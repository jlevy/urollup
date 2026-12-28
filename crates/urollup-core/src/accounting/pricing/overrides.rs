//! Custom offline list-price override loader (`--prices` / `--pricing-file`).
//!
//! Override files are JSON documents (valid YAML 1.2) using schema `"urollup:PriceTable/v1"`.
//! Override rows take precedence over bundled rows for the dates and context bands they
//! cover; overlapping override rows within or across files fail closed.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Read as _;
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
    #[error("invalid price override table ({}): {source}", format_paths(paths))]
    Table {
        /// Override file path(s) involved in the validation failure.
        paths: Vec<PathBuf>,
        /// Underlying table validation error.
        #[source]
        source: PriceTableError,
    },
}

fn format_paths(paths: &[PathBuf]) -> String {
    paths.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", ")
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

struct ValidatedRow<'a> {
    provider: &'a str,
    channel: &'a str,
    models: Vec<&'a str>,
    tiers: &'static [&'static str],
    explicit_tier: Option<&'a str>,
    speed: &'a str,
    geographies: &'static [&'static str],
    explicit_geography: Option<&'a str>,
    effective_from: Timestamp,
    effective_until: Option<Timestamp>,
    input_over: Option<u64>,
    currency: &'a str,
    rates: TokenRates,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct OverlapKey<'a> {
    provider: &'a str,
    channel: &'a str,
    model: &'a str,
    tier: &'a str,
    speed: &'a str,
    geography: &'a str,
    input_over: Option<u64>,
}

struct OverlapEntry<'a> {
    key: OverlapKey<'a>,
    effective_from: Timestamp,
    effective_until: Option<Timestamp>,
}

const DEFAULT_TIERS: &[&str] = &["standard", "default"];
const DEFAULT_GEOGRAPHIES: &[&str] = &["global", "not_available"];

