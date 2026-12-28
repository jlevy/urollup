//! Validated, offline date and context-band matching for explicit model/rate keys.

use std::borrow::Cow;

use jiff::Timestamp;
use jiff::civil::Date;

use super::TokenRates;
use super::builtin::{BUILTIN_REVIEWED_DATE, BUILTIN_TABLE_VERSION, STALE_AFTER_DAYS};
use crate::ledger::names::Name;

/// Every recorded/default-resolved dimension must match exactly.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PriceKey {
    /// Provider, not the coding agent.
    pub provider: Name,
    /// Billing channel such as the first-party API.
    pub channel: Name,
    /// Exact model ID or an explicitly expanded table alias.
    pub model: Name,
    /// Service tier.
    pub tier: Name,
    /// Inference speed, independent of service tier.
    pub speed: Name,
    /// Inference geography, independent of machine timezone.
    pub geography: Name,
}

/// One reviewed or configured interval and whole-request context band.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceRow {
    /// Exact match dimensions.
    pub key: PriceKey,
    /// Inclusive UTC lower bound.
    pub effective_from: Timestamp,
    /// Exclusive UTC upper bound, or open-ended when the source states no end.
    pub effective_until: Option<Timestamp>,
    /// This band applies only when inclusive input exceeds the threshold.
    pub input_over: Option<u64>,
    /// Three-letter uppercase ISO currency code; never inferred or converted.
    pub currency: Name,
    /// Disjoint per-million rates.
    pub rates: TokenRates,
}

/// Identity and SHA-256 fingerprint of one applied custom list-price override table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceTableOverride {
    /// Declared `version` string from the override document.
    pub version: String,
    /// Lowercase SHA-256 hex digest of the raw override file bytes.
    pub sha256: String,
    /// Optional declared review date (`YYYY-MM-DD`) from the override document.
    pub reviewed: Option<String>,
}

/// Malformed or ambiguous table data is rejected before any request is priced.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PriceTableError {
    /// The currency is not a three-letter uppercase code.
    #[error("invalid pricing currency for model {0}")]
    InvalidCurrency(Name),
    /// An interval ends at or before its start.
    #[error("invalid effective pricing interval for model {0}")]
    InvalidInterval(Name),
    /// Two rows could select different rates for the same request.
    #[error("overlapping effective rates for model {0}")]
    OverlappingRates(Name),
}

/// Why an exact lookup cannot safely select a rate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnpricedReason {
    /// No exact model identity is recorded.
    MissingModel,
    /// Original records disagree about a pricing dimension.
    ConflictingContext,
    /// Historical pricing requires a recorded request timestamp.
    MissingDate,
    /// A relevant context band exists but inclusive input is not known.
    UnknownContextSize,
    /// No exact model/context key and dated interval match.
    NoMatchingRate,
}

impl UnpricedReason {
    /// Stable kebab-case identifier for JSON and CLI summaries.
    pub const fn token(self) -> &'static str {
        match self {
            Self::MissingModel => "missing-model",
            Self::ConflictingContext => "conflicting-context",
            Self::MissingDate => "missing-date",
            Self::UnknownContextSize => "unknown-context-size",
            Self::NoMatchingRate => "no-matching-rate",
        }
    }
}

/// A validated offline index stored as one flat sorted slice. Lookup allocates no strings
/// or per-request rate rows.
#[derive(Clone, Debug)]
pub struct PriceTable {
    rows: Box<[PriceRow]>,
    version: Cow<'static, str>,
    reviewed: Cow<'static, str>,
    overrides: Vec<PriceTableOverride>,
}

impl PriceTable {
    /// Validate all rows and index them by exact dimensions, including explicit aliases.
    pub fn new(rows: Vec<PriceRow>) -> Result<Self, PriceTableError> {
        Self::with_metadata(
            rows,
            Cow::Borrowed(BUILTIN_TABLE_VERSION),
            Cow::Borrowed(BUILTIN_REVIEWED_DATE),
            Vec::new(),
        )
    }

