//! Shared, deterministic report queries for the CLI and optional serving layer.
//!
//! Adapters and the reconciliation ledger remain the source of truth. This module only
//! selects counted requests, aggregates normalized measures, and returns stable report
//! records. Presentation code can serialize or tabulate them without reimplementing
//! accounting rules.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;

use crate::accounting::money::Decimal;
use crate::accounting::pricing::PricingError;
use crate::adapters::Ingested;
use crate::ledger::identity::AnalyticalId;
use crate::ledger::tokens::{TokenMeasures, TokenOverflow};
use crate::selection::{Agent, Scope};

mod aggregate;

pub use aggregate::{
    daily, daily_with_last, daily_with_pricing, populate_session_meta, report, report_with_options,
    report_with_pricing, sessions, sessions_with_pricing,
};

/// Per-thread effective time windows (union of intervals per thread), used for
/// `--sessions-from` tab-delimited per-selector time bounds.
pub type ThreadWindowMap = BTreeMap<AnalyticalId, Vec<TimeWindow>>;

/// Default number of trailing active days shown in an embedded `daily` section for `--full`
/// when neither `--last` nor `--since`/`--until` is specified.
pub const DEFAULT_FULL_LAST_DAYS: usize = 14;

/// The JSON schema version of alpha report renderings.
pub const REPORT_SCHEMA_VERSION: u8 = 2;

/// One reconciled adapter result available to a query.
#[derive(Clone, Copy, Debug)]
pub struct QuerySource<'a> {
    /// The agent that wrote the source.
    pub agent: Agent,
    /// Its normalized and reconciled records.
    pub ingested: &'a Ingested,
}

/// A normalized timezone used for calendar bucketing and recorded in query output.
#[derive(Clone, Debug)]
pub struct ResolvedTimeZone {
    pub(crate) zone: TimeZone,
    name: String,
}

impl ResolvedTimeZone {
    /// Resolves an IANA timezone, or the system timezone when no name was supplied.
    ///
    /// When `name` is `None` and the `TZ` environment variable is set, validates `TZ`
    /// (supporting `UTC`/`Etc/UTC`/`Etc/GMT`, IANA names, optional leading `:`, and POSIX
    /// TZ strings) and returns [`QueryError::InvalidTimeZone`] for invalid, whitespace-only,
    /// or non-UTF-8 values instead of silently falling back to `Etc/Unknown` (`uro-o3l4`).
    pub fn resolve(name: Option<&str>) -> Result<Self, QueryError> {
        let zone = match name {
            Some("UTC" | "Etc/UTC" | "Etc/GMT") => TimeZone::UTC,
            Some(name) => TimeZone::get(name)
                .map_err(|source| QueryError::InvalidTimeZone { name: name.to_owned(), source })?,
            None => match std::env::var_os("TZ") {
                None => TimeZone::system(),
                Some(raw) => resolve_tz_env(&raw)?,
            },
        };
        let name = zone.iana_name().unwrap_or("Etc/Unknown").to_owned();
        Ok(Self { zone, name })
    }

    /// The normalized IANA name, or `Etc/Unknown` for a system zone without one.
    pub fn name(&self) -> &str {
        &self.name
    }

    #[cfg(test)]
    pub(crate) fn from_posix(spec: &str) -> Self {
        let zone = TimeZone::posix(spec).expect("valid POSIX TZ string");
        Self { zone, name: spec.to_owned() }
    }
}

fn resolve_tz_env(raw: &std::ffi::OsStr) -> Result<TimeZone, QueryError> {
    let Some(text) = raw.to_str() else {
        return Err(QueryError::InvalidTimeZoneEnv { name: raw.to_string_lossy().into_owned() });
    };
    if text.is_empty() {
        // POSIX treats empty `TZ=""` as UTC.
        return Ok(TimeZone::UTC);
    }
    let stripped = text.strip_prefix(':').unwrap_or(text);
    if matches!(stripped, "UTC" | "Etc/UTC" | "Etc/GMT") {
        return Ok(TimeZone::UTC);
    }
    if let Ok(zone) = TimeZone::get(stripped) {
        return Ok(zone);
    }
    if !text.starts_with(':')
        && let Ok(zone) = TimeZone::posix(text)
    {
        return Ok(zone);
    }
    if stripped.starts_with('/')
        && let Ok(meta) = std::fs::metadata(stripped)
        && meta.len() <= 1024 * 1024
        && let Ok(bytes) = std::fs::read(stripped)
        && let Ok(zone) = TimeZone::tzif(stripped, &bytes)
    {
        return Ok(zone);
    }
    let source = TimeZone::get(stripped).expect_err("already failed above");
    Err(QueryError::InvalidTimeZone { name: text.to_owned(), source })
}

