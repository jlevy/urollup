//! Deterministic, aligned terminal-table rendering for milestone 0.1 reports.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroUsize;

use clap::builder::styling::{AnsiColor, Style as AnsiStyle};

use urollup_core::accounting::money::Decimal;
use urollup_core::query::{
    CacheSummary, CostSummary, CoverageSummary, DailyDocument, GroupRow, PricingSummary,
    ReportDocument, RequestCounts, SessionRow, SessionsDocument, TokenCounts,
};

const STYLE_HEADING: AnsiStyle = AnsiColor::Cyan.on_default().bold();
const STYLE_COMPLETE: AnsiStyle = AnsiColor::Green.on_default().bold();
const STYLE_PARTIAL: AnsiStyle = AnsiColor::Yellow.on_default().bold();
const MAX_LABEL_WIDTH: usize = 40;

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
}

struct Table {
    headers: Vec<&'static str>,
    align: Vec<Align>,
    rows: Vec<Vec<String>>,
    footer: Option<Vec<String>>,
}

impl Table {
    fn new(columns: &[(&'static str, Align)]) -> Self {
        Self {
            headers: columns.iter().map(|(h, _)| *h).collect(),
            align: columns.iter().map(|(_, a)| *a).collect(),
            rows: Vec::new(),
            footer: None,
        }
    }

    fn push(&mut self, row: Vec<String>) {
        debug_assert_eq!(row.len(), self.headers.len());
        self.rows.push(row);
    }

    fn set_footer(&mut self, row: Vec<String>) {
        debug_assert_eq!(row.len(), self.headers.len());
        self.footer = Some(row);
    }

    fn write_to(&self, output: &mut String) {
        let cols = self.headers.len();
        let mut widths: Vec<usize> = self.headers.iter().map(|h| h.chars().count()).collect();
        for row in self.rows.iter().chain(self.footer.iter()) {
            for (index, cell) in row.iter().enumerate().take(cols) {
                widths[index] = widths[index].max(cell.chars().count());
            }
        }
        write_table_row(output, &self.headers, &widths, &self.align);
        write_table_rule(output, &widths);
        for row in &self.rows {
            write_table_row(output, row, &widths, &self.align);
        }
        if let Some(footer) = &self.footer {
            write_table_rule(output, &widths);
            write_table_row(output, footer, &widths, &self.align);
        }
    }
}

fn write_table_row<S: AsRef<str>>(
    output: &mut String,
    cells: &[S],
    widths: &[usize],
    align: &[Align],
) {
    let last = cells.len().saturating_sub(1);
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            output.push_str("  ");
        }
        let text = cell.as_ref();
        let width = widths[index];
        let len = text.chars().count();
        let pad = width.saturating_sub(len);
        match align[index] {
            Align::Left => {
                output.push_str(text);
                // Omit trailing padding on the final column so lines carry no trailing spaces.
                if index < last {
                    for _ in 0..pad {
                        output.push(' ');
                    }
                }
            }
            Align::Right => {
                for _ in 0..pad {
                    output.push(' ');
                }
                output.push_str(text);
            }
        }
    }
    // Trim any trailing spaces when the last column is empty (e.g. blank STATUS cell).
    while output.ends_with(' ') {
        output.pop();
    }
    output.push('\n');
}

fn write_table_rule(output: &mut String, widths: &[usize]) {
    for (index, &width) in widths.iter().enumerate() {
        if index > 0 {
            output.push_str("  ");
        }
        for _ in 0..width {
            output.push('-');
        }
    }
    output.push('\n');
}

/// Truncates a label to at most `max_chars` Unicode scalar values, replacing ASCII
/// control characters (`\n`, `\r`, `\t`, etc.) with spaces so corrupted log values cannot
/// break table row layout. Column widths measure scalar values (`chars().count()`); wide
/// East Asian / emoji terminal display-width alignment is deferred until a width crate is
/// reviewed under `SUPPLY-CHAIN-SECURITY.md`.
fn truncate_label(text: &str, max_chars: usize) -> String {
    let sanitized: String = text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let count = sanitized.chars().count();
    if count <= max_chars || max_chars <= 1 {
        return sanitized;
    }
    let mut out: String = sanitized.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

pub(crate) fn report(document: &ReportDocument, color: bool, top: Option<NonZeroUsize>) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup report", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    let total_requests = request_total(document.totals.requests);
    if total_requests == 0 && document.coverage.complete && document.diagnostics.is_empty() {
        write_empty_hint(&mut output, &document.query);
        let _ = writeln!(output);
    }
    let _ = writeln!(output, "{}", paint("TOTALS", STYLE_HEADING, color));
    let _ = writeln!(output, "Requests  {}", number(total_requests));
    let _ = writeln!(output, "Owned     {}", number(document.totals.requests.owned));
    let _ = writeln!(output, "Ambiguous {}", number(document.totals.requests.ambiguous));
    let _ = writeln!(output, "Unknown   {}", number(document.totals.requests.unknown));
    write_tokens(&mut output, &document.totals.tokens);
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, color);
    let _ = writeln!(output);
    write_cache(&mut output, &document.cache, color);
    let _ = writeln!(output);
    write_coverage(&mut output, &document.coverage, color);
    let _ = writeln!(output);
    let _ = writeln!(
        output,
        "{}",
        paint("REQUEST SIZES (inclusive input tokens)", STYLE_HEADING, color)
    );
    let _ = writeln!(
        output,
        "Count {}  p50 {}  p90 {}  p99 {}  max {}",
        number(document.sizes.count),
        optional_number(document.sizes.p50),
        optional_number(document.sizes.p90),
        optional_number(document.sizes.p99),
        optional_number(document.sizes.max),
    );
    for (group, rows) in &document.breakdowns {
        let _ = writeln!(output);
        let heading = format!("{} BREAKDOWN", group.to_uppercase());
        let _ = writeln!(output, "{}", paint(&heading, STYLE_HEADING, color));
        let mut table = Table::new(&[
            ("VALUE", Align::Left),
            ("REQUESTS", Align::Right),
            ("INPUT", Align::Right),
            ("OUTPUT", Align::Right),
            ("TOTAL", Align::Right),
            ("COST", Align::Right),
        ]);
        let sorted_rows = sort_breakdown_rows(rows);
        let visible_limit = top.map_or(sorted_rows.len(), NonZeroUsize::get);
        let mut sum_requests = 0_u64;
        let mut sum_input = OptionalSum::default();
        let mut sum_output = OptionalSum::default();
        let mut sum_total = OptionalSum::default();
        let mut sum_cost = CostRollup::default();
        let mut other_count = 0_u64;
        let mut other_requests = 0_u64;
        let mut other_input = OptionalSum::default();
        let mut other_output = OptionalSum::default();
        let mut other_total = OptionalSum::default();
        let mut other_cost = CostRollup::default();
        for (index, row) in sorted_rows.into_iter().enumerate() {
            let reqs = request_total(row.requests);
            sum_requests = sum_requests.saturating_add(reqs);
            sum_input.add(inclusive_input_value(&row.tokens));
            sum_output.add(row.tokens.output);
            sum_total.add(row.tokens.total);
            sum_cost.add(&row.cost);
            if index < visible_limit {
                table.push(vec![
                    truncate_label(&row.value, MAX_LABEL_WIDTH),
                    number(reqs),
                    input(&row.tokens),
                    optional_number(row.tokens.output),
                    optional_number(row.tokens.total),
                    format_cost(&row.cost),
                ]);
            } else {
                other_count = other_count.saturating_add(1);
                other_requests = other_requests.saturating_add(reqs);
                other_input.add(inclusive_input_value(&row.tokens));
                other_output.add(row.tokens.output);
                other_total.add(row.tokens.total);
                other_cost.add(&row.cost);
            }
        }
        if other_count > 0 {
            let other_requests_cell =
                if group == "model" && sum_requests != total_requests && other_count > 1 {
                    "-".to_owned()
                } else {
                    number(other_requests)
                };
            table.push(vec![
                format!("other ({} more)", number(other_count)),
                other_requests_cell,
                optional_number(other_input.value),
                optional_number(other_output.value),
                optional_number(other_total.value),
                other_cost.format(),
            ]);
        }
        if !rows.is_empty() {
            let footer_requests = if group == "model" && sum_requests != total_requests {
                "-".to_owned()
            } else {
                number(sum_requests)
            };
            table.set_footer(vec![
                "TOTAL".to_owned(),
                footer_requests,
                optional_number(sum_input.value),
                optional_number(sum_output.value),
                optional_number(sum_total.value),
                sum_cost.format(),
            ]);
        }
        table.write_to(&mut output);
    }
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

