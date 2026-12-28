//! Custom offline list-price override loader (`--prices` / `--pricing-file`).
//!
//! Override files are JSON documents (valid YAML 1.2) using schema `"urollup:PriceTable/v1"`.
//! Override rows take precedence over bundled rows for the dates and context bands they
//! cover; overlapping override rows within or across files fail closed.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::TokenRates;
use super::table::{PriceKey, PriceRow, PriceTable, PriceTableError, PriceTableOverride};
use crate::accounting::money::Decimal;
use crate::ledger::names::Name;

/// Schema identifier required on every custom list-price override document.
pub const PRICE_TABLE_SCHEMA: &str = "urollup:PriceTable/v1";

/// Maximum override file size accepted (16 MiB), preventing accidental OOM on huge files.
const MAX_OVERRIDE_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// Failure loading, parsing, or validating a `--prices` override file.
#[derive(Debug, thiserror::Error)]
pub enum PriceOverrideError {
    /// Reading the override file failed.
    #[error("cannot read price override file {}: {source}", path.display())]
    Io {
        /// Path passed to `--prices`.
        path: PathBuf,
        /// Underlying filesystem error.
        #[source]
        source: std::io::Error,
    },
    /// The override file exceeded the safety size limit.
    #[error("price override file {} is too large ({bytes} bytes; max {MAX_OVERRIDE_FILE_BYTES})", path.display())]
    FileTooLarge {
        /// Path passed to `--prices`.
        path: PathBuf,
        /// File length in bytes.
        bytes: u64,
    },
    /// JSON parsing or schema shape failed.
    #[error("invalid JSON in price override file {}: {source}", path.display())]
    Json {
        /// Path passed to `--prices`.
        path: PathBuf,
        /// Serde JSON error.
        #[source]
        source: serde_json::Error,
    },
    /// Schema header did not match [`PRICE_TABLE_SCHEMA`].
    #[error("unsupported schema {found:?} in price override file {} (expected {PRICE_TABLE_SCHEMA:?})", path.display())]
    UnsupportedSchema {
        /// Path passed to `--prices`.
        path: PathBuf,
        /// Schema string found in the document.
        found: String,
    },
    /// A row or header field failed validation.
    #[error("invalid {field} in price override file {}: {detail}", path.display())]
    InvalidField {
        /// Path passed to `--prices`.
        path: PathBuf,
        /// Field name.
        field: &'static str,
        /// Validation failure explanation.
        detail: String,
    },
    /// Table-level validation (currency, date interval, or overlapping overrides) failed.
    #[error("invalid price override table: {0}")]
    Table(#[from] PriceTableError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPriceTableFile {
    schema: String,
    version: String,
    #[serde(default)]
    reviewed_date: Option<String>,
    rows: Vec<RawPriceRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPriceRow {
    provider: String,
    channel: String,
    model: String,
    #[serde(default)]
    aliases: Vec<String>,
    effective_from: String,
    #[serde(default)]
    effective_until: Option<String>,
    #[serde(default)]
    tier: Option<String>,
    #[serde(default)]
    speed: Option<String>,
    #[serde(default)]
    geography: Option<String>,
    #[serde(default)]
    input_over: Option<u64>,
    currency: String,
    #[serde(default)]
    uncached_input: Option<Decimal>,
    #[serde(default)]
    cache_read: Option<Decimal>,
    #[serde(default)]
    cache_write_5m: Option<Decimal>,
    #[serde(default)]
    cache_write_1h: Option<Decimal>,
    #[serde(default)]
    cache_write_unspecified: Option<Decimal>,
    #[serde(default)]
    output: Option<Decimal>,
    #[serde(default)]
    provider_only: Option<Decimal>,
}

fn require_non_empty<'a>(
    value: &'a str,
    field: &'static str,
    path: &Path,
) -> Result<&'a str, PriceOverrideError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(PriceOverrideError::InvalidField {
            path: path.to_path_buf(),
            field,
            detail: "must be a non-empty string".to_owned(),
        });
    }
    Ok(trimmed)
}