/// A selectable section of a multi-view `report` query (`--view` / `--full`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReportView {
    /// Headline totals, list-price estimate, cache coverage, completeness, and request sizes.
    Summary,
    /// Dimension breakdowns (`--group-by`).
    Breakdowns,
    /// Daily calendar rollup over the same ingested corpus.
    Daily,
    /// Per-agent sections containing totals, breakdowns, sizes, and recent daily activity.
    Agents,
    /// Session inventory over the same ingested corpus.
    Sessions,
    /// Composite shorthand expanding to `summary`, `breakdowns`, `daily`, and `agents`.
    Full,
}

impl ReportView {
    /// The stable output token.
    pub const fn token(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Breakdowns => "breakdowns",
            Self::Daily => "daily",
            Self::Agents => "agents",
            Self::Sessions => "sessions",
            Self::Full => "full",
        }
    }
}

/// Trailing calendar-day selection for `--last <N|all>`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LastDays {
    /// Keep at most the trailing `N` active dates in the report timezone.
    Count(NonZeroUsize),
    /// Keep every matching date in the window.
    All,
}

/// Options controlling which sections and breakdowns a multi-view `report` query produces.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReportOptions {
    /// Dimension breakdowns to compute; empty means every milestone 0.1 dimension.
    pub groups: BTreeSet<GroupBy>,
    /// Requested views. Empty means the default `report` layout (`summary` + `breakdowns`).
    pub views: BTreeSet<ReportView>,
    /// Optional trailing-day limit for embedded `daily` sections.
    pub last_days: Option<LastDays>,
}

impl ReportOptions {
    /// Expands requested views into the concrete set of sections to render.
    pub fn effective_views(&self) -> BTreeSet<ReportView> {
        if self.views.is_empty() {
            return BTreeSet::from([ReportView::Summary, ReportView::Breakdowns]);
        }
        let mut expanded = BTreeSet::new();
        for &view in &self.views {
            if view == ReportView::Full {
                expanded.insert(ReportView::Summary);
                expanded.insert(ReportView::Breakdowns);
                expanded.insert(ReportView::Daily);
                expanded.insert(ReportView::Agents);
            } else {
                expanded.insert(view);
            }
        }
        expanded
    }

    /// Resolves the trailing-day cap for embedded `daily` sections given whether an explicit
    /// time window (`--since`/`--until`) is active.
    pub fn effective_daily_limit(&self, window_active: bool) -> Option<usize> {
        match self.last_days {
            Some(LastDays::All) => None,
            Some(LastDays::Count(count)) => Some(count.get()),
            None => {
                if self.views.contains(&ReportView::Full) && !window_active {
                    Some(DEFAULT_FULL_LAST_DAYS)
                } else {
                    None
                }
            }
        }
    }
}

/// A report grouping supported in milestone 0.1.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GroupBy {
    /// Coding agent (`claude`, `codex`, `antigravity`).
    Agent,
    /// Logical project from the owning thread.
    Project,
    /// Stable account attribution.
    Account,
    /// Served or requested model, splitting multi-model requests by model usage.
    Model,
    /// Recorded reasoning effort.
    Effort,
}

impl GroupBy {
    /// The stable output token.
    pub const fn token(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Project => "project",
            Self::Account => "account",
            Self::Model => "model",
            Self::Effort => "effort",
        }
    }
}

/// Half-open timestamp window `[since, until)` for `--since` and `--until` filtering (`uro-4u5a`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TimeWindow {
    /// Inclusive lower bound.
    pub since: Option<Timestamp>,
    /// Exclusive upper bound.
    pub until: Option<Timestamp>,
}

impl TimeWindow {
    /// Whether either bound is active.
    pub const fn is_active(self) -> bool {
        self.since.is_some() || self.until.is_some()
    }

