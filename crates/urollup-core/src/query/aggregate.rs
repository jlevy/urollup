//! Aggregation implementation for the public query records.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rusqlite::config::DbConfig;
use serde_json::Value;

use crate::accounting::pricing::builtin::{builtin_price_table, default_pricing_policy};
use crate::accounting::pricing::request::{RequestPrice, price_request};
use crate::accounting::pricing::table::PriceTable;
use crate::accounting::pricing::totals::CostTotals;
use crate::accounting::totals::{
    Completeness, PartialReason, ledger_totals_filtered, selection_totals_filtered,
};
use crate::adapters::Ingested;
use crate::ledger::diagnostics::DiagnosticCode;
use crate::ledger::entities::{Counting, Ownership, Request};
use crate::ledger::identity::AnalyticalId;
use crate::ledger::names::Name;
use crate::ledger::tokens::TokenMeasures;
use crate::selection::{Agent, IndexedSession, SessionIndex};
use crate::sources::manifest::Representation;

use super::{
    AgentReportSection, AggregateTotals, CacheSummary, CostSummary, CoverageSummary, DailyDocument,
    DailyRow, DailySection, DiagnosticSummary, GapSummary, GroupBy, GroupRow, LastDays,
    PricingOverrideSummary, PricingSummary, QueryError, QueryMetadata, QuerySource,
    REPORT_SCHEMA_VERSION, ReportDocument, ReportOptions, ReportView, RequestCounts,
    ResolvedTimeZone, SessionMetaInfo, SessionRow, SessionsDocument, SessionsSection, SideTotals,
    SizeSummary, ThreadWindowMap, TimeWindow, TokenCounts,
};

#[derive(Clone, Copy)]
enum OwnershipClass {
    Owned,
    Ambiguous,
    Unknown,
}

#[derive(Clone, Debug, Default)]
struct Accumulator {
    requests: RequestCounts,
    tokens: TokenMeasures,
    cost: CostTotals,
}

impl Accumulator {
    fn add(
        &mut self,
        ownership: OwnershipClass,
        tokens: TokenMeasures,
        priced: &RequestPrice,
    ) -> Result<(), QueryError> {
        add_request_count(&mut self.requests, ownership)?;
        self.tokens = self.tokens.checked_add(&tokens)?;
        self.cost.add(priced)?;
        Ok(())
    }

    fn group_row(self, group: GroupBy, value: String) -> Result<GroupRow, QueryError> {
        Ok(GroupRow {
            group: group.token().to_owned(),
            value,
            requests: self.requests,
            tokens: TokenCounts::from_measures(self.tokens)?,
            cost: cost_summary(&self.cost),
        })
    }
}

#[derive(Clone, Debug, Default)]
struct PricingAccumulator {
    totals: CostTotals,
    unpriced_reasons: BTreeMap<&'static str, u64>,
    latest_date: Option<Date>,
}

impl PricingAccumulator {
    fn add(&mut self, priced: &RequestPrice, date: Option<Date>) -> Result<(), QueryError> {
        self.totals.add(priced)?;
        if let Some(date) = date {
            self.latest_date = self.latest_date.max(Some(date));
        }
        if priced.missing_usage {
            let entry = self.unpriced_reasons.entry("missing-usage").or_insert(0);
            *entry = checked_count(*entry, 1, "unpriced reasons")?;
        }
        for model in &priced.models {
            if let Some(reason) = model.price.unmatched {
                let entry = self.unpriced_reasons.entry(reason.token()).or_insert(0);
                *entry = checked_count(*entry, 1, "unpriced reasons")?;
            } else {
                if model.price.tokens.unpriced_tokens > 0 {
                    let entry = self.unpriced_reasons.entry("missing-category-rate").or_insert(0);
                    *entry = checked_count(*entry, 1, "unpriced reasons")?;
                }
                if !model.price.tokens.unknown_usage.is_empty() {
                    let entry = self.unpriced_reasons.entry("missing-usage").or_insert(0);
                    *entry = checked_count(*entry, 1, "unpriced reasons")?;
                }
            }
        }
        Ok(())
    }

    fn into_summary(self, price_table: &PriceTable) -> PricingSummary {
        PricingSummary {
            table: price_table.version().to_owned(),
            reviewed: price_table.reviewed().to_owned(),
            stale: price_table.is_stale(self.latest_date),
            overrides: price_table
                .overrides()
                .iter()
                .map(|entry| PricingOverrideSummary {
                    version: entry.version.clone(),
                    sha256: entry.sha256.clone(),
                    reviewed: entry.reviewed.clone(),
                })
                .collect(),
            known_amounts: self.totals.known_amounts,
            priced_requests: self.totals.priced_requests,
            default_assumed_requests: self.totals.default_assumed_requests,
            partially_priced_requests: self.totals.partially_priced_requests,
            unpriced_requests: self.totals.unpriced_requests,
            unknown_usage_requests: self.totals.unknown_usage_requests,
            priced_tokens: self.totals.priced_tokens,
            unpriced_tokens: self.totals.unpriced_tokens,
            unpriced_reasons: self
                .unpriced_reasons
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        }
    }
}

fn cost_summary(totals: &CostTotals) -> CostSummary {
    CostSummary {
        known_amounts: totals.known_amounts.clone(),
        priced_tokens: totals.priced_tokens,
        unpriced_tokens: totals.unpriced_tokens,
        complete: totals.unpriced_requests == 0
            && totals.partially_priced_requests == 0
            && totals.unpriced_tokens == 0
            && totals.unknown_usage_requests == 0,
    }
}

fn price_selected(
    agent: Agent,
    request: &Request,
    price_table: &PriceTable,
) -> Result<RequestPrice, QueryError> {
    let defaults = default_pricing_policy(agent);
    Ok(price_request(request, price_table, defaults, None)?)
}

#[derive(Clone, Copy, Debug, Default)]
struct CacheAccumulator {
    summary: CacheSummary,
}

impl CacheAccumulator {
    fn add(&mut self, request: &Request) -> Result<(), QueryError> {
        let Some(usage) = &request.usage else {
            self.summary.requests_with_unknown_cache =
                checked_count(self.summary.requests_with_unknown_cache, 1, "cache requests")?;
            return Ok(());
        };
        let measures = TokenMeasures::from(usage.revision.usage);
        if measures.cache_write()?.is_some_and(|w| w > 0) {
            self.summary.requests_with_cache_write =
                checked_count(self.summary.requests_with_cache_write, 1, "cache requests")?;
        }
        let Some(read) = measures.cache_read else {
            self.summary.requests_with_unknown_cache =
                checked_count(self.summary.requests_with_unknown_cache, 1, "cache requests")?;
            return Ok(());
        };
        self.summary.requests_with_known_cache =
            checked_count(self.summary.requests_with_known_cache, 1, "cache requests")?;
        if read > 0 {
            self.summary.requests_with_cache_read =
                checked_count(self.summary.requests_with_cache_read, 1, "cache requests")?;
        }
        let writes_complete = measures.cache_write_unspecified.is_some()
            || measures.cache_write_5m.is_some() == measures.cache_write_1h.is_some();
        if measures.uncached_input.is_some()
            && writes_complete
            && let Some(input) = measures.inclusive_input()?
        {
            self.summary.cache_read_tokens = Some(checked_count(
                self.summary.cache_read_tokens.unwrap_or(0),
                read,
                "cache read tokens",
            )?);
            self.summary.inclusive_input_tokens = Some(checked_count(
                self.summary.inclusive_input_tokens.unwrap_or(0),
                input,
                "inclusive input",
            )?);
        }
        Ok(())
    }

    const fn finish(self) -> CacheSummary {
        self.summary
    }
}

fn cache_summary(requests: &[SelectedRequest<'_>]) -> Result<CacheSummary, QueryError> {
    let mut acc = CacheAccumulator::default();
    for selected in requests {
        acc.add(selected.0)?;
    }
    Ok(acc.finish())
}

#[derive(Clone, Debug, Default)]
struct PeriodSummary {
    first_date: Option<String>,
    last_date: Option<String>,
    active_days: u64,
    session_count: u64,
}

fn period_summary(
    requests: &[SelectedRequest<'_>],
    timezone: Option<&ResolvedTimeZone>,
) -> Result<PeriodSummary, QueryError> {
    let mut dates: BTreeSet<Date> = BTreeSet::new();
    let mut threads: BTreeSet<&AnalyticalId> = BTreeSet::new();
    for selected in requests {
        if let Ownership::Owned { thread } = &selected.0.ownership {
            threads.insert(thread);
        }
        if let Some(tz) = timezone
            && let Some(date) = request_date(selected.0, tz)
        {
            dates.insert(date);
        }
    }
    Ok(PeriodSummary {
        first_date: dates.first().map(ToString::to_string),
        last_date: dates.last().map(ToString::to_string),
        active_days: usize_count(dates.len(), "active days")?,
        session_count: usize_count(threads.len(), "sessions")?,
    })
}

fn resolve_metadata_timezone(name: &str) -> Option<ResolvedTimeZone> {
    ResolvedTimeZone::resolve(Some(name)).ok().or_else(|| {
        TimeZone::posix(name).ok().map(|zone| ResolvedTimeZone { zone, name: name.to_owned() })
    })
}

/// Builds the default session report (`summary` + `breakdowns`) over selected threads.
///
/// Period bounds (`first_date`, `last_date`, `active_days`) are computed by re-resolving
/// `metadata.timezone`; if that name cannot be resolved (for example `Etc/Unknown`), those
/// date fields are omitted (`active_days: 0`). Callers that already hold a
/// [`ResolvedTimeZone`] should prefer [`report_with_options`].
pub fn report(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    groups: &BTreeSet<GroupBy>,
) -> Result<ReportDocument, QueryError> {
    let options = ReportOptions { groups: groups.clone(), ..ReportOptions::default() };
    let timezone = resolve_metadata_timezone(&metadata.timezone);
    report_inner(
        sources,
        index,
        selected,
        all,
        metadata,
        timezone.as_ref(),
        &options,
        builtin_price_table(),
    )
}

/// Builds a single-ingest multi-view report (`--view` / `--full` / `--last`) over selected
/// threads using the bundled price table.
///
/// Every requested section (`summary`, `breakdowns`, `daily`, `agents`, `sessions`) is
/// computed directly from the already-ingested `sources` slice without rereading logs.
pub fn report_with_options(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
    options: &ReportOptions,
) -> Result<ReportDocument, QueryError> {
    report_with_pricing(
        sources,
        index,
        selected,
        all,
        metadata,
        timezone,
        options,
        builtin_price_table(),
    )
}

/// Builds a single-ingest multi-view report over selected threads using an explicit
/// [`PriceTable`] (such as the bundled table merged with `--prices` overrides).
#[allow(clippy::too_many_arguments)]
pub fn report_with_pricing(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
    options: &ReportOptions,
    price_table: &PriceTable,
) -> Result<ReportDocument, QueryError> {
    report_inner(sources, index, selected, all, metadata, Some(timezone), options, price_table)
}

#[allow(clippy::too_many_arguments)]
fn report_inner(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: Option<&ResolvedTimeZone>,
    options: &ReportOptions,
    price_table: &PriceTable,
) -> Result<ReportDocument, QueryError> {
    let window = metadata.window;
    let effective_views = options.effective_views();
    let include_breakdowns = effective_views.contains(&ReportView::Breakdowns);
    let include_daily = effective_views.contains(&ReportView::Daily);
    let include_agents = effective_views.contains(&ReportView::Agents);
    let include_sessions = effective_views.contains(&ReportView::Sessions);
    let daily_limit = options.effective_daily_limit(window.is_active());

    let selected_agents = (!all).then(|| selected_agents_from_index(index, selected));
    let scope = SelectionScope {
        selected,
        all,
        selected_agents: selected_agents.as_ref(),
        total_source_count: sources.len(),
    };
    let filter = RequestFilter::new(window, &metadata.per_thread_windows);
    let aggregate = aggregate_totals(sources, scope, filter)?;
    // The report reads the selected requests multiple times, so collect pointer-wide
    // references once along with per-source slices so `SelectedRequest` stays 8 bytes.
    let (requests, source_ranges) = collect_selected_by_source(sources, selected, all, filter);
    let coverage = coverage_summary(sources, scope, &requests, &aggregate)?;
    let (pricing, breakdowns, daily_map) = pricing_breakdowns_and_daily(
        &requests,
        &source_ranges,
        index,
        if include_breakdowns { Some(&options.groups) } else { None },
        if include_daily { timezone } else { None },
        price_table,
    )?;
    let cache = cache_summary(&requests)?;
    let period = period_summary(&requests, timezone)?;
    let daily = daily_map.map(|dated| build_daily_section(dated, daily_limit)).transpose()?;
    let agents = if include_agents {
        build_agent_sections(
            sources,
            &AgentSectionContext {
                index,
                scope,
                filter,
                timezone,
                groups: &options.groups,
                daily_limit,
                price_table,
            },
        )?
    } else {
        Vec::new()
    };
    let sessions = if include_sessions {
        let tz = timezone.ok_or_else(|| QueryError::InvalidTimeBound {
            flag: "--timezone",
            value: metadata.timezone.clone(),
            detail: "timezone is required for sessions view".to_owned(),
        })?;
        let omit_inactive_in_window = all
            || (metadata.selection == "all"
                && (!metadata.projects.is_empty() || !metadata.exclude_projects.is_empty()));
        let (rows, _) = build_session_rows(
            sources,
            index,
            selected,
            all,
            omit_inactive_in_window,
            filter,
            tz,
            price_table,
        )?;
        Some(SessionsSection { rows })
    } else {
        None
    };
    let views = if options.views.is_empty() {
        Vec::new()
    } else {
        [
            ReportView::Summary,
            ReportView::Breakdowns,
            ReportView::Daily,
            ReportView::Agents,
            ReportView::Sessions,
        ]
        .into_iter()
        .filter(|view| effective_views.contains(view))
        .map(|view| view.token().to_owned())
        .collect()
    };

    Ok(ReportDocument {
        schema_version: REPORT_SCHEMA_VERSION,
        query: metadata,
        first_date: period.first_date,
        last_date: period.last_date,
        active_days: period.active_days,
        session_count: period.session_count,
        coverage,
        pricing,
        cache,
        diagnostics: diagnostic_summaries(sources, scope)?,
        breakdowns,
        sizes: size_summary(&requests)?,
        totals: aggregate.totals,
        views,
        daily,
        agents,
        sessions,
    })
}

#[derive(Clone, Copy)]
struct RequestFilter<'a> {
    window: TimeWindow,
    per_thread: Option<&'a ThreadWindowMap>,
    min_local_date: Option<(Date, &'a ResolvedTimeZone)>,
}

impl<'a> RequestFilter<'a> {
    fn new(window: TimeWindow, per_thread: &'a ThreadWindowMap) -> Self {
        Self {
            window,
            per_thread: (!per_thread.is_empty()).then_some(per_thread),
            min_local_date: None,
        }
    }

    fn matches(self, request: &Request) -> bool {
        let ts = request_timestamp(request);
        let in_time = match self.per_thread {
            Some(map) => match &request.ownership {
                Ownership::Owned { thread } => match map.get(thread) {
                    Some(windows) => windows.iter().any(|window| window.contains(ts)),
                    None => self.window.contains(ts),
                },
                Ownership::Ambiguous { candidates } => {
                    if candidates.iter().any(|candidate| map.contains_key(candidate)) {
                        candidates.iter().any(|candidate| {
                            map.get(candidate)
                                .is_some_and(|windows| windows.iter().any(|w| w.contains(ts)))
                        })
                    } else {
                        self.window.contains(ts)
                    }
                }
                Ownership::Unknown => self.window.contains(ts),
            },
            None => self.window.contains(ts),
        };
        if !in_time {
            return false;
        }
        if let Some((min_date, tz)) = self.min_local_date {
            return request_date(request, tz).is_some_and(|date| date >= min_date);
        }
        true
    }
}

#[derive(Clone, Copy)]
struct SelectionScope<'a> {
    selected: &'a BTreeSet<AnalyticalId>,
    all: bool,
    selected_agents: Option<&'a BTreeSet<Agent>>,
    total_source_count: usize,
}

struct AgentSectionContext<'a> {
    index: &'a SessionIndex,
    scope: SelectionScope<'a>,
    filter: RequestFilter<'a>,
    timezone: Option<&'a ResolvedTimeZone>,
    groups: &'a BTreeSet<GroupBy>,
    daily_limit: Option<usize>,
    price_table: &'a PriceTable,
}