/// Parse and validate one `urollup:PriceTable/v1` JSON override document from raw bytes,
/// returning its expanded [`PriceRow`]s and SHA-256 [`PriceTableOverride`] provenance.
///
/// When a row omits `tier`, it expands to both `"standard"` and `"default"` so it matches
/// real Codex (`service_tier: "default"`) and default-assumed logs alike. When a row omits
/// `geography`, it expands to both `"global"` and `"not_available"` so it matches real
/// Claude (`inference_geo: "not_available"`) and default-assumed logs alike. Explicit
/// `tier` or `geography` values match only that exact value.
pub fn parse_price_table_override(
    bytes: &[u8],
    path: &Path,
) -> Result<(Vec<PriceRow>, PriceTableOverride), PriceOverrideError> {
    let byte_len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if byte_len > MAX_OVERRIDE_FILE_BYTES {
        return Err(PriceOverrideError::FileTooLarge { path: path.to_path_buf(), bytes: byte_len });
    }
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

    // Pass 1: validate every row completely (including currency, effective interval,
    // non-empty rates, aliases, and intra-file overlaps) BEFORE interning any strings
    // into process-global `Name` storage.
    let mut validated = Vec::with_capacity(raw.rows.len());
    let mut overlap_check: Vec<OverlapEntry<'_>> = Vec::new();
    for entry in &raw.rows {
        let provider = require_non_empty(&entry.provider, "provider", path)?;
        let channel = require_non_empty(&entry.channel, "channel", path)?;
        let model = require_non_empty(&entry.model, "model", path)?;
        let explicit_tier =
            entry.tier.as_deref().map(|val| require_non_empty(val, "tier", path)).transpose()?;
        let speed = match entry.speed.as_deref() {
            Some(val) => require_non_empty(val, "speed", path)?,
            None => "standard",
        };
        let explicit_geography = entry
            .geography
            .as_deref()
            .map(|val| require_non_empty(val, "geography", path))
            .transpose()?;
        let currency = require_non_empty(&entry.currency, "currency", path)?;
        if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(PriceOverrideError::InvalidField {
                path: path.to_path_buf(),
                field: "currency",
                detail: format!(
                    "must be a 3-letter uppercase ISO currency code (found {currency:?})"
                ),
            });
        }
        let effective_from =
            parse_effective_timestamp(&entry.effective_from, "effective_from", path)?;
        let effective_until = entry
            .effective_until
            .as_deref()
            .map(|val| parse_effective_timestamp(val, "effective_until", path))
            .transpose()?;
        if effective_until.is_some_and(|until| until <= effective_from) {
            return Err(PriceOverrideError::InvalidField {
                path: path.to_path_buf(),
                field: "effective_until",
                detail: "must be strictly after effective_from".to_owned(),
            });
        }

        let mut models = Vec::with_capacity(1 + entry.aliases.len());
        let mut seen_models = BTreeSet::new();
        seen_models.insert(model);
        models.push(model);
        for alias in &entry.aliases {
            let trimmed = require_non_empty(alias, "aliases", path)?;
            if !seen_models.insert(trimmed) {
                return Err(PriceOverrideError::InvalidField {
                    path: path.to_path_buf(),
                    field: "aliases",
                    detail: format!("duplicate model/alias {trimmed:?} in the same row"),
                });
            }
            models.push(trimmed);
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
        if !rates.has_any_rate() {
            return Err(PriceOverrideError::InvalidField {
                path: path.to_path_buf(),
                field: "rates",
                detail: format!("row for model {model:?} must specify at least one token rate"),
            });
        }

        let tiers = if explicit_tier.is_some() { &[][..] } else { DEFAULT_TIERS };
        let geographies = if explicit_geography.is_some() { &[][..] } else { DEFAULT_GEOGRAPHIES };
        let tier_slice: &[&str] = match explicit_tier {
            Some(ref val) => std::slice::from_ref(val),
            None => tiers,
        };
        let geo_slice: &[&str] = match explicit_geography {
            Some(ref val) => std::slice::from_ref(val),
            None => geographies,
        };
        for &model_name in &models {
            for &tier_name in tier_slice {
                for &geo_name in geo_slice {
                    overlap_check.push(OverlapEntry {
                        key: OverlapKey {
                            provider,
                            channel,
                            model: model_name,
                            tier: tier_name,
                            speed,
                            geography: geo_name,
                            input_over: entry.input_over,
                        },
                        effective_from,
                        effective_until,
                    });
                }
            }
        }

        validated.push(ValidatedRow {
            provider,
            channel,
            models,
            tiers,
            explicit_tier,
            speed,
            geographies,
            explicit_geography,
            effective_from,
            effective_until,
            input_over: entry.input_over,
            currency,
            rates,
        });
    }

    overlap_check.sort_by_key(|entry| (entry.key, entry.effective_from));
    for pair in overlap_check.windows(2) {
        if pair[0].key == pair[1].key
            && pair[0].effective_until.is_none_or(|until| pair[1].effective_from < until)
        {
            return Err(PriceOverrideError::Table {
                paths: vec![path.to_path_buf()],
                source: PriceTableError::OverlappingRates(Name::new(pair[0].key.model)),
            });
        }
    }

    // Pass 2: intern validated strings and materialize rows.
    let mut rows = Vec::with_capacity(overlap_check.len());
    for entry in validated {
        let provider = Name::new(entry.provider);
        let channel = Name::new(entry.channel);
        let speed = Name::new(entry.speed);
        let currency = Name::new(entry.currency);
        let tier_slice: &[&str] = match entry.explicit_tier {
            Some(ref val) => std::slice::from_ref(val),
            None => entry.tiers,
        };
        let geo_slice: &[&str] = match entry.explicit_geography {
            Some(ref val) => std::slice::from_ref(val),
            None => entry.geographies,
        };
        let interned_tiers: Vec<Name> = tier_slice.iter().map(|&t| Name::new(t)).collect();
        let interned_geos: Vec<Name> = geo_slice.iter().map(|&g| Name::new(g)).collect();

        for model_name in entry.models {
            let model = Name::new(model_name);
            for &tier in &interned_tiers {
                for &geography in &interned_geos {
                    rows.push(PriceRow {
                        key: PriceKey { provider, channel, model, tier, speed, geography },
                        effective_from: entry.effective_from,
                        effective_until: entry.effective_until,
                        input_over: entry.input_over,
                        currency,
                        rates: entry.rates,
                    });
                }
            }
        }
    }

    let info = PriceTableOverride { version, sha256: sha256_hex(bytes), reviewed };
    Ok((rows, info))
}