    /// Parses optional `--since` and `--until` CLI strings in `timezone` and validates that
    /// `since < until` when both are provided.
    ///
    /// Full RFC 3339 instants (`YYYY-MM-DDTHH:MM:SSZ` / offset) define half-open bounds
    /// `[since, until)`. Plain calendar dates (`YYYY-MM-DD`) interpret `--since` as local
    /// midnight at the start of that date and `--until` as local midnight at the start of the
    /// following date (inclusive local calendar date) in `timezone`.
    pub fn parse(
        since: Option<&str>,
        until: Option<&str>,
        timezone: &ResolvedTimeZone,
    ) -> Result<Self, QueryError> {
        let since_ts =
            since.map(|raw| parse_time_bound("--since", raw, timezone, false)).transpose()?;
        let until_ts =
            until.map(|raw| parse_time_bound("--until", raw, timezone, true)).transpose()?;
        if let (Some(s), Some(u)) = (since_ts, until_ts)
            && s >= u
        {
            return Err(QueryError::InvalidTimeRange {
                since: since.unwrap_or_default().to_owned(),
                until: until.unwrap_or_default().to_owned(),
            });
        }
        Ok(Self { since: since_ts, until: until_ts })
    }

    /// Whether a request timestamp falls inside this half-open window.
    /// When the window is active, undated requests (`None`) are excluded.
    pub fn contains(self, timestamp: Option<Timestamp>) -> bool {
        if !self.is_active() {
            return true;
        }
        let Some(ts) = timestamp else {
            return false;
        };
        self.since.is_none_or(|since| ts >= since) && self.until.is_none_or(|until| ts < until)
    }

    /// Intersects two half-open time windows `[since, until)`.
    ///
    /// Returns `None` when the intersection is empty (`effective_since >= effective_until`).
    pub fn intersect(self, other: Self) -> Option<Self> {
        let since = match (self.since, other.since) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        let until = match (self.until, other.until) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        if let (Some(s), Some(u)) = (since, until)
            && s >= u
        {
            return None;
        }
        Some(Self { since, until })
    }
}

fn parse_time_bound(
    flag: &'static str,
    raw: &str,
    timezone: &ResolvedTimeZone,
    is_until: bool,
) -> Result<Timestamp, QueryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(QueryError::InvalidTimeBound {
            flag,
            value: raw.to_owned(),
            detail: "expected YYYY-MM-DD or RFC 3339 timestamp".to_owned(),
        });
    }
    if trimmed.contains(['T', 't', ' ']) {
        return trimmed.parse::<Timestamp>().map_err(|error| QueryError::InvalidTimeBound {
            flag,
            value: raw.to_owned(),
            detail: error.to_string(),
        });
    }
    let date = trimmed.parse::<Date>().map_err(|error| QueryError::InvalidTimeBound {
        flag,
        value: raw.to_owned(),
        detail: error.to_string(),
    })?;
    let boundary_date = if is_until {
        date.tomorrow().map_err(|error| QueryError::InvalidTimeBound {
            flag,
            value: raw.to_owned(),
            detail: error.to_string(),
        })?
    } else {
        date
    };
    let zoned = timezone
        .zone
        .to_ambiguous_zoned_datetime(boundary_date.at(0, 0, 0, 0))
        .compatible()
        .map_err(|error| QueryError::InvalidTimeBound {
            flag,
            value: raw.to_owned(),
            detail: error.to_string(),
        })?;
    Ok(zoned.timestamp())
}

/// The selection and calendar policy recorded with every report.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct QueryMetadata {
    /// Command that produced the result.
    pub command: String,
    /// Human-readable normalized selector kind.
    pub selection: String,
    /// Effective hierarchy scope.
    pub scope: String,
    /// Normalized IANA timezone name.
    pub timezone: String,
    /// Agent filter when `--agent` was specified; empty when every agent is included.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
    /// Project filter when `--project` was specified; empty when every project is included.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    /// Excluded project filter when `--exclude-project` was specified; empty when none are excluded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_projects: Vec<String>,
    /// Recorded `--since` bound when specified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Recorded `--until` bound when specified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Active half-open timestamp window `[since, until)`.
    #[serde(skip)]
    pub window: TimeWindow,
    /// Optional per-thread effective time windows from `--sessions-from` per-selector bounds.
    /// Empty when no per-selector bounds are active.
    #[serde(skip)]
    pub per_thread_windows: ThreadWindowMap,
}