pub(crate) fn daily(document: &DailyDocument, color: bool) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup daily", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    let mut table = Table::new(&[
        ("DATE", Align::Left),
        ("REQUESTS", Align::Right),
        ("UNCACHED", Align::Right),
        ("CACHE READ", Align::Right),
        ("CACHE WRITE", Align::Right),
        ("OUTPUT", Align::Right),
        ("TOTAL", Align::Right),
        ("COST", Align::Right),
    ]);
    let mut sum_requests = 0_u64;
    let mut sum_uncached = OptionalSum::default();
    let mut sum_cache_read = OptionalSum::default();
    let mut sum_cache_write = OptionalSum::default();
    let mut sum_output = OptionalSum::default();
    let mut sum_total = OptionalSum::default();
    for row in &document.rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_uncached.add(row.tokens.uncached_input);
        sum_cache_read.add(row.tokens.cache_read);
        sum_cache_write.add(row.tokens.cache_write);
        sum_output.add(row.tokens.output);
        sum_total.add(row.tokens.total);
        table.push(vec![
            row.date.as_deref().unwrap_or("unknown").to_owned(),
            number(reqs),
            optional_number(row.tokens.uncached_input),
            optional_number(row.tokens.cache_read),
            optional_number(row.tokens.cache_write),
            optional_number(row.tokens.output),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
        ]);
    }
    if !document.rows.is_empty() {
        table.set_footer(vec![
            "TOTAL".to_owned(),
            number(sum_requests),
            optional_number(sum_uncached.value),
            optional_number(sum_cache_read.value),
            optional_number(sum_cache_write.value),
            optional_number(sum_output.value),
            optional_number(sum_total.value),
            format_amounts(&document.pricing.known_amounts, !document.pricing.has_unpriced()),
        ]);
    }
    table.write_to(&mut output);
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, color);
    let _ = writeln!(output);
    write_coverage(&mut output, &document.coverage, color);
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

pub(crate) fn sessions(document: &SessionsDocument, color: bool) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup sessions", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    let mut table = Table::new(&[
        ("SESSION", Align::Left),
        ("AGENT", Align::Left),
        ("PROJECT", Align::Left),
        ("FIRST", Align::Left),
        ("LAST", Align::Left),
        ("REQUESTS", Align::Right),
        ("TOKENS", Align::Right),
        ("COST", Align::Right),
        ("STATUS", Align::Left),
    ]);
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut any_partial = false;
    for row in &document.rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        any_partial |= row.partial;
        // An unowned row is not a session, so it has no project to be unknown: `-`, as its
        // JSON row has no `project`. A thread whose project was not recorded is `unknown`.
        let project = match row.thread {
            None => "-",
            Some(_) => row.project.as_deref().unwrap_or("unknown"),
        };
        table.push(vec![
            display_session_id(row),
            row.agent.clone(),
            truncate_label(project, MAX_LABEL_WIDTH),
            row.first_date.as_deref().unwrap_or("-").to_owned(),
            row.last_date.as_deref().unwrap_or("-").to_owned(),
            number(reqs),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
            if row.partial { "partial".to_owned() } else { String::new() },
        ]);
    }
    if !document.rows.is_empty() {
        table.set_footer(vec![
            format!("TOTAL ({})", number(document.rows.len() as u64)),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            number(sum_requests),
            optional_number(sum_tokens.value),
            format_amounts(&document.pricing.known_amounts, !document.pricing.has_unpriced()),
            if any_partial || !document.coverage.complete {
                "partial".to_owned()
            } else {
                String::new()
            },
        ]);
    }
    table.write_to(&mut output);
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, color);
    let _ = writeln!(output);
    write_coverage(&mut output, &document.coverage, color);
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

fn display_session_id(row: &SessionRow) -> String {
    if let Some(native) = row.session.as_deref() {
        return abbreviate_session_id(native);
    }
    if let Some(thread) = row.thread.as_deref() {
        return abbreviate_token(thread);
    }
    "unowned".to_owned()
}

fn abbreviate_session_id(native: &str) -> String {
    if let Some((parent, subagent)) = native.split_once('/') {
        return format!("{}/{}", abbreviate_token(parent), abbreviate_token(subagent));
    }
    abbreviate_token(native)
}