fn parse_effective_timestamp(
    raw: &str,
    field: &'static str,
    path: &Path,
) -> Result<Timestamp, PriceOverrideError> {
    let trimmed = require_non_empty(raw, field, path)?;
    if trimmed.contains(['T', 't', ' ']) {
        return trimmed.parse::<Timestamp>().map_err(|error| PriceOverrideError::InvalidField {
            path: path.to_path_buf(),
            field,
            detail: error.to_string(),
        });
    }
    let date = trimmed.parse::<Date>().map_err(|error| PriceOverrideError::InvalidField {
        path: path.to_path_buf(),
        field,
        detail: error.to_string(),
    })?;
    format!("{date}T00:00:00Z").parse::<Timestamp>().map_err(|error| {
        PriceOverrideError::InvalidField {
            path: path.to_path_buf(),
            field,
            detail: error.to_string(),
        }
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Parse and validate one `urollup:PriceTable/v1` JSON override document from raw bytes,
/// returning its expanded [`PriceRow`]s and SHA-256 [`PriceTableOverride`] provenance.
pub fn parse_price_table_override(
    bytes: &[u8],
    path: &Path,
) -> Result<(Vec<PriceRow>, PriceTableOverride), PriceOverrideError> {
    let raw: RawPriceTableFile = serde_json::from_slice(bytes)
        .map_err(|source| PriceOverrideError::Json { path: path.to_path_buf(), source })?;
    if raw.schema != PRICE_TABLE_SCHEMA {
        return Err(PriceOverrideError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: raw.schema,
        });
    }
    let version = require_non_empty(&raw.version, "version", path)?.to_owned();
    let reviewed = match raw.reviewed_date.as_deref() {
        Some(raw_date) => {
            let trimmed = require_non_empty(raw_date, "reviewed_date", path)?;
            let parsed =
                trimmed.parse::<Date>().map_err(|error| PriceOverrideError::InvalidField {
                    path: path.to_path_buf(),
                    field: "reviewed_date",
                    detail: error.to_string(),
                })?;
            Some(parsed.to_string())
        }
        None => None,
    };

    let mut rows = Vec::with_capacity(raw.rows.len());
    for entry in raw.rows {
        let provider = Name::new(require_non_empty(&entry.provider, "provider", path)?);
        let channel = Name::new(require_non_empty(&entry.channel, "channel", path)?);
        let model = require_non_empty(&entry.model, "model", path)?;
        let tier = match entry.tier.as_deref() {
            Some(val) => Name::new(require_non_empty(val, "tier", path)?),
            None => Name::new("standard"),
        };
        let speed = match entry.speed.as_deref() {
            Some(val) => Name::new(require_non_empty(val, "speed", path)?),
            None => Name::new("standard"),
        };
        let geography = match entry.geography.as_deref() {
            Some(val) => Name::new(require_non_empty(val, "geography", path)?),
            None => Name::new("global"),
        };
        let currency = Name::new(require_non_empty(&entry.currency, "currency", path)?);
        let effective_from =
            parse_effective_timestamp(&entry.effective_from, "effective_from", path)?;
        let effective_until = entry
            .effective_until
            .as_deref()
            .map(|val| parse_effective_timestamp(val, "effective_until", path))
            .transpose()?;

        let mut models = Vec::with_capacity(1 + entry.aliases.len());
        let mut seen_models = BTreeSet::new();
        seen_models.insert(model.to_owned());
        models.push(model.to_owned());
        for alias in &entry.aliases {
            let trimmed = require_non_empty(alias, "aliases", path)?;
            if !seen_models.insert(trimmed.to_owned()) {
                return Err(PriceOverrideError::InvalidField {
                    path: path.to_path_buf(),
                    field: "aliases",
                    detail: format!("duplicate model/alias {trimmed:?} in the same row"),
                });
            }
            models.push(trimmed.to_owned());
        }

        let rates = TokenRates {
            uncached_input: entry.uncached_input,
            cache_read: entry.cache_read,
            cache_write_5m: entry.cache_write_5m,
            cache_write_1h: entry.cache_write_1h,
            cache_write_unspecified: entry.cache_write_unspecified,
            output: entry.output,
            provider_only: entry.provider_only,
        };

        for model_name in models {
            rows.push(PriceRow {
                key: PriceKey {
                    provider,
                    channel,
                    model: Name::new(&model_name),
                    tier,
                    speed,
                    geography,
                },
                effective_from,
                effective_until,
                input_over: entry.input_over,
                currency,
                rates,
            });
        }
    }

    let info = PriceTableOverride { version, sha256: sha256_hex(bytes), reviewed };
    Ok((rows, info))
}

/// Load one or more custom JSON override files and merge them on top of `base`.
///
/// Override rows take precedence over bundled rows for the dates and bands they cover;
/// overlapping override rows within or across files fail with [`PriceOverrideError::Table`].
pub fn load_price_table_with_overrides(
    base: &PriceTable,
    paths: &[PathBuf],
) -> Result<PriceTable, PriceOverrideError> {
    let mut all_rows = Vec::new();
    let mut all_overrides = Vec::with_capacity(paths.len());
    for path in paths {
        let meta = std::fs::metadata(path)
            .map_err(|source| PriceOverrideError::Io { path: path.clone(), source })?;
        if meta.len() > MAX_OVERRIDE_FILE_BYTES {
            return Err(PriceOverrideError::FileTooLarge { path: path.clone(), bytes: meta.len() });
        }
        let bytes = std::fs::read(path)
            .map_err(|source| PriceOverrideError::Io { path: path.clone(), source })?;
        let (rows, info) = parse_price_table_override(&bytes, path)?;
        all_rows.extend(rows);
        all_overrides.push(info);
    }
    Ok(base.merge_overrides(all_rows, all_overrides)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounting::pricing::builtin::builtin_price_table;
    use crate::accounting::pricing::price_component;
    use crate::ledger::tokens::TokenMeasures;

    fn write_override(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, body).expect("write override fixture");
        path
    }

    #[test]
    fn custom_override_prices_unknown_model_overrides_bundled_and_records_sha256() {
        let dir = tempfile::tempdir().unwrap();
        let json = r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "custom-2026.12",
  "reviewed_date": "2026-12-27",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "custom-future-model",
      "aliases": ["custom-future-model-2026-12"],
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "5",
      "cache_read": "0.5",
      "output": "25"
    },
    {
      "provider": "openai",
      "channel": "api",
      "model": "gpt-6.3-astra",
      "effective_from": "2026-12-15T00:00:00Z",
      "currency": "USD",
      "uncached_input": "6",
      "cache_read": "0.3",
      "output": "30"
    }
  ]
}"#;
        let path = write_override(dir.path(), "prices.json", json);
        let merged =
            load_price_table_with_overrides(builtin_price_table(), std::slice::from_ref(&path))
                .unwrap();

        assert_eq!(merged.version(), "urollup-2026.12+custom-2026.12");
        assert_eq!(merged.reviewed(), "2026-12-27");
        assert_eq!(merged.overrides().len(), 1);
        assert_eq!(merged.overrides()[0].sha256, sha256_hex(json.as_bytes()));
        assert_eq!(merged.overrides()[0].sha256.len(), 64);

        let usage = TokenMeasures {
            uncached_input: Some(1_000_000),
            cache_read: Some(1_000_000),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };
        let dec20: Timestamp = "2026-12-20T00:00:00Z".parse().unwrap();
        let dec01: Timestamp = "2026-12-01T00:00:00Z".parse().unwrap();

        // Custom model and its alias both price cleanly.
        for model in ["custom-future-model", "custom-future-model-2026-12"] {
            let key = PriceKey {
                provider: Name::new("openai"),
                channel: Name::new("api"),
                model: Name::new(model),
                tier: Name::new("standard"),
                speed: Name::new("standard"),
                geography: Name::new("global"),
            };
            let priced = price_component(&merged, key, Some(dec20), &usage).unwrap();
            assert_eq!(priced.unmatched, None);
            assert_eq!(priced.tokens.known_amount.to_string(), "30.5");
        }

        // Bundled gpt-6.3-astra keeps its bundled rates before 2026-12-15 (base <=272K and
        // long-context >272K) and uses the flat override on/after 2026-12-15.
        let astra_key = PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new("gpt-6.3-astra"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let short_usage = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(100_000),
            output: Some(100_000),
            ..TokenMeasures::default()
        };
        let before_short = price_component(&merged, astra_key, Some(dec01), &short_usage).unwrap();
        assert_eq!(before_short.tokens.known_amount.to_string(), "4.84"); // 0.1*($8 + $0.4 + $40)
        let before_long = price_component(&merged, astra_key, Some(dec01), &usage).unwrap();
        assert_eq!(before_long.tokens.known_amount.to_string(), "76.8"); // $16 + $0.8 + $60
        let after_short = price_component(&merged, astra_key, Some(dec20), &short_usage).unwrap();
        assert_eq!(after_short.tokens.known_amount.to_string(), "3.63"); // 0.1*($6 + $0.3 + $30)
        let after_long = price_component(&merged, astra_key, Some(dec20), &usage).unwrap();
        assert_eq!(after_long.tokens.known_amount.to_string(), "36.3"); // flat override $6 + $0.3 + $30
    }

    #[test]
    fn overlapping_overrides_across_files_and_malformed_inputs_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let first = write_override(
            dir.path(),
            "first.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "overlap-model",
      "effective_from": "2026-01-01",
      "currency": "USD",
      "uncached_input": "1",
      "output": "2"
    }
  ]
}"#,
        );
        let second = write_override(
            dir.path(),
            "second.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "v2",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "overlap-model",
      "effective_from": "2026-06-01",
      "currency": "USD",
      "uncached_input": "3",
      "output": "4"
    }
  ]
}"#,
        );
        let err = load_price_table_with_overrides(builtin_price_table(), &[first, second])
            .expect_err("overlapping overrides must fail");
        assert!(matches!(err, PriceOverrideError::Table(PriceTableError::OverlappingRates(_))));

        // Wrong schema fails closed.
        let bad_schema = write_override(
            dir.path(),
            "bad-schema.json",
            r#"{"schema":"urollup:PriceTable/v99","version":"v1","rows":[]}"#,
        );
        let err = load_price_table_with_overrides(builtin_price_table(), &[bad_schema])
            .expect_err("wrong schema must fail");
        assert!(matches!(err, PriceOverrideError::UnsupportedSchema { .. }));

        // Malformed JSON fails closed.
        let malformed = write_override(dir.path(), "bad.json", "{ not json");
        let err = load_price_table_with_overrides(builtin_price_table(), &[malformed])
            .expect_err("malformed JSON must fail");
        assert!(matches!(err, PriceOverrideError::Json { .. }));

        // JSON float rate fails closed (Decimal requires exact strings).
        let float_rate = write_override(
            dir.path(),
            "float.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "float-model",
      "effective_from": "2026-01-01",
      "currency": "USD",
      "uncached_input": 1.5
    }
  ]
}"#,
        );
        let err = load_price_table_with_overrides(builtin_price_table(), &[float_rate])
            .expect_err("numeric JSON float rate must fail");
        assert!(matches!(err, PriceOverrideError::Json { .. }));
    }
}