impl QueryMetadata {
    /// Builds metadata from already-normalized command inputs.
    pub fn new(
        command: impl Into<String>,
        selection: impl Into<String>,
        scope: Scope,
        timezone: &ResolvedTimeZone,
    ) -> Self {
        Self {
            command: command.into(),
            selection: selection.into(),
            scope: match scope {
                Scope::SelfOnly => "self",
                Scope::Descendants => "descendants",
            }
            .to_owned(),
            timezone: timezone.name().to_owned(),
            agents: Vec::new(),
            projects: Vec::new(),
            exclude_projects: Vec::new(),
            since: None,
            until: None,
            window: TimeWindow::default(),
            per_thread_windows: ThreadWindowMap::new(),
        }
    }

    /// Attaches an explicit agent filter to this query metadata.
    #[must_use]
    pub fn with_agents(mut self, agents: Vec<String>) -> Self {
        self.agents = agents;
        self
    }

    /// Attaches an explicit project filter to this query metadata.
    #[must_use]
    pub fn with_projects(mut self, projects: Vec<String>) -> Self {
        self.projects = projects;
        self
    }

    /// Attaches an explicit excluded-project filter to this query metadata.
    #[must_use]
    pub fn with_exclude_projects(mut self, exclude_projects: Vec<String>) -> Self {
        self.exclude_projects = exclude_projects;
        self
    }

    /// Attaches an explicit half-open time window and its trimmed user-supplied labels.
    #[must_use]
    pub fn with_time_window(
        mut self,
        since: Option<String>,
        until: Option<String>,
        window: TimeWindow,
    ) -> Self {
        self.since = since.map(|value| value.trim().to_owned());
        self.until = until.map(|value| value.trim().to_owned());
        self.window = window;
        self
    }

    /// Attaches per-thread effective time windows (from `--sessions-from` bounds).
    #[must_use]
    pub fn with_per_thread_windows(mut self, per_thread_windows: ThreadWindowMap) -> Self {
        self.per_thread_windows = per_thread_windows;
        self
    }
}

/// Request counts split by ownership status.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct RequestCounts {
    /// Requests with a proven owner.
    pub owned: u64,
    /// Requests with candidate owners.
    pub ambiguous: u64,
    /// Requests with no owner evidence.
    pub unknown: u64,
}

impl RequestCounts {
    /// Total requests represented by the split.
    pub fn total(self) -> Result<u64, QueryError> {
        self.owned
            .checked_add(self.ambiguous)
            .and_then(|value| value.checked_add(self.unknown))
            .ok_or(QueryError::CountOverflow("requests"))
    }
}

/// Normalized disjoint token categories in a report.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct TokenCounts {
    /// Input tokens neither read from nor written to a cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncached_input: Option<u64>,
    /// Input tokens read from cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<u64>,
    /// All cache writes, across recorded lifetimes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<u64>,
    /// Five-minute cache writes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write_5m: Option<u64>,
    /// One-hour cache writes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write_1h: Option<u64>,
    /// Cache writes whose lifetime is unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write_unspecified: Option<u64>,
    /// Output tokens, including reasoning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    /// Reasoning tokens, a subset of output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<u64>,
    /// Provider-specific additive tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_only: Option<u64>,
    /// Sum of every reported additive category; reasoning is not added twice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

impl TokenCounts {
    pub(crate) fn from_measures(measures: TokenMeasures) -> Result<Self, QueryError> {
        Ok(Self {
            uncached_input: measures.uncached_input,
            cache_read: measures.cache_read,
            cache_write: measures.cache_write()?,
            cache_write_5m: measures.cache_write_5m,
            cache_write_1h: measures.cache_write_1h,
            cache_write_unspecified: measures.cache_write_unspecified,
            output: measures.output,
            reasoning: measures.reasoning,
            provider_only: measures.provider_only,
            total: measures.total()?,
        })
    }

    pub(crate) fn from_measures_saturating(measures: TokenMeasures) -> Self {
        let cache_write = measures.cache_write().unwrap_or(Some(u64::MAX));
        let total = measures.total().unwrap_or(Some(u64::MAX));
        Self {
            uncached_input: measures.uncached_input,
            cache_read: measures.cache_read,
            cache_write,
            cache_write_5m: measures.cache_write_5m,
            cache_write_1h: measures.cache_write_1h,
            cache_write_unspecified: measures.cache_write_unspecified,
            output: measures.output,
            reasoning: measures.reasoning,
            provider_only: measures.provider_only,
            total,
        }
    }
}

