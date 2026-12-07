//! Deterministic terminal-table rendering for milestone 0.1 reports.

use std::fmt::Write as _;

use clap::builder::styling::{AnsiColor, Style as AnsiStyle};

use urollup_core::accounting::money::Decimal;
use urollup_core::query::{
    CacheSummary, CostSummary, CoverageSummary, DailyDocument, PricingSummary, ReportDocument,
    RequestCounts, SessionsDocument, TokenCounts,
};

const STYLE_HEADING: AnsiStyle = AnsiColor::Cyan.on_default().bold();
const STYLE_COMPLETE: AnsiStyle = AnsiColor::Green.on_default().bold();
const STYLE_PARTIAL: AnsiStyle = AnsiColor::Yellow.on_default().bold();

pub(crate) fn report(document: &ReportDocument, color: bool) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup report", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    let _ = writeln!(output, "{}", paint("TOTALS", STYLE_HEADING, color));
    let _ = writeln!(output, "Requests  {}", number(request_total(document.totals.requests)));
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
        let _ = writeln!(output, "VALUE | REQUESTS | INPUT | OUTPUT | TOTAL | COST");
        for row in rows {
            let _ = writeln!(
                output,
                "{} | {} | {} | {} | {} | {}",
                row.value,
                number(request_total(row.requests)),
                input(&row.tokens),
                optional_number(row.tokens.output),
                optional_number(row.tokens.total),
                format_cost(&row.cost),
            );
        }
    }
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

pub(crate) fn daily(document: &DailyDocument, color: bool) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup daily", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    let _ = writeln!(
        output,
        "DATE | REQUESTS | UNCACHED | CACHE READ | CACHE WRITE | OUTPUT | TOTAL | COST"
    );
    for row in &document.rows {
        let _ = writeln!(
            output,
            "{} | {} | {} | {} | {} | {} | {} | {}",
            row.date.as_deref().unwrap_or("unknown"),
            number(request_total(row.requests)),
            optional_number(row.tokens.uncached_input),
            optional_number(row.tokens.cache_read),
            optional_number(row.tokens.cache_write),
            optional_number(row.tokens.output),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
        );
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
    let _ = writeln!(output, "THREAD | AGENT | PROJECT | REQUESTS | INPUT | OUTPUT | TOTAL | COST");
    for row in &document.rows {
        // An unowned row is not a session, so it has no project to be unknown: `-`, as its
        // JSON row has no `project`. A thread whose project was not recorded is `unknown`.
        let project = match row.thread {
            None => "-",
            Some(_) => row.project.as_deref().unwrap_or("unknown"),
        };
        let _ = writeln!(
            output,
            "{} | {} | {} | {} | {} | {} | {} | {}{}",
            row.thread.as_deref().unwrap_or("unowned"),
            row.agent,
            project,
            number(request_total(row.requests)),
            input(&row.tokens),
            optional_number(row.tokens.output),
            optional_number(row.tokens.total),
            format_cost(&row.cost),
            if row.partial { " (partial)" } else { "" },
        );
    }
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, color);
    let _ = writeln!(output);
    write_coverage(&mut output, &document.coverage, color);
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

fn write_query(output: &mut String, query: &urollup_core::query::QueryMetadata) {
    let _ = writeln!(
        output,
        "Selection {}  Scope {}  Timezone {}",
        query.selection, query.scope, query.timezone
    );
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

fn format_amounts(amounts: &std::collections::BTreeMap<String, Decimal>, complete: bool) -> String {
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
    let display = if let Some((whole, frac)) = text.split_once('.') {
        if frac.len() < 2 {
            format!("{whole}.{frac:0<2}")
        } else if frac.len() <= 4 {
            text
        } else {
            round_half_up_4(whole, frac)
        }
    } else {
        format!("{text}.00")
    };
    if currency == "USD" { format!("${display}") } else { format!("{currency} {display}") }
}

fn round_half_up_4(whole: &str, frac: &str) -> String {
    let mut digits: Vec<u8> = whole.bytes().chain(frac.bytes().take(4)).map(|b| b - b'0').collect();
    let round_up = frac.as_bytes().get(4).is_some_and(|&b| b >= b'5');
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
    let split = digits.len() - 4;
    let mut out = String::with_capacity(digits.len() + 1);
    for (i, d) in digits.into_iter().enumerate() {
        if i == split {
            out.push('.');
        }
        out.push(char::from(b'0' + d));
    }
    out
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

fn input(tokens: &TokenCounts) -> String {
    let values = [
        tokens.uncached_input,
        tokens.cache_read,
        tokens.cache_write_5m,
        tokens.cache_write_1h,
        tokens.cache_write_unspecified,
    ];
    let any = values.iter().any(Option::is_some);
    if !any {
        return "-".to_owned();
    }
    number(values.into_iter().flatten().fold(0_u64, u64::saturating_add))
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

    use super::{number, sessions};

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
        assert_eq!(super::format_decimal_currency("EUR", dec("0.25")), "EUR 0.25");
    }

    #[test]
    fn unowned_session_rows_have_no_project() {
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let row = |thread: Option<&str>, project: Option<&str>| SessionRow {
            thread: thread.map(str::to_owned),
            session: None,
            agent: "claude".to_owned(),
            project: project.map(str::to_owned),
            requests: RequestCounts { owned: 1, ..RequestCounts::default() },
            tokens: TokenCounts { total: Some(5), ..TokenCounts::default() },
            cost: CostSummary::default(),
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
                row(None, None),
                row(Some("thr-v1-unrecorded"), None),
                row(Some("thr-v1-recorded"), Some("project")),
            ],
            diagnostics: Vec::new(),
        };
        let table = sessions(&document, false);
        let lines: Vec<_> = table.lines().filter(|line| line.contains(" | claude | ")).collect();
        assert_eq!(
            lines,
            [
                "unowned | claude | - | 1 | - | - | 5 | -",
                "thr-v1-unrecorded | claude | unknown | 1 | - | - | 5 | -",
                "thr-v1-recorded | claude | project | 1 | - | - | 5 | -",
            ]
        );
    }
}