    /// Validate all rows and attach explicit table metadata and override provenance.
    pub fn with_metadata(
        mut rows: Vec<PriceRow>,
        version: impl Into<Cow<'static, str>>,
        reviewed: impl Into<Cow<'static, str>>,
        overrides: Vec<PriceTableOverride>,
    ) -> Result<Self, PriceTableError> {
        for row in &rows {
            let currency = row.currency.as_str();
            if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
                return Err(PriceTableError::InvalidCurrency(row.key.model));
            }
            if row.effective_until.is_some_and(|until| until <= row.effective_from) {
                return Err(PriceTableError::InvalidInterval(row.key.model));
            }
        }
        rows.sort_by_key(|row| (row.key, row.input_over, row.effective_from));
        for pair in rows.windows(2) {
            if pair[0].key == pair[1].key
                && pair[0].input_over == pair[1].input_over
                && pair[0].effective_until.is_none_or(|until| pair[1].effective_from < until)
            {
                return Err(PriceTableError::OverlappingRates(pair[0].key.model));
            }
        }
        Ok(Self {
            rows: rows.into_boxed_slice(),
            version: version.into(),
            reviewed: reviewed.into(),
            overrides,
        })
    }

    /// Identifier for this table revision (including applied override versions, if any).
    pub fn version(&self) -> &str {
        &self.version
    }

    /// ISO calendar date (`YYYY-MM-DD`) when this table was last reviewed.
    pub fn reviewed(&self) -> &str {
        &self.reviewed
    }

    /// Applied custom override tables in CLI load order; empty for the bundled table alone.
    pub fn overrides(&self) -> &[PriceTableOverride] {
        &self.overrides
    }

    /// Whether a request dated `latest_request` makes this table stale.
    pub fn is_stale(&self, latest_request: Option<Date>) -> bool {
        let Some(latest) = latest_request else {
            return false;
        };
        let Ok(reviewed) = self.reviewed.parse::<Date>() else {
            return false;
        };
        latest.since(reviewed).is_ok_and(|span| i64::from(span.get_days()) > STALE_AFTER_DAYS)
    }

    /// Merge validated override rows on top of this table.
    ///
    /// Override rows are validated against each other first (so overlapping override rows
    /// within or across override files return [`PriceTableError::OverlappingRates`]). For
    /// any `(key, input_over)` band, override rows take precedence over bundled rows on the
    /// intervals they cover, trimming or splitting bundled intervals cleanly around them.
    pub fn merge_overrides(
        &self,
        override_rows: Vec<PriceRow>,
        overrides: Vec<PriceTableOverride>,
    ) -> Result<Self, PriceTableError> {
        let validated = Self::new(override_rows)?;
        let mut merged = Vec::with_capacity(self.rows.len() + validated.rows.len());

        for base_row in &self.rows {
            // A base-band override (`input_over: None`) supersedes every bundled band for
            // that key on the dates it covers (so overriding a tiered model with a flat rate
            // cleanly replaces its bundled long-context band), while a band-specific override
            // supersedes only that same `input_over` band.
            let mut covering: Vec<(Timestamp, Option<Timestamp>)> = validated
                .rows_for_key(base_row.key)
                .iter()
                .filter(|ov| ov.input_over == base_row.input_over || ov.input_over.is_none())
                .map(|ov| (ov.effective_from, ov.effective_until))
                .collect();
            covering.sort_by_key(|(from, _)| *from);

            let mut cur_from = base_row.effective_from;
            let cur_until = base_row.effective_until;
            let mut exhausted = false;

            for (ov_from, ov_until) in covering {
                if ov_until.is_some_and(|end| end <= cur_from) {
                    continue;
                }
                if cur_until.is_some_and(|end| ov_from >= end) {
                    break;
                }
                if ov_from > cur_from {
                    merged.push(PriceRow {
                        effective_from: cur_from,
                        effective_until: Some(ov_from),
                        ..base_row.clone()
                    });
                }
                match ov_until {
                    None => {
                        exhausted = true;
                        break;
                    }
                    Some(end_ov) => {
                        if cur_until.is_some_and(|end| end_ov >= end) {
                            exhausted = true;
                            break;
                        }
                        cur_from = end_ov;
                    }
                }
            }
            if !exhausted {
                merged.push(PriceRow {
                    effective_from: cur_from,
                    effective_until: cur_until,
                    ..base_row.clone()
                });
            }
        }
        merged.extend(validated.rows.iter().cloned());

        let version = if overrides.is_empty() {
            self.version.clone()
        } else {
            let suffix: Vec<&str> = overrides.iter().map(|o| o.version.as_str()).collect();
            Cow::Owned(format!("{}+{}", self.version, suffix.join("+")))
        };

        let mut all_overrides = self.overrides.clone();
        all_overrides.extend(overrides);
        // Preserve the bundled catalog's review date so a newer custom override does not
        // silence staleness diagnostics for all remaining bundled models; each override
        // carries its own `reviewed` date in `self.overrides`.
        Self::with_metadata(merged, version, self.reviewed.clone(), all_overrides)
    }

    fn rows_for_key(&self, key: PriceKey) -> &[PriceRow] {
        let start = self.rows.partition_point(|row| row.key < key);
        let rest = &self.rows[start..];
        let len = rest.partition_point(|row| row.key == key);
        &rest[..len]
    }

    /// Whether any rate row registered under `key` defines a cache-write rate.
    pub fn key_uses_cache_write(&self, key: PriceKey) -> bool {
        self.rows_for_key(key).iter().any(|row| row.rates.has_cache_write())
    }

    /// Match at a request date (or an explicitly chosen counterfactual date).
    /// Inclusive input must include ordinary input, cache reads and cache writes.
    pub fn lookup(
        &self,
        key: PriceKey,
        date: Option<Timestamp>,
        inclusive_input: Option<u64>,
    ) -> Result<&PriceRow, UnpricedReason> {
        let date = date.ok_or(UnpricedReason::MissingDate)?;
        let rows = self.rows_for_key(key);
        if rows.is_empty() {
            return Err(UnpricedReason::NoMatchingRate);
        }
        let active = rows.iter().filter(|row| {
            row.effective_from <= date && row.effective_until.is_none_or(|until| date < until)
        });
        let mut selected: Option<&PriceRow> = None;
        for row in active {
            let eligible = if let Some(threshold) = row.input_over {
                inclusive_input.ok_or(UnpricedReason::UnknownContextSize)? > threshold
            } else {
                true
            };
            if eligible && selected.is_none_or(|previous| row.input_over > previous.input_over) {
                selected = Some(row);
            }
        }
        selected.ok_or(UnpricedReason::NoMatchingRate)
    }
}