/// Non-counted usage shown beside, never added to, the main totals.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SideTotals {
    /// Requests in this side measure.
    pub requests: u64,
    /// Their tokens.
    pub tokens: TokenCounts,
}

/// The counted totals and the non-additive unresolved and possible measures.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AggregateTotals {
    /// Counted requests by ownership.
    pub requests: RequestCounts,
    /// Counted tokens.
    pub tokens: TokenCounts,
    /// Unresolved candidate-set members.
    pub unresolved: SideTotals,
    /// Ambiguous requests partly inside an explicit selection.
    pub possible: SideTotals,
}

/// One kind of unobserved coverage gap summed over the selection, with excluded magnitudes.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct GapSummary {
    /// Stable reason token (for example `unverified-history-boundary`, `unreadable-source`).
    pub reason: String,
    /// Number of gap records of this kind.
    pub count: u64,
    /// Number of distinct threads affected by gaps of this kind.
    pub threads: u64,
    /// Excluded request count known to sit behind gaps of this kind.
    pub excluded_requests: u64,
    /// Excluded token measures known to sit behind gaps of this kind; never added to totals.
    pub excluded_tokens: TokenCounts,
}

/// Shared coverage block carried by `report`, `daily`, and `sessions`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct CoverageSummary {
    /// Copy observations excluded from totals.
    pub copies_excluded: u64,
    /// Native provider limit observations retained.
    pub limit_observations: u64,
    /// Counted requests with no usage-bearing revision.
    pub requests_without_usage: u64,
    /// Whether no known usage is missing or unresolved.
    pub complete: bool,
    /// Stable reasons why `complete` is `false`; empty when complete.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub partial_reasons: Vec<String>,
    /// Unobserved coverage gaps grouped by reason, with excluded magnitudes when known.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<GapSummary>,
    /// Unresolved candidate-set members touching the selection; never added to totals.
    pub unresolved: SideTotals,
    /// Ambiguous requests partly inside an explicit selection; never added to totals.
    pub possible: SideTotals,
    /// Counted requests with no known owner omitted from an explicit selection.
    #[serde(skip_serializing_if = "is_empty_side_totals")]
    pub unowned_excluded: SideTotals,
}

fn is_empty_side_totals(side: &SideTotals) -> bool {
    side.requests == 0 && side.tokens == TokenCounts::default()
}

/// One stable diagnostic code with its occurrences summed over the selection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DiagnosticSummary {
    /// Stable diagnostic token; a document lists each code once.
    pub code: String,
    /// Number of source-record or physical-location occurrences of the code.
    pub count: u64,
    /// Distinct diagnostic details for this code joined in canonical sorted order with
    /// `"; "`, capped at the first 5 distinct details followed by `"; and N more"`.
    pub detail: String,
}

/// List-price cost estimate for one row or group, keeping currencies separate.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct CostSummary {
    /// Known list-price totals per uppercase ISO currency code (exact decimal strings).
    pub known_amounts: BTreeMap<String, Decimal>,
    /// Known tokens that matched a rate.
    pub priced_tokens: u64,
    /// Known tokens without a matching rate; never treated as free.
    pub unpriced_tokens: u64,
    /// True when every request in this row/group was fully priced (with or without explicit
    /// valuation defaults) and had no unpriced tokens or unknown usage.
    pub complete: bool,
}

/// Identity and SHA-256 fingerprint of one custom `--prices` override table.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PricingOverrideSummary {
    /// Declared version string of the override file.
    pub version: String,
    /// Lowercase SHA-256 hex digest of the raw override file bytes.
    pub sha256: String,
    /// Optional declared review date (`YYYY-MM-DD`) of the override file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<String>,
}