fn read_override_file(path: &Path) -> Result<Vec<u8>, PriceOverrideError> {
    let meta = std::fs::metadata(path)
        .map_err(|source| PriceOverrideError::Io { path: path.to_path_buf(), source })?;
    if !meta.is_file() {
        return Err(PriceOverrideError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "price override path is not a regular file",
            ),
        });
    }
    let file = std::fs::File::open(path)
        .map_err(|source| PriceOverrideError::Io { path: path.to_path_buf(), source })?;
    let opened = file
        .metadata()
        .map_err(|source| PriceOverrideError::Io { path: path.to_path_buf(), source })?;
    if !opened.is_file() {
        return Err(PriceOverrideError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "price override path changed or is not a regular file",
            ),
        });
    }
    if opened.len() > MAX_OVERRIDE_FILE_BYTES {
        return Err(PriceOverrideError::FileTooLarge {
            path: path.to_path_buf(),
            bytes: opened.len(),
        });
    }
    let mut bytes = Vec::new();
    file.take(MAX_OVERRIDE_FILE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| PriceOverrideError::Io { path: path.to_path_buf(), source })?;
    let byte_len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if byte_len > MAX_OVERRIDE_FILE_BYTES {
        return Err(PriceOverrideError::FileTooLarge { path: path.to_path_buf(), bytes: byte_len });
    }
    Ok(bytes)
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
        let bytes = read_override_file(path)?;
        let (rows, info) = parse_price_table_override(&bytes, path)?;
        all_rows.extend(rows);
        all_overrides.push(info);
    }
    base.merge_overrides(all_rows, all_overrides)
        .map_err(|source| PriceOverrideError::Table { paths: paths.to_vec(), source })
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
        assert_eq!(merged.reviewed(), "2026-12-12");
        assert_eq!(merged.overrides().len(), 1);
        assert_eq!(merged.overrides()[0].reviewed.as_deref(), Some("2026-12-27"));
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
        let err = load_price_table_with_overrides(
            builtin_price_table(),
            &[first.clone(), second.clone()],
        )
        .expect_err("overlapping overrides must fail");
        assert!(matches!(
            err,
            PriceOverrideError::Table { source: PriceTableError::OverlappingRates(_), .. }
        ));
        let msg = err.to_string();
        assert!(msg.contains(&first.display().to_string()), "{msg}");
        assert!(msg.contains(&second.display().to_string()), "{msg}");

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

    #[test]
    fn oversized_override_bytes_and_files_fail_closed() {
        let oversized_len = usize::try_from(MAX_OVERRIDE_FILE_BYTES).unwrap() + 1;
        let bytes = vec![b' '; oversized_len];
        let fake_path = Path::new("oversized-direct.json");
        let err = parse_price_table_override(&bytes, fake_path)
            .expect_err("direct oversized bytes must fail");
        assert!(matches!(err, PriceOverrideError::FileTooLarge { .. }));
        assert!(err.to_string().contains("oversized-direct.json"), "{err}");

        let dir = tempfile::tempdir().unwrap();
        let big_file = dir.path().join("too-big.json");
        let sparse_bytes = MAX_OVERRIDE_FILE_BYTES * 4;
        let file = std::fs::File::create(&big_file).unwrap();
        file.set_len(sparse_bytes).unwrap();
        drop(file);
        let err =
            load_price_table_with_overrides(builtin_price_table(), std::slice::from_ref(&big_file))
                .expect_err("oversized file on disk must fail");
        assert!(
            matches!(err, PriceOverrideError::FileTooLarge { bytes, .. } if bytes == sparse_bytes),
            "expected fast-fail with exact file length {sparse_bytes}, got {err:?}",
        );
        assert!(err.to_string().contains(&big_file.display().to_string()), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_regular_override_file_loads_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let target = write_override(
            dir.path(),
            "prices-2026-12.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "symlink-2026.12",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "symlink-model",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "2",
      "output": "8"
    }
  ]
}"#,
        );
        let link = dir.path().join("prices-current.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let merged = load_price_table_with_overrides(builtin_price_table(), &[link]).unwrap();
        assert_eq!(merged.version(), "urollup-2026.12+symlink-2026.12");

        let usage = TokenMeasures {
            uncached_input: Some(1_000_000),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };
        let key = PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new("symlink-model"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let ts: Timestamp = "2026-12-20T00:00:00Z".parse().unwrap();
        let priced = price_component(&merged, key, Some(ts), &usage).unwrap();
        assert_eq!(priced.unmatched, None);
        assert_eq!(priced.tokens.known_amount.to_string(), "10");
    }

    #[cfg(unix)]
    #[test]
    fn fifo_and_non_regular_override_paths_are_rejected_without_blocking() {
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("prices.fifo");
        let status = std::process::Command::new("mkfifo").arg(&fifo).status().unwrap();
        assert!(status.success(), "mkfifo creates FIFO");
        let err =
            load_price_table_with_overrides(builtin_price_table(), std::slice::from_ref(&fifo))
                .expect_err("FIFO must be rejected without blocking");
        assert!(matches!(err, PriceOverrideError::Io { .. }));
        assert!(err.to_string().contains("not a regular file"), "{err}");

        let fifo_link = dir.path().join("fifo-link.json");
        std::os::unix::fs::symlink(&fifo, &fifo_link).unwrap();
        let err = load_price_table_with_overrides(builtin_price_table(), &[fifo_link])
            .expect_err("symlink to FIFO must be rejected without blocking");
        assert!(matches!(err, PriceOverrideError::Io { .. }));
        assert!(err.to_string().contains("not a regular file"), "{err}");

        let dev_zero_link = dir.path().join("zero-link.json");
        std::os::unix::fs::symlink("/dev/zero", &dev_zero_link).unwrap();
        let err = load_price_table_with_overrides(builtin_price_table(), &[dev_zero_link])
            .expect_err("symlink to /dev/zero must be rejected");
        assert!(matches!(err, PriceOverrideError::Io { .. }));
        assert!(err.to_string().contains("not a regular file"), "{err}");

        let err =
            load_price_table_with_overrides(builtin_price_table(), &[dir.path().to_path_buf()])
                .expect_err("directory must be rejected");
        assert!(matches!(err, PriceOverrideError::Io { .. }));
        assert!(err.to_string().contains("not a regular file"), "{err}");
    }

    #[test]
    fn omitted_geography_and_tier_match_real_claude_and_codex_requests() {
        use crate::accounting::pricing::builtin::default_pricing_policy;
        use crate::accounting::pricing::request::price_request;
        use crate::accounting::pricing::table::UnpricedReason;
        use crate::ledger::entities::{
            ModelBasis, ModelName, Pricing, PricingContext, ServiceTier, TierBasis,
        };
        use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
        use crate::ledger::reconcile::{
            LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
            reconcile,
        };
        use crate::selection::Agent;
        use crate::sources::evidence::{EvidenceRef, SourceTable};

        let dir = tempfile::tempdir().unwrap();
        let path = write_override(
            dir.path(),
            "defaults.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "defaults-1",
  "rows": [
    {
      "provider": "anthropic",
      "channel": "api",
      "model": "claude-custom-omitted",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "4",
      "output": "20"
    },
    {
      "provider": "anthropic",
      "channel": "api",
      "model": "claude-sonnet-4-6",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "7",
      "output": "21"
    },
    {
      "provider": "openai",
      "channel": "api",
      "model": "gpt-custom-omitted",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "3",
      "output": "15"
    },
    {
      "provider": "openai",
      "channel": "api",
      "model": "gpt-5.4",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "9",
      "output": "27"
    }
  ]
}"#,
        );
        let merged = load_price_table_with_overrides(builtin_price_table(), &[path]).unwrap();

        let make_request = |model: &str, context: PricingContext| {
            let source_table = SourceTable::from_ordered(vec![
                IdentityKey::new(IdPrefix::Source, "test-src", vec![KeyComponent::text("src")])
                    .derive_id()
                    .unwrap(),
            ]);
            let mut obs = RequestObservation::new(EvidenceRef { source: 0, offset: 0, length: 1 });
            obs.timestamp = Some("2026-12-20T00:00:00Z".parse::<Timestamp>().unwrap().into());
            obs.owner = OwnerEvidence::None;
            obs.model = Some(ModelName { name: Name::new(model), basis: ModelBasis::Served });
            obs.pricing = Some(Pricing::new(context));
            obs.usage = Some(
                TokenMeasures {
                    uncached_input: Some(1_000_000),
                    cache_read: Some(0),
                    output: Some(1_000_000),
                    ..TokenMeasures::default()
                }
                .into(),
            );
            obs.role = ObservationRole::Original;
            let ledger = reconcile(
                ReconcileInput { source_table, requests: vec![obs], ..ReconcileInput::default() },
                &LatestRevision,
            )
            .unwrap();
            ledger.requests.values().next().unwrap().clone()
        };

        // Real Claude log: inference_geo = "not_available", service_tier = "standard".
        let claude_ctx = PricingContext {
            provider: Some(Name::new("anthropic")),
            billing_channel: Some(Name::new("api")),
            service_tier: Some(ServiceTier {
                name: Name::new("standard"),
                basis: TierBasis::Request,
            }),
            speed: Some(Name::new("standard")),
            inference_geo: Some(Name::new("not_available")),
            conflicted: false,
        };
        let claude_custom = price_request(
            &make_request("claude-custom-omitted", claude_ctx.clone()),
            &merged,
            default_pricing_policy(Agent::Claude),
            None,
        )
        .unwrap();
        assert_eq!(claude_custom.models[0].price.unmatched, None);
        assert_eq!(claude_custom.models[0].price.tokens.known_amount.to_string(), "24");

        // Bundled Claude model override also supersedes bundled `not_available` row.
        let claude_bundled = price_request(
            &make_request("claude-sonnet-4-6", claude_ctx.clone()),
            &merged,
            default_pricing_policy(Agent::Claude),
            None,
        )
        .unwrap();
        assert_eq!(claude_bundled.models[0].price.unmatched, None);
        assert_eq!(claude_bundled.models[0].price.tokens.known_amount.to_string(), "28");

        // Omitted geography does NOT silently match US residency.
        let claude_us = price_request(
            &make_request(
                "claude-custom-omitted",
                PricingContext { inference_geo: Some(Name::new("us")), ..claude_ctx },
            ),
            &merged,
            default_pricing_policy(Agent::Claude),
            None,
        )
        .unwrap();
        assert_eq!(claude_us.models[0].price.unmatched, Some(UnpricedReason::NoMatchingRate));

        // Real Codex log: service_tier = "default", geography omitted (-> default "global").
        let codex_ctx = PricingContext {
            provider: Some(Name::new("openai")),
            billing_channel: Some(Name::new("api")),
            service_tier: Some(ServiceTier {
                name: Name::new("default"),
                basis: TierBasis::ThreadSetting,
            }),
            speed: None,
            inference_geo: None,
            conflicted: false,
        };
        let codex_custom = price_request(
            &make_request("gpt-custom-omitted", codex_ctx.clone()),
            &merged,
            default_pricing_policy(Agent::Codex),
            None,
        )
        .unwrap();
        assert_eq!(codex_custom.models[0].price.unmatched, None);
        assert_eq!(codex_custom.models[0].price.tokens.known_amount.to_string(), "18");

        // Bundled OpenAI model override also supersedes bundled `default` tier row.
        let codex_bundled = price_request(
            &make_request("gpt-5.4", codex_ctx.clone()),
            &merged,
            default_pricing_policy(Agent::Codex),
            None,
        )
        .unwrap();
        assert_eq!(codex_bundled.models[0].price.unmatched, None);
        assert_eq!(codex_bundled.models[0].price.tokens.known_amount.to_string(), "36");

        // Omitted tier does NOT silently match priority tier.
        let codex_priority = price_request(
            &make_request(
                "gpt-custom-omitted",
                PricingContext {
                    service_tier: Some(ServiceTier {
                        name: Name::new("priority"),
                        basis: TierBasis::ThreadSetting,
                    }),
                    ..codex_ctx
                },
            ),
            &merged,
            default_pricing_policy(Agent::Codex),
            None,
        )
        .unwrap();
        assert_eq!(codex_priority.models[0].price.unmatched, Some(UnpricedReason::NoMatchingRate));
    }

    #[test]
    fn invalid_currency_dates_all_none_rates_and_intra_file_overlaps_report_file_path() {
        let dir = tempfile::tempdir().unwrap();

        // All-None rate row is rejected before interning and names the file path.
        let empty_rates = write_override(
            dir.path(),
            "empty-rates.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "no-rates-model",
      "effective_from": "2026-01-01",
      "currency": "USD"
    }
  ]
}"#,
        );
        let err = load_price_table_with_overrides(
            builtin_price_table(),
            std::slice::from_ref(&empty_rates),
        )
        .expect_err("row with all-None rates must fail");
        assert!(matches!(err, PriceOverrideError::InvalidField { field: "rates", .. }));
        assert!(err.to_string().contains(&empty_rates.display().to_string()), "{err}");

        // Invalid currency (lowercase / wrong length) is rejected and names the file path.
        for bad_currency in ["usd", "US", "USDD", "US1"] {
            let bad_curr = write_override(
                dir.path(),
                "bad-currency.json",
                &format!(
                    r#"{{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {{
      "provider": "openai",
      "channel": "api",
      "model": "bad-curr-model",
      "effective_from": "2026-01-01",
      "currency": "{bad_currency}",
      "uncached_input": "1"
    }}
  ]
}}"#
                ),
            );
            let err = load_price_table_with_overrides(
                builtin_price_table(),
                std::slice::from_ref(&bad_curr),
            )
            .expect_err("invalid currency must fail");
            assert!(matches!(err, PriceOverrideError::InvalidField { field: "currency", .. }));
            assert!(err.to_string().contains(&bad_curr.display().to_string()), "{err}");
        }

        // Equal or reversed effective_from / effective_until fails and names the file path.
        for until in ["2026-01-01", "2025-12-31"] {
            let bad_dates = write_override(
                dir.path(),
                "bad-dates.json",
                &format!(
                    r#"{{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {{
      "provider": "openai",
      "channel": "api",
      "model": "bad-dates-model",
      "effective_from": "2026-01-01",
      "effective_until": "{until}",
      "currency": "USD",
      "uncached_input": "1"
    }}
  ]
}}"#
                ),
            );
            let err = load_price_table_with_overrides(
                builtin_price_table(),
                std::slice::from_ref(&bad_dates),
            )
            .expect_err("invalid effective date interval must fail");
            assert!(matches!(
                err,
                PriceOverrideError::InvalidField { field: "effective_until", .. }
            ));
            assert!(err.to_string().contains(&bad_dates.display().to_string()), "{err}");
        }

        // Intra-file overlap fails closed and names the exact file path.
        let intra = write_override(
            dir.path(),
            "intra-overlap.json",
            r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "v1",
  "rows": [
    {
      "provider": "openai",
      "channel": "api",
      "model": "dup-model",
      "effective_from": "2026-01-01",
      "currency": "USD",
      "uncached_input": "1"
    },
    {
      "provider": "openai",
      "channel": "api",
      "model": "dup-model",
      "tier": "default",
      "effective_from": "2026-06-01",
      "currency": "USD",
      "uncached_input": "2"
    }
  ]
}"#,
        );
        let err =
            load_price_table_with_overrides(builtin_price_table(), std::slice::from_ref(&intra))
                .expect_err("intra-file overlap must fail");
        assert!(matches!(
            err,
            PriceOverrideError::Table { source: PriceTableError::OverlappingRates(_), .. }
        ));
        assert!(err.to_string().contains(&intra.display().to_string()), "{err}");
    }
}