fn build_agent_sections(
    sources: &[QuerySource<'_>],
    ctx: &AgentSectionContext<'_>,
) -> Result<Vec<AgentReportSection>, QueryError> {
    let mut by_agent: BTreeMap<Agent, Vec<QuerySource<'_>>> = BTreeMap::new();
    for &source in sources {
        by_agent.entry(source.agent).or_default().push(source);
    }
    let agent_groups = agent_section_groups(ctx.groups);
    let mut sections = Vec::with_capacity(by_agent.len());
    for (agent, agent_sources) in by_agent {
        let aggregate = aggregate_totals(&agent_sources, ctx.scope, ctx.filter)?;
        let (requests, source_ranges) = collect_selected_by_source(
            &agent_sources,
            ctx.scope.selected,
            ctx.scope.all,
            ctx.filter,
        );
        let coverage = coverage_summary(&agent_sources, ctx.scope, &requests, &aggregate)?;
        let diagnostics = diagnostic_summaries(&agent_sources, ctx.scope)?;
        let has_activity = aggregate.totals.requests.total()? > 0
            || aggregate.totals.unresolved.requests > 0
            || aggregate.totals.possible.requests > 0
            || !coverage.gaps.is_empty()
            || !diagnostics.is_empty();
        if !has_activity {
            continue;
        }
        let (pricing, breakdowns, daily_map) = pricing_breakdowns_and_daily(
            &requests,
            &source_ranges,
            ctx.index,
            Some(&agent_groups),
            ctx.timezone,
            ctx.price_table,
        )?;
        let cache = cache_summary(&requests)?;
        let period = period_summary(&requests, ctx.timezone)?;
        let daily = daily_map
            .map(|dated| build_daily_section(dated, ctx.daily_limit))
            .transpose()?
            .unwrap_or_default();
        sections.push(AgentReportSection {
            agent: agent.token().to_owned(),
            first_date: period.first_date,
            last_date: period.last_date,
            active_days: period.active_days,
            session_count: period.session_count,
            coverage,
            pricing,
            cache,
            diagnostics,
            totals: aggregate.totals,
            breakdowns,
            sizes: size_summary(&requests)?,
            daily,
        });
    }
    sections.sort_by(|left, right| {
        right
            .totals
            .tokens
            .total
            .unwrap_or(0)
            .cmp(&left.totals.tokens.total.unwrap_or(0))
            .then_with(|| {
                right
                    .totals
                    .requests
                    .total()
                    .unwrap_or(0)
                    .cmp(&left.totals.requests.total().unwrap_or(0))
            })
            .then_with(|| left.agent.cmp(&right.agent))
    });
    Ok(sections)
}

fn agent_section_groups(groups: &BTreeSet<GroupBy>) -> BTreeSet<GroupBy> {
    if groups.is_empty() {
        return BTreeSet::from([GroupBy::Effort, GroupBy::Model, GroupBy::Project]);
    }
    let filtered: BTreeSet<GroupBy> =
        groups.iter().copied().filter(|&group| group != GroupBy::Agent).collect();
    if filtered.is_empty() { groups.clone() } else { filtered }
}

fn build_daily_section(
    dated: BTreeMap<Option<String>, Accumulator>,
    last_days: Option<usize>,
) -> Result<DailySection, QueryError> {
    let mut rows = daily_rows_from_map(dated)?;
    let total_days = rows.len();
    let dated_count = rows.iter().filter(|row| row.date.is_some()).count();
    if let Some(limit) = last_days
        && dated_count > limit
    {
        let mut dated_rows: Vec<DailyRow> =
            rows.into_iter().filter(|row| row.date.is_some()).collect();
        let keep_from = dated_rows.len() - limit;
        dated_rows.drain(..keep_from);
        rows = dated_rows;
    }
    let shown_days = rows.len();
    Ok(DailySection { total_days, shown_days, rows })
}

fn daily_rows_from_map(
    dated: BTreeMap<Option<String>, Accumulator>,
) -> Result<Vec<DailyRow>, QueryError> {
    let mut rows: Vec<_> = dated
        .into_iter()
        .map(|(date, row)| {
            Ok(DailyRow {
                date,
                requests: row.requests,
                tokens: TokenCounts::from_measures(row.tokens)?,
                cost: cost_summary(&row.cost),
            })
        })
        .collect::<Result<_, QueryError>>()?;
    rows.sort_by(|left, right| match (&left.date, &right.date) {
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    Ok(rows)
}

/// Builds daily calendar rows over selected threads.
pub fn daily(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
) -> Result<DailyDocument, QueryError> {
    daily_with_last(sources, index, selected, all, metadata, timezone, None)
}

/// Builds daily calendar rows over selected threads, optionally limiting to the trailing
/// `N` active dates in `timezone` (`--last <N|all>`).
pub fn daily_with_last(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
    last_days: Option<LastDays>,
) -> Result<DailyDocument, QueryError> {
    daily_with_pricing(
        sources,
        index,
        selected,
        all,
        metadata,
        timezone,
        last_days,
        builtin_price_table(),
    )
}

/// Builds daily calendar rows over selected threads using an explicit [`PriceTable`].
#[allow(clippy::too_many_arguments)]
pub fn daily_with_pricing(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
    last_days: Option<LastDays>,
    price_table: &PriceTable,
) -> Result<DailyDocument, QueryError> {
    let window = metadata.window;
    let mut filter = RequestFilter::new(window, &metadata.per_thread_windows);
    if let Some(LastDays::Count(limit)) = last_days {
        let mut distinct_dates: BTreeSet<Date> = BTreeSet::new();
        for request in selected_requests(sources, selected, all, filter) {
            if let Some(date) = request_date(request.0, timezone) {
                distinct_dates.insert(date);
            }
        }
        if distinct_dates.len() > limit.get()
            && let Some(min_date) = distinct_dates.iter().rev().nth(limit.get() - 1).copied()
        {
            filter.min_local_date = Some((min_date, timezone));
        }
    }
    let selected_agents = (!all).then(|| selected_agents_from_index(index, selected));
    let scope = SelectionScope {
        selected,
        all,
        selected_agents: selected_agents.as_ref(),
        total_source_count: sources.len(),
    };
    let aggregate = aggregate_totals(sources, scope, filter)?;
    let (requests, source_ranges) = collect_selected_by_source(sources, selected, all, filter);
    let coverage = coverage_summary(sources, scope, &requests, &aggregate)?;
    let mut dated: BTreeMap<Option<String>, Accumulator> = BTreeMap::new();
    let mut pricing_acc = PricingAccumulator::default();
    for (agent, range) in source_ranges {
        for selected_request in &requests[range] {
            let priced = price_selected(agent, selected_request.0, price_table)?;
            pricing_acc.add(&priced, request_utc_date(selected_request.0))?;
            let date = request_date(selected_request.0, timezone).map(|date| date.to_string());
            dated.entry(date).or_default().add(
                ownership_class(&selected_request.0.ownership),
                selected_request.measures(),
                &priced,
            )?;
        }
    }
    let rows = daily_rows_from_map(dated)?;
    Ok(DailyDocument {
        schema_version: REPORT_SCHEMA_VERSION,
        query: metadata,
        coverage,
        pricing: pricing_acc.into_summary(price_table),
        rows,
        diagnostics: diagnostic_summaries(sources, scope)?,
    })
}

/// The group one `sessions` row reports.
///
/// Ownership and agent are separate facts. A request whose owner is ambiguous or unknown
/// still came from one agent's logs, so it joins that agent's unowned group: never a
/// guessed session or project, and never another agent's requests.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum SessionGroup {
    /// An agent's requests with no single proven owner; these sort before every thread.
    Unowned(Agent),
    /// One analytical thread.
    Thread(AnalyticalId),
}

#[derive(Clone, Copy, Debug, Default)]
struct ModelContribution {
    tokens: u64,
    requests: u64,
}

/// Per-session model breakdown, kept inline for the common 0- and 1-model cases so
/// single-model sessions avoid allocating a `BTreeMap` node.
#[derive(Clone, Debug, Default)]
enum SessionModels {
    #[default]
    Empty,
    One(Name, ModelContribution),
    Many(BTreeMap<Name, ModelContribution>),
}

impl SessionModels {
    fn add(&mut self, name: Name, tokens: u64) -> Result<(), QueryError> {
        match self {
            Self::Empty => {
                *self = Self::One(name, ModelContribution { tokens, requests: 1 });
            }
            Self::One(existing_name, contribution) if *existing_name == name => {
                contribution.tokens = checked_count(contribution.tokens, tokens, "model tokens")?;
                contribution.requests = checked_count(contribution.requests, 1, "model requests")?;
            }
            Self::One(existing_name, existing_contribution) => {
                let mut map = BTreeMap::new();
                map.insert(*existing_name, *existing_contribution);
                map.insert(name, ModelContribution { tokens, requests: 1 });
                *self = Self::Many(map);
            }
            Self::Many(map) => {
                let entry = map.entry(name).or_default();
                entry.tokens = checked_count(entry.tokens, tokens, "model tokens")?;
                entry.requests = checked_count(entry.requests, 1, "model requests")?;
            }
        }
        Ok(())
    }

    fn primary_model(&self) -> Option<String> {
        match self {
            Self::Empty => None,
            Self::One(name, _) => Some(name.as_str().to_owned()),
            Self::Many(map) => map
                .iter()
                .min_by(|(left_name, left), (right_name, right)| {
                    right
                        .tokens
                        .cmp(&left.tokens)
                        .then_with(|| right.requests.cmp(&left.requests))
                        .then_with(|| left_name.as_str().cmp(right_name.as_str()))
                })
                .map(|(name, _)| name.as_str().to_owned()),
        }
    }
}

fn record_session_models(
    models: &mut SessionModels,
    selected: &SelectedRequest<'_>,
) -> Result<(), QueryError> {
    if let Some(usage) = &selected.0.usage
        && !usage.revision.model_usage.is_empty()
    {
        for component in &usage.revision.model_usage {
            let Some(model) = &component.model else {
                continue;
            };
            let tokens = TokenMeasures::from(component.usage).total()?.unwrap_or(0);
            models.add(model.name, tokens)?;
        }
        return Ok(());
    }
    if let Some(model) = &selected.0.model {
        let tokens = selected.measures().total()?.unwrap_or(0);
        models.add(model.name, tokens)?;
    }
    Ok(())
}

/// One session row's totals, the calendar extent `daily` would show for them, and the
/// agent whose source reported its requests.
#[derive(Clone, Debug, Default)]
struct SessionAccumulator {
    source: Option<Agent>,
    totals: Accumulator,
    cache: CacheAccumulator,
    models: SessionModels,
    first_date: Option<Date>,
    last_date: Option<Date>,
    last_seen: Option<Timestamp>,
    undated_requests: u64,
    partial: bool,
}

/// Builds one row per selected session, plus one unowned row per agent whose requests
/// include some with no single proven owner.
pub fn sessions(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
) -> Result<SessionsDocument, QueryError> {
    sessions_with_pricing(sources, index, selected, all, metadata, timezone, builtin_price_table())
}

/// Builds one row per selected session using an explicit [`PriceTable`].
pub fn sessions_with_pricing(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    metadata: QueryMetadata,
    timezone: &ResolvedTimeZone,
    price_table: &PriceTable,
) -> Result<SessionsDocument, QueryError> {
    let window = metadata.window;
    let selected_agents = (!all).then(|| selected_agents_from_index(index, selected));
    let scope = SelectionScope {
        selected,
        all,
        selected_agents: selected_agents.as_ref(),
        total_source_count: sources.len(),
    };
    let filter = RequestFilter::new(window, &metadata.per_thread_windows);
    let aggregate = aggregate_totals(sources, scope, filter)?;
    let selected_reqs: Vec<_> = selected_requests(sources, selected, all, filter).collect();
    let coverage = coverage_summary(sources, scope, &selected_reqs, &aggregate)?;
    let omit_inactive_in_window = all
        || (metadata.selection == "all"
            && (!metadata.projects.is_empty() || !metadata.exclude_projects.is_empty()));
    let (rows, pricing) = build_session_rows(
        sources,
        index,
        selected,
        all,
        omit_inactive_in_window,
        filter,
        timezone,
        price_table,
    )?;
    Ok(SessionsDocument {
        schema_version: REPORT_SCHEMA_VERSION,
        query: metadata,
        coverage,
        pricing,
        rows,
        diagnostics: diagnostic_summaries(sources, scope)?,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_session_rows(
    sources: &[QuerySource<'_>],
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    omit_inactive_in_window: bool,
    filter: RequestFilter<'_>,
    timezone: &ResolvedTimeZone,
    price_table: &PriceTable,
) -> Result<(Vec<SessionRow>, PricingSummary), QueryError> {
    // When a time window is active on a whole-corpus or `--project` filter selection (not an
    // explicit `--session`/`--current` selection), include only sessions that have counted
    // usage inside the window; otherwise retain every selected thread (including 0-request
    // sessions).
    let mut groups: BTreeMap<SessionGroup, SessionAccumulator> =
        if filter.window.is_active() && omit_inactive_in_window {
            BTreeMap::new()
        } else {
            selected
                .iter()
                .cloned()
                .map(|thread| (SessionGroup::Thread(thread), SessionAccumulator::default()))
                .collect()
        };
    let mut partial_threads: BTreeSet<AnalyticalId> = BTreeSet::new();
    let mut partial_unowned: BTreeSet<Agent> = BTreeSet::new();
    let mut pricing_acc = PricingAccumulator::default();
    // Walk one source at a time, where its agent is in scope, so the requests every
    // command selects need not each carry an agent.
    for source in sources {
        for gap in &source.ingested.ledger.gaps {
            if let Some(thread) = &gap.thread {
                partial_threads.insert(thread.clone());
            }
        }
        for request in source.ingested.ledger.requests.values() {
            if !filter.matches(request) {
                continue;
            }
            match request.counting {
                Counting::Unresolved { .. } => match &request.ownership {
                    Ownership::Owned { thread } => {
                        partial_threads.insert(thread.clone());
                    }
                    Ownership::Ambiguous { candidates } => {
                        partial_threads.extend(candidates.iter().cloned());
                    }
                    Ownership::Unknown => {
                        partial_unowned.insert(source.agent);
                    }
                },
                Counting::Counted => {
                    if !all
                        && let Ownership::Ambiguous { candidates } = &request.ownership
                        && candidates.iter().any(|c| selected.contains(c))
                        && !candidates.iter().all(|c| selected.contains(c))
                    {
                        partial_threads
                            .extend(candidates.iter().filter(|c| selected.contains(*c)).cloned());
                    }
                }
                Counting::CopyOnly => {}
            }
        }
        for selected_request in source_requests(source.ingested, selected, all, filter) {
            let ownership = &selected_request.0.ownership;
            let group = match ownership {
                Ownership::Owned { thread } => SessionGroup::Thread(thread.clone()),
                Ownership::Ambiguous { .. } | Ownership::Unknown => {
                    SessionGroup::Unowned(source.agent)
                }
            };
            let priced = price_selected(source.agent, selected_request.0, price_table)?;
            pricing_acc.add(&priced, request_utc_date(selected_request.0))?;
            let req_ts = request_timestamp(selected_request.0);
            let req_date = request_date(selected_request.0, timezone);
            let row = groups.entry(group).or_default();
            row.source.get_or_insert(source.agent);
            if selected_request.0.usage.is_none() {
                row.partial = true;
            }
            row.totals.add(ownership_class(ownership), selected_request.measures(), &priced)?;
            row.cache.add(selected_request.0)?;
            record_session_models(&mut row.models, &selected_request)?;
            if let Some(ts) = req_ts {
                row.last_seen = row.last_seen.max(Some(ts));
            }
            match req_date {
                Some(date) => {
                    row.first_date =
                        Some(row.first_date.map_or(date, |existing| existing.min(date)));
                    row.last_date = row.last_date.max(Some(date));
                }
                None => {
                    row.undated_requests =
                        checked_count(row.undated_requests, 1, "undated requests")?;
                }
            }
        }
    }
    let mut rows: Vec<SessionRow> = Vec::with_capacity(groups.len());
    let mut last_seen: Vec<Option<Timestamp>> = Vec::with_capacity(groups.len());
    for (group, row) in groups {
        let (thread, indexed, agent, partial) = match group {
            SessionGroup::Unowned(agent) => {
                (None, None, Some(agent), row.partial || partial_unowned.contains(&agent))
            }
            SessionGroup::Thread(id) => {
                // The index names a thread's agent; a thread it lacks keeps the agent
                // of the source that reported its requests.
                let indexed = index.get(&id);
                let partial = row.partial || partial_threads.contains(&id);
                (Some(id), indexed, indexed.map(|session| session.agent).or(row.source), partial)
            }
        };
        let source_paths: Vec<String> = indexed
            .map(|session| {
                session.source_paths.iter().map(|path| format_source_path(path)).collect()
            })
            .unwrap_or_default();
        let source_path = source_paths.first().cloned();
        let parent_id = thread.as_ref().and_then(|id| index.parent_of(id));
        let parent_thread = parent_id.map(ToString::to_string);
        let parent_session =
            parent_id.and_then(|pid| index.get(pid)).and_then(IndexedSession::native_id);
        last_seen.push(row.last_seen);
        rows.push(SessionRow {
            thread: thread.map(|id| id.to_string()),
            session: indexed.and_then(IndexedSession::native_id),
            agent: agent.map_or("unknown", Agent::token).to_owned(),
            project: indexed.and_then(|session| session.thread.project.value()).cloned(),
            primary_model: row.models.primary_model(),
            source_path,
            source_paths,
            parent_thread,
            parent_session,
            meta: None,
            requests: row.totals.requests,
            tokens: TokenCounts::from_measures(row.totals.tokens)?,
            cost: cost_summary(&row.totals.cost),
            cache: row.cache.finish(),
            first_date: row.first_date.map(|date| date.to_string()),
            last_date: row.last_date.map(|date| date.to_string()),
            undated_requests: row.undated_requests,
            partial,
        });
    }
    // Keep unowned rows first (by agent), then order thread rows by last activity ascending
    // (newest last, right above the terminal prompt), breaking same-day ties by exact
    // last-request timestamp and finally by analytical thread ID (`uro-eqia`).
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&left_idx, &right_idx| {
        let left = &rows[left_idx];
        let right = &rows[right_idx];
        match (left.thread.is_some(), right.thread.is_some()) {
            (false, true) => std::cmp::Ordering::Less,
            (true, false) => std::cmp::Ordering::Greater,
            (false, false) => left.agent.cmp(&right.agent),
            (true, true) => left
                .last_date
                .as_deref()
                .cmp(&right.last_date.as_deref())
                .then_with(|| last_seen[left_idx].cmp(&last_seen[right_idx]))
                .then_with(|| left.thread.as_deref().cmp(&right.thread.as_deref())),
        }
    });
    drop(last_seen);
    // Apply the permutation in place (`final[i] = original[order[i]]`) without
    // allocating a second `Vec<SessionRow>`.
    for i in 0..order.len() {
        let mut current = i;
        loop {
            let target = order[current];
            order[current] = current;
            if target == i {
                break;
            }
            rows.swap(current, target);
            current = target;
        }
    }
    Ok((rows, pricing_acc.into_summary(price_table)))
}

fn selected_agents_from_index(
    index: &SessionIndex,
    selected: &BTreeSet<AnalyticalId>,
) -> BTreeSet<Agent> {
    selected.iter().filter_map(|id| index.get(id).map(|session| session.agent)).collect()
}

fn source_is_active(
    source: &QuerySource<'_>,
    selected: &BTreeSet<AnalyticalId>,
    selected_agents: Option<&BTreeSet<Agent>>,
    source_count: usize,
) -> bool {
    if let Some(agents) = selected_agents
        && !agents.is_empty()
    {
        return agents.contains(&source.agent);
    }
    if source_touches_selection(source.ingested, selected) {
        return true;
    }
    source_count == 1 && !selected.is_empty()
}

struct AggregatedTotals {
    totals: AggregateTotals,
    unowned_excluded: SideTotals,
    partial_reasons: BTreeSet<PartialReason>,
}

fn aggregate_totals(
    sources: &[QuerySource<'_>],
    scope: SelectionScope<'_>,
    filter: RequestFilter<'_>,
) -> Result<AggregatedTotals, QueryError> {
    let mut partial_reasons = BTreeSet::new();
    let mut requests = RequestCounts::default();
    let mut tokens = TokenMeasures::default();
    let mut unresolved_requests = 0_u64;
    let mut unresolved_tokens = TokenMeasures::default();
    let mut possible_requests = 0_u64;
    let mut possible_tokens = TokenMeasures::default();
    let mut unowned_excluded_requests = 0_u64;
    let mut unowned_excluded_tokens = TokenMeasures::default();
    let in_window = |request: &Request| filter.matches(request);
    for source in sources {
        if scope.all {
            let source_totals = ledger_totals_filtered(&source.ingested.ledger, in_window)?;
            if let Completeness::Partial(reasons) = source_totals.completeness {
                partial_reasons.extend(reasons);
            }
            requests = add_request_counts(
                requests,
                RequestCounts {
                    owned: source_totals.owned.requests,
                    ambiguous: source_totals.ambiguous.requests,
                    unknown: source_totals.unknown.requests,
                },
            )?;
            tokens = tokens.checked_add(&source_totals.total.tokens)?;
            unresolved_requests = checked_count(
                unresolved_requests,
                source_totals.unresolved.requests,
                "unresolved requests",
            )?;
            unresolved_tokens = unresolved_tokens.checked_add(&source_totals.unresolved.tokens)?;
        } else {
            if !source_is_active(
                source,
                scope.selected,
                scope.selected_agents,
                scope.total_source_count,
            ) {
                continue;
            }
            let source_totals =
                selection_totals_filtered(&source.ingested.ledger, scope.selected, in_window)?;
            if let Completeness::Partial(reasons) = source_totals.completeness {
                partial_reasons.extend(reasons);
            }
            requests = add_request_counts(
                requests,
                RequestCounts {
                    owned: source_totals.owned.requests,
                    ambiguous: source_totals.ambiguous.requests,
                    unknown: 0,
                },
            )?;
            tokens = tokens.checked_add(&source_totals.counted.tokens)?;
            unresolved_requests = checked_count(
                unresolved_requests,
                source_totals.unresolved.requests,
                "unresolved requests",
            )?;
            unresolved_tokens = unresolved_tokens.checked_add(&source_totals.unresolved.tokens)?;
            possible_requests = checked_count(
                possible_requests,
                source_totals.possible.requests,
                "possible requests",
            )?;
            possible_tokens = possible_tokens.checked_add(&source_totals.possible.tokens)?;
            unowned_excluded_requests = checked_count(
                unowned_excluded_requests,
                source_totals.unknown_owner_excluded.requests,
                "unowned excluded requests",
            )?;
            unowned_excluded_tokens = unowned_excluded_tokens
                .checked_add(&source_totals.unknown_owner_excluded.tokens)?;
        }
    }
    let totals = AggregateTotals {
        requests,
        tokens: TokenCounts::from_measures(tokens)?,
        unresolved: SideTotals {
            requests: unresolved_requests,
            tokens: TokenCounts::from_measures(unresolved_tokens)?,
        },
        possible: SideTotals {
            requests: possible_requests,
            tokens: TokenCounts::from_measures(possible_tokens)?,
        },
    };
    let unowned_excluded = SideTotals {
        requests: unowned_excluded_requests,
        tokens: TokenCounts::from_measures(unowned_excluded_tokens)?,
    };
    Ok(AggregatedTotals { totals, unowned_excluded, partial_reasons })
}

fn coverage_summary(
    sources: &[QuerySource<'_>],
    scope: SelectionScope<'_>,
    requests: &[SelectedRequest<'_>],
    aggregate: &AggregatedTotals,
) -> Result<CoverageSummary, QueryError> {
    let requests_without_usage = usize_count(
        requests.iter().filter(|selected| selected.0.usage.is_none()).count(),
        "requests without usage",
    )?;
    let partial_reasons: Vec<String> =
        aggregate.partial_reasons.iter().map(|reason| reason.token().to_owned()).collect();
    let complete = partial_reasons.is_empty();
    let mut summary = CoverageSummary {
        requests_without_usage,
        complete,
        partial_reasons,
        gaps: gap_summaries(sources, scope)?,
        unresolved: aggregate.totals.unresolved.clone(),
        possible: aggregate.totals.possible.clone(),
        unowned_excluded: aggregate.unowned_excluded.clone(),
        ..CoverageSummary::default()
    };
    for source in sources {
        if !scope.all
            && !source_is_active(
                source,
                scope.selected,
                scope.selected_agents,
                scope.total_source_count,
            )
        {
            continue;
        }
        summary.copies_excluded = checked_count(
            summary.copies_excluded,
            source.ingested.ledger.coverage.copies,
            "excluded copies",
        )?;
        summary.limit_observations = checked_count(
            summary.limit_observations,
            usize_count(source.ingested.limit_observations.len(), "limit observations")?,
            "limit observations",
        )?;
    }
    Ok(summary)
}

fn source_touches_selection(ingested: &Ingested, selected: &BTreeSet<AnalyticalId>) -> bool {
    ingested.ledger.requests.values().any(|request| request_touches_selection(request, selected))
        || ingested
            .ledger
            .gaps
            .iter()
            .any(|gap| gap.thread.as_ref().is_some_and(|thread| selected.contains(thread)))
        || ingested.threads.keys().any(|thread| selected.contains(thread))
}

fn request_touches_selection(request: &Request, selected: &BTreeSet<AnalyticalId>) -> bool {
    match &request.ownership {
        Ownership::Owned { thread } => selected.contains(thread),
        Ownership::Ambiguous { candidates } => {
            candidates.iter().any(|thread| selected.contains(thread))
        }
        Ownership::Unknown => false,
    }
}

fn gap_summaries(
    sources: &[QuerySource<'_>],
    scope: SelectionScope<'_>,
) -> Result<Vec<GapSummary>, QueryError> {
    struct GapAcc<'a> {
        count: u64,
        threads: BTreeSet<&'a AnalyticalId>,
        excluded_requests: u64,
        excluded_tokens: TokenMeasures,
    }
    let mut by_reason: BTreeMap<String, GapAcc<'_>> = BTreeMap::new();
    for source in sources {
        let active = scope.all
            || source_is_active(
                source,
                scope.selected,
                scope.selected_agents,
                scope.total_source_count,
            );
        for gap in &source.ingested.ledger.gaps {
            let relevant = scope.all
                || match &gap.thread {
                    Some(thread) => scope.selected.contains(thread),
                    None => active,
                };
            if !relevant {
                continue;
            }
            let acc = by_reason.entry(gap.reason.token().to_owned()).or_insert_with(|| GapAcc {
                count: 0,
                threads: BTreeSet::new(),
                excluded_requests: 0,
                excluded_tokens: TokenMeasures::default(),
            });
            acc.count = checked_count(acc.count, 1, "coverage gaps")?;
            if let Some(thread) = &gap.thread {
                acc.threads.insert(thread);
            }
            acc.excluded_requests = acc.excluded_requests.saturating_add(gap.excluded_requests);
            acc.excluded_tokens = acc.excluded_tokens.saturating_add(&gap.excluded_tokens);
        }
    }
    by_reason
        .into_iter()
        .map(|(reason, acc)| {
            Ok(GapSummary {
                reason,
                count: acc.count,
                threads: usize_count(acc.threads.len(), "affected threads")?,
                excluded_requests: acc.excluded_requests,
                excluded_tokens: TokenCounts::from_measures_saturating(acc.excluded_tokens),
            })
        })
        .collect()
}

/// Maximum distinct detail strings joined into one [`DiagnosticSummary::detail`] before
/// appending `"; and N more"`.
const MAX_DIAGNOSTIC_SUMMARY_DETAILS: usize = 5;

/// Joins up to [`MAX_DIAGNOSTIC_SUMMARY_DETAILS`] distinct details in canonical sorted
/// order with `"; "`, appending `"; and N more"` when additional distinct details exist.
fn join_diagnostic_details(details: &BTreeSet<&str>) -> String {
    let mut joined = String::new();
    for (index, detail) in details.iter().take(MAX_DIAGNOSTIC_SUMMARY_DETAILS).enumerate() {
        if index > 0 {
            joined.push_str("; ");
        }
        joined.push_str(detail);
    }
    if let Some(remaining) = details.len().checked_sub(MAX_DIAGNOSTIC_SUMMARY_DETAILS)
        && remaining > 0
    {
        use std::fmt::Write as _;
        let _ = write!(joined, "; and {remaining} more");
    }
    joined
}

/// One row per diagnostic code over the selected subjects, in code order.
///
/// Diagnostics are filtered by subject first and then aggregated: `count` sums their
/// occurrences and `detail` joins up to [`MAX_DIAGNOSTIC_SUMMARY_DETAILS`] distinct detail
/// strings for that code in canonical sorted order with `"; "` (followed by
/// `"; and N more"` when truncated), so multi-agent and multi-cause diagnostics stay visible
/// without unbounded single-line details (`uro-h6m9`).
///
/// Under an explicit thread selection (`!all`), diagnostics whose subject is a selected
/// thread OR a request owned/claimed by any selected thread (`uro-1vg5`) are kept, along
/// with subject-less diagnostics from sources touching the selection.
fn diagnostic_summaries(
    sources: &[QuerySource<'_>],
    scope: SelectionScope<'_>,
) -> Result<Vec<DiagnosticSummary>, QueryError> {
    let mut by_code: BTreeMap<DiagnosticCode, (u64, BTreeSet<&str>)> = BTreeMap::new();
    for source in sources {
        let relevant_requests: BTreeSet<&AnalyticalId> = if scope.all {
            BTreeSet::new()
        } else {
            source
                .ingested
                .ledger
                .requests
                .values()
                .filter(|request| request_touches_selection(request, scope.selected))
                .map(|request| &request.id)
                .collect()
        };
        let source_active = scope.all
            || source_is_active(
                source,
                scope.selected,
                scope.selected_agents,
                scope.total_source_count,
            );
        let relevant = source.ingested.ledger.diagnostics.iter().filter(|diagnostic| {
            if scope.all {
                return true;
            }
            match &diagnostic.subject {
                None => source_active,
                Some(subject) => {
                    scope.selected.contains(subject) || relevant_requests.contains(subject)
                }
            }
        });
        for diagnostic in relevant {
            let (count, details) = by_code.entry(diagnostic.code).or_default();
            *count = checked_count(*count, diagnostic.occurrences, "diagnostic occurrences")?;
            details.insert(diagnostic.detail.as_str());
        }
    }
    Ok(by_code
        .into_iter()
        .map(|(code, (count, details))| DiagnosticSummary {
            code: code.token().to_owned(),
            count,
            detail: join_diagnostic_details(&details),
        })
        .collect())
}

struct SelectedRequest<'a>(&'a Request);

impl SelectedRequest<'_> {
    fn measures(&self) -> TokenMeasures {
        self.0
            .usage
            .as_ref()
            .map_or_else(TokenMeasures::default, |usage| usage.revision.usage.into())
    }
}

/// The timestamp used to place a request in a time window or calendar day.
fn request_timestamp(request: &Request) -> Option<Timestamp> {
    request.last_seen.or(request.first_seen).map(crate::ledger::entities::CompactTimestamp::get)
}

/// Every source's counted requests inside the selection and time window, in source then
/// ledger order.
fn selected_requests<'a, 'b>(
    sources: &'b [QuerySource<'a>],
    selected: &'b BTreeSet<AnalyticalId>,
    all: bool,
    filter: RequestFilter<'b>,
) -> impl Iterator<Item = SelectedRequest<'a>> + 'b
where
    'a: 'b,
{
    sources.iter().flat_map(move |source| source_requests(source.ingested, selected, all, filter))
}

/// Collects pointer-wide selected request references once and records each source's slice
/// range paired with its agent.
fn collect_selected_by_source<'a>(
    sources: &[QuerySource<'a>],
    selected: &BTreeSet<AnalyticalId>,
    all: bool,
    filter: RequestFilter<'_>,
) -> (Vec<SelectedRequest<'a>>, Vec<(Agent, std::ops::Range<usize>)>) {
    let mut requests = Vec::new();
    let mut ranges = Vec::with_capacity(sources.len());
    for source in sources {
        let start = requests.len();
        requests.extend(source_requests(source.ingested, selected, all, filter));
        ranges.push((source.agent, start..requests.len()));
    }
    (requests, ranges)
}

/// One source's counted requests inside the selection and time window, in ledger order.
fn source_requests<'a, 'b>(
    ingested: &'a Ingested,
    selected: &'b BTreeSet<AnalyticalId>,
    all: bool,
    filter: RequestFilter<'b>,
) -> impl Iterator<Item = SelectedRequest<'a>> + 'b
where
    'a: 'b,
{
    ingested
        .ledger
        .requests
        .values()
        .filter(|request| request.counting == Counting::Counted)
        .filter(move |request| all || request_is_inside(request, selected))
        .filter(move |request| filter.matches(request))
        .map(SelectedRequest)
}

/// The calendar date `daily` buckets a request under: its last, else its first, timestamp
/// in the report timezone.
fn request_date(request: &Request, timezone: &ResolvedTimeZone) -> Option<Date> {
    request
        .last_seen
        .or(request.first_seen)
        .map(|timestamp| timezone.zone.to_datetime(timestamp.get()).date())
}

/// The UTC calendar date used consistently across commands for price-table staleness checks.
fn request_utc_date(request: &Request) -> Option<Date> {
    request
        .last_seen
        .or(request.first_seen)
        .map(|timestamp| TimeZone::UTC.to_datetime(timestamp.get()).date())
}

fn request_is_inside(request: &Request, selected: &BTreeSet<AnalyticalId>) -> bool {
    match &request.ownership {
        Ownership::Owned { thread } => selected.contains(thread),
        Ownership::Ambiguous { candidates } => {
            !candidates.is_empty() && candidates.iter().all(|thread| selected.contains(thread))
        }
        Ownership::Unknown => false,
    }
}

fn ownership_class(ownership: &Ownership) -> OwnershipClass {
    match ownership {
        Ownership::Owned { .. } => OwnershipClass::Owned,
        Ownership::Ambiguous { .. } => OwnershipClass::Ambiguous,
        Ownership::Unknown => OwnershipClass::Unknown,
    }
}

type PricingBreakdownsAndDaily = (
    PricingSummary,
    BTreeMap<String, Vec<GroupRow>>,
    Option<BTreeMap<Option<String>, Accumulator>>,
);

fn pricing_breakdowns_and_daily(
    requests: &[SelectedRequest<'_>],
    source_ranges: &[(Agent, std::ops::Range<usize>)],
    index: &SessionIndex,
    groups: Option<&BTreeSet<GroupBy>>,
    daily_timezone: Option<&ResolvedTimeZone>,
    price_table: &PriceTable,
) -> Result<PricingBreakdownsAndDaily, QueryError> {
    let requested = match groups {
        None => BTreeSet::new(),
        Some(groups) if groups.is_empty() => BTreeSet::from([
            GroupBy::Agent,
            GroupBy::Project,
            GroupBy::Account,
            GroupBy::Model,
            GroupBy::Effort,
        ]),
        Some(groups) => groups.clone(),
    };
    let mut pricing_acc = PricingAccumulator::default();
    let mut group_maps: BTreeMap<GroupBy, BTreeMap<String, Accumulator>> =
        requested.iter().map(|&group| (group, BTreeMap::new())).collect();
    let mut daily_map: Option<BTreeMap<Option<String>, Accumulator>> =
        daily_timezone.map(|_| BTreeMap::new());

    for (agent, range) in source_ranges {
        for selected in &requests[range.clone()] {
            let ownership = ownership_class(&selected.0.ownership);
            let priced = price_selected(*agent, selected.0, price_table)?;
            pricing_acc.add(&priced, request_utc_date(selected.0))?;
            let measures = selected.measures();

            if let (Some(tz), Some(dated)) = (daily_timezone, daily_map.as_mut()) {
                let date = request_date(selected.0, tz).map(|date| date.to_string());
                dated.entry(date).or_default().add(ownership, measures, &priced)?;
            }

            for (&group, rows) in &mut group_maps {
                if group == GroupBy::Model
                    && let Some(usage) = &selected.0.usage
                    && !usage.revision.model_usage.is_empty()
                {
                    for (component, model_price) in
                        usage.revision.model_usage.iter().zip(priced.models.iter())
                    {
                        let value = component
                            .model
                            .as_ref()
                            .map_or("unknown", |model| model.name.as_str())
                            .to_owned();
                        let component_price = RequestPrice {
                            missing_usage: false,
                            models: vec![model_price.clone()],
                        };
                        rows.entry(value).or_default().add(
                            ownership,
                            component.usage.into(),
                            &component_price,
                        )?;
                    }
                    continue;
                }
                let value = group_value(group, *agent, selected.0, index);
                rows.entry(value).or_default().add(ownership, measures, &priced)?;
            }
        }
    }

    let mut result = BTreeMap::new();
    for (group, rows) in group_maps {
        let rows = rows
            .into_iter()
            .map(|(value, row)| row.group_row(group, value))
            .collect::<Result<_, QueryError>>()?;
        result.insert(group.token().to_owned(), rows);
    }
    Ok((pricing_acc.into_summary(price_table), result, daily_map))
}

fn group_value(group: GroupBy, agent: Agent, request: &Request, index: &SessionIndex) -> String {
    match group {
        GroupBy::Agent => agent.token().to_owned(),
        GroupBy::Project => project_for_owners(request, index),
        // No adapter records a stable account identifier yet.
        GroupBy::Account => "unknown".to_owned(),
        GroupBy::Model => {
            request.model.as_ref().map_or("unknown", |model| model.name.as_str()).to_owned()
        }
        GroupBy::Effort => request.effort.map_or("unknown", Name::as_str).to_owned(),
    }
}

fn project_for_owners(request: &Request, index: &SessionIndex) -> String {
    let owners: Vec<_> = match &request.ownership {
        Ownership::Owned { thread } => vec![thread],
        Ownership::Ambiguous { candidates } => candidates.iter().collect(),
        Ownership::Unknown => return "unknown".to_owned(),
    };
    let values: BTreeSet<_> = owners
        .into_iter()
        .map(|owner| {
            index
                .get(owner)
                .and_then(|session| session.thread.project.value())
                .map_or("unknown", String::as_str)
        })
        .collect();
    if values.len() == 1 {
        values.into_iter().next().unwrap_or("unknown").to_owned()
    } else {
        "ambiguous".to_owned()
    }
}

fn size_summary(requests: &[SelectedRequest<'_>]) -> Result<SizeSummary, QueryError> {
    let mut values: Vec<_> = requests
        .iter()
        .filter_map(|request| {
            request.0.usage.as_ref().and_then(|usage| {
                TokenMeasures::from(usage.revision.usage).inclusive_input().ok().flatten()
            })
        })
        .collect();
    values.sort_unstable();
    Ok(SizeSummary {
        count: usize_count(values.len(), "request sizes")?,
        p50: percentile(&values, 50),
        p90: percentile(&values, 90),
        p99: percentile(&values, 99),
        max: values.last().copied(),
    })
}

fn percentile(values: &[u64], percent: usize) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    let rank = values.len().saturating_mul(percent).div_ceil(100).saturating_sub(1);
    values.get(rank).copied()
}

fn add_request_count(
    counts: &mut RequestCounts,
    ownership: OwnershipClass,
) -> Result<(), QueryError> {
    let counter = match ownership {
        OwnershipClass::Owned => &mut counts.owned,
        OwnershipClass::Ambiguous => &mut counts.ambiguous,
        OwnershipClass::Unknown => &mut counts.unknown,
    };
    *counter = counter.checked_add(1).ok_or(QueryError::CountOverflow("requests"))?;
    Ok(())
}

fn add_request_counts(
    left: RequestCounts,
    right: RequestCounts,
) -> Result<RequestCounts, QueryError> {
    Ok(RequestCounts {
        owned: checked_count(left.owned, right.owned, "owned requests")?,
        ambiguous: checked_count(left.ambiguous, right.ambiguous, "ambiguous requests")?,
        unknown: checked_count(left.unknown, right.unknown, "unknown requests")?,
    })
}

fn checked_count(left: u64, right: u64, category: &'static str) -> Result<u64, QueryError> {
    left.checked_add(right).ok_or(QueryError::CountOverflow(category))
}

fn usize_count(value: usize, category: &'static str) -> Result<u64, QueryError> {
    u64::try_from(value).map_err(|_| QueryError::CountOverflow(category))
}

/// Bounded byte window per source file when extracting opt-in `--with-meta` fields.
const META_PEEK_BYTES: u64 = 256 * 1024;
/// Maximum Unicode scalar characters retained in `title` and `first_prompt` before appending `"..."`.
const META_MAX_TEXT_CHARS: usize = 200;
/// Maximum byte length accepted for a `cwd` string extracted by `--with-meta`.
const META_MAX_CWD_BYTES: usize = 4096;
/// Maximum rows scanned from an Antigravity `conversation_summaries.db` table during `--with-meta`.
const META_MAX_SUMMARY_DB_ROWS: usize = 1_000_000;

/// Formats a discovered source file path with forward slashes while preserving Windows
/// verbatim prefixes (`\\?\C:\...` -> `C:/...`, `\\?\UNC\server\share\...` ->
/// `//server/share/...`) instead of corrupting `\\?\` into `//?/`.
fn format_source_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\").or_else(|| raw.strip_prefix(r"\\?\unc\")) {
        format!("//{}", unc.replace('\\', "/"))
    } else if let Some(verbatim) = raw.strip_prefix(r"\\?\") {
        verbatim.replace('\\', "/")
    } else {
        raw.replace('\\', "/")
    }
}

/// Populates opt-in [`SessionMetaInfo`] (`title`, `first_prompt`, `cwd`) on `rows` via a
/// bounded post-selection peek over each selected session's source files and (for
/// Antigravity) `conversation_summaries.db` files strictly contained within
/// `antigravity_roots`.
///
/// Only called when `--with-meta` is explicitly passed for structured output formats.
/// Unowned rows and sessions with no extractable metadata keep `meta: None`. Read,
/// decompression, JSON, and SQLite errors are ignored defensively so metadata extraction
/// never aborts a completed `sessions` query.
pub fn populate_session_meta(
    rows: &mut [SessionRow],
    index: &SessionIndex,
    antigravity_roots: &[PathBuf],
) {
    let root_dbs: Vec<(PathBuf, PathBuf, PathBuf)> = antigravity_roots
        .iter()
        .filter_map(|root| {
            crate::adapters::antigravity::discover_summary_db_for_root(root)
                .map(|(canonical_root, db_path)| (root.clone(), canonical_root, db_path))
        })
        .collect();
    // Batch Antigravity `conversation_summaries.db` lookups so each DB opens at most once.
    let mut ag_wanted: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for row in rows.iter() {
        let Some(thread_str) = row.thread.as_deref() else { continue };
        let Ok(thread_id) = AnalyticalId::parse(thread_str) else { continue };
        let Some(indexed) = index.get(&thread_id) else { continue };
        if indexed.agent != Agent::Antigravity {
            continue;
        }
        let Some(conv_id) = indexed.native_id() else { continue };
        if let Some(db_path) = find_antigravity_summary_db(&indexed.source_paths, &root_dbs) {
            ag_wanted.entry(db_path).or_default().insert(conv_id);
        }
    }
    let ag_db_cache: BTreeMap<PathBuf, BTreeMap<String, AntigravityDbMeta>> = ag_wanted
        .into_iter()
        .map(|(db_path, wanted)| {
            let loaded = load_antigravity_db_meta(&db_path, &wanted);
            (db_path, loaded)
        })
        .collect();

    for row in rows.iter_mut() {
        let Some(thread_str) = row.thread.as_deref() else { continue };
        let Ok(thread_id) = AnalyticalId::parse(thread_str) else { continue };
        let Some(indexed) = index.get(&thread_id) else { continue };
        let info = match indexed.agent {
            Agent::Claude => extract_claude_meta(&indexed.source_paths),
            Agent::Codex => extract_codex_meta(&indexed.source_paths),
            Agent::Antigravity => extract_antigravity_meta(indexed, &root_dbs, &ag_db_cache),
            Agent::Pi => SessionMetaInfo::default(),
        };
        row.meta = (!info.is_empty()).then_some(info);
    }
}

fn normalize_meta_text(raw: &str) -> Option<String> {
    let mut normalized = String::new();
    let mut chars_written = 0_usize;
    let mut truncated = false;
    for word in raw.split_whitespace() {
        if !normalized.is_empty() {
            if chars_written >= META_MAX_TEXT_CHARS {
                truncated = true;
                break;
            }
            normalized.push(' ');
            chars_written += 1;
        }
        for ch in word.chars() {
            if chars_written >= META_MAX_TEXT_CHARS {
                truncated = true;
                break;
            }
            normalized.push(ch);
            chars_written += 1;
        }
        if truncated {
            break;
        }
    }
    if normalized.is_empty() {
        return None;
    }
    if truncated {
        normalized.push_str("...");
    }
    Some(normalized)
}

fn normalize_meta_cwd(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > META_MAX_CWD_BYTES {
        return None;
    }
    Some(trimmed.to_owned())
}

fn logical_stem(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy());
    if let Some(name) = name {
        let stripped = name
            .strip_suffix(".jsonl.zst")
            .or_else(|| name.strip_suffix(".jsonl.gz"))
            .or_else(|| name.strip_suffix(".jsonl"));
        if let Some(stem) = stripped {
            return path.with_file_name(stem);
        }
    }
    path.to_path_buf()
}

fn read_bounded_lines(path: &Path, max_bytes: u64, mut on_line: impl FnMut(&[u8]) -> bool) -> bool {
    let Ok(Some(file)) = crate::sources::reader::open_regular_file(path) else {
        return false;
    };
    let representation = Representation::of_path(path).unwrap_or(Representation::Plain);
    let admission = crate::ledger::admission::MemoryAdmission::unlimited();
    let Ok(decoded) = crate::sources::reader::decode(file, representation, &admission) else {
        return false;
    };
    let mut buffered = decoded.take(max_bytes);
    let mut line = Vec::new();
    let mut read_any = false;
    loop {
        line.clear();
        match buffered.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                read_any = true;
                while matches!(line.last(), Some(b'\n' | b'\r')) {
                    line.pop();
                }
                if line.is_empty() {
                    continue;
                }
                if !on_line(&line) {
                    break;
                }
            }
        }
    }
    read_any
}

fn extract_text_content(value: &Value, allow_input_text: bool) -> Option<String> {
    match value {
        Value::String(text) => normalize_meta_text(text),
        Value::Array(blocks) => {
            let mut joined = String::new();
            for block in blocks {
                let text = match block {
                    Value::String(text) => Some(text.as_str()),
                    Value::Object(obj) => {
                        let kind = obj.get("type").and_then(Value::as_str);
                        let valid_kind = match kind {
                            None | Some("text") => true,
                            Some("input_text") => allow_input_text,
                            Some(_) => false,
                        };
                        if valid_kind { obj.get("text").and_then(Value::as_str) } else { None }
                    }
                    Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => None,
                };
                if let Some(piece) = text.map(str::trim).filter(|s| !s.is_empty()) {
                    if !joined.is_empty() {
                        joined.push(' ');
                    }
                    joined.push_str(piece);
                }
            }
            normalize_meta_text(&joined)
        }
        Value::Object(obj) => obj.get("text").and_then(Value::as_str).and_then(normalize_meta_text),
        Value::Null | Value::Bool(_) | Value::Number(_) => None,
    }
}

fn extract_claude_meta(paths: &[PathBuf]) -> SessionMetaInfo {
    let mut custom_title: Option<String> = None;
    let mut summary_title: Option<String> = None;
    let mut first_prompt: Option<String> = None;
    let mut cwd: Option<String> = None;
    let mut seen_stems: BTreeSet<PathBuf> = BTreeSet::new();

    for path in paths {
        let stem = logical_stem(path);
        if seen_stems.contains(&stem) {
            continue;
        }
        let ok = read_bounded_lines(path, META_PEEK_BYTES, |line| {
            let Ok(value) = serde_json::from_slice::<Value>(line) else {
                return true;
            };
            if cwd.is_none()
                && let Some(raw_cwd) = value.get("cwd").and_then(Value::as_str)
            {
                cwd = normalize_meta_cwd(raw_cwd);
            }
            match value.get("type").and_then(Value::as_str) {
                Some("custom-title") => {
                    if let Some(title) = value
                        .get("customTitle")
                        .and_then(Value::as_str)
                        .and_then(normalize_meta_text)
                    {
                        custom_title = Some(title);
                    }
                }
                Some("summary") => {
                    if summary_title.is_none()
                        && let Some(summary) = value
                            .get("summary")
                            .and_then(Value::as_str)
                            .and_then(normalize_meta_text)
                    {
                        summary_title = Some(summary);
                    }
                }
                Some("user") => {
                    if first_prompt.is_none()
                        && value.get("isMeta").and_then(Value::as_bool) != Some(true)
                        && let Some(content) = value.get("message").and_then(|m| m.get("content"))
                    {
                        first_prompt = extract_text_content(content, false);
                    }
                }
                _ => {}
            }
            true
        });
        if ok {
            seen_stems.insert(stem);
        }
    }

    SessionMetaInfo { title: custom_title.or(summary_title), first_prompt, cwd }
}

fn extract_codex_meta(paths: &[PathBuf]) -> SessionMetaInfo {
    let mut meta_cwd: Option<String> = None;
    let mut turn_cwd: Option<String> = None;
    let mut event_prompt: Option<String> = None;
    let mut response_prompt: Option<String> = None;
    let mut seen_stems: BTreeSet<PathBuf> = BTreeSet::new();

    for path in paths {
        let stem = logical_stem(path);
        if seen_stems.contains(&stem) {
            continue;
        }
        let ok = read_bounded_lines(path, META_PEEK_BYTES, |line| {
            let Ok(value) = serde_json::from_slice::<Value>(line) else {
                return true;
            };
            let Some(payload) = value.get("payload") else {
                return true;
            };
            match value.get("type").and_then(Value::as_str) {
                Some("session_meta") => {
                    if meta_cwd.is_none()
                        && let Some(raw) = payload.get("cwd").and_then(Value::as_str)
                    {
                        meta_cwd = normalize_meta_cwd(raw);
                    }
                }
                Some("turn_context") => {
                    if turn_cwd.is_none()
                        && let Some(raw) = payload.get("cwd").and_then(Value::as_str)
                    {
                        turn_cwd = normalize_meta_cwd(raw);
                    }
                }
                Some("event_msg") => {
                    if event_prompt.is_none()
                        && payload.get("type").and_then(Value::as_str) == Some("user_message")
                        && let Some(msg) = payload.get("message").and_then(Value::as_str)
                    {
                        event_prompt = normalize_meta_text(msg);
                    }
                }
                Some("response_item") => {
                    if response_prompt.is_none()
                        && payload.get("type").and_then(Value::as_str) == Some("message")
                        && payload.get("role").and_then(Value::as_str) == Some("user")
                        && let Some(content) = payload.get("content")
                    {
                        response_prompt = extract_text_content(content, true);
                    }
                }
                _ => {}
            }
            !(meta_cwd.is_some() && event_prompt.is_some())
        });
        if ok {
            seen_stems.insert(stem);
        }
    }

    SessionMetaInfo {
        title: None,
        first_prompt: event_prompt.or(response_prompt),
        cwd: meta_cwd.or(turn_cwd),
    }
}

#[derive(Clone, Debug, Default)]
struct AntigravityDbMeta {
    title: Option<String>,
    cwd: Option<String>,
}

fn find_antigravity_summary_db(
    paths: &[PathBuf],
    root_dbs: &[(PathBuf, PathBuf, PathBuf)],
) -> Option<PathBuf> {
    if root_dbs.is_empty() {
        return None;
    }
    let mut best: Option<(usize, &PathBuf)> = None;
    for path in paths {
        let canonical = fs::canonicalize(path).ok();
        for (raw_root, canonical_root, db_path) in root_dbs {
            let matches = match canonical.as_deref() {
                Some(canon) => canon.starts_with(canonical_root),
                None => path.starts_with(raw_root) || path.starts_with(canonical_root),
            };
            if matches {
                let depth = canonical_root.components().count();
                if best.is_none_or(|(best_depth, _)| depth > best_depth) {
                    best = Some((depth, db_path));
                }
            }
        }
    }
    best.map(|(_, db_path)| db_path.clone())
}

fn load_antigravity_db_meta(
    db_path: &Path,
    wanted: &BTreeSet<String>,
) -> BTreeMap<String, AntigravityDbMeta> {
    let mut result = BTreeMap::new();
    if wanted.is_empty() {
        return result;
    }
    let Ok(conn) = crate::adapters::antigravity::open_readonly_sqlite(db_path) else {
        return result;
    };
    if conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true).is_err()
        || conn
            .execute_batch(
                "PRAGMA query_only = ON; PRAGMA trusted_schema = OFF; PRAGMA busy_timeout = 2000;",
            )
            .is_err()
    {
        return result;
    }
    let Ok(table_sql) = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'conversation_summaries'",
        [],
        |row| row.get::<_, String>(0),
    ) else {
        return result;
    };
    if table_sql.trim_start().to_ascii_uppercase().starts_with("CREATE VIRTUAL TABLE") {
        return result;
    }
    let mut columns = BTreeSet::new();
    let Ok(mut pragma) = conn.prepare("PRAGMA table_info(conversation_summaries)") else {
        return result;
    };
    let Ok(mut pragma_rows) = pragma.query([]) else {
        return result;
    };
    while let Ok(Some(row)) = pragma_rows.next() {
        if let Ok(name) = row.get::<_, String>(1) {
            columns.insert(name);
        }
    }
    drop(pragma_rows);
    drop(pragma);
    if !columns.contains("conversation_id") {
        return result;
    }
    let has_title = columns.contains("title");
    let has_summary = columns.contains("summary");
    let has_workspaces = columns.contains("workspace_uris");
    if !has_title && !has_summary && !has_workspaces {
        return result;
    }
    let title_expr = if has_title { "substr(title, 1, 65537)" } else { "NULL" };
    let summary_expr = if has_summary { "substr(summary, 1, 65537)" } else { "NULL" };
    let workspace_expr = if has_workspaces { "substr(workspace_uris, 1, 65537)" } else { "NULL" };
    let sql = format!(
        "SELECT substr(conversation_id, 1, 65537), {title_expr}, {summary_expr}, {workspace_expr} \
         FROM conversation_summaries"
    );
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return result;
    };
    let Ok(mut rows) = stmt.query([]) else {
        return result;
    };
    let mut scanned = 0_usize;
    while let Ok(Some(row)) = rows.next() {
        scanned = scanned.saturating_add(1);
        if scanned > META_MAX_SUMMARY_DB_ROWS {
            break;
        }
        let Ok(conv_id) = row.get::<_, String>(0) else { continue };
        if !wanted.contains(&conv_id) || result.contains_key(&conv_id) {
            continue;
        }
        let title_col = row.get::<_, Option<String>>(1).ok().flatten();
        let summary_col = row.get::<_, Option<String>>(2).ok().flatten();
        let workspaces_col = row.get::<_, Option<String>>(3).ok().flatten();
        let title = title_col
            .as_deref()
            .and_then(normalize_meta_text)
            .or_else(|| summary_col.as_deref().and_then(normalize_meta_text));
        let cwd = workspaces_col.as_deref().and_then(extract_first_workspace_cwd);
        result.insert(conv_id, AntigravityDbMeta { title, cwd });
        if result.len() == wanted.len() {
            break;
        }
    }
    result
}