fn abbreviate_token(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() <= 16 {
        return token.to_owned();
    }
    let head: String = chars[..8].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

#[derive(Default)]
struct OptionalSum {
    value: Option<u64>,
}

impl OptionalSum {
    fn add(&mut self, incoming: Option<u64>) {
        if let Some(amount) = incoming {
            self.value = Some(self.value.unwrap_or(0).saturating_add(amount));
        }
    }
}

struct CostRollup {
    amounts: BTreeMap<String, Decimal>,
    complete: bool,
}

impl Default for CostRollup {
    fn default() -> Self {
        Self { amounts: BTreeMap::new(), complete: true }
    }
}

impl CostRollup {
    fn add(&mut self, cost: &CostSummary) {
        self.complete &= cost.complete;
        for (currency, &amount) in &cost.known_amounts {
            let entry = self.amounts.entry(currency.clone()).or_default();
            if let Ok(sum) = entry.checked_add(amount) {
                *entry = sum;
            } else {
                self.complete = false;
            }
        }
    }

    fn format(&self) -> String {
        format_amounts(&self.amounts, self.complete)
    }
}

fn write_query(output: &mut String, query: &urollup_core::query::QueryMetadata) {
    let _ = write!(
        output,
        "Selection {}  Scope {}  Timezone {}",
        query.selection, query.scope, query.timezone
    );
    if !query.agents.is_empty() {
        let _ = write!(output, "  Agents {}", query.agents.join(","));
    }
    if let Some(since) = &query.since {
        let _ = write!(output, "  Since {since}");
    }
    if let Some(until) = &query.until {
        let _ = write!(output, "  Until {until}");
    }
    output.push('\n');
}

fn write_empty_hint(output: &mut String, query: &urollup_core::query::QueryMetadata) {
    if query.since.is_some() || query.until.is_some() || !query.agents.is_empty() {
        let _ =
            writeln!(output, "No matching sessions or requests found for the requested filter.");
    } else if query.selection != "all" {
        let _ = writeln!(output, "No counted requests found in the selected session(s).");
    } else {
        let _ = writeln!(
            output,
            "No Claude Code, Codex, or Antigravity logs found (pass --source <PATH> or check default log directories)."
        );
    }
}

fn write_tokens(output: &mut String, tokens: &TokenCounts) {
    let _ = writeln!(output, "Uncached input {}", optional_number(tokens.uncached_input));
    let _ = writeln!(output, "Cache read     {}", optional_number(tokens.cache_read));
    let _ = writeln!(output, "Cache write    {}", optional_number(tokens.cache_write));
    let _ = writeln!(output, "Output         {}", optional_number(tokens.output));
    let _ = writeln!(output, "Reasoning      {}", optional_number(tokens.reasoning));
    let _ = writeln!(output, "Total tokens   {}", optional_number(tokens.total));
}

fn write_pricing(output: &mut String, pricing: &PricingSummary, color: bool) {
    let _ = writeln!(output, "{}", paint("COST (list-price estimate)", STYLE_HEADING, color));
    let amounts = format_amounts(&pricing.known_amounts, !pricing.has_unpriced());
    let _ = writeln!(output, "Estimate  {amounts}");
    let stale_note = if pricing.stale { "; stale" } else { "" };
    let _ = writeln!(
        output,
        "Table     {} (reviewed {}{})",
        pricing.table, pricing.reviewed, stale_note
    );
    let _ = writeln!(
        output,
        "Coverage  {} priced  {} default-assumed  {} partial  {} unpriced  ({} priced / {} unpriced tokens)",
        number(pricing.priced_requests),
        number(pricing.default_assumed_requests),
        number(pricing.partially_priced_requests),
        number(pricing.unpriced_requests),
        number(pricing.priced_tokens),
        number(pricing.unpriced_tokens),
    );
    if !pricing.unpriced_reasons.is_empty() {
        let reasons: Vec<String> = pricing
            .unpriced_reasons
            .iter()
            .map(|(reason, count)| format!("{reason} x{}", number(*count)))
            .collect();
        let _ = writeln!(output, "Unpriced  {}", reasons.join(", "));
    }
}

fn write_cache(output: &mut String, cache: &CacheSummary, color: bool) {
    let _ = writeln!(output, "{}", paint("CACHE", STYLE_HEADING, color));
    let share = match (cache.cache_read_tokens, cache.inclusive_input_tokens) {
        (Some(read), Some(input)) if input > 0 => {
            let tenths = (u128::from(read) * 2000 + u128::from(input)) / (u128::from(input) * 2);
            format!("{}.{}%", tenths / 10, tenths % 10)
        }
        _ => "-".to_owned(),
    };
    let _ = writeln!(
        output,
        "Requests  {} cache-read  {} cache-write  ({} known / {} unknown cache)  Read share {}",
        number(cache.requests_with_cache_read),
        number(cache.requests_with_cache_write),
        number(cache.requests_with_known_cache),
        number(cache.requests_with_unknown_cache),
        share,
    );
}

fn format_cost(cost: &CostSummary) -> String {
    format_amounts(&cost.known_amounts, cost.complete)
}

fn format_amounts(amounts: &BTreeMap<String, Decimal>, complete: bool) -> String {
    if amounts.is_empty() {
        return "-".to_owned();
    }
    let parts: Vec<String> = amounts
        .iter()
        .map(|(currency, amount)| {
            let formatted = format_decimal_currency(currency, *amount);
            if complete { formatted } else { format!("{formatted}+") }
        })
        .collect();
    parts.join(", ")
}

fn format_decimal_currency(currency: &str, amount: Decimal) -> String {
    let text = amount.to_string();
    let (whole, frac) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let (rounded_whole, rounded_frac) = if whole.len() >= 2 {
        round_half_up(whole, frac, 2)
    } else if frac.len() <= 2 {
        (whole.to_owned(), format!("{frac:0<2}"))
    } else if frac.len() <= 4 {
        (whole.to_owned(), frac.to_owned())
    } else {
        let (w, f) = round_half_up(whole, frac, 4);
        if w.len() >= 2 { round_half_up(&w, &f, 2) } else { (w, f) }
    };
    let display = format!("{}.{rounded_frac}", insert_thousands_commas(&rounded_whole));
    if currency == "USD" { format!("${display}") } else { format!("{currency} {display}") }
}

fn insert_thousands_commas(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        let remaining = digits.len() - index;
        if index > 0 && remaining.is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn round_half_up(whole: &str, frac: &str, places: usize) -> (String, String) {
    let mut digits: Vec<u8> = whole
        .bytes()
        .chain(frac.bytes().take(places))
        .chain(std::iter::repeat_n(b'0', places.saturating_sub(frac.len())))
        .map(|b| b - b'0')
        .collect();
    let round_up = frac.as_bytes().get(places).is_some_and(|&b| b >= b'5');
    if round_up {
        let mut carry = 1_u8;
        for d in digits.iter_mut().rev() {
            let sum = *d + carry;
            if sum >= 10 {
                *d = sum - 10;
            } else {
                *d = sum;
                carry = 0;
                break;
            }
        }
        if carry > 0 {
            digits.insert(0, carry);
        }
    }
    let split = digits.len() - places;
    let out_whole: String = digits[..split].iter().map(|&d| char::from(b'0' + d)).collect();
    let out_frac: String = digits[split..].iter().map(|&d| char::from(b'0' + d)).collect();
    (out_whole, out_frac)
}

fn write_coverage(output: &mut String, coverage: &CoverageSummary, color: bool) {
    let _ = writeln!(output, "{}", paint("COVERAGE", STYLE_HEADING, color));
    let status = if coverage.complete {
        paint("complete", STYLE_COMPLETE, color)
    } else if coverage.partial_reasons.is_empty() {
        paint("partial", STYLE_PARTIAL, color)
    } else {
        format!(
            "{} ({})",
            paint("partial", STYLE_PARTIAL, color),
            coverage.partial_reasons.join(", ")
        )
    };
    let _ = writeln!(
        output,
        "Status {}  Copies excluded {}  Limit observations {}",
        status,
        number(coverage.copies_excluded),
        number(coverage.limit_observations),
    );
    let _ = writeln!(
        output,
        "Unresolved {}  Possible {}  Requests without usage {}",
        number(coverage.unresolved.requests),
        number(coverage.possible.requests),
        number(coverage.requests_without_usage),
    );
    if coverage.unowned_excluded.requests > 0 {
        let _ = writeln!(
            output,
            "Unowned excluded {} requests ({} tokens)",
            number(coverage.unowned_excluded.requests),
            optional_number(coverage.unowned_excluded.tokens.total),
        );
    }
    for gap in &coverage.gaps {
        let mut line = format!("Gap {}: {} gap(s)", gap.reason, number(gap.count));
        if gap.threads > 0 {
            let _ = write!(line, ", {} thread(s)", number(gap.threads));
        }
        if gap.excluded_requests > 0 {
            let _ = write!(line, ", {} excluded request(s)", number(gap.excluded_requests));
        }
        if let Some(tokens) = gap.excluded_tokens.total {
            let _ = write!(line, ", {} excluded tokens", number(tokens));
        }
        let _ = writeln!(output, "{line}");
    }
}

pub(crate) fn report_markdown(document: &ReportDocument, top: Option<NonZeroUsize>) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup report", &document.query);
    let total_requests = request_total(document.totals.requests);
    if total_requests == 0 && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    let _ = writeln!(output, "\n## Totals\n");
    let _ = writeln!(
        output,
        "- **Requests:** {} (owned {}, ambiguous {}, unknown {})",
        number(total_requests),
        number(document.totals.requests.owned),
        number(document.totals.requests.ambiguous),
        number(document.totals.requests.unknown),
    );
    let _ = writeln!(
        output,
        "- **Tokens:** {} total ({} uncached input, {} cache read, {} cache write, {} output, {} reasoning)",
        optional_number(document.totals.tokens.total),
        optional_number(document.totals.tokens.uncached_input),
        optional_number(document.totals.tokens.cache_read),
        optional_number(document.totals.tokens.cache_write),
        optional_number(document.totals.tokens.output),
        optional_number(document.totals.tokens.reasoning),
    );
    write_markdown_pricing(&mut output, &document.pricing);
    write_markdown_cache(&mut output, &document.cache);
    write_markdown_coverage(&mut output, &document.coverage);
    let _ = writeln!(output, "\n## Request Sizes (inclusive input tokens)\n");
    let _ = writeln!(
        output,
        "- **Count:** {} · **p50:** {} · **p90:** {} · **p99:** {} · **max:** {}",
        number(document.sizes.count),
        optional_number(document.sizes.p50),
        optional_number(document.sizes.p90),
        optional_number(document.sizes.p99),
        optional_number(document.sizes.max),
    );
    for (group, rows) in &document.breakdowns {
        let _ = writeln!(output, "\n## {} Breakdown\n", capitalize_group(group));
        let mut md_rows: Vec<Vec<String>> = Vec::new();
        let sorted_rows = sort_breakdown_rows(rows);
        let visible_limit = top.map_or(sorted_rows.len(), NonZeroUsize::get);
        let mut sum_requests = 0_u64;
        let mut sum_input = OptionalSum::default();
        let mut sum_output = OptionalSum::default();
        let mut sum_total = OptionalSum::default();
        let mut sum_cost = CostRollup::default();
        let mut other_count = 0_u64;
        let mut other_requests = 0_u64;
        let mut other_input = OptionalSum::default();
        let mut other_output = OptionalSum::default();
        let mut other_total = OptionalSum::default();
        let mut other_cost = CostRollup::default();
        for (index, row) in sorted_rows.into_iter().enumerate() {
            let reqs = request_total(row.requests);
            sum_requests = sum_requests.saturating_add(reqs);
            sum_input.add(inclusive_input_value(&row.tokens));
            sum_output.add(row.tokens.output);
            sum_total.add(row.tokens.total);
            sum_cost.add(&row.cost);
            if index < visible_limit {
                md_rows.push(vec![
                    escape_md_cell(&truncate_label(&row.value, MAX_LABEL_WIDTH)),
                    number(reqs),
                    input(&row.tokens),
                    optional_number(row.tokens.output),
                    optional_number(row.tokens.total),
                    format_cost(&row.cost),
                ]);
            } else {
                other_count = other_count.saturating_add(1);
                other_requests = other_requests.saturating_add(reqs);
                other_input.add(inclusive_input_value(&row.tokens));
                other_output.add(row.tokens.output);
                other_total.add(row.tokens.total);
                other_cost.add(&row.cost);
            }
        }
        if other_count > 0 {
            let other_requests_cell =
                if group == "model" && sum_requests != total_requests && other_count > 1 {
                    "-".to_owned()
                } else {
                    number(other_requests)
                };
            md_rows.push(vec![
                format!("other ({} more)", number(other_count)),
                other_requests_cell,
                optional_number(other_input.value),
                optional_number(other_output.value),
                optional_number(other_total.value),
                other_cost.format(),
            ]);
        }
        if !rows.is_empty() {
            let footer_requests = if group == "model" && sum_requests != total_requests {
                "-".to_owned()
            } else {
                number(sum_requests)
            };
            md_rows.push(vec![
                "**TOTAL**".to_owned(),
                format!("**{footer_requests}**"),
                format!("**{}**", optional_number(sum_input.value)),
                format!("**{}**", optional_number(sum_output.value)),
                format!("**{}**", optional_number(sum_total.value)),
                format!("**{}**", sum_cost.format()),
            ]);
        }
        write_markdown_table(
            &mut output,
            &[
                ("VALUE", Align::Left),
                ("REQUESTS", Align::Right),
                ("INPUT", Align::Right),
                ("OUTPUT", Align::Right),
                ("TOTAL", Align::Right),
                ("COST", Align::Right),
            ],
            &md_rows,
        );
    }
    write_markdown_diagnostics(&mut output, &document.diagnostics);
    output
}

pub(crate) fn daily_markdown(document: &DailyDocument) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup daily", &document.query);
    let _ = writeln!(output);
    let mut md_rows: Vec<Vec<String>> = Vec::new();
    let mut sum_requests = 0_u64;
    let mut sum_uncached = OptionalSum::default();
    let mut sum_cache_read = OptionalSum::default();
    let mut sum_cache_write = OptionalSum::default();
    let mut sum_output = OptionalSum::default();
    let mut sum_total = OptionalSum::default();
    for row in &document.rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_uncached.add(row.tokens.uncached_input);
        sum_cache_read.add(row.tokens.cache_read);
        sum_cache_write.add(row.tokens.cache_write);
        sum_output.add(row.tokens.output);
        sum_total.add(row.tokens.total);
        md_rows.push(vec![
            escape_md_cell(row.date.as_deref().unwrap_or("unknown")),
            number(reqs),
            optional_number(row.tokens.uncached_input),
            optional_number(row.tokens.cache_read),
            optional_number(row.tokens.cache_write),
            optional_number(row.tokens.output),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
        ]);
    }
    if !document.rows.is_empty() {
        md_rows.push(vec![
            "**TOTAL**".to_owned(),
            format!("**{}**", number(sum_requests)),
            format!("**{}**", optional_number(sum_uncached.value)),
            format!("**{}**", optional_number(sum_cache_read.value)),
            format!("**{}**", optional_number(sum_cache_write.value)),
            format!("**{}**", optional_number(sum_output.value)),
            format!("**{}**", optional_number(sum_total.value)),
            format!(
                "**{}**",
                format_amounts(&document.pricing.known_amounts, !document.pricing.has_unpriced())
            ),
        ]);
    }
    write_markdown_table(
        &mut output,
        &[
            ("DATE", Align::Left),
            ("REQUESTS", Align::Right),
            ("UNCACHED", Align::Right),
            ("CACHE READ", Align::Right),
            ("CACHE WRITE", Align::Right),
            ("OUTPUT", Align::Right),
            ("TOTAL", Align::Right),
            ("COST", Align::Right),
        ],
        &md_rows,
    );
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, &document.pricing);
    write_markdown_coverage(&mut output, &document.coverage);
    write_markdown_diagnostics(&mut output, &document.diagnostics);
    output
}