#[cfg(test)]
mod tests {
    use super::{PriceKey, PriceRow, PriceTable, PriceTableOverride, UnpricedReason};
    use crate::accounting::pricing::TokenRates;
    use crate::ledger::names::Name;

    fn row(from: &str, until: Option<&str>, threshold: Option<u64>, rate: &str) -> PriceRow {
        PriceRow {
            key: PriceKey {
                provider: Name::new("synthetic-provider"),
                channel: Name::new("api"),
                model: Name::new("exact-model"),
                tier: Name::new("standard"),
                speed: Name::new("standard"),
                geography: Name::new("global"),
            },
            effective_from: from.parse().expect("synthetic timestamp"),
            effective_until: until.map(|date| date.parse().expect("synthetic timestamp")),
            input_over: threshold,
            currency: Name::new("USD"),
            rates: TokenRates {
                uncached_input: Some(rate.parse().expect("synthetic rate")),
                ..TokenRates::default()
            },
        }
    }

    #[test]
    fn dates_are_half_open_and_bands_apply_only_above_the_threshold() {
        let base = row("2026-01-01T00:00:00Z", Some("2026-02-01T00:00:00Z"), None, "2");
        let key = base.key;
        let table = PriceTable::new(vec![
            base,
            row("2026-01-01T00:00:00Z", Some("2026-02-01T00:00:00Z"), Some(200_000), "4"),
            row("2026-02-01T00:00:00Z", None, None, "3"),
        ])
        .unwrap();
        for (date, input, expected) in [
            ("2026-01-01T00:00:00Z", 200_000, "2"),
            ("2026-01-31T23:59:59Z", 200_001, "4"),
            ("2026-02-01T00:00:00Z", 200_001, "3"),
        ] {
            let matched = table.lookup(key, Some(date.parse().unwrap()), Some(input)).unwrap();
            assert_eq!(matched.rates.uncached_input.unwrap().to_string(), expected);
        }
        assert_eq!(table.lookup(key, None, Some(1)), Err(UnpricedReason::MissingDate));
        assert_eq!(
            table.lookup(key, Some("2026-01-01T00:00:00Z".parse().unwrap()), None),
            Err(UnpricedReason::UnknownContextSize)
        );
        let wrong = PriceKey { model: Name::new("exact-model-extra"), ..key };
        assert_eq!(
            table.lookup(wrong, Some("2026-01-01T00:00:00Z".parse().unwrap()), Some(1)),
            Err(UnpricedReason::NoMatchingRate)
        );
    }

    #[test]
    fn ambiguous_ranges_invalid_currencies_and_reversed_dates_are_rejected() {
        let base = row("2026-01-01T00:00:00Z", None, None, "2");
        assert!(PriceTable::new(vec![base.clone(), base.clone()]).is_err());
        let mut invalid = base.clone();
        invalid.currency = Name::new("usd");
        assert!(PriceTable::new(vec![invalid]).is_err());
        let mut invalid = base;
        invalid.effective_until = Some(invalid.effective_from);
        assert!(PriceTable::new(vec![invalid]).is_err());
    }