/// Document-level list-price estimate, pricing basis, staleness, and coverage (`uro-7nhm`,
/// `uro-unf7`).
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct PricingSummary {
    /// Reviewed price table revision identifier.
    pub table: String,
    /// ISO calendar date when the bundled price table was last reviewed.
    pub reviewed: String,
    /// Whether the latest dated request in this query is more than 90 days newer than `reviewed`.
    pub stale: bool,
    /// Applied custom override tables, omitted when using only the bundled table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<PricingOverrideSummary>,
    /// Known list-price totals per uppercase ISO currency code (exact decimal strings).
    pub known_amounts: BTreeMap<String, Decimal>,
    /// Requests fully priced from recorded pricing context without defaults.
    pub priced_requests: u64,
    /// Requests fully priced after applying documented valuation defaults.
    pub default_assumed_requests: u64,
    /// Requests with some priced tokens and some unpriced tokens or unknown usage.
    pub partially_priced_requests: u64,
    /// Requests with no priced tokens.
    pub unpriced_requests: u64,
    /// Requests with unknown native usage quantities.
    pub unknown_usage_requests: u64,
    /// Known tokens to which a rate was applied.
    pub priced_tokens: u64,
    /// Known tokens without a matching rate; never treated as zero-cost.
    pub unpriced_tokens: u64,
    /// Counts of unmatched model components grouped by stable unpriced reason token.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unpriced_reasons: BTreeMap<String, u64>,
}

impl PricingSummary {
    /// Whether any counted request or token in this summary lacked full pricing coverage.
    pub const fn has_unpriced(&self) -> bool {
        self.unpriced_requests > 0 || self.partially_priced_requests > 0 || self.unpriced_tokens > 0
    }
}

/// Cache-request coverage and aggregate cache volume (`uro-381f`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct CacheSummary {
    /// Counted requests with at least one cache-read token.
    pub requests_with_cache_read: u64,
    /// Counted requests with at least one cache-write token.
    pub requests_with_cache_write: u64,
    /// Counted requests with known cache-read counts (denominator for cache-read rates).
    pub requests_with_known_cache: u64,
    /// Counted requests with unknown cache-read counts or missing usage.
    pub requests_with_unknown_cache: u64,
    /// Sum of cache-read tokens across requests with known cache counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read_tokens: Option<u64>,
    /// Sum of inclusive input tokens across requests with known cache counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inclusive_input_tokens: Option<u64>,
}

/// One grouped report row.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct GroupRow {
    /// Group dimension.
    pub group: String,
    /// Group value, using `unknown` rather than an implicit null bucket.
    pub value: String,
    /// Counted requests by ownership.
    pub requests: RequestCounts,
    /// Counted tokens.
    pub tokens: TokenCounts,
    /// List-price cost estimate for this group.
    pub cost: CostSummary,
}

/// Exact input-size percentiles over counted usage-bearing requests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SizeSummary {
    /// Number of requests with a reported inclusive input size.
    pub count: u64,
    /// Median inclusive input tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p50: Option<u64>,
    /// 90th percentile inclusive input tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p90: Option<u64>,
    /// 99th percentile inclusive input tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p99: Option<u64>,
    /// Largest inclusive input size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u64>,
}

/// Embedded daily calendar section inside a multi-view `report`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct DailySection {
    /// Total daily rows across the selected window before `--last` slicing.
    pub total_days: usize,
    /// Number of rows included in `rows`.
    pub shown_days: usize,
    /// Calendar rows in ascending date order, with any unknown bucket last.
    pub rows: Vec<DailyRow>,
}

/// Per-agent report section embedded in a multi-view `report` (`--view agents` / `--full`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AgentReportSection {
    /// Coding agent token (`claude`, `codex`, `antigravity`).
    pub agent: String,
    /// Earliest local `YYYY-MM-DD` date among this agent's counted requests, if any are dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_date: Option<String>,
    /// Latest local `YYYY-MM-DD` date among this agent's counted requests, if any are dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_date: Option<String>,
    /// Number of distinct local calendar dates with at least one counted request for this
    /// agent; excludes undated requests.
    pub active_days: u64,
    /// Number of distinct owned threads with at least one counted request for this agent.
    pub session_count: u64,
    /// Coverage counters scoped to this agent.
    pub coverage: CoverageSummary,
    /// List-price cost estimate and pricing coverage scoped to this agent.
    pub pricing: PricingSummary,
    /// Cache-request coverage and volume metrics scoped to this agent.
    pub cache: CacheSummary,
    /// Agent-scoped diagnostics in stable code order.
    pub diagnostics: Vec<DiagnosticSummary>,
    /// Counted and non-additive totals for this agent.
    pub totals: AggregateTotals,
    /// Agent-scoped dimension breakdowns.
    pub breakdowns: BTreeMap<String, Vec<GroupRow>>,
    /// Exact request input-size summary for this agent.
    pub sizes: SizeSummary,
    /// Embedded recent daily calendar rows for this agent.
    pub daily: DailySection,
}