pub(crate) fn sessions_markdown(document: &SessionsDocument) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup sessions", &document.query);
    let _ = writeln!(output);
    let mut md_rows: Vec<Vec<String>> = Vec::new();
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut any_partial = false;
    for row in &document.rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        any_partial |= row.partial;
        let project = match row.thread {
            None => "-",
            Some(_) => row.project.as_deref().unwrap_or("unknown"),
        };
        md_rows.push(vec![
            escape_md_cell(&display_session_id(row)),
            escape_md_cell(&row.agent),
            escape_md_cell(&truncate_label(project, MAX_LABEL_WIDTH)),
            escape_md_cell(row.first_date.as_deref().unwrap_or("-")),
            escape_md_cell(row.last_date.as_deref().unwrap_or("-")),
            number(reqs),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
            if row.partial { "partial".to_owned() } else { String::new() },
        ]);
    }
    if !document.rows.is_empty() {
        md_rows.push(vec![
            format!("**TOTAL ({})**", number(document.rows.len() as u64)),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            format!("**{}**", number(sum_requests)),
            format!("**{}**", optional_number(sum_tokens.value)),
            format!(
                "**{}**",
                format_amounts(&document.pricing.known_amounts, !document.pricing.has_unpriced())
            ),
            if any_partial || !document.coverage.complete {
                "**partial**".to_owned()
            } else {
                String::new()
            },
        ]);
    }
    write_markdown_table(
        &mut output,
        &[
            ("SESSION", Align::Left),
            ("AGENT", Align::Left),
            ("PROJECT", Align::Left),
            ("FIRST", Align::Left),
            ("LAST", Align::Left),
            ("REQUESTS", Align::Right),
            ("TOKENS", Align::Right),
            ("COST", Align::Right),
            ("STATUS", Align::Left),
        ],
        &md_rows,
    );
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, &document.pricing);
    write_markdown_coverage(&mut output, &document.coverage);
    write_markdown_diagnostics(&mut output, &document.diagnostics);
    output
}