    #[test]
    fn highest_band_wins_and_no_dimension_is_silently_substituted() {
        let base = row("2026-01-01T00:00:00Z", None, None, "1");
        let key = base.key;
        let date = Some("2026-01-01T00:00:00Z".parse().unwrap());
        let table = PriceTable::new(vec![
            row("2026-01-01T00:00:00Z", None, Some(400_000), "3"),
            base,
            row("2026-01-01T00:00:00Z", None, Some(200_000), "2"),
        ])
        .unwrap();
        assert_eq!(
            table
                .lookup(key, date, Some(400_001))
                .unwrap()
                .rates
                .uncached_input
                .unwrap()
                .to_string(),
            "3"
        );
        let unknown = Name::new("unknown");
        for different in [
            PriceKey { provider: unknown, ..key },
            PriceKey { channel: unknown, ..key },
            PriceKey { model: unknown, ..key },
            PriceKey { tier: unknown, ..key },
            PriceKey { speed: unknown, ..key },
            PriceKey { geography: unknown, ..key },
        ] {
            assert_eq!(table.lookup(different, date, Some(1)), Err(UnpricedReason::NoMatchingRate));
        }
        assert_eq!(
            table.lookup(key, Some("2025-12-31T23:59:59Z".parse().unwrap()), Some(1)),
            Err(UnpricedReason::NoMatchingRate)
        );
    }

    #[test]
    fn merge_overrides_trims_and_splits_bundled_intervals_and_rejects_override_overlaps() {
        let base = PriceTable::new(vec![row("2026-01-01T00:00:00Z", None, None, "2")]).unwrap();
        let key = base.rows[0].key;
        let merged = base
            .merge_overrides(
                vec![row("2026-06-01T00:00:00Z", Some("2026-07-01T00:00:00Z"), None, "5")],
                vec![PriceTableOverride {
                    version: "custom-june".to_owned(),
                    sha256: "a".repeat(64),
                    reviewed: Some("2026-12-27".to_owned()),
                }],
            )
            .unwrap();
        assert_eq!(merged.version(), "urollup-2026.12+custom-june");
        assert_eq!(merged.reviewed(), "2026-12-12");
        assert_eq!(merged.overrides().len(), 1);
        assert_eq!(merged.overrides()[0].reviewed.as_deref(), Some("2026-12-27"));
        for (date, expected) in [
            ("2026-05-31T23:59:59Z", "2"),
            ("2026-06-01T00:00:00Z", "5"),
            ("2026-06-30T23:59:59Z", "5"),
            ("2026-07-01T00:00:00Z", "2"),
        ] {
            let matched = merged.lookup(key, Some(date.parse().unwrap()), Some(1)).unwrap();
            assert_eq!(matched.rates.uncached_input.unwrap().to_string(), expected, "{date}");
        }

        // Overlapping override rows fail closed even when merging onto a base table.
        let overlap = base.merge_overrides(
            vec![
                row("2026-06-01T00:00:00Z", Some("2026-08-01T00:00:00Z"), None, "5"),
                row("2026-07-01T00:00:00Z", None, None, "6"),
            ],
            Vec::new(),
        );
        assert!(overlap.is_err());
    }

    #[test]
    fn merge_overrides_preserves_bundled_reviewed_date_and_staleness_diagnostics() {
        let base = PriceTable::new(vec![row("2026-01-01T00:00:00Z", None, None, "2")]).unwrap();
        let merged = base
            .merge_overrides(
                vec![row("2027-05-01T00:00:00Z", None, None, "5")],
                vec![PriceTableOverride {
                    version: "custom-2027".to_owned(),
                    sha256: "b".repeat(64),
                    reviewed: Some("2027-06-01".to_owned()),
                }],
            )
            .unwrap();
        assert_eq!(merged.reviewed(), base.reviewed());
        assert_eq!(merged.overrides()[0].reviewed.as_deref(), Some("2027-06-01"));
        let future_request: jiff::civil::Date = "2027-06-01".parse().unwrap();
        assert!(
            base.is_stale(Some(future_request)),
            "bundled table must be stale >90 days past its review date"
        );
        assert!(
            merged.is_stale(Some(future_request)),
            "newer override review date must not silence bundled table staleness"
        );
    }
}