/// Embedded session inventory section inside a multi-view `report` (`--view sessions`).
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SessionsSection {
    /// Session rows in canonical `sessions` order.
    pub rows: Vec<SessionRow>,
}

/// Complete `report` command result.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReportDocument {
    /// Rendering schema version.
    pub schema_version: u8,
    /// Normalized query.
    pub query: QueryMetadata,
    /// Earliest local `YYYY-MM-DD` date among counted requests, if any are dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_date: Option<String>,
    /// Latest local `YYYY-MM-DD` date among counted requests, if any are dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_date: Option<String>,
    /// Number of distinct local calendar dates with at least one counted request; excludes
    /// undated requests.
    pub active_days: u64,
    /// Number of distinct owned threads with at least one counted request.
    pub session_count: u64,
    /// Coverage counters.
    pub coverage: CoverageSummary,
    /// List-price cost estimate and pricing coverage.
    pub pricing: PricingSummary,
    /// Cache-request coverage and volume metrics.
    pub cache: CacheSummary,
    /// One diagnostic row per code, in stable code order.
    pub diagnostics: Vec<DiagnosticSummary>,
    /// Counted and non-additive totals.
    pub totals: AggregateTotals,
    /// Requested dimension breakdowns, sorted by dimension then value.
    pub breakdowns: BTreeMap<String, Vec<GroupRow>>,
    /// Exact request input-size summary.
    pub sizes: SizeSummary,
    /// Expanded view tokens when non-default views were requested (`--view` / `--full`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<String>,
    /// Embedded daily calendar section when `daily` or `full` was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily: Option<DailySection>,
    /// Embedded per-agent sections when `agents` or `full` was requested.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<AgentReportSection>,
    /// Embedded session inventory when `sessions` was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions: Option<SessionsSection>,
}

/// One calendar row from `daily`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DailyRow {
    /// Calendar date in the report timezone; `None` when the request has no timestamp.
    pub date: Option<String>,
    /// Counted requests by ownership.
    pub requests: RequestCounts,
    /// Counted tokens.
    pub tokens: TokenCounts,
    /// List-price cost estimate for this calendar date.
    pub cost: CostSummary,
}

/// Opt-in privacy-sensitive session metadata extracted via bounded post-selection peek
/// when `sessions --with-meta` is explicitly requested.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SessionMetaInfo {
    /// Session title or summary, normalized and truncated, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// First user prompt text, normalized and truncated, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_prompt: Option<String>,
    /// Recorded working directory or primary workspace path, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

impl SessionMetaInfo {
    /// Whether every metadata field is absent.
    pub const fn is_empty(&self) -> bool {
        self.title.is_none() && self.first_prompt.is_none() && self.cwd.is_none()
    }
}