pub(crate) fn report_jsonl(document: &ReportDocument) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    push_jsonl_line(
        &mut out,
        &serde_json::json!({
            "record": "summary",
            "schema_version": document.schema_version,
            "query": &document.query,
            "totals": &document.totals,
            "pricing": &document.pricing,
            "cache": &document.cache,
            "coverage": &document.coverage,
            "sizes": &document.sizes,
        }),
    )?;
    for rows in document.breakdowns.values() {
        for row in rows {
            push_jsonl_record(&mut out, "breakdown", serde_json::to_value(row)?)?;
        }
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?)?;
    }
    Ok(out)
}

pub(crate) fn daily_jsonl(document: &DailyDocument) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    push_jsonl_line(
        &mut out,
        &serde_json::json!({
            "record": "summary",
            "schema_version": document.schema_version,
            "query": &document.query,
            "pricing": &document.pricing,
            "coverage": &document.coverage,
        }),
    )?;
    for row in &document.rows {
        push_jsonl_record(&mut out, "daily", serde_json::to_value(row)?)?;
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?)?;
    }
    Ok(out)
}

pub(crate) fn sessions_jsonl(document: &SessionsDocument) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    push_jsonl_line(
        &mut out,
        &serde_json::json!({
            "record": "summary",
            "schema_version": document.schema_version,
            "query": &document.query,
            "pricing": &document.pricing,
            "coverage": &document.coverage,
        }),
    )?;
    for row in &document.rows {
        push_jsonl_record(&mut out, "session", serde_json::to_value(row)?)?;
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?)?;
    }
    Ok(out)
}