fn extract_first_workspace_cwd(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first_uri = if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(trimmed) {
        items.into_iter().find_map(|item| match item {
            Value::String(s) if !s.trim().is_empty() => Some(s),
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => None,
        })
    } else {
        Some(trimmed.to_owned())
    }?;
    let decoded = crate::adapters::antigravity::decode_file_uri_path(&first_uri);
    normalize_meta_cwd(&decoded)
}

fn extract_antigravity_meta(
    indexed: &IndexedSession,
    root_dbs: &[(PathBuf, PathBuf, PathBuf)],
    db_cache: &BTreeMap<PathBuf, BTreeMap<String, AntigravityDbMeta>>,
) -> SessionMetaInfo {
    let db_meta = indexed
        .native_id()
        .and_then(|conv_id| {
            find_antigravity_summary_db(&indexed.source_paths, root_dbs)
                .and_then(|db_path| db_cache.get(&db_path))
                .and_then(|entries| entries.get(&conv_id))
        })
        .cloned()
        .unwrap_or_default();

    let mut first_prompt: Option<String> = None;
    let mut seen_stems: BTreeSet<PathBuf> = BTreeSet::new();
    for path in &indexed.source_paths {
        if first_prompt.is_some() {
            break;
        }
        let stem = logical_stem(path);
        if seen_stems.contains(&stem) {
            continue;
        }
        let ok = read_bounded_lines(path, META_PEEK_BYTES, |line| {
            let Ok(value) = serde_json::from_slice::<Value>(line) else {
                return true;
            };
            if value.get("type").and_then(Value::as_str) == Some("USER_INPUT")
                && let Some(content) = value.get("content")
            {
                first_prompt = extract_text_content(content, true);
                if first_prompt.is_some() {
                    return false;
                }
            }
            true
        });
        if ok {
            seen_stems.insert(stem);
        }
    }

    SessionMetaInfo { title: db_meta.title, first_prompt, cwd: db_meta.cwd }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use super::{daily, daily_with_last, report, report_with_options, sessions};
    use crate::adapters::{claude_project, codex_rollout};
    use crate::ledger::diagnostics::DiagnosticCode;
    use crate::query::{
        GroupBy, LastDays, QueryError, QueryMetadata, QuerySource, ReportOptions, ReportView,
        RequestCounts, ResolvedTimeZone, TimeWindow,
    };
    use crate::selection::{Agent, Scope, SelectionQuery, SessionIndex};

    fn fixture(case: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude-project").join(case)
    }

    fn observation(
        offset: u64,
        owner: &str,
        with_usage: bool,
    ) -> crate::ledger::reconcile::RequestObservation {
        use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
        use crate::ledger::reconcile::{OwnerEvidence, RequestObservation};
        use crate::ledger::tokens::TokenMeasures;
        use crate::sources::evidence::EvidenceRef;

        let identity = |prefix, name| {
            IdentityKey::new(prefix, "coverage-test", vec![KeyComponent::text(name)])
                .derive_id()
                .unwrap()
        };
        let mut observation = RequestObservation::new(EvidenceRef { source: 0, offset, length: 1 });
        observation.owner = OwnerEvidence::Proven(identity(IdPrefix::Thread, owner));
        observation.usage = with_usage.then(|| {
            TokenMeasures { uncached_input: Some(10), output: Some(1), ..TokenMeasures::default() }
                .into()
        });
        observation
    }

    /// Reconciles synthetic observations from one source into an adapter result.
    fn reconciled(
        mut input: crate::ledger::reconcile::ReconcileInput,
    ) -> crate::adapters::Ingested {
        use crate::adapters::Ingested;
        use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
        use crate::ledger::reconcile::{LatestRevision, reconcile};
        use crate::sources::evidence::SourceTable;
        input.source_table = SourceTable::from_ordered(vec![
            IdentityKey::new(IdPrefix::Source, "coverage-test", vec![KeyComponent::text("source")])
                .derive_id()
                .unwrap(),
        ]);
        Ingested { ledger: reconcile(input, &LatestRevision).unwrap(), ..Ingested::default() }
    }

    /// Los Angeles time from its POSIX rule. A named zone needs a time zone database,
    /// which Windows runners lack (`uro-o3l4`); the rule is exact for 2026.
    fn pacific() -> ResolvedTimeZone {
        ResolvedTimeZone {
            zone: jiff::tz::TimeZone::posix("PST8PDT,M3.2.0,M11.1.0").expect("valid rule"),
            name: "America/Los_Angeles".to_owned(),
        }
    }

    fn coverage_report(
        input: crate::ledger::reconcile::ReconcileInput,
        selected: &BTreeSet<crate::ledger::identity::AnalyticalId>,
        all: bool,
    ) -> crate::query::ReportDocument {
        let ingested = reconciled(input);
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        report(
            &[QuerySource { agent: Agent::Claude, ingested: &ingested }],
            &SessionIndex::default(),
            selected,
            all,
            QueryMetadata::new("report", "test", Scope::SelfOnly, &timezone),
            &BTreeSet::new(),
        )
        .unwrap()
    }

    #[test]
    fn copy_only_requests_do_not_make_counted_usage_incomplete() {
        use crate::ledger::reconcile::{ObservationRole, ReconcileInput};
        let original = observation(0, "one", true);
        let mut copy = observation(1, "one", true);
        copy.role = ObservationRole::Copy;
        let report = coverage_report(
            ReconcileInput { requests: vec![original, copy], ..ReconcileInput::default() },
            &BTreeSet::new(),
            true,
        );
        assert_eq!(report.totals.requests.owned, 1);
        assert_eq!(report.totals.tokens.uncached_input, Some(10));
        assert_eq!(report.coverage.copies_excluded, 1);
        assert_eq!(report.coverage.requests_without_usage, 0);
        assert!(report.coverage.complete);
        assert!(
            report.diagnostics.iter().any(|diagnostic| diagnostic.code == "copy-without-original")
        );
    }

    #[test]
    fn missing_usage_is_counted_only_inside_the_report_selection() {
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput};
        let healthy = observation(0, "one", true);
        let OwnerEvidence::Proven(owner) = healthy.owner.clone() else { unreachable!() };
        let input = ReconcileInput {
            requests: vec![healthy, observation(1, "two", false)],
            ..ReconcileInput::default()
        };
        let all = coverage_report(input.clone(), &BTreeSet::new(), true);
        assert_eq!(all.coverage.requests_without_usage, 1);
        assert!(!all.coverage.complete);
        let selected = coverage_report(input, &BTreeSet::from([owner]), false);
        assert_eq!(selected.totals.requests.owned, 1);
        assert_eq!(selected.coverage.requests_without_usage, 0);
        assert!(selected.coverage.complete);
    }

    #[test]
    fn selected_completeness_respects_gap_scope_and_unresolved_usage() {
        use crate::ledger::coverage::{CoverageGap, UnobservedReason};
        use crate::ledger::identity::KeyComponent;
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput};
        use crate::ledger::scope::tests::PROVIDER_RESPONSE;
        let first = observation(0, "one", true);
        let second = observation(1, "two", true);
        let OwnerEvidence::Proven(first_owner) = first.owner.clone() else { unreachable!() };
        let OwnerEvidence::Proven(second_owner) = second.owner.clone() else { unreachable!() };
        let input = ReconcileInput {
            requests: vec![first.clone(), second],
            gaps: vec![CoverageGap::new(
                UnobservedReason::EphemeralThread,
                Some(second_owner.clone()),
                vec![],
            )],
            ..ReconcileInput::default()
        };
        assert!(
            coverage_report(input.clone(), &BTreeSet::from([first_owner.clone()]), false)
                .coverage
                .complete
        );
        assert!(!coverage_report(input, &BTreeSet::from([second_owner]), false).coverage.complete);
        let mut one = first;
        let mut two = observation(2, "one", true);
        let shared = PROVIDER_RESPONSE
            .key(vec![KeyComponent::text("anthropic"), KeyComponent::text("possible-duplicate")])
            .unwrap()
            .derive()
            .unwrap();
        one.keys.push(shared.clone());
        two.keys.push(shared);
        one.invariants.push(("session", "one".into()));
        two.invariants.push(("session", "two".into()));
        let unresolved = coverage_report(
            ReconcileInput { requests: vec![one, two], ..ReconcileInput::default() },
            &BTreeSet::from([first_owner]),
            false,
        );
        assert_eq!(unresolved.coverage.requests_without_usage, 0);
        assert!(!unresolved.coverage.complete);
        assert_eq!(unresolved.coverage.partial_reasons, vec!["unresolved-usage"]);
        assert_eq!(unresolved.totals.unresolved.requests, 1);
        assert_eq!(unresolved.coverage.unresolved.requests, 1);
    }

    /// One agent's synthetic ledger: an owned request, a request two threads both prove
    /// they own (ambiguous), and a request with no owner evidence (unknown).
    fn ledger_with_unowned_requests(agent: &str) -> crate::adapters::Ingested {
        use crate::ledger::identity::KeyComponent;
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput};
        use crate::ledger::scope::tests::PROVIDER_RESPONSE;
        let shared = PROVIDER_RESPONSE
            .key(vec![KeyComponent::text("provider"), KeyComponent::text(agent)])
            .unwrap()
            .derive()
            .unwrap();
        let mut first_claim = observation(1, &format!("{agent}-first"), true);
        first_claim.keys.push(shared.clone());
        let mut second_claim = observation(2, &format!("{agent}-second"), true);
        second_claim.keys.push(shared);
        let mut unknown = observation(3, &format!("{agent}-unused"), true);
        unknown.owner = OwnerEvidence::None;
        reconciled(ReconcileInput {
            requests: vec![
                observation(0, &format!("{agent}-owned"), true),
                first_claim,
                second_claim,
                unknown,
            ],
            ..ReconcileInput::default()
        })
    }

    /// Asserts that session rows partition the report's counted requests and tokens.
    fn assert_rows_reconcile(
        rows: &[crate::query::SessionRow],
        totals: &crate::query::AggregateTotals,
    ) {
        let mut requests = RequestCounts::default();
        let mut tokens = crate::query::TokenCounts::default();
        let add = |sum: &mut Option<u64>, value: Option<u64>| {
            if let Some(value) = value {
                *sum = Some(sum.unwrap_or(0) + value);
            }
        };
        for row in rows {
            requests.owned += row.requests.owned;
            requests.ambiguous += row.requests.ambiguous;
            requests.unknown += row.requests.unknown;
            add(&mut tokens.uncached_input, row.tokens.uncached_input);
            add(&mut tokens.cache_read, row.tokens.cache_read);
            add(&mut tokens.cache_write, row.tokens.cache_write);
            add(&mut tokens.cache_write_5m, row.tokens.cache_write_5m);
            add(&mut tokens.cache_write_1h, row.tokens.cache_write_1h);
            add(&mut tokens.cache_write_unspecified, row.tokens.cache_write_unspecified);
            add(&mut tokens.output, row.tokens.output);
            add(&mut tokens.reasoning, row.tokens.reasoning);
            add(&mut tokens.provider_only, row.tokens.provider_only);
            add(&mut tokens.total, row.tokens.total);
        }
        assert_eq!(requests, totals.requests, "session rows partition the counted requests");
        assert_eq!(tokens, totals.tokens, "session rows partition the counted tokens");
    }

    #[test]
    fn unowned_session_rows_keep_their_source_agent() {
        let claude = ledger_with_unowned_requests("claude");
        let codex = ledger_with_unowned_requests("codex");
        let sources = [
            QuerySource { agent: Agent::Claude, ingested: &claude },
            QuerySource { agent: Agent::Codex, ingested: &codex },
        ];
        let index = SessionIndex::default();
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let document = sessions(
            &sources,
            &index,
            &BTreeSet::new(),
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .unwrap();

        let unowned = RequestCounts { owned: 0, ambiguous: 1, unknown: 1 };
        let owned = RequestCounts { owned: 1, ..RequestCounts::default() };
        let rows: Vec<_> = document
            .rows
            .iter()
            .map(|row| (row.thread.as_deref(), row.agent.as_str(), row.requests))
            .collect();
        assert_eq!(
            rows[..2],
            [(None, "claude", unowned), (None, "codex", unowned)],
            "one unowned row per source agent, before the threads"
        );
        // Threads follow in analytical-ID order, each keeping its source agent.
        let mut threads = rows[2..].to_vec();
        assert!(threads.iter().all(|(thread, ..)| thread.is_some()));
        assert!(threads.is_sorted_by_key(|(thread, ..)| *thread));
        threads.sort_by_key(|(_, agent, _)| *agent);
        assert_eq!(
            threads.iter().map(|(_, agent, requests)| (*agent, *requests)).collect::<Vec<_>>(),
            [("claude", owned), ("codex", owned)],
            "never an unknown agent"
        );
        for row in document.rows.iter().filter(|row| row.thread.is_none()) {
            assert_eq!(
                (&row.session, &row.project),
                (&None, &None),
                "no session or project guessed"
            );
            assert_eq!(row.tokens.uncached_input, Some(20));
            assert_eq!(row.tokens.output, Some(2));
            // No observation has a timestamp, so each agent's row counts only its own
            // two unowned requests as undated.
            assert_eq!((row.last_date.as_deref(), row.undated_requests), (None, 2));
        }

        let report = report(
            &sources,
            &index,
            &BTreeSet::new(),
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(report.totals.requests, RequestCounts { owned: 2, ambiguous: 2, unknown: 2 });
        assert_rows_reconcile(&document.rows, &report.totals);
    }

    #[test]
    fn mixed_agent_fixtures_keep_unowned_rows_per_agent_and_reconcile() {
        let claude =
            claude_project::ingest_root(&fixture("ambiguous-owner")).expect("Claude ingests");
        let codex = codex_rollout::ingest_root(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/codex-rollout/ambiguous-owner"),
        )
        .expect("Codex ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &claude).expect("Claude indexes");
        index.add(Agent::Codex, &codex).expect("Codex indexes");
        let selected = index
            .select(&SelectionQuery { all: true, ..SelectionQuery::default() })
            .expect("all sessions select");
        let sources = [
            QuerySource { agent: Agent::Claude, ingested: &claude },
            QuerySource { agent: Agent::Codex, ingested: &codex },
        ];
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC resolves");
        let totals = |sources: &[QuerySource<'_>]| {
            report(
                sources,
                &index,
                &selected,
                true,
                QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
                &BTreeSet::new(),
            )
            .expect("report builds")
            .totals
        };
        let document = sessions(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .expect("sessions build");

        let ambiguous = RequestCounts { ambiguous: 1, ..RequestCounts::default() };
        let unowned: Vec<_> = document
            .rows
            .iter()
            .filter(|row| row.thread.is_none())
            .map(|row| (row.agent.as_str(), row.session.as_deref(), row.requests, row.tokens.total))
            .collect();
        assert_eq!(
            unowned,
            [("claude", None, ambiguous, Some(2_310)), ("codex", None, ambiguous, Some(12_600))]
        );
        // Each agent's unowned row carries the calendar fields `daily` uses.
        for row in document.rows.iter().filter(|row| row.thread.is_none()) {
            assert_eq!((row.last_date.as_deref(), row.undated_requests), (Some("2026-09-05"), 0));
        }
        assert!(document.rows.iter().all(|row| row.agent != "unknown"));

        let combined = totals(&sources);
        assert_eq!(combined.requests, RequestCounts { owned: 4, ambiguous: 2, unknown: 0 });
        assert_eq!(combined.tokens.total, Some(30_335));
        assert_rows_reconcile(&document.rows, &combined);
        for (agent, source) in [("claude", &sources[..1]), ("codex", &sources[1..])] {
            let rows: Vec<_> =
                document.rows.iter().filter(|row| row.agent == agent).cloned().collect();
            assert_rows_reconcile(&rows, &totals(source));
        }
    }

    #[test]
    fn selected_requests_stay_one_pointer_wide() {
        // `report` collects one per selected request; `daily` and `sessions` stream them.
        // Only `sessions` needs the source agent, and it reads that from the source.
        assert_eq!(
            std::mem::size_of::<super::SelectedRequest<'_>>(),
            std::mem::size_of::<&crate::ledger::entities::Request>()
        );
    }

    #[test]
    fn fixture_reports_share_one_reconciled_total() {
        let ingested = claude_project::ingest_root(&fixture("block-record-selection"))
            .expect("fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &ingested).expect("fixture indexes");
        let selected = index
            .select(&SelectionQuery { all: true, ..SelectionQuery::default() })
            .expect("all sessions select");
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC resolves");
        let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let report = report(
            &source,
            &index,
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            &BTreeSet::default(),
        )
        .expect("report builds");
        let daily = daily(
            &source,
            &index,
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .expect("daily builds");
        let sessions = sessions(
            &source,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .expect("sessions build");

        assert_eq!(report.totals.requests, RequestCounts { owned: 3, ..RequestCounts::default() });
        assert_eq!(report.totals.tokens.uncached_input, Some(7));
        assert_eq!(report.totals.tokens.cache_read, Some(93_300));
        assert_eq!(report.totals.tokens.cache_write, Some(1_210));
        assert_eq!(report.totals.tokens.output, Some(470));
        assert_eq!(daily.rows.len(), 1);
        assert_eq!(daily.rows[0].requests, report.totals.requests);
        assert_eq!(sessions.rows.len(), 1);
        assert_eq!(sessions.rows[0].requests, report.totals.requests);
        assert_eq!(
            sessions.rows[0].session.as_deref(),
            Some("00000000-0000-4000-8000-000200000001")
        );
        assert_eq!(report.breakdowns.len(), 5);
        assert!(report.breakdowns.contains_key(GroupBy::Agent.token()));
        assert_eq!(report.breakdowns[GroupBy::Agent.token()][0].value, "claude");
        assert!(report.breakdowns.contains_key(GroupBy::Model.token()));
    }

    #[test]
    fn diagnostics_filter_by_selected_subject_then_aggregate_per_code() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/codex-rollout/legacy-subagent-prefix");
        let ingested = codex_rollout::ingest_root(&root).expect("fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Codex, &ingested).expect("fixture indexes");
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC resolves");
        let source = [QuerySource { agent: Agent::Codex, ingested: &ingested }];
        let summaries = |selected: &BTreeSet<_>, all| {
            sessions(
                &source,
                &index,
                selected,
                all,
                QueryMetadata::new("sessions", "test", Scope::SelfOnly, &timezone),
                &timezone,
            )
            .expect("sessions build")
            .diagnostics
            .into_iter()
            .map(|row| (row.code, row.count))
            .collect::<Vec<_>>()
        };

        let everything = summaries(&BTreeSet::new(), true);
        assert_eq!(
            everything,
            [("codex-copied-history-inferred".to_owned(), 17), ("thread-orphan".to_owned(), 2)],
            "one row per code, with occurrences summed across ledger rows"
        );

        let subject = ingested
            .ledger
            .diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::ThreadOrphan)
            .and_then(|d| d.subject.clone())
            .expect("an orphan names its thread");
        let selected = BTreeSet::from([subject.clone()]);
        let expected: u64 = ingested
            .ledger
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::CodexCopiedHistoryInferred)
            .filter(|d| d.subject.as_ref().is_none_or(|s| *s == subject))
            .map(|d| d.occurrences)
            .sum();
        assert!(expected < 17, "the selection excludes other threads' diagnostics");
        assert_eq!(
            summaries(&selected, false),
            [
                ("codex-copied-history-inferred".to_owned(), expected),
                ("thread-orphan".to_owned(), 1)
            ]
        );
    }

    #[test]
    fn session_rows_date_their_latest_request_and_count_undated_ones() {
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput, RequestObservation};
        let dated = |offset, owner, instant: &str| {
            let mut observation = observation(offset, owner, true);
            observation.timestamp = Some(instant.parse::<jiff::Timestamp>().unwrap().into());
            observation
        };
        let thread = |observation: &RequestObservation| {
            let OwnerEvidence::Proven(id) = &observation.owner else { unreachable!() };
            id.to_string()
        };
        let requests = vec![
            dated(0, "one", "2026-09-14T12:00:00Z"),
            // 05:00 UTC on the 16th is still the 15th in Los Angeles.
            dated(1, "one", "2026-09-16T05:00:00Z"),
            dated(2, "two", "2026-09-13T12:00:00Z"),
            observation(3, "two", true),
            observation(4, "three", true),
        ];
        let threads = [thread(&requests[0]), thread(&requests[2]), thread(&requests[4])];
        let ingested = reconciled(ReconcileInput { requests, ..ReconcileInput::default() });
        let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let calendar = |timezone: ResolvedTimeZone| {
            let rows = sessions(
                &source,
                &SessionIndex::default(),
                &BTreeSet::new(),
                true,
                QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
                &timezone,
            )
            .unwrap()
            .rows;
            threads
                .iter()
                .map(|id| {
                    let row = rows.iter().find(|row| row.thread.as_ref() == Some(id)).unwrap();
                    (row.last_date.clone(), row.undated_requests)
                })
                .collect::<Vec<_>>()
        };

        assert_eq!(
            calendar(pacific()),
            [(Some("2026-09-15".to_owned()), 0), (Some("2026-09-13".to_owned()), 1), (None, 1)]
        );
        let utc = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        assert_eq!(calendar(utc)[0], (Some("2026-09-16".to_owned()), 0));
    }

    #[test]
    fn a_request_two_sessions_both_prove_is_dated_on_the_unowned_row() {
        use crate::ledger::identity::KeyComponent;
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput, RequestObservation};
        use crate::ledger::scope::tests::PROVIDER_RESPONSE;
        let shared = PROVIDER_RESPONSE
            .key(vec![KeyComponent::text("anthropic"), KeyComponent::text("copied-response")])
            .unwrap()
            .derive()
            .unwrap();
        let claimed = |offset, owner| {
            let mut observation = observation(offset, owner, true);
            observation.timestamp =
                Some("2026-09-14T12:00:00Z".parse::<jiff::Timestamp>().unwrap().into());
            observation.keys.push(shared.clone());
            observation
        };
        let thread = |observation: &RequestObservation| {
            let OwnerEvidence::Proven(id) = &observation.owner else { unreachable!() };
            id.clone()
        };
        let requests = vec![claimed(0, "one"), claimed(1, "two")];
        // Both sessions are selected, as in a whole-history run.
        let selected = BTreeSet::from([thread(&requests[0]), thread(&requests[1])]);
        let ingested = reconciled(ReconcileInput { requests, ..ReconcileInput::default() });
        let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let rows = sessions(
            &source,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .unwrap()
        .rows;

        // The local aggregate counts neither session as stable: each has no owned request.
        for id in &selected {
            let row =
                rows.iter().find(|row| row.thread.as_deref() == Some(&*id.to_string())).unwrap();
            assert_eq!(row.requests, RequestCounts::default());
            assert_eq!((row.last_date.as_deref(), row.undated_requests), (None, 0));
        }
        let unowned = rows.iter().find(|row| row.thread.is_none()).unwrap();
        assert_eq!(unowned.requests, RequestCounts { ambiguous: 1, ..RequestCounts::default() });
        assert_eq!(unowned.last_date.as_deref(), Some("2026-09-14"));
    }

    #[test]
    fn session_dates_match_a_daily_query_over_each_thread() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/codex-rollout/archived-rename");
        let ingested = codex_rollout::ingest_root(&root).expect("fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Codex, &ingested).expect("fixture indexes");
        let selected = index
            .select(&SelectionQuery { all: true, ..SelectionQuery::default() })
            .expect("all sessions select");
        let timezone = pacific();
        let source = [QuerySource { agent: Agent::Codex, ingested: &ingested }];
        let rows = sessions(
            &source,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            &timezone,
        )
        .expect("sessions build")
        .rows;

        let mut dated = 0;
        for thread in &selected {
            let days = daily(
                &source,
                &index,
                &BTreeSet::from([thread.clone()]),
                false,
                QueryMetadata::new("daily", "session", Scope::SelfOnly, &timezone),
                &timezone,
            )
            .expect("daily builds")
            .rows;
            let row = rows
                .iter()
                .find(|row| row.thread.as_deref() == Some(thread.to_string().as_str()))
                .expect("every selected thread has a session row");
            let last = days.iter().filter_map(|day| day.date.clone()).max();
            let undated: u64 = days
                .iter()
                .filter(|day| day.date.is_none())
                .map(|day| day.requests.total().expect("counts fit"))
                .sum();
            assert_eq!((row.last_date.clone(), row.undated_requests), (last, undated));
            let first = days.iter().filter_map(|day| day.date.clone()).min();
            assert_eq!(row.first_date, first);
            dated += usize::from(row.last_date.is_some());
        }
        assert!(dated >= 2, "the fixture has several dated sessions");
        // Thread rows are ordered newest-last by (last_date, thread), with unowned rows first.
        let thread_dates: Vec<&Option<String>> =
            rows.iter().filter(|row| row.thread.is_some()).map(|row| &row.last_date).collect();
        let mut sorted = thread_dates.clone();
        sorted.sort();
        assert_eq!(thread_dates, sorted, "session rows should be sorted newest-last");
    }

    #[test]
    fn time_window_filters_conserve_totals_and_handle_dst_dates_and_undated_requests() {
        let tz = pacific();
        // 2026-03-08 is US spring-forward DST day in America/Los_Angeles (PST -08:00 -> PDT -07:00).
        let window =
            TimeWindow::parse(Some("2026-03-08"), Some("2026-03-08"), &tz).expect("DST day parses");
        assert!(window.contains(Some("2026-03-08T08:00:00Z".parse().unwrap()))); // 00:00 PST
        assert!(window.contains(Some("2026-03-09T06:59:59Z".parse().unwrap()))); // 23:59:59 PDT
        assert!(!window.contains(Some("2026-03-08T07:59:59Z".parse().unwrap()))); // previous day
        assert!(!window.contains(Some("2026-03-09T07:00:00Z".parse().unwrap()))); // next day 00:00 PDT
        assert!(!window.contains(None), "active time window excludes undated requests");

        // Reversed bounds are rejected.
        assert!(matches!(
            TimeWindow::parse(Some("2026-09-10"), Some("2026-09-09"), &tz),
            Err(QueryError::InvalidTimeRange { .. })
        ));
        assert!(matches!(
            TimeWindow::parse(Some("2026-09-10T12:00:00Z"), Some("2026-09-10T12:00:00Z"), &tz),
            Err(QueryError::InvalidTimeRange { .. })
        ));

        // Window filtering conserves totals across report, daily, and sessions.
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/codex-rollout/archived-rename");
        let ingested = codex_rollout::ingest_root(&root).expect("fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Codex, &ingested).expect("fixture indexes");
        let selected = index
            .select(&SelectionQuery { all: true, ..SelectionQuery::default() })
            .expect("all sessions select");
        let source = [QuerySource { agent: Agent::Codex, ingested: &ingested }];
        let all_days = daily(
            &source,
            &index,
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .expect("daily builds");
        let target_day = all_days
            .rows
            .iter()
            .find_map(|row| row.date.clone())
            .expect("fixture has at least one dated day");
        let day_window =
            TimeWindow::parse(Some(&target_day), Some(&target_day), &tz).expect("day window");
        let make_meta = |cmd: &str| {
            let mut m = QueryMetadata::new(cmd, "all", Scope::SelfOnly, &tz);
            m.since = Some(target_day.clone());
            m.until = Some(target_day.clone());
            m.window = day_window;
            m
        };
        let r = report(
            &source,
            &index,
            &selected,
            true,
            make_meta("report"),
            &BTreeSet::from([GroupBy::Model]),
        )
        .expect("windowed report");
        let d = daily(&source, &index, &selected, true, make_meta("daily"), &tz)
            .expect("windowed daily");
        let s = sessions(&source, &index, &selected, true, make_meta("sessions"), &tz)
            .expect("windowed sessions");
        assert_eq!(d.rows.len(), 1);
        assert_eq!(d.rows[0].date.as_deref(), Some(target_day.as_str()));
        assert_eq!(d.rows[0].tokens, r.totals.tokens);
        assert_rows_reconcile(&s.rows, &r.totals);
        assert_eq!(r.pricing, d.pricing);
        assert_eq!(r.pricing, s.pricing);
    }

    #[test]
    fn cache_summary_excludes_requests_with_unknown_uncached_input_from_token_share() {
        use crate::ledger::reconcile::ReconcileInput;
        use crate::ledger::tokens::TokenMeasures;

        let mut obs = observation(0, "session-a", true);
        obs.usage = Some(
            TokenMeasures {
                uncached_input: None,
                cache_read: Some(1_000),
                output: Some(100),
                ..TokenMeasures::default()
            }
            .into(),
        );
        let ingested =
            reconciled(ReconcileInput { requests: vec![obs], ..ReconcileInput::default() });
        let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let doc = report(
            &source,
            &SessionIndex::default(),
            &BTreeSet::new(),
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            &BTreeSet::new(),
        )
        .expect("report builds");
        assert_eq!(doc.cache.requests_with_known_cache, 1);
        assert_eq!(doc.cache.requests_with_cache_read, 1);
        assert_eq!(doc.cache.cache_read_tokens, None);
        assert_eq!(doc.cache.inclusive_input_tokens, None);
    }

    #[test]
    fn time_window_filters_completeness_unresolved_and_session_partial_flags_and_tiebreaks() {
        use crate::ledger::reconcile::ReconcileInput;

        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        // Space-separated RFC 3339 timestamps are accepted and metadata trims labels (A6).
        let spaced = TimeWindow::parse(
            Some("  2026-09-02 00:00:00Z  "),
            Some(" 2026-09-03 00:00:00Z "),
            &tz,
        )
        .expect("space-separated RFC 3339 parses");
        let meta = QueryMetadata::new("report", "all", Scope::SelfOnly, &tz).with_time_window(
            Some("  2026-09-02 00:00:00Z  ".to_owned()),
            Some(" 2026-09-03 00:00:00Z ".to_owned()),
            spaced,
        );
        assert_eq!(meta.since.as_deref(), Some("2026-09-02 00:00:00Z"));
        assert_eq!(meta.until.as_deref(), Some("2026-09-03 00:00:00Z"));

        // Out-of-window request with missing usage on day 1; two complete requests on day 2
        // at different timestamps so same-day sessions sort by last_seen (A1, A8).
        let mut day1_missing = observation(0, "session-old", false);
        day1_missing.timestamp =
            Some("2026-09-01T10:00:00Z".parse::<jiff::Timestamp>().unwrap().into());
        let mut day2_later = observation(1, "session-later", true);
        day2_later.timestamp =
            Some("2026-09-02T18:00:00Z".parse::<jiff::Timestamp>().unwrap().into());
        let mut day2_earlier = observation(2, "session-earlier", true);
        day2_earlier.timestamp =
            Some("2026-09-02T09:00:00Z".parse::<jiff::Timestamp>().unwrap().into());

        let ingested = reconciled(ReconcileInput {
            requests: vec![day1_missing, day2_later, day2_earlier],
            ..ReconcileInput::default()
        });
        let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let selected = BTreeSet::new();

        // Day 2 window sees complete coverage despite day 1's missing-usage request.
        let r = report(&source, &SessionIndex::default(), &selected, true, meta, &BTreeSet::new())
            .expect("windowed report");
        assert!(r.coverage.complete, "out-of-window missing usage must not mark day 2 partial");
        assert!(r.coverage.partial_reasons.is_empty());
        assert_eq!(r.coverage.requests_without_usage, 0);
        assert_eq!(r.totals.requests.owned, 2);

        let s = sessions(
            &source,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz).with_time_window(
                Some("2026-09-02".to_owned()),
                Some("2026-09-02".to_owned()),
                spaced,
            ),
            &tz,
        )
        .expect("windowed sessions");
        assert!(s.coverage.complete);
        assert_eq!(s.rows.len(), 2);
        assert!(s.rows.iter().all(|row| !row.partial));
        // Same-day tie-breaker puts the earlier timestamp first and the later timestamp last.
        let earlier_id = crate::ledger::identity::IdentityKey::new(
            crate::ledger::identity::IdPrefix::Thread,
            "coverage-test",
            vec![crate::ledger::identity::KeyComponent::text("session-earlier")],
        )
        .derive_id()
        .unwrap()
        .to_string();
        let later_id = crate::ledger::identity::IdentityKey::new(
            crate::ledger::identity::IdPrefix::Thread,
            "coverage-test",
            vec![crate::ledger::identity::KeyComponent::text("session-later")],
        )
        .derive_id()
        .unwrap()
        .to_string();
        assert_eq!(s.rows[0].thread.as_deref(), Some(earlier_id.as_str()));
        assert_eq!(s.rows[1].thread.as_deref(), Some(later_id.as_str()));

        // Disjoint future window is also complete with zero requests.
        let future = TimeWindow::parse(Some("2099-01-01"), None, &tz).unwrap();
        let empty = report(
            &source,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz).with_time_window(
                Some("2099-01-01".to_owned()),
                None,
                future,
            ),
            &BTreeSet::new(),
        )
        .expect("future report");
        assert!(empty.coverage.complete);
        assert!(empty.coverage.partial_reasons.is_empty());
        assert_eq!(empty.totals.requests.owned, 0);
    }

    #[test]
    fn report_with_options_full_conserves_across_agents_and_slices_daily() {
        use std::num::NonZeroUsize;

        let fixtures_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let claude =
            claude_project::ingest_root(&fixtures_root.join("claude-project/advisor-iterations"))
                .expect("claude fixture ingests");
        let codex =
            codex_rollout::ingest_root(&fixtures_root.join("codex-rollout/token-usage-records"))
                .expect("codex fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &claude).expect("claude indexes");
        index.add(Agent::Codex, &codex).expect("codex indexes");
        let sources = [
            QuerySource { agent: Agent::Claude, ingested: &claude },
            QuerySource { agent: Agent::Codex, ingested: &codex },
        ];
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected = BTreeSet::new();

        // Default report leaves additive multi-view fields absent in JSON.
        let default_doc = report(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &BTreeSet::new(),
        )
        .expect("default report");
        let default_json = serde_json::to_value(&default_doc).unwrap();
        assert!(default_json.get("views").is_none());
        assert!(default_json.get("daily").is_none());
        assert!(default_json.get("agents").is_none());
        assert!(default_json.get("sessions").is_none());

        // Full multi-view report computes summary, breakdowns, daily, agents, and sessions
        // in one call, and per-agent totals conserve combined totals.
        let options = ReportOptions {
            groups: BTreeSet::new(),
            views: BTreeSet::from([ReportView::Full, ReportView::Sessions]),
            last_days: Some(LastDays::Count(NonZeroUsize::new(1).unwrap())),
        };
        let full_doc = report_with_options(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &tz,
            &options,
        )
        .expect("full report");
        assert_eq!(full_doc.views, ["summary", "breakdowns", "daily", "agents", "sessions"]);
        assert_eq!(full_doc.agents.len(), 2);
        let agent_tokens: u64 =
            full_doc.agents.iter().map(|section| section.totals.tokens.total.unwrap_or(0)).sum();
        assert_eq!(agent_tokens, full_doc.totals.tokens.total.unwrap_or(0));
        let agent_requests: u64 =
            full_doc.agents.iter().map(|section| section.totals.requests.total().unwrap()).sum();
        assert_eq!(agent_requests, full_doc.totals.requests.total().unwrap());
        let daily_section = full_doc.daily.as_ref().expect("daily section");
        assert!(daily_section.shown_days <= 1);
        assert!(daily_section.total_days >= daily_section.shown_days);

        // Embedded sessions match standalone sessions identically.
        let standalone_sessions = sessions(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .expect("standalone sessions");
        assert_eq!(
            full_doc.sessions.as_ref().expect("sessions section").rows,
            standalone_sessions.rows
        );
    }

    #[test]
    fn daily_with_last_slices_trailing_active_days_consistently() {
        use std::num::NonZeroUsize;

        use crate::ledger::reconcile::ReconcileInput;

        let make_obs = |offset: u64, owner: &str, ts: &str| {
            let mut obs = observation(offset, owner, true);
            obs.timestamp = Some(ts.parse::<jiff::Timestamp>().unwrap().into());
            obs
        };
        let ingested = reconciled(ReconcileInput {
            requests: vec![
                make_obs(0, "day-1", "2026-10-01T10:00:00Z"),
                make_obs(1, "day-2", "2026-10-03T10:00:00Z"),
                make_obs(2, "day-3", "2026-10-07T10:00:00Z"),
            ],
            ..ReconcileInput::default()
        });
        let sources = [QuerySource { agent: Agent::Codex, ingested: &ingested }];
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected = BTreeSet::new();

        let last_two = daily_with_last(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
            &tz,
            Some(LastDays::Count(NonZeroUsize::new(2).unwrap())),
        )
        .expect("daily --last 2");
        let dates: Vec<_> = last_two.rows.iter().filter_map(|row| row.date.as_deref()).collect();
        assert_eq!(dates, ["2026-10-03", "2026-10-07"]);
        assert_eq!(last_two.rows.iter().map(|row| row.requests.owned).sum::<u64>(), 2);

        let all_days = daily_with_last(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
            &tz,
            Some(LastDays::All),
        )
        .expect("daily --last all");
        assert_eq!(all_days.rows.len(), 3);

        // Undated row consistency between `daily_with_last` and `report_with_options`:
        // when dated_count == limit both keep undated; when dated_count > limit both drop it.
        let mut undated = observation(3, "undated", true);
        undated.timestamp = None;
        let with_undated = reconciled(ReconcileInput {
            requests: vec![
                make_obs(0, "day-1", "2026-10-01T10:00:00Z"),
                make_obs(1, "day-2", "2026-10-03T10:00:00Z"),
                undated,
            ],
            ..ReconcileInput::default()
        });
        let undated_sources = [QuerySource { agent: Agent::Codex, ingested: &with_undated }];
        let daily_keep = daily_with_last(
            &undated_sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
            &tz,
            Some(LastDays::Count(NonZeroUsize::new(2).unwrap())),
        )
        .unwrap();
        let report_keep = report_with_options(
            &undated_sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &tz,
            &ReportOptions {
                groups: BTreeSet::new(),
                views: BTreeSet::from([ReportView::Daily]),
                last_days: Some(LastDays::Count(NonZeroUsize::new(2).unwrap())),
            },
        )
        .unwrap();
        assert_eq!(daily_keep.rows, report_keep.daily.as_ref().unwrap().rows);
        assert_eq!(daily_keep.rows.len(), 3);

        let daily_drop = daily_with_last(
            &undated_sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
            &tz,
            Some(LastDays::Count(NonZeroUsize::new(1).unwrap())),
        )
        .unwrap();
        let report_drop = report_with_options(
            &undated_sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &tz,
            &ReportOptions {
                groups: BTreeSet::new(),
                views: BTreeSet::from([ReportView::Daily]),
                last_days: Some(LastDays::Count(NonZeroUsize::new(1).unwrap())),
            },
        )
        .unwrap();
        assert_eq!(daily_drop.rows, report_drop.daily.as_ref().unwrap().rows);
        assert_eq!(daily_drop.rows.len(), 1);
        assert_eq!(daily_drop.rows[0].date.as_deref(), Some("2026-10-03"));

        // Post-midnight DST fall-back (matching historical `America/St_Johns` on 2010-11-07,
        // rolling back 00:01 -> 23:01 on 2010-11-06 via a portable POSIX TZ rule so the test
        // also runs on Windows without an OS IANA tzdb): `--last 1` must never leak 2010-11-06.
        let st_johns = ResolvedTimeZone::from_posix("NST3:30NDT,M3.2.0/0:01,M11.1.0/0:01");
        let dst_ingested = reconciled(ReconcileInput {
            requests: vec![
                // 2010-11-07T03:00:00Z is 2010-11-06 23:30:00-03:30 (NST after fall-back).
                make_obs(10, "dst-prev", "2010-11-07T03:00:00Z"),
                // 2010-11-07T04:00:00Z is 2010-11-07 00:30:00-03:30 (NST).
                make_obs(11, "dst-curr", "2010-11-07T04:00:00Z"),
            ],
            ..ReconcileInput::default()
        });
        let dst_sources = [QuerySource { agent: Agent::Codex, ingested: &dst_ingested }];
        let dst_last1 = daily_with_last(
            &dst_sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("daily", "all", Scope::SelfOnly, &st_johns),
            &st_johns,
            Some(LastDays::Count(NonZeroUsize::new(1).unwrap())),
        )
        .unwrap();
        assert_eq!(dst_last1.rows.len(), 1);
        assert_eq!(dst_last1.rows[0].date.as_deref(), Some("2010-11-07"));

        // Multi-agent unindexed selection must not mark inactive agents active via `source_count == 1`.
        let mut inactive = reconciled(ReconcileInput::default());
        inactive.ledger.diagnostics.push(crate::ledger::diagnostics::Diagnostic {
            code: DiagnosticCode::UsageInconsistency,
            occurrences: 1,
            detail: "unrelated agent diagnostic".to_owned(),
            subject: None,
            evidence: Vec::new(),
        });
        let active = reconciled(ReconcileInput {
            requests: vec![make_obs(20, "only-active", "2026-10-05T10:00:00Z")],
            ..ReconcileInput::default()
        });
        let unindexed_thread = crate::ledger::identity::IdentityKey::new(
            crate::ledger::identity::IdPrefix::Thread,
            "coverage-test",
            vec![crate::ledger::identity::KeyComponent::text("missing-thread")],
        )
        .derive_id()
        .unwrap();
        let explicit_selected = BTreeSet::from([unindexed_thread]);
        let two_sources = [
            QuerySource { agent: Agent::Claude, ingested: &inactive },
            QuerySource { agent: Agent::Codex, ingested: &active },
        ];
        let scoped_doc = report_with_options(
            &two_sources,
            &SessionIndex::default(),
            &explicit_selected,
            false,
            QueryMetadata::new("report", "session", Scope::SelfOnly, &tz),
            &tz,
            &ReportOptions {
                groups: BTreeSet::new(),
                views: BTreeSet::from([ReportView::Agents]),
                last_days: None,
            },
        )
        .unwrap();
        assert!(
            scoped_doc.agents.is_empty(),
            "inactive agents must stay excluded when total source_count > 1"
        );
        assert!(scoped_doc.diagnostics.is_empty());
    }

    #[test]
    fn report_period_and_session_metadata_respects_timezone_undated_unowned_and_empty() {
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput};

        let dated = |offset: u64, owner: &str, instant: &str| {
            let mut obs = observation(offset, owner, true);
            obs.timestamp = Some(instant.parse::<jiff::Timestamp>().unwrap().into());
            obs
        };

        // Claude: two owned threads (s1 has two requests on day 15 and UTC day 16 / Pacific day 15;
        // s2 is undated) plus one dated unowned request on day 14 (contributes to dates, not sessions).
        let mut unowned_day14 = dated(3, "unused", "2026-09-14T12:00:00Z");
        unowned_day14.owner = OwnerEvidence::None;
        let claude = reconciled(ReconcileInput {
            requests: vec![
                dated(0, "claude-s1", "2026-09-15T18:00:00Z"),
                // 05:00Z on Sep 16 is still Sep 15 in America/Los_Angeles (PDT, UTC-7).
                dated(1, "claude-s1", "2026-09-16T05:00:00Z"),
                observation(2, "claude-s2-undated", true),
                unowned_day14,
            ],
            ..ReconcileInput::default()
        });
        // Codex: one owned thread with requests on Sep 15 and Sep 18.
        let codex = reconciled(ReconcileInput {
            requests: vec![
                dated(10, "codex-s1", "2026-09-15T20:00:00Z"),
                dated(11, "codex-s1", "2026-09-18T12:00:00Z"),
            ],
            ..ReconcileInput::default()
        });
        let sources = [
            QuerySource { agent: Agent::Claude, ingested: &claude },
            QuerySource { agent: Agent::Codex, ingested: &codex },
        ];
        let selected = BTreeSet::new();
        let full_opts = ReportOptions {
            groups: BTreeSet::new(),
            views: BTreeSet::from([ReportView::Full]),
            last_days: None,
        };

        // In UTC: Claude has dates {14, 15, 16} (3 active days, 2 owned sessions),
        // Codex has dates {15, 18} (2 active days, 1 owned session),
        // Combined has dates {14, 15, 16, 18} (4 active days, 3 owned sessions).
        let utc = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let utc_full = report_with_options(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &utc),
            &utc,
            &full_opts,
        )
        .expect("UTC full report");
        assert_eq!(utc_full.first_date.as_deref(), Some("2026-09-14"));
        assert_eq!(utc_full.last_date.as_deref(), Some("2026-09-18"));
        assert_eq!(utc_full.active_days, 4);
        assert_eq!(utc_full.session_count, 3);

        let claude_utc = utc_full.agents.iter().find(|s| s.agent == "claude").unwrap();
        assert_eq!(claude_utc.first_date.as_deref(), Some("2026-09-14"));
        assert_eq!(claude_utc.last_date.as_deref(), Some("2026-09-16"));
        assert_eq!(claude_utc.active_days, 3);
        assert_eq!(claude_utc.session_count, 2);

        let codex_utc = utc_full.agents.iter().find(|s| s.agent == "codex").unwrap();
        assert_eq!(codex_utc.first_date.as_deref(), Some("2026-09-15"));
        assert_eq!(codex_utc.last_date.as_deref(), Some("2026-09-18"));
        assert_eq!(codex_utc.active_days, 2);
        assert_eq!(codex_utc.session_count, 1);

        // `query::report()` resolves `metadata.timezone` and produces identical summary metadata.
        let utc_default = report(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &utc),
            &BTreeSet::new(),
        )
        .expect("UTC default report");
        assert_eq!(utc_default.first_date, utc_full.first_date);
        assert_eq!(utc_default.last_date, utc_full.last_date);
        assert_eq!(utc_default.active_days, utc_full.active_days);
        assert_eq!(utc_default.session_count, utc_full.session_count);

        // In Pacific (PDT): 2026-09-16T05:00:00Z moves to 2026-09-15, so Claude drops from
        // 3 active days to 2 ({14, 15}) and combined drops from 4 active days to 3 ({14, 15, 18}).
        let pac = pacific();
        let pac_full = report_with_options(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &pac),
            &pac,
            &full_opts,
        )
        .expect("Pacific full report");
        assert_eq!(pac_full.first_date.as_deref(), Some("2026-09-14"));
        assert_eq!(pac_full.last_date.as_deref(), Some("2026-09-18"));
        assert_eq!(pac_full.active_days, 3);
        assert_eq!(pac_full.session_count, 3);
        let claude_pac = pac_full.agents.iter().find(|s| s.agent == "claude").unwrap();
        assert_eq!(claude_pac.first_date.as_deref(), Some("2026-09-14"));
        assert_eq!(claude_pac.last_date.as_deref(), Some("2026-09-15"));
        assert_eq!(claude_pac.active_days, 2);
        assert_eq!(claude_pac.session_count, 2);

        // Undated-only report omits `first_date`/`last_date`, has `active_days == 0`,
        // and still counts its owned session.
        let undated_only = reconciled(ReconcileInput {
            requests: vec![observation(0, "undated-thread", true)],
            ..ReconcileInput::default()
        });
        let undated_doc = report_with_options(
            &[QuerySource { agent: Agent::Claude, ingested: &undated_only }],
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &utc),
            &utc,
            &ReportOptions::default(),
        )
        .expect("undated report");
        assert_eq!(undated_doc.first_date, None);
        assert_eq!(undated_doc.last_date, None);
        assert_eq!(undated_doc.active_days, 0);
        assert_eq!(undated_doc.session_count, 1);
        let undated_json = serde_json::to_value(&undated_doc).unwrap();
        assert!(undated_json.get("first_date").is_none());
        assert!(undated_json.get("last_date").is_none());
        assert_eq!(undated_json["active_days"], 0);
        assert_eq!(undated_json["session_count"], 1);

        // Empty report omits `first_date`/`last_date` and sets both counts to 0.
        let empty = reconciled(ReconcileInput::default());
        let empty_doc = report_with_options(
            &[QuerySource { agent: Agent::Claude, ingested: &empty }],
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &utc),
            &utc,
            &ReportOptions::default(),
        )
        .expect("empty report");
        assert_eq!(empty_doc.first_date, None);
        assert_eq!(empty_doc.last_date, None);
        assert_eq!(empty_doc.active_days, 0);
        assert_eq!(empty_doc.session_count, 0);
    }

    #[test]
    fn session_rows_compute_primary_model_and_per_session_cache_matching_top_level() {
        use crate::ledger::entities::{ModelBasis, ModelName, ModelUsage};
        use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
        use crate::ledger::names::Name;
        use crate::ledger::reconcile::{OwnerEvidence, ReconcileInput};
        use crate::ledger::tokens::TokenMeasures;

        let thread_id = |name: &str| {
            IdentityKey::new(IdPrefix::Thread, "coverage-test", vec![KeyComponent::text(name)])
                .derive_id()
                .unwrap()
        };
        let model = |name: &str| ModelName { name: Name::new(name), basis: ModelBasis::Served };
        let make_req = |offset: u64,
                        owner: Option<&str>,
                        req_model: Option<&str>,
                        measures: Option<TokenMeasures>| {
            let mut obs = observation(offset, owner.unwrap_or("unused"), false);
            if owner.is_none() {
                obs.owner = OwnerEvidence::None;
            }
            obs.model = req_model.map(model);
            obs.usage = measures.map(Into::into);
            obs
        };

        // 1. Single model with known cache read + write.
        let s_single = make_req(
            0,
            Some("s-single"),
            Some("claude-sonnet-4-5"),
            Some(TokenMeasures {
                uncached_input: Some(100),
                cache_read: Some(400),
                cache_write_5m: Some(50),
                cache_write_1h: Some(0),
                output: Some(50),
                ..TokenMeasures::default()
            }),
        );

        // 2. Multi-model: fewer requests but more total tokens wins.
        let s_tokens_a1 = make_req(
            1,
            Some("s-tokens"),
            Some("small-model"),
            Some(TokenMeasures {
                uncached_input: Some(10),
                output: Some(10),
                ..Default::default()
            }),
        );
        let s_tokens_a2 = make_req(
            2,
            Some("s-tokens"),
            Some("small-model"),
            Some(TokenMeasures {
                uncached_input: Some(10),
                output: Some(10),
                ..Default::default()
            }),
        );
        let s_tokens_b = make_req(
            3,
            Some("s-tokens"),
            Some("big-model"),
            Some(TokenMeasures {
                uncached_input: Some(90),
                output: Some(10),
                ..Default::default()
            }),
        );

        // 3. Tie on total tokens (100 each): higher request count (2 vs 1) wins.
        let s_tie_reqs_1 = make_req(
            4,
            Some("s-tie-reqs"),
            Some("z-more-reqs"),
            Some(TokenMeasures {
                uncached_input: Some(40),
                output: Some(10),
                ..Default::default()
            }),
        );
        let s_tie_reqs_2 = make_req(
            5,
            Some("s-tie-reqs"),
            Some("z-more-reqs"),
            Some(TokenMeasures {
                uncached_input: Some(40),
                output: Some(10),
                ..Default::default()
            }),
        );
        let s_tie_reqs_other = make_req(
            6,
            Some("s-tie-reqs"),
            Some("a-one-req"),
            Some(TokenMeasures {
                uncached_input: Some(90),
                output: Some(10),
                ..Default::default()
            }),
        );

        // 4. Tie on total tokens (100) AND request count (1): lexicographically smallest wins.
        let s_tie_name_z = make_req(
            7,
            Some("s-tie-name"),
            Some("zeta-model"),
            Some(TokenMeasures {
                uncached_input: Some(80),
                output: Some(20),
                ..Default::default()
            }),
        );
        let s_tie_name_a = make_req(
            8,
            Some("s-tie-name"),
            Some("alpha-model"),
            Some(TokenMeasures {
                uncached_input: Some(80),
                output: Some(20),
                ..Default::default()
            }),
        );

        // 5. Multi-component `model_usage` request (unnamed component ignored, advisor wins by tokens).
        let mut s_multi_comp = make_req(
            9,
            Some("s-multi-comp"),
            Some("main-model"),
            Some(TokenMeasures {
                uncached_input: Some(200),
                cache_read: Some(0),
                output: Some(800),
                ..Default::default()
            }),
        );
        s_multi_comp.model_usage = vec![
            ModelUsage {
                model: None,
                usage: TokenMeasures { uncached_input: Some(9_999), ..TokenMeasures::default() }
                    .into(),
                source: "unnamed",
            },
            ModelUsage {
                model: Some(model("main-model")),
                usage: TokenMeasures {
                    uncached_input: Some(100),
                    output: Some(100),
                    ..TokenMeasures::default()
                }
                .into(),
                source: "main",
            },
            ModelUsage {
                model: Some(model("advisor-model")),
                usage: TokenMeasures {
                    uncached_input: Some(100),
                    output: Some(700),
                    ..TokenMeasures::default()
                }
                .into(),
                source: "advisor",
            },
        ]
        .into();

        // 6. Session with no recorded model and mixed cache invariants:
        //    - missing usage (unknown cache)
        //    - cache_read = Some(500) with uncached_input = None (known cache, excluded from token share)
        //    - incomplete split cache write (known cache + cache_write, excluded from token share)
        let s_nomodel_missing = make_req(10, Some("s-nomodel"), None, None);
        let s_nomodel_no_uncached = make_req(
            11,
            Some("s-nomodel"),
            None,
            Some(TokenMeasures {
                uncached_input: None,
                cache_read: Some(500),
                output: Some(20),
                ..TokenMeasures::default()
            }),
        );
        let s_nomodel_partial_write = make_req(
            12,
            Some("s-nomodel"),
            None,
            Some(TokenMeasures {
                uncached_input: Some(100),
                cache_read: Some(200),
                cache_write_5m: Some(30),
                cache_write_1h: None,
                output: Some(10),
                ..TokenMeasures::default()
            }),
        );

        // 7. Unowned request with known cache.
        let unowned_req = make_req(
            13,
            None,
            Some("unowned-model"),
            Some(TokenMeasures {
                uncached_input: Some(50),
                cache_read: Some(150),
                output: Some(25),
                ..TokenMeasures::default()
            }),
        );

        let ingested = reconciled(ReconcileInput {
            requests: vec![
                s_single,
                s_tokens_a1,
                s_tokens_a2,
                s_tokens_b,
                s_tie_reqs_1,
                s_tie_reqs_2,
                s_tie_reqs_other,
                s_tie_name_z,
                s_tie_name_a,
                s_multi_comp,
                s_nomodel_missing,
                s_nomodel_no_uncached,
                s_nomodel_partial_write,
                unowned_req,
            ],
            ..ReconcileInput::default()
        });
        let sources = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let zero_req_thread = thread_id("s-empty-selected");
        let selected = BTreeSet::from([zero_req_thread.clone()]);

        let sessions_doc = sessions(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .expect("sessions build");
        let report_doc = report_with_options(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &tz,
            &ReportOptions::default(),
        )
        .expect("report builds");

        let find_row = |name: Option<&str>| {
            let expected = name.map(|n| thread_id(n).to_string());
            sessions_doc.rows.iter().find(|row| row.thread == expected).expect("session row exists")
        };

        // Check primary_model outcomes.
        assert_eq!(find_row(Some("s-single")).primary_model.as_deref(), Some("claude-sonnet-4-5"));
        assert_eq!(find_row(Some("s-tokens")).primary_model.as_deref(), Some("big-model"));
        assert_eq!(find_row(Some("s-tie-reqs")).primary_model.as_deref(), Some("z-more-reqs"));
        assert_eq!(find_row(Some("s-tie-name")).primary_model.as_deref(), Some("alpha-model"));
        assert_eq!(find_row(Some("s-multi-comp")).primary_model.as_deref(), Some("advisor-model"));
        assert_eq!(find_row(Some("s-nomodel")).primary_model, None);
        assert_eq!(find_row(Some("s-empty-selected")).primary_model, None);
        assert_eq!(find_row(None).primary_model.as_deref(), Some("unowned-model"));

        // Absent `primary_model` is omitted in JSON.
        let nomodel_json = serde_json::to_value(find_row(Some("s-nomodel"))).unwrap();
        assert!(nomodel_json.get("primary_model").is_none());

        // Check exact per-session CacheSummary invariants.
        let single_cache = find_row(Some("s-single")).cache;
        assert_eq!(single_cache.requests_with_cache_read, 1);
        assert_eq!(single_cache.requests_with_cache_write, 1);
        assert_eq!(single_cache.requests_with_known_cache, 1);
        assert_eq!(single_cache.requests_with_unknown_cache, 0);
        assert_eq!(single_cache.cache_read_tokens, Some(400));
        assert_eq!(single_cache.inclusive_input_tokens, Some(550));

        let nomodel_cache = find_row(Some("s-nomodel")).cache;
        assert_eq!(nomodel_cache.requests_with_unknown_cache, 1);
        assert_eq!(nomodel_cache.requests_with_known_cache, 2);
        assert_eq!(nomodel_cache.requests_with_cache_read, 2);
        assert_eq!(nomodel_cache.requests_with_cache_write, 1);
        assert_eq!(nomodel_cache.cache_read_tokens, None);
        assert_eq!(nomodel_cache.inclusive_input_tokens, None);

        assert_eq!(find_row(Some("s-empty-selected")).cache, crate::query::CacheSummary::default());

        // Summing per-session CacheSummary across all rows reconciles identically with `report.cache`.
        let mut sum_cache = crate::query::CacheSummary::default();
        for row in &sessions_doc.rows {
            sum_cache.requests_with_cache_read += row.cache.requests_with_cache_read;
            sum_cache.requests_with_cache_write += row.cache.requests_with_cache_write;
            sum_cache.requests_with_known_cache += row.cache.requests_with_known_cache;
            sum_cache.requests_with_unknown_cache += row.cache.requests_with_unknown_cache;
            if let Some(v) = row.cache.cache_read_tokens {
                sum_cache.cache_read_tokens = Some(sum_cache.cache_read_tokens.unwrap_or(0) + v);
            }
            if let Some(v) = row.cache.inclusive_input_tokens {
                sum_cache.inclusive_input_tokens =
                    Some(sum_cache.inclusive_input_tokens.unwrap_or(0) + v);
            }
        }
        assert_eq!(sum_cache, report_doc.cache);
    }

    #[test]
    fn diagnostic_summaries_preserve_all_distinct_details_deterministically() {
        use crate::ledger::diagnostics::Diagnostic;
        use crate::ledger::reconcile::ReconcileInput;

        let mut claude_ingested = reconciled(ReconcileInput {
            requests: vec![observation(0, "claude-t", true)],
            ..ReconcileInput::default()
        });
        claude_ingested.ledger.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::SourceIncomplete,
                None,
                Vec::new(),
                "1 Claude subagent metadata sidecar(s) could not be read: /tmp/a.meta.json",
            )
            .with_occurrences(2),
        );

        let mut codex_ingested = reconciled(ReconcileInput {
            requests: vec![observation(10, "codex-t", true)],
            ..ReconcileInput::default()
        });
        codex_ingested.ledger.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::SourceIncomplete,
                None,
                Vec::new(),
                "1 Codex session root(s) are dangling or unmounted symlinks and could not be read: /tmp/archived_sessions",
            )
            .with_occurrences(3),
        );

        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected = BTreeSet::new();
        let forward = [
            QuerySource { agent: Agent::Claude, ingested: &claude_ingested },
            QuerySource { agent: Agent::Codex, ingested: &codex_ingested },
        ];
        let reversed = [
            QuerySource { agent: Agent::Codex, ingested: &codex_ingested },
            QuerySource { agent: Agent::Claude, ingested: &claude_ingested },
        ];

        let doc_forward = report(
            &forward,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &BTreeSet::new(),
        )
        .unwrap();
        let doc_reversed = report(
            &reversed,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &BTreeSet::new(),
        )
        .unwrap();

        assert_eq!(doc_forward.diagnostics.len(), 1);
        assert_eq!(doc_forward.diagnostics, doc_reversed.diagnostics);
        let summary = &doc_forward.diagnostics[0];
        assert_eq!(summary.code, "source-incomplete");
        assert_eq!(summary.count, 5);
        assert_eq!(
            summary.detail,
            "1 Claude subagent metadata sidecar(s) could not be read: /tmp/a.meta.json; \
             1 Codex session root(s) are dangling or unmounted symlinks and could not be read: /tmp/archived_sessions"
        );
    }

    #[test]
    fn diagnostic_summaries_cap_distinct_details_with_deterministic_overflow_suffix() {
        use crate::ledger::diagnostics::Diagnostic;
        use crate::ledger::reconcile::ReconcileInput;

        let mut ingested = reconciled(ReconcileInput {
            requests: vec![observation(0, "t-cap", true)],
            ..ReconcileInput::default()
        });
        // Insert 7 distinct details in non-sorted order plus one duplicate to verify
        // canonical sorting, deduplication, capping at 5, "; and 2 more" suffix, and
        // exact summed `count`.
        for (detail, occurrences) in [
            ("detail-g", 2),
            ("detail-b", 3),
            ("detail-e", 1),
            ("detail-a", 4),
            ("detail-f", 5),
            ("detail-c", 1),
            ("detail-d", 2),
            ("detail-b", 10),
        ] {
            ingested.ledger.diagnostics.push(
                Diagnostic::new(DiagnosticCode::SourceIncomplete, None, Vec::new(), detail)
                    .with_occurrences(occurrences),
            );
        }

        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected = BTreeSet::new();
        let sources = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let doc = report(
            &sources,
            &SessionIndex::default(),
            &selected,
            true,
            QueryMetadata::new("report", "all", Scope::SelfOnly, &tz),
            &BTreeSet::new(),
        )
        .unwrap();

        assert_eq!(doc.diagnostics.len(), 1);
        let summary = &doc.diagnostics[0];
        assert_eq!(summary.code, "source-incomplete");
        assert_eq!(summary.count, 28, "exact total count across all diagnostics must be preserved");
        assert_eq!(summary.detail, "detail-a; detail-b; detail-c; detail-d; detail-e; and 2 more");
    }

    #[test]
    fn time_window_intersect_handles_open_overlapping_and_disjoint_bounds() {
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let open = TimeWindow::default();
        let w1 = TimeWindow::parse(Some("2026-10-01T10:00:00Z"), Some("2026-10-01T14:00:00Z"), &tz)
            .unwrap();
        let w2 = TimeWindow::parse(Some("2026-10-01T12:00:00Z"), Some("2026-10-01T16:00:00Z"), &tz)
            .unwrap();
        let disjoint = TimeWindow::parse(Some("2026-10-01T14:00:00Z"), None, &tz).unwrap();

        assert_eq!(open.intersect(w1), Some(w1));
        assert_eq!(w1.intersect(open), Some(w1));
        assert_eq!(
            w1.intersect(w2),
            Some(
                TimeWindow::parse(Some("2026-10-01T12:00:00Z"), Some("2026-10-01T14:00:00Z"), &tz)
                    .unwrap()
            )
        );
        assert_eq!(w1.intersect(disjoint), None);
    }

    #[test]
    fn normalize_meta_text_collapses_whitespace_and_truncates_unicode_safely() {
        assert_eq!(super::normalize_meta_text("   \n\t  "), None);
        assert_eq!(
            super::normalize_meta_text("  hello \n\t  world  "),
            Some("hello world".to_owned())
        );
        let exact = "é".repeat(super::META_MAX_TEXT_CHARS);
        assert_eq!(super::normalize_meta_text(&exact), Some(exact.clone()));
        let over = format!("{exact}z");
        assert_eq!(super::normalize_meta_text(&over), Some(format!("{exact}...")));
    }

    #[test]
    fn populate_session_meta_reads_gz_zst_and_defensive_sqlite_without_touching_unowned() {
        use std::io::Write as _;

        let sandbox = tempfile::tempdir().expect("tempdir");

        // Claude gzip-compressed transcript with isMeta skip, summary, custom-title, and cwd.
        let claude_dir = sandbox.path().join("claude/projects/-Users-dev-repo");
        std::fs::create_dir_all(&claude_dir).expect("claude dir");
        let gz_path = claude_dir.join("cl-gz.jsonl.gz");
        let mut gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&gz_path).expect("gz file"),
            flate2::Compression::default(),
        );
        writeln!(gz, r#"{{"type":"summary","summary":"Fallback summary"}}"#).unwrap();
        writeln!(
            gz,
            r#"{{"type":"user","isMeta":true,"sessionId":"cl-gz","cwd":"/Users/dev/repo","message":{{"role":"user","content":"hidden meta prompt"}}}}"#
        )
        .unwrap();
        writeln!(
            gz,
            r#"{{"type":"user","sessionId":"cl-gz","cwd":"/Users/dev/repo","message":{{"role":"user","content":[{{"type":"text","text":"First\n  real   prompt"}}]}}}}"#
        )
        .unwrap();
        writeln!(
            gz,
            r#"{{"type":"assistant","uuid":"u1","sessionId":"cl-gz","requestId":"r1","cwd":"/Users/dev/repo","timestamp":"2026-10-05T10:00:00Z","message":{{"id":"m1","model":"claude-opus-5-5","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
        )
        .unwrap();
        writeln!(gz, r#"{{"type":"custom-title","customTitle":"Renamed   Session"}}"#).unwrap();
        gz.finish().unwrap();

        // Codex zstd-compressed rollout with response_item fallback and session_meta cwd.
        let codex_dir = sandbox.path().join("codex/sessions/2026/10/05");
        std::fs::create_dir_all(&codex_dir).expect("codex dir");
        let cx_id = "019f0000-0000-7000-8000-009100000001";
        let zst_path = codex_dir.join(format!("rollout-2026-10-05T10-00-00-{cx_id}.jsonl.zst"));
        let mut zst =
            zstd::stream::write::Encoder::new(std::fs::File::create(&zst_path).unwrap(), 1)
                .unwrap();
        writeln!(
            zst,
            r#"{{"timestamp":"2026-10-05T10:00:00Z","type":"session_meta","payload":{{"id":"{cx_id}","cwd":"/Users/dev/codex-repo"}}}}"#
        )
        .unwrap();
        writeln!(
            zst,
            r#"{{"timestamp":"2026-10-05T10:00:01Z","type":"response_item","payload":{{"type":"message","role":"user","content":[{{"type":"input_text","text":"Codex   fallback prompt"}}]}}}}"#
        )
        .unwrap();
        writeln!(
            zst,
            r#"{{"timestamp":"2026-10-05T10:00:02Z","type":"turn_context","payload":{{"cwd":"/Users/dev/codex-repo","model":"gpt-5.4"}}}}"#
        )
        .unwrap();
        writeln!(
            zst,
            r#"{{"timestamp":"2026-10-05T10:00:03Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}},"last_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}}}}}}}}"#
        )
        .unwrap();
        zst.finish().unwrap();

        // Antigravity transcript + DB with ONLY `summary` and `workspace_uris` (no `title` column!).
        let ag_home = sandbox.path().join("antigravity");
        let ag_id = "22222222-2222-4222-8222-000000000001";
        let ag_logs = ag_home.join("brain").join(ag_id).join(".system_generated/logs");
        std::fs::create_dir_all(&ag_logs).unwrap();
        std::fs::write(
            ag_logs.join("transcript.jsonl"),
            concat!(
                r#"{"type":"USER_INPUT","step_index":0,"created_at":"2026-10-05T10:00:00Z","content":"Investigate\tcache   hit rate"}"#,
                "\n",
                r#"{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-10-05T10:00:05Z","model":"gemini-4-neon-high","input_tokens":30,"cache_read_tokens":0,"output_tokens":5}"#,
                "\n"
            ),
        )
        .unwrap();
        let db = rusqlite::Connection::open(ag_home.join("conversation_summaries.db")).unwrap();
        db.execute(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT,
                summary TEXT
            )",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/my%20repo\"]', '', 'AG Summary Title')",
            [ag_id],
        )
        .unwrap();
        drop(db);

        let claude = claude_project::ingest_root(&sandbox.path().join("claude/projects")).unwrap();
        let codex = codex_rollout::ingest_root(&sandbox.path().join("codex")).unwrap();
        let ag = crate::adapters::antigravity::ingest_root(&ag_home).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &claude).unwrap();
        index.add(Agent::Codex, &codex).unwrap();
        index.add(Agent::Antigravity, &ag).unwrap();

        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected =
            index.select(&SelectionQuery { all: true, ..SelectionQuery::default() }).unwrap();
        let sources = [
            QuerySource { agent: Agent::Claude, ingested: &claude },
            QuerySource { agent: Agent::Codex, ingested: &codex },
            QuerySource { agent: Agent::Antigravity, ingested: &ag },
        ];
        let mut doc = sessions(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .unwrap();
        assert!(doc.rows.iter().all(|row| row.meta.is_none()), "meta must be None by default");

        super::populate_session_meta(&mut doc.rows, &index, &[ag_home]);
        let by_agent =
            |agent: &str| doc.rows.iter().find(|row| row.agent == agent).expect("row for agent");
        let claude_meta = by_agent("claude").meta.as_ref().expect("claude meta");
        assert_eq!(claude_meta.title.as_deref(), Some("Renamed Session"));
        assert_eq!(claude_meta.first_prompt.as_deref(), Some("First real prompt"));
        assert_eq!(claude_meta.cwd.as_deref(), Some("/Users/dev/repo"));

        let codex_meta = by_agent("codex").meta.as_ref().expect("codex meta");
        assert_eq!(codex_meta.title, None);
        assert_eq!(codex_meta.first_prompt.as_deref(), Some("Codex fallback prompt"));
        assert_eq!(codex_meta.cwd.as_deref(), Some("/Users/dev/codex-repo"));

        let ag_meta = by_agent("antigravity").meta.as_ref().expect("ag meta");
        assert_eq!(ag_meta.title.as_deref(), Some("AG Summary Title"));
        assert_eq!(ag_meta.first_prompt.as_deref(), Some("Investigate cache hit rate"));
        assert_eq!(ag_meta.cwd.as_deref(), Some("/Users/dev/my repo"));
    }

    #[test]
    fn per_thread_windows_slice_individual_threads_consistently_across_report_daily_and_sessions() {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let root = sandbox.path().join("projects/-Users-dev-proj");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("coord.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"u1","sessionId":"coord","requestId":"r1","cwd":"/Users/dev/proj","timestamp":"2026-10-01T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":10}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u2","sessionId":"coord","requestId":"r2","cwd":"/Users/dev/proj","timestamp":"2026-10-02T10:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":20}}}"#,
                "\n"
            ),
        )
        .unwrap();
        std::fs::write(
            root.join("worker.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"u3","sessionId":"worker","requestId":"r3","cwd":"/Users/dev/proj","timestamp":"2026-10-01T08:00:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":5}}}"#,
                "\n"
            ),
        )
        .unwrap();

        let ingested = claude_project::ingest_root(&sandbox.path().join("projects")).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &ingested).unwrap();
        let coord = index.resolve(std::ffi::OsStr::new("coord")).unwrap();
        let worker = index.resolve(std::ffi::OsStr::new("worker")).unwrap();
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let sources = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
        let selected = BTreeSet::from([coord.clone(), worker.clone()]);
        let mut per_thread = crate::query::ThreadWindowMap::new();
        per_thread.insert(
            coord.clone(),
            vec![TimeWindow::parse(Some("2026-10-02T00:00:00Z"), None, &tz).unwrap()],
        );
        per_thread.insert(worker.clone(), vec![TimeWindow::default()]);

        let meta = |cmd: &str| {
            QueryMetadata::new(cmd, "session", Scope::SelfOnly, &tz)
                .with_per_thread_windows(per_thread.clone())
        };

        let rep = report_with_options(
            &sources,
            &index,
            &selected,
            false,
            meta("report"),
            &tz,
            &ReportOptions::default(),
        )
        .unwrap();
        // coord keeps only r2 (220); worker keeps r3 (55) -> total 275 across 2 requests.
        assert_eq!(rep.totals.requests.owned, 2);
        assert_eq!(rep.totals.tokens.total, Some(275));

        let day = daily(&sources, &index, &selected, false, meta("daily"), &tz).unwrap();
        assert_eq!(day.rows.len(), 2);
        assert_eq!(day.rows[0].date.as_deref(), Some("2026-10-01"));
        assert_eq!(day.rows[0].tokens.total, Some(55));
        assert_eq!(day.rows[1].date.as_deref(), Some("2026-10-02"));
        assert_eq!(day.rows[1].tokens.total, Some(220));

        let sess = sessions(&sources, &index, &selected, false, meta("sessions"), &tz).unwrap();
        let coord_row =
            sess.rows.iter().find(|r| r.thread.as_deref() == Some(&coord.to_string())).unwrap();
        let worker_row =
            sess.rows.iter().find(|r| r.thread.as_deref() == Some(&worker.to_string())).unwrap();
        assert_eq!(coord_row.tokens.total, Some(220));
        assert_eq!(worker_row.tokens.total, Some(55));
    }

    #[test]
    fn format_source_path_preserves_windows_verbatim_and_unc_prefixes() {
        use std::path::Path;

        assert_eq!(
            super::format_source_path(Path::new("/Users/dev/.claude/projects/repo/s1.jsonl")),
            "/Users/dev/.claude/projects/repo/s1.jsonl"
        );
        assert_eq!(
            super::format_source_path(Path::new(r"C:\Users\dev\.claude\projects\repo\s1.jsonl")),
            "C:/Users/dev/.claude/projects/repo/s1.jsonl"
        );
        assert_eq!(
            super::format_source_path(Path::new(
                r"\\?\C:\Users\dev\.claude\projects\repo\s1.jsonl"
            )),
            "C:/Users/dev/.claude/projects/repo/s1.jsonl"
        );
        assert_eq!(
            super::format_source_path(Path::new(r"\\?\UNC\server\share\logs\s1.jsonl")),
            "//server/share/logs/s1.jsonl"
        );
        assert_eq!(
            super::format_source_path(Path::new(r"\\?\unc\server\share\logs\s1.jsonl")),
            "//server/share/logs/s1.jsonl"
        );
        assert_eq!(
            super::format_source_path(Path::new(r"\\server\share\logs\s1.jsonl")),
            "//server/share/logs/s1.jsonl"
        );
    }

    #[test]
    fn extract_first_workspace_cwd_handles_localhost_query_fragment_and_windows_drive() {
        assert_eq!(
            super::extract_first_workspace_cwd("file://localhost/Users/dev/proj?a=1#top")
                .as_deref(),
            Some("/Users/dev/proj")
        );
        assert_eq!(
            super::extract_first_workspace_cwd("file://LOCALHOST/Users/dev/my%20proj?x=1#section")
                .as_deref(),
            Some("/Users/dev/my proj")
        );
        assert_eq!(
            super::extract_first_workspace_cwd(
                r#"["file://localhost/C:/Users/dev/my%20proj?k=v#frag"]"#
            )
            .as_deref(),
            Some("C:/Users/dev/my proj")
        );
        assert_eq!(
            super::extract_first_workspace_cwd(r#"["file:///C%3A/Users/dev/repo#head"]"#)
                .as_deref(),
            Some("C:/Users/dev/repo")
        );
        assert_eq!(
            super::extract_first_workspace_cwd("file:///Users/dev/my%20repo?foo=bar").as_deref(),
            Some("/Users/dev/my repo")
        );
        assert_eq!(
            super::extract_first_workspace_cwd("file://localhost-other/share/proj").as_deref(),
            Some("localhost-other/share/proj")
        );
    }

    #[test]
    fn populate_session_meta_does_not_escape_antigravity_root_or_follow_escaping_symlink() {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let ag_home = sandbox.path().join("antigravity");
        let brain_root = ag_home.join("brain");
        let conv_id = "33333333-3333-4333-8333-000000000001";
        let logs_dir = brain_root.join(conv_id).join(".system_generated/logs");
        std::fs::create_dir_all(&logs_dir).unwrap();
        std::fs::write(
            logs_dir.join("transcript.jsonl"),
            concat!(
                r#"{"type":"USER_INPUT","step_index":0,"created_at":"2026-10-05T10:00:00Z","content":"Brain-scoped prompt"}"#,
                "\n",
                r#"{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-10-05T10:00:05Z","model":"gemini-4-neon-high","input_tokens":30,"cache_read_tokens":0,"output_tokens":5}"#,
                "\n"
            ),
        )
        .unwrap();

        let parent_db = ag_home.join("conversation_summaries.db");
        let db = rusqlite::Connection::open(&parent_db).unwrap();
        db.execute(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT,
                title TEXT
            )",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/secret\"]', '', 'Parent Secret Title')",
            [conv_id],
        )
        .unwrap();
        drop(db);

        #[cfg(unix)]
        std::os::unix::fs::symlink(&parent_db, brain_root.join("conversation_summaries.db"))
            .unwrap();

        let ag = crate::adapters::antigravity::ingest_root(&brain_root).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Antigravity, &ag).unwrap();
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected =
            index.select(&SelectionQuery { all: true, ..SelectionQuery::default() }).unwrap();
        let sources = [QuerySource { agent: Agent::Antigravity, ingested: &ag }];
        let mut doc = sessions(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .unwrap();

        // Scoped to `brain_root`: must NOT climb to `ag_home/conversation_summaries.db` and
        // must NOT follow the escaping symlink placed inside `brain_root`.
        super::populate_session_meta(&mut doc.rows, &index, std::slice::from_ref(&brain_root));
        let meta = doc.rows[0].meta.as_ref().expect("transcript prompt meta");
        assert_eq!(meta.first_prompt.as_deref(), Some("Brain-scoped prompt"));
        assert_eq!(meta.title, None);
        assert_eq!(meta.cwd, None);

        // When `ag_home` itself is declared as a root, its direct DB is read normally.
        super::populate_session_meta(&mut doc.rows, &index, &[ag_home]);
        let meta = doc.rows[0].meta.as_ref().expect("db + prompt meta");
        assert_eq!(meta.title.as_deref(), Some("Parent Secret Title"));
        assert_eq!(meta.cwd.as_deref(), Some("/Users/dev/secret"));
    }

    #[cfg(unix)]
    #[test]
    fn read_bounded_lines_and_populate_session_meta_refuse_fifo_and_symlink_without_hanging() {
        let sandbox = tempfile::tempdir().expect("tempdir");

        // 1. Direct FIFO and symlink checks on `read_bounded_lines`.
        let fifo = sandbox.path().join("pipe.jsonl");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status().unwrap();
        assert!(made.success(), "mkfifo creates the FIFO");
        assert!(!super::read_bounded_lines(&fifo, super::META_PEEK_BYTES, |_| true));

        let real_file = sandbox.path().join("real.jsonl");
        std::fs::write(&real_file, "{\"type\":\"user\"}\n").unwrap();
        let link = sandbox.path().join("link.jsonl");
        std::os::unix::fs::symlink(&real_file, &link).unwrap();
        assert!(!super::read_bounded_lines(&link, super::META_PEEK_BYTES, |_| true));

        // 2. Replacing an ingested session's source file with a FIFO before `populate_session_meta`
        //    must return immediately without hanging and leave `meta: None`.
        let claude_dir = sandbox.path().join("claude/projects/-Users-dev-repo");
        std::fs::create_dir_all(&claude_dir).unwrap();
        let session_file = claude_dir.join("s1.jsonl");
        std::fs::write(
            &session_file,
            r#"{"type":"assistant","uuid":"u1","sessionId":"s1","requestId":"r1","cwd":"/Users/dev/repo","timestamp":"2026-10-05T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}"#,
        )
        .unwrap();
        let claude = claude_project::ingest_root(&sandbox.path().join("claude/projects")).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &claude).unwrap();
        let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let selected =
            index.select(&SelectionQuery { all: true, ..SelectionQuery::default() }).unwrap();
        let sources = [QuerySource { agent: Agent::Claude, ingested: &claude }];
        let mut doc = sessions(
            &sources,
            &index,
            &selected,
            true,
            QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
            &tz,
        )
        .unwrap();

        std::fs::remove_file(&session_file).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&session_file).status().unwrap();
        assert!(made.success(), "mkfifo replaces source file with a FIFO");

        super::populate_session_meta(&mut doc.rows, &index, &[]);
        assert!(doc.rows[0].meta.is_none());
    }
}