/// One session row from `sessions`.
///
/// A row is either one thread or one agent's unowned group: the requests that agent's
/// logs report with an ambiguous or unknown owner. Ownership uncertainty never hides the
/// agent, so unowned requests of different agents stay in separate rows.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SessionRow {
    /// Analytical thread ID; `None` for an agent's unowned group.
    pub thread: Option<String>,
    /// Agent-native session ID: the Claude session ID, `session/agent` for a Claude
    /// subagent, or the Codex thread ID. `None` for an unowned group and for threads
    /// without a native key, such as inline Claude sidechains.
    pub session: Option<String>,
    /// Agent token of the logs that reported the row's requests; an unowned group names
    /// its source agent. `unknown` only for a thread no index entry or source names.
    pub agent: String,
    /// Project name from the thread, when known. Always `None` for an unowned group,
    /// which is not a session; the table prints `-` there and `unknown` for a thread
    /// whose project was not recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Recorded model with the highest total tokens in this session row (splitting
    /// multi-model requests by model usage, breaking ties by highest request count and
    /// then lexicographically smallest model name); `None` when no counted request in
    /// the row has a recorded model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_model: Option<String>,
    /// Primary source path whose records establish this session; `None` for unowned rows
    /// and inline sidechains with no dedicated transcript file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    /// Full sorted list of source paths whose records establish this session.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_paths: Vec<String>,
    /// Analytical `thr-` ID of the canonical spawning parent thread, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_thread: Option<String>,
    /// Native session ID of the canonical spawning parent thread, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session: Option<String>,
    /// Opt-in session metadata (`title`, `first_prompt`, `cwd`), populated only when
    /// explicitly requested via `--with-meta`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<SessionMetaInfo>,
    /// Counted requests by ownership.
    pub requests: RequestCounts,
    /// Counted tokens.
    pub tokens: TokenCounts,
    /// List-price cost estimate for this session row.
    pub cost: CostSummary,
    /// Cache-request coverage and volume metrics for this session row.
    pub cache: CacheSummary,
    /// Calendar date, in the report timezone, of the row's earliest dated counted request.
    /// `None` when none is dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_date: Option<String>,
    /// Calendar date, in the report timezone, of the row's latest dated counted request:
    /// the last date `daily` would show for these requests. `None` when none is dated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_date: Option<String>,
    /// Counted requests in the row without a timestamp, which `daily` puts in its
    /// unknown-date bucket.
    pub undated_requests: u64,
    /// Whether this row's own coverage is partial (missing usage, unresolved/possible
    /// candidates, or a thread-scoped coverage gap).
    pub partial: bool,
}

/// Complete `daily` command result.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DailyDocument {
    /// Rendering schema version.
    pub schema_version: u8,
    /// Normalized query.
    pub query: QueryMetadata,
    /// Shared coverage counters, partial reasons, and gaps.
    pub coverage: CoverageSummary,
    /// List-price cost estimate and pricing coverage.
    pub pricing: PricingSummary,
    /// Calendar rows in ascending date order, with the unknown bucket last.
    pub rows: Vec<DailyRow>,
    /// One diagnostic row per code relevant to the selection, in stable code order.
    pub diagnostics: Vec<DiagnosticSummary>,
}

/// Complete `sessions` command result.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SessionsDocument {
    /// Rendering schema version.
    pub schema_version: u8,
    /// Normalized query.
    pub query: QueryMetadata,
    /// Shared coverage counters, partial reasons, and gaps.
    pub coverage: CoverageSummary,
    /// List-price cost estimate and pricing coverage.
    pub pricing: PricingSummary,
    /// One unowned row per agent that has unowned requests, in agent order, then thread
    /// rows ordered newest-last by `(last_date, thread)`.
    pub rows: Vec<SessionRow>,
    /// One diagnostic row per code relevant to the selection, in stable code order.
    pub diagnostics: Vec<DiagnosticSummary>,
}

/// Query construction or aggregation failed.
#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    /// A timezone name was not available in the configured database.
    #[error("invalid timezone {name:?}: {source}")]
    InvalidTimeZone {
        /// Requested name.
        name: String,
        /// Timezone database error.
        #[source]
        source: jiff::Error,
    },
    /// The `TZ` environment variable was not valid UTF-8.
    #[error("invalid TZ environment value {name:?}: not valid UTF-8")]
    InvalidTimeZoneEnv {
        /// Lossy representation of the environment value.
        name: String,
    },
    /// A request or coverage counter overflowed.
    #[error("counter overflow in {0}")]
    CountOverflow(&'static str),
    /// Token aggregation overflowed.
    #[error(transparent)]
    Tokens(#[from] TokenOverflow),
    /// Pricing arithmetic overflowed.
    #[error(transparent)]
    Pricing(#[from] PricingError),
    /// A `--since` or `--until` bound could not be parsed.
    #[error("invalid {flag} value {value:?}: {detail}")]
    InvalidTimeBound {
        /// CLI flag name (`--since` or `--until`).
        flag: &'static str,
        /// Invalid user input.
        value: String,
        /// Reason parsing failed.
        detail: String,
    },
    /// `--since` was not strictly before `--until`.
    #[error("invalid time range: --since {since:?} must be earlier than --until {until:?}")]
    InvalidTimeRange {
        /// User `--since` input.
        since: String,
        /// User `--until` input.
        until: String,
    },
}