fn push_jsonl_record(
    out: &mut String,
    kind: &str,
    mut value: serde_json::Value,
) -> Result<(), serde_json::Error> {
    if let Some(map) = value.as_object_mut() {
        map.insert("record".to_owned(), serde_json::Value::String(kind.to_owned()));
    }
    push_jsonl_line(out, &value)
}

fn push_jsonl_line(out: &mut String, value: &serde_json::Value) -> Result<(), serde_json::Error> {
    out.push_str(&serde_json::to_string(value)?);
    out.push('\n');
    Ok(())
}

fn sort_breakdown_rows(rows: &[GroupRow]) -> Vec<&GroupRow> {
    let mut sorted_rows: Vec<_> = rows.iter().collect();
    sorted_rows.sort_by(|left, right| {
        Reverse(left.tokens.total.unwrap_or(0))
            .cmp(&Reverse(right.tokens.total.unwrap_or(0)))
            .then_with(|| {
                Reverse(request_total(left.requests)).cmp(&Reverse(request_total(right.requests)))
            })
            .then_with(|| left.value.cmp(&right.value))
    });
    sorted_rows
}

fn capitalize_group(group: &str) -> String {
    let mut chars = group.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

fn escape_md_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

fn write_markdown_query_header(
    output: &mut String,
    title: &str,
    query: &urollup_core::query::QueryMetadata,
) {
    let _ = writeln!(output, "{title}\n");
    let _ = write!(
        output,
        "- **Selection:** `{}` · **Scope:** `{}` · **Timezone:** `{}`",
        query.selection, query.scope, query.timezone
    );
    if !query.agents.is_empty() {
        let _ = write!(output, " · **Agents:** `{}`", query.agents.join(","));
    }
    if let Some(since) = &query.since {
        let _ = write!(output, " · **Since:** `{since}`");
    }
    if let Some(until) = &query.until {
        let _ = write!(output, " · **Until:** `{until}`");
    }
    output.push('\n');
}

fn write_markdown_table(output: &mut String, columns: &[(&str, Align)], rows: &[Vec<String>]) {
    let _ = write!(output, "|");
    for (header, _) in columns {
        let _ = write!(output, " {header} |");
    }
    output.push('\n');
    let _ = write!(output, "|");
    for (_, align) in columns {
        let sep = match align {
            Align::Left => " --- |",
            Align::Right => " ---: |",
        };
        output.push_str(sep);
    }
    output.push('\n');
    for row in rows {
        output.push('|');
        for cell in row {
            if cell.is_empty() {
                output.push_str("  |");
            } else {
                let _ = write!(output, " {cell} |");
            }
        }
        output.push('\n');
    }
}

fn write_markdown_pricing(output: &mut String, pricing: &PricingSummary) {
    let _ = writeln!(output, "\n## Cost (list-price estimate)\n");
    let amounts = format_amounts(&pricing.known_amounts, !pricing.has_unpriced());
    let stale_note = if pricing.stale { "; stale" } else { "" };
    let _ = writeln!(
        output,
        "- **Estimate:** {amounts} (table `{}` reviewed `{}`{})",
        pricing.table, pricing.reviewed, stale_note
    );
    let _ = writeln!(
        output,
        "- **Coverage:** {} priced · {} default-assumed · {} partial · {} unpriced ({} priced / {} unpriced tokens)",
        number(pricing.priced_requests),
        number(pricing.default_assumed_requests),
        number(pricing.partially_priced_requests),
        number(pricing.unpriced_requests),
        number(pricing.priced_tokens),
        number(pricing.unpriced_tokens),
    );
    if !pricing.unpriced_reasons.is_empty() {
        let reasons: Vec<String> = pricing
            .unpriced_reasons
            .iter()
            .map(|(reason, count)| format!("`{reason}` ×{}", number(*count)))
            .collect();
        let _ = writeln!(output, "- **Unpriced:** {}", reasons.join(", "));
    }
}

fn write_markdown_cache(output: &mut String, cache: &CacheSummary) {
    let _ = writeln!(output, "\n## Cache\n");
    let share = match (cache.cache_read_tokens, cache.inclusive_input_tokens) {
        (Some(read), Some(input)) if input > 0 => {
            let tenths = (u128::from(read) * 2000 + u128::from(input)) / (u128::from(input) * 2);
            format!("{}.{}%", tenths / 10, tenths % 10)
        }
        _ => "-".to_owned(),
    };
    let _ = writeln!(
        output,
        "- **Requests:** {} cache-read · {} cache-write ({} known / {} unknown cache) · **Read share:** {share}",
        number(cache.requests_with_cache_read),
        number(cache.requests_with_cache_write),
        number(cache.requests_with_known_cache),
        number(cache.requests_with_unknown_cache),
    );
}

fn write_markdown_coverage(output: &mut String, coverage: &CoverageSummary) {
    let _ = writeln!(output, "\n## Coverage\n");
    let status = if coverage.complete {
        "complete".to_owned()
    } else if coverage.partial_reasons.is_empty() {
        "partial".to_owned()
    } else {
        format!("partial ({})", coverage.partial_reasons.join(", "))
    };
    let _ = writeln!(
        output,
        "- **Status:** {status} · **Copies excluded:** {} · **Limit observations:** {}",
        number(coverage.copies_excluded),
        number(coverage.limit_observations),
    );
    let _ = writeln!(
        output,
        "- **Unresolved:** {} · **Possible:** {} · **Requests without usage:** {}",
        number(coverage.unresolved.requests),
        number(coverage.possible.requests),
        number(coverage.requests_without_usage),
    );
    if coverage.unowned_excluded.requests > 0 {
        let _ = writeln!(
            output,
            "- **Unowned excluded:** {} requests ({} tokens)",
            number(coverage.unowned_excluded.requests),
            optional_number(coverage.unowned_excluded.tokens.total),
        );
    }
    for gap in &coverage.gaps {
        let mut line = format!("- **Gap `{}`:** {} gap(s)", gap.reason, number(gap.count));
        if gap.threads > 0 {
            let _ = write!(line, ", {} thread(s)", number(gap.threads));
        }
        if gap.excluded_requests > 0 {
            let _ = write!(line, ", {} excluded request(s)", number(gap.excluded_requests));
        }
        if let Some(tokens) = gap.excluded_tokens.total {
            let _ = write!(line, ", {} excluded tokens", number(tokens));
        }
        let _ = writeln!(output, "{line}");
    }
}

fn write_markdown_diagnostics(
    output: &mut String,
    diagnostics: &[urollup_core::query::DiagnosticSummary],
) {
    if diagnostics.is_empty() {
        return;
    }
    let _ = writeln!(output, "\n## Diagnostics\n");
    for diagnostic in diagnostics {
        let _ = writeln!(
            output,
            "- `{}` ×{}: {}",
            diagnostic.code,
            number(diagnostic.count),
            escape_md_cell(&diagnostic.detail),
        );
    }
}

fn write_diagnostics(
    output: &mut String,
    diagnostics: &[urollup_core::query::DiagnosticSummary],
    color: bool,
) {
    if diagnostics.is_empty() {
        return;
    }
    let _ = writeln!(output);
    let _ = writeln!(output, "{}", paint("DIAGNOSTICS", STYLE_HEADING, color));
    for diagnostic in diagnostics {
        let _ =
            writeln!(output, "{} x{}: {}", diagnostic.code, diagnostic.count, diagnostic.detail);
    }
}

fn request_total(counts: RequestCounts) -> u64 {
    counts.owned.saturating_add(counts.ambiguous).saturating_add(counts.unknown)
}

fn inclusive_input_value(tokens: &TokenCounts) -> Option<u64> {
    let values = [
        tokens.uncached_input,
        tokens.cache_read,
        tokens.cache_write_5m,
        tokens.cache_write_1h,
        tokens.cache_write_unspecified,
    ];
    values
        .iter()
        .any(Option::is_some)
        .then(|| values.into_iter().flatten().fold(0_u64, u64::saturating_add))
}

fn input(tokens: &TokenCounts) -> String {
    optional_number(inclusive_input_value(tokens))
}

fn optional_number(value: Option<u64>) -> String {
    value.map_or_else(|| "-".to_owned(), number)
}

fn number(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    let first = digits.len() % 3;
    for (index, byte) in digits.bytes().enumerate() {
        if index > 0 && index % 3 == first {
            output.push(',');
        }
        output.push(char::from(byte));
    }
    output
}

fn paint(text: &str, style: AnsiStyle, color: bool) -> String {
    if color { format!("{style}{text}{style:#}") } else { text.to_owned() }
}

#[cfg(test)]
mod tests {
    use urollup_core::query::{
        CostSummary, CoverageSummary, PricingSummary, QueryMetadata, RequestCounts,
        ResolvedTimeZone, SessionRow, SessionsDocument, TokenCounts,
    };
    use urollup_core::selection::Scope;

    use super::{abbreviate_session_id, number, sessions};

    #[test]
    fn formats_counts_without_locale_state() {
        assert_eq!(number(0), "0");
        assert_eq!(number(999), "999");
        assert_eq!(number(1_000), "1,000");
        assert_eq!(number(12_345_678), "12,345,678");
    }

    #[test]
    fn formats_currency_with_half_up_rounding_and_exact_currencies() {
        use urollup_core::accounting::money::Decimal;
        let dec = |s: &str| s.parse::<Decimal>().unwrap();
        assert_eq!(super::format_decimal_currency("USD", dec("0")), "$0.00");
        assert_eq!(super::format_decimal_currency("USD", dec("1.5")), "$1.50");
        assert_eq!(super::format_decimal_currency("USD", dec("0.0395985")), "$0.0396");
        assert_eq!(super::format_decimal_currency("USD", dec("0.14875")), "$0.1488");
        assert_eq!(super::format_decimal_currency("USD", dec("0.99999")), "$1.0000");
        assert_eq!(super::format_decimal_currency("USD", dec("9.99999")), "$10.00");
        assert_eq!(super::format_decimal_currency("USD", dec("10.005")), "$10.01");
        assert_eq!(super::format_decimal_currency("USD", dec("1600.2421")), "$1,600.24");
        assert_eq!(super::format_decimal_currency("USD", dec("123456.786")), "$123,456.79");
        assert_eq!(super::format_decimal_currency("EUR", dec("0.25")), "EUR 0.25");
        assert_eq!(super::format_decimal_currency("EUR", dec("1234.567")), "EUR 1,234.57");
    }

    #[test]
    fn abbreviates_uuid_and_subagent_session_ids() {
        assert_eq!(abbreviate_session_id("00000000-0000-4000-8000-000200000001"), "00000000…0001");
        assert_eq!(
            abbreviate_session_id("00000000-0000-4000-8000-000200000001/sub-1"),
            "00000000…0001/sub-1"
        );
        assert_eq!(abbreviate_session_id("short-id"), "short-id");
    }

    #[test]
    fn unowned_session_rows_have_no_project_and_render_aligned_table_with_total() {
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let row = |thread: Option<&str>, session: Option<&str>, project: Option<&str>| SessionRow {
            thread: thread.map(str::to_owned),
            session: session.map(str::to_owned),
            agent: "claude".to_owned(),
            project: project.map(str::to_owned),
            requests: RequestCounts { owned: 1, ..RequestCounts::default() },
            tokens: TokenCounts { total: Some(5), ..TokenCounts::default() },
            cost: CostSummary::default(),
            first_date: Some("2026-09-04".to_owned()),
            last_date: Some("2026-09-05".to_owned()),
            undated_requests: 0,
            partial: false,
        };
        let document = SessionsDocument {
            schema_version: 2,
            query: QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            rows: vec![
                row(None, None, None),
                row(Some("thr-v1-unrecorded"), Some("00000000-0000-4000-8000-000200000001"), None),
                row(
                    Some("thr-v1-recorded"),
                    Some("00000000-0000-4000-8000-000200000002"),
                    Some("project"),
                ),
            ],
            diagnostics: Vec::new(),
        };
        let table = sessions(&document, false);
        assert!(table.contains(
            "SESSION        AGENT   PROJECT  FIRST       LAST        REQUESTS  TOKENS  COST  STATUS"
        ));
        assert!(table.contains(
            "unowned        claude  -        2026-09-04  2026-09-05         1       5     -"
        ));
        assert!(table.contains(
            "00000000…0001  claude  unknown  2026-09-04  2026-09-05         1       5     -"
        ));
        assert!(table.contains(
            "00000000…0002  claude  project  2026-09-04  2026-09-05         1       5     -"
        ));
        assert!(table.contains("TOTAL (3)"));

        // `sessions_jsonl` preserves `SessionRow`'s `skip_serializing_if` rules (unowned omits `project`).
        let jsonl = super::sessions_jsonl(&document).expect("sessions jsonl");
        let lines: Vec<serde_json::Value> =
            jsonl.lines().map(|line| serde_json::from_str(line).expect("valid jsonl")).collect();
        assert_eq!(lines[0]["record"], "summary");
        assert_eq!(lines[1]["record"], "session");
        assert!(lines[1].get("project").is_none(), "unowned JSONL row must omit absent project");
        assert_eq!(lines[3]["project"], "project");
    }

    #[test]
    fn empty_hint_distinguishes_selected_session_and_truncation_sanitizes_control_chars() {
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let mut out = String::new();
        super::write_empty_hint(
            &mut out,
            &QueryMetadata::new("report", "session", Scope::Descendants, &timezone),
        );
        assert!(out.contains("No counted requests found in the selected session(s)."));
        assert!(!out.contains("No Claude Code"));

        assert_eq!(super::truncate_label("bad\nname\twith\rctrl", 40), "bad name with ctrl");
    }

    #[test]
    fn report_breakdowns_sort_by_usage_desc_and_rollup_tail_with_top() {
        use std::collections::BTreeMap;
        use std::num::NonZeroUsize;
        use urollup_core::accounting::money::Decimal;
        use urollup_core::query::{
            AggregateTotals, CacheSummary, GroupRow, ReportDocument, SizeSummary,
        };

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let row = |value: &str, reqs: u64, total: u64, cost: &str| GroupRow {
            group: "project".to_owned(),
            value: value.to_owned(),
            requests: RequestCounts { owned: reqs, ..RequestCounts::default() },
            tokens: TokenCounts {
                uncached_input: Some(total),
                output: Some(0),
                total: Some(total),
                ..TokenCounts::default()
            },
            cost: CostSummary {
                known_amounts: BTreeMap::from([(
                    "USD".to_owned(),
                    cost.parse::<Decimal>().unwrap(),
                )]),
                priced_tokens: total,
                unpriced_tokens: 0,
                complete: true,
            },
        };
        let mut breakdowns = BTreeMap::new();
        breakdowns.insert(
            "project".to_owned(),
            vec![
                row("alpha", 1, 100, "0.10"),
                row("beta", 3, 500, "0.50"),
                row("gamma", 2, 250, "0.25"),
                row("delta", 4, 100, "0.15"),
            ],
        );
        let doc = ReportDocument {
            schema_version: 2,
            query: QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            cache: CacheSummary::default(),
            diagnostics: Vec::new(),
            breakdowns,
            sizes: SizeSummary::default(),
            totals: AggregateTotals {
                requests: RequestCounts { owned: 10, ..RequestCounts::default() },
                tokens: TokenCounts { total: Some(950), ..TokenCounts::default() },
                unresolved: urollup_core::query::SideTotals::default(),
                possible: urollup_core::query::SideTotals::default(),
            },
        };

        let full = super::report(&doc, false, None);
        let beta_pos = full.find("beta").unwrap();
        let gamma_pos = full.find("gamma").unwrap();
        let delta_pos = full.find("delta").unwrap();
        let alpha_pos = full.find("alpha").unwrap();
        assert!(beta_pos < gamma_pos && gamma_pos < delta_pos && delta_pos < alpha_pos);

        let top2 = super::report(&doc, false, NonZeroUsize::new(2));
        assert!(top2.contains("beta"));
        assert!(top2.contains("gamma"));
        assert!(!top2.contains("delta"));
        assert!(!top2.contains("alpha"));
        assert!(top2.contains("other (2 more)"));
        assert!(top2.contains("$0.25")); // 0.10 + 0.15 rolled into other
        assert!(top2.contains("$1.00")); // total conserved

        // Multi-model requests where model breakdown rows overlap on shared requests must
        // suppress the summed request count on `other (K more)` just like `TOTAL`.
        let mut model_breakdowns = BTreeMap::new();
        model_breakdowns.insert(
            "model".to_owned(),
            vec![
                row("m-top", 2, 500, "0.50"),
                row("m-a", 1, 200, "0.20"),
                row("m-b", 1, 100, "0.10"),
            ],
        );
        let multi_doc = ReportDocument {
            breakdowns: model_breakdowns,
            totals: AggregateTotals {
                requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                tokens: TokenCounts { total: Some(800), ..TokenCounts::default() },
                unresolved: urollup_core::query::SideTotals::default(),
                possible: urollup_core::query::SideTotals::default(),
            },
            ..doc
        };
        let multi_top1 = super::report(&multi_doc, false, NonZeroUsize::new(1));
        assert!(multi_top1.contains("other (2 more)         -"));

        let md = super::report_markdown(&multi_doc, NonZeroUsize::new(1));
        assert!(md.starts_with("# urollup report\n"));
        assert!(md.contains("| VALUE | REQUESTS | INPUT | OUTPUT | TOTAL | COST |"));
        assert!(md.contains("| other (2 more) | - |"));
        assert!(md.contains("| **TOTAL** | **-** |"));
        assert!(!md.contains('\u{1b}'));

        let jsonl = super::report_jsonl(&multi_doc).expect("jsonl");
        let lines: Vec<serde_json::Value> = jsonl
            .lines()
            .map(|line| serde_json::from_str(line).expect("each jsonl line is valid JSON"))
            .collect();
        assert_eq!(lines[0]["record"], "summary");
        assert_eq!(lines.iter().filter(|line| line["record"] == "breakdown").count(), 3);
    }

    #[test]
    fn markdown_cell_escaping_neutralizes_pipes_html_and_controls() {
        assert_eq!(super::escape_md_cell("a|b\nc\td"), "a\\|b c d");
        assert_eq!(super::escape_md_cell("<synthetic>"), "&lt;synthetic&gt;");
        assert_eq!(super::escape_md_cell("a\\|b"), "a\\\\\\|b");
    }
}
