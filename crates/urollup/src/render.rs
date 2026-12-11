//! Deterministic, aligned terminal-table rendering for milestone 0.1 reports.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroUsize;

use clap::builder::styling::{AnsiColor, Style as AnsiStyle};

use urollup_core::accounting::money::Decimal;
use urollup_core::query::{
    AgentReportSection, AggregateTotals, CacheSummary, CostSummary, CoverageSummary, DailyDocument,
    DailyRow, DailySection, GroupRow, PricingSummary, ReportDocument, RequestCounts, SessionRow,
    SessionsDocument, SizeSummary, TokenCounts,
};

const STYLE_HEADING: AnsiStyle = AnsiColor::Cyan.on_default().bold();
const STYLE_NAME: AnsiStyle = AnsiColor::BrightCyan.on_default().bold();
const STYLE_BAR: AnsiStyle = AnsiColor::Green.on_default();
const STYLE_COMPLETE: AnsiStyle = AnsiColor::Green.on_default().bold();
const STYLE_PARTIAL: AnsiStyle = AnsiColor::Yellow.on_default().bold();
const STYLE_DETAIL: AnsiStyle = AnsiColor::BrightBlack.on_default();
const STYLE_TOTAL: AnsiStyle = AnsiStyle::new().bold();
const MAX_LABEL_WIDTH: usize = 40;

/// Default share-bar width in cells for `--format text`.
pub(crate) const DEFAULT_TEXT_BAR_SIZE: usize = 10;
/// Maximum share-bar width accepted by `--bar-size` (matches `fdu::MAX_BAR_SIZE`).
pub(crate) const MAX_BAR_SIZE: usize = 4096;

/// Human presentation controls; machine formats ignore `color`, `bar_size`, and `compact`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RenderOptions {
    pub(crate) color: bool,
    pub(crate) bar_size: usize,
    pub(crate) compact: bool,
    pub(crate) no_cost: bool,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
}

enum Cell {
    Plain { text: String, style: Option<AnsiStyle> },
    Bar { filled: usize, width: usize },
}

impl Cell {
    fn plain(text: impl Into<String>) -> Self {
        Self::Plain { text: text.into(), style: None }
    }

    fn styled(text: impl Into<String>, style: AnsiStyle) -> Self {
        Self::Plain { text: text.into(), style: Some(style) }
    }

    fn name(text: impl Into<String>) -> Self {
        let text = text.into();
        let style = if matches!(text.as_str(), "unknown" | "-" | "unowned") {
            STYLE_DETAIL
        } else {
            STYLE_NAME
        };
        Self::Plain { text, style: Some(style) }
    }

    fn metric(text: impl Into<String>) -> Self {
        let text = text.into();
        let style = matches!(text.as_str(), "0" | "-").then_some(STYLE_DETAIL);
        Self::Plain { text, style }
    }

    fn bar(part: Option<u64>, whole: u64, width: usize) -> Self {
        Self::Bar { filled: bar_filled(part, whole, width), width }
    }

    fn share(part: Option<u64>, whole: u64) -> Self {
        let (text, dim) = format_share(part, whole);
        Self::Plain { text, style: dim.then_some(STYLE_DETAIL) }
    }

    fn visible_width(&self) -> usize {
        match self {
            Self::Plain { text, .. } => text.chars().count(),
            Self::Bar { width, .. } => *width,
        }
    }

    fn write_padded(
        &self,
        output: &mut String,
        width: usize,
        align: Align,
        omit_trailing_pad: bool,
        color: bool,
    ) {
        let len = self.visible_width();
        let pad = width.saturating_sub(len);
        match self {
            Self::Plain { text, style } => {
                let mut padded = String::with_capacity(text.len() + pad);
                match align {
                    Align::Left => {
                        padded.push_str(text);
                        if !omit_trailing_pad {
                            for _ in 0..pad {
                                padded.push(' ');
                            }
                        }
                    }
                    Align::Right => {
                        for _ in 0..pad {
                            padded.push(' ');
                        }
                        padded.push_str(text);
                    }
                }
                if let Some(style) = style {
                    output.push_str(&paint(&padded, *style, color));
                } else {
                    output.push_str(&padded);
                }
            }
            Self::Bar { filled, width: bar_width } => {
                let empty = bar_width.saturating_sub(*filled);
                if align_is_right(align) {
                    for _ in 0..pad {
                        output.push(' ');
                    }
                }
                if color {
                    if *filled > 0 {
                        output.push_str(&paint(&"█".repeat(*filled), STYLE_BAR, true));
                    }
                    if empty > 0 {
                        output.push_str(&paint(&"░".repeat(empty), STYLE_BAR.dimmed(), true));
                    }
                } else {
                    for _ in 0..*filled {
                        output.push('█');
                    }
                    for _ in 0..empty {
                        output.push('░');
                    }
                }
                if !align_is_right(align) && !omit_trailing_pad {
                    for _ in 0..pad {
                        output.push(' ');
                    }
                }
            }
        }
    }
}

const fn align_is_right(align: Align) -> bool {
    matches!(align, Align::Right)
}

fn bar_filled(part: Option<u64>, whole: u64, width: usize) -> usize {
    let Some(part) = part else {
        return 0;
    };
    if whole == 0 || part == 0 || width == 0 {
        return 0;
    }
    if part >= whole {
        return width;
    }
    let scaled = u128::from(part).saturating_mul(width as u128).saturating_mul(2);
    let numerator = scaled.saturating_add(u128::from(whole));
    let denominator = u128::from(whole) * 2;
    let rounded = numerator / denominator;
    usize::try_from(rounded).unwrap_or(width).min(width)
}

fn format_share(part: Option<u64>, whole: u64) -> (String, bool) {
    let Some(part) = part else {
        return ("-".to_owned(), true);
    };
    if whole == 0 {
        return ("-".to_owned(), true);
    }
    if part == 0 {
        return ("0.0%".to_owned(), true);
    }
    if u128::from(part) * 1000 < u128::from(whole) {
        return ("<0.1%".to_owned(), true);
    }
    if part >= whole {
        return ("100.0%".to_owned(), false);
    }
    let tenths = (u128::from(part) * 2000 + u128::from(whole)) / (u128::from(whole) * 2);
    let dim = tenths < 10;
    (format!("{}.{}%", tenths / 10, tenths % 10), dim)
}

struct Table {
    headers: Vec<&'static str>,
    align: Vec<Align>,
    rows: Vec<Vec<Cell>>,
    footer: Option<Vec<Cell>>,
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

    fn push(&mut self, row: Vec<Cell>) {
        debug_assert_eq!(row.len(), self.headers.len());
        self.rows.push(row);
    }

    fn set_footer(&mut self, row: Vec<Cell>) {
        debug_assert_eq!(row.len(), self.headers.len());
        self.footer = Some(row);
    }

    fn write_to(&self, output: &mut String, color: bool) {
        let cols = self.headers.len();
        let mut widths: Vec<usize> = self.headers.iter().map(|h| h.chars().count()).collect();
        for row in self.rows.iter().chain(self.footer.iter()) {
            for (index, cell) in row.iter().enumerate().take(cols) {
                widths[index] = widths[index].max(cell.visible_width());
            }
        }
        let header_cells: Vec<Cell> = self.headers.iter().map(|h| Cell::plain(*h)).collect();
        write_table_row(output, &header_cells, &widths, &self.align, color);
        write_table_rule(output, &widths, color);
        for row in &self.rows {
            write_table_row(output, row, &widths, &self.align, color);
        }
        if let Some(footer) = &self.footer {
            write_table_rule(output, &widths, color);
            write_table_row(output, footer, &widths, &self.align, color);
        }
    }
}

fn write_table_row(
    output: &mut String,
    cells: &[Cell],
    widths: &[usize],
    align: &[Align],
    color: bool,
) {
    let Some(last_non_empty) = cells.iter().rposition(|cell| cell.visible_width() > 0) else {
        output.push('\n');
        return;
    };
    for (index, cell) in cells.iter().enumerate().take(last_non_empty + 1) {
        if index > 0 {
            output.push_str("  ");
        }
        let omit_trailing = index == last_non_empty;
        cell.write_padded(output, widths[index], align[index], omit_trailing, color);
    }
    output.push('\n');
}

fn write_table_rule(output: &mut String, widths: &[usize], color: bool) {
    let mut rule = String::new();
    for (index, &width) in widths.iter().enumerate() {
        if index > 0 {
            rule.push_str("  ");
        }
        for _ in 0..width {
            rule.push('-');
        }
    }
    output.push_str(&paint(&rule, STYLE_DETAIL, color));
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

fn view_enabled(document: &ReportDocument, name: &str) -> bool {
    if document.views.is_empty() {
        matches!(name, "summary" | "breakdowns")
    } else {
        document.views.iter().any(|view| view == name)
    }
}

fn daily_section_heading(section: &DailySection) -> String {
    if section.shown_days < section.total_days {
        format!(
            "DAILY (last {} of {} active days)",
            number(section.shown_days as u64),
            number(section.total_days as u64)
        )
    } else {
        "DAILY".to_owned()
    }
}

fn daily_section_markdown_heading(section: &DailySection) -> String {
    if section.shown_days < section.total_days {
        format!(
            "Daily (last {} of {} active days)",
            number(section.shown_days as u64),
            number(section.total_days as u64)
        )
    } else {
        "Daily".to_owned()
    }
}

#[derive(Clone, Copy)]
struct SummaryBlocks<'a> {
    totals: &'a AggregateTotals,
    pricing: &'a PricingSummary,
    cache: &'a CacheSummary,
    coverage: &'a CoverageSummary,
    sizes: &'a SizeSummary,
}

fn write_summary_blocks(output: &mut String, summary: SummaryBlocks<'_>, options: RenderOptions) {
    let color = options.color;
    let total_requests = request_total(summary.totals.requests);
    let _ = writeln!(output, "{}", paint("TOTALS", STYLE_HEADING, color));
    let _ = writeln!(output, "Requests  {}", number(total_requests));
    let _ = writeln!(output, "Owned     {}", number(summary.totals.requests.owned));
    let _ = writeln!(output, "Ambiguous {}", number(summary.totals.requests.ambiguous));
    let _ = writeln!(output, "Unknown   {}", number(summary.totals.requests.unknown));
    write_tokens(output, &summary.totals.tokens);
    let _ = writeln!(output);
    write_pricing(output, summary.pricing, options);
    let _ = writeln!(output);
    write_cache(output, summary.cache, color);
    let _ = writeln!(output);
    write_coverage(output, summary.coverage, color);
    let _ = writeln!(output);
    let _ = writeln!(
        output,
        "{}",
        paint("REQUEST SIZES (inclusive input tokens)", STYLE_HEADING, color)
    );
    let _ = writeln!(
        output,
        "Count {}  p50 {}  p90 {}  p99 {}  max {}",
        number(summary.sizes.count),
        optional_number(summary.sizes.p50),
        optional_number(summary.sizes.p90),
        optional_number(summary.sizes.p99),
        optional_number(summary.sizes.max),
    );
}

fn write_breakdowns(
    output: &mut String,
    breakdowns: &BTreeMap<String, Vec<GroupRow>>,
    total_requests: u64,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
    leading_blank: &mut bool,
) {
    let color = options.color;
    for (group, rows) in breakdowns {
        if *leading_blank {
            let _ = writeln!(output);
        }
        *leading_blank = true;
        let heading = format!("{} BREAKDOWN", group.to_uppercase());
        let _ = writeln!(output, "{}", paint(&heading, STYLE_HEADING, color));
        let show_bars = options.bar_size > 0;
        let mut columns = Vec::new();
        if show_bars {
            columns.push(("BAR", Align::Left));
            columns.push(("SHARE", Align::Right));
        }
        columns.push(("VALUE", Align::Left));
        if !options.compact {
            columns.push(("REQUESTS", Align::Right));
            columns.push(("INPUT", Align::Right));
            columns.push(("OUTPUT", Align::Right));
        }
        columns.push(("TOTAL", Align::Right));
        if !options.no_cost {
            columns.push(("COST", Align::Right));
        }
        let mut table = Table::new(&columns);
        let sorted_rows = sort_breakdown_rows(rows);
        let section_total_tokens: u64 =
            sorted_rows.iter().filter_map(|row| row.tokens.total).fold(0_u64, u64::saturating_add);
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
                let mut cells = Vec::with_capacity(columns.len());
                if show_bars {
                    cells.push(Cell::bar(row.tokens.total, section_total_tokens, options.bar_size));
                    cells.push(Cell::share(row.tokens.total, section_total_tokens));
                }
                cells.push(Cell::name(truncate_label(&row.value, MAX_LABEL_WIDTH)));
                if !options.compact {
                    cells.push(Cell::metric(number(reqs)));
                    cells.push(Cell::metric(input(&row.tokens)));
                    cells.push(Cell::metric(optional_number(row.tokens.output)));
                }
                cells.push(Cell::metric(optional_number(row.tokens.total)));
                if !options.no_cost {
                    cells.push(Cell::metric(format_cost(&row.cost)));
                }
                table.push(cells);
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
            let mut cells = Vec::with_capacity(columns.len());
            if show_bars {
                cells.push(Cell::bar(other_total.value, section_total_tokens, options.bar_size));
                cells.push(Cell::share(other_total.value, section_total_tokens));
            }
            cells.push(Cell::styled(format!("other ({} more)", number(other_count)), STYLE_DETAIL));
            if !options.compact {
                cells.push(Cell::metric(other_requests_cell));
                cells.push(Cell::metric(optional_number(other_input.value)));
                cells.push(Cell::metric(optional_number(other_output.value)));
            }
            cells.push(Cell::metric(optional_number(other_total.value)));
            if !options.no_cost {
                cells.push(Cell::metric(other_cost.format()));
            }
            table.push(cells);
        }
        if !rows.is_empty() {
            let footer_requests = if group == "model" && sum_requests != total_requests {
                "-".to_owned()
            } else {
                number(sum_requests)
            };
            let mut footer = Vec::with_capacity(columns.len());
            if show_bars {
                footer.push(Cell::bar(sum_total.value, section_total_tokens, options.bar_size));
                footer.push(Cell::styled(
                    format_share(sum_total.value, section_total_tokens).0,
                    STYLE_TOTAL,
                ));
            }
            footer.push(Cell::styled("TOTAL", STYLE_TOTAL));
            if !options.compact {
                footer.push(Cell::styled(footer_requests, STYLE_TOTAL));
                footer.push(Cell::styled(optional_number(sum_input.value), STYLE_TOTAL));
                footer.push(Cell::styled(optional_number(sum_output.value), STYLE_TOTAL));
            }
            footer.push(Cell::styled(optional_number(sum_total.value), STYLE_TOTAL));
            if !options.no_cost {
                footer.push(Cell::styled(sum_cost.format(), STYLE_TOTAL));
            }
            table.set_footer(footer);
        }
        table.write_to(output, color);
    }
}

fn write_daily_table(
    output: &mut String,
    rows: &[DailyRow],
    pricing_footer: Option<&PricingSummary>,
    options: RenderOptions,
) {
    let show_bars = options.bar_size > 0;
    let mut columns = Vec::new();
    if show_bars {
        columns.push(("BAR", Align::Left));
        columns.push(("SHARE", Align::Right));
    }
    columns.push(("DATE", Align::Left));
    columns.push(("REQUESTS", Align::Right));
    if !options.compact {
        columns.push(("UNCACHED", Align::Right));
        columns.push(("CACHE READ", Align::Right));
        columns.push(("CACHE WRITE", Align::Right));
        columns.push(("OUTPUT", Align::Right));
    }
    columns.push(("TOTAL", Align::Right));
    if !options.no_cost {
        columns.push(("COST", Align::Right));
    }
    let mut table = Table::new(&columns);
    let section_total_tokens: u64 =
        rows.iter().filter_map(|row| row.tokens.total).fold(0_u64, u64::saturating_add);
    let mut sum_requests = 0_u64;
    let mut sum_uncached = OptionalSum::default();
    let mut sum_cache_read = OptionalSum::default();
    let mut sum_cache_write = OptionalSum::default();
    let mut sum_output = OptionalSum::default();
    let mut sum_total = OptionalSum::default();
    let mut sum_cost = CostRollup::default();
    for row in rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_uncached.add(row.tokens.uncached_input);
        sum_cache_read.add(row.tokens.cache_read);
        sum_cache_write.add(row.tokens.cache_write);
        sum_output.add(row.tokens.output);
        sum_total.add(row.tokens.total);
        sum_cost.add(&row.cost);
        let mut cells = Vec::with_capacity(columns.len());
        if show_bars {
            cells.push(Cell::bar(row.tokens.total, section_total_tokens, options.bar_size));
            cells.push(Cell::share(row.tokens.total, section_total_tokens));
        }
        cells.push(Cell::name(row.date.as_deref().unwrap_or("unknown")));
        cells.push(Cell::metric(number(reqs)));
        if !options.compact {
            cells.push(Cell::metric(optional_number(row.tokens.uncached_input)));
            cells.push(Cell::metric(optional_number(row.tokens.cache_read)));
            cells.push(Cell::metric(optional_number(row.tokens.cache_write)));
            cells.push(Cell::metric(optional_number(row.tokens.output)));
        }
        cells.push(Cell::metric(optional_number(row.tokens.total)));
        if !options.no_cost {
            cells.push(Cell::metric(format_cost(&row.cost)));
        }
        table.push(cells);
    }
    if !rows.is_empty() {
        let mut footer = Vec::with_capacity(columns.len());
        if show_bars {
            footer.push(Cell::bar(sum_total.value, section_total_tokens, options.bar_size));
            footer.push(Cell::styled(
                format_share(sum_total.value, section_total_tokens).0,
                STYLE_TOTAL,
            ));
        }
        footer.push(Cell::styled("TOTAL", STYLE_TOTAL));
        footer.push(Cell::styled(number(sum_requests), STYLE_TOTAL));
        if !options.compact {
            footer.push(Cell::styled(optional_number(sum_uncached.value), STYLE_TOTAL));
            footer.push(Cell::styled(optional_number(sum_cache_read.value), STYLE_TOTAL));
            footer.push(Cell::styled(optional_number(sum_cache_write.value), STYLE_TOTAL));
            footer.push(Cell::styled(optional_number(sum_output.value), STYLE_TOTAL));
        }
        footer.push(Cell::styled(optional_number(sum_total.value), STYLE_TOTAL));
        if !options.no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(Cell::styled(footer_cost, STYLE_TOTAL));
        }
        table.set_footer(footer);
    }
    table.write_to(output, options.color);
}

fn order_session_rows(rows: &[SessionRow], top: Option<NonZeroUsize>) -> Vec<&SessionRow> {
    let mut ordered: Vec<&SessionRow> = rows.iter().collect();
    if top.is_some() {
        ordered.sort_by(|left, right| {
            right
                .tokens
                .total
                .unwrap_or(0)
                .cmp(&left.tokens.total.unwrap_or(0))
                .then_with(|| request_total(right.requests).cmp(&request_total(left.requests)))
                .then_with(|| right.last_date.as_deref().cmp(&left.last_date.as_deref()))
                .then_with(|| left.thread.as_deref().cmp(&right.thread.as_deref()))
                .then_with(|| left.agent.cmp(&right.agent))
        });
    }
    ordered
}

fn write_sessions_table(
    output: &mut String,
    rows: &[SessionRow],
    pricing_footer: Option<&PricingSummary>,
    coverage_complete: bool,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
) {
    let show_bars = options.bar_size > 0;
    let mut columns = Vec::new();
    if show_bars {
        columns.push(("BAR", Align::Left));
        columns.push(("SHARE", Align::Right));
    }
    columns.push(("SESSION", Align::Left));
    columns.push(("AGENT", Align::Left));
    columns.push(("PROJECT", Align::Left));
    if !options.compact {
        columns.push(("FIRST", Align::Left));
        columns.push(("LAST", Align::Left));
        columns.push(("REQUESTS", Align::Right));
    }
    columns.push(("TOKENS", Align::Right));
    if !options.no_cost {
        columns.push(("COST", Align::Right));
    }
    if !options.compact {
        columns.push(("STATUS", Align::Left));
    }
    let mut table = Table::new(&columns);
    let ordered = order_session_rows(rows, top);
    let visible_limit = top.map_or(ordered.len(), NonZeroUsize::get);
    let section_total_tokens: u64 =
        ordered.iter().filter_map(|row| row.tokens.total).fold(0_u64, u64::saturating_add);
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut sum_cost = CostRollup::default();
    let mut any_partial = false;
    let mut other_count = 0_u64;
    let mut other_requests = 0_u64;
    let mut other_tokens = OptionalSum::default();
    let mut other_cost = CostRollup::default();
    let mut other_partial = false;
    for (index, row) in ordered.into_iter().enumerate() {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        sum_cost.add(&row.cost);
        any_partial |= row.partial;
        if index < visible_limit {
            // An unowned row is not a session, so it has no project to be unknown: `-`, as its
            // JSON row has no `project`. A thread whose project was not recorded is `unknown`.
            let project = match row.thread {
                None => "-",
                Some(_) => row.project.as_deref().unwrap_or("unknown"),
            };
            let mut cells = Vec::with_capacity(columns.len());
            if show_bars {
                cells.push(Cell::bar(row.tokens.total, section_total_tokens, options.bar_size));
                cells.push(Cell::share(row.tokens.total, section_total_tokens));
            }
            cells.push(Cell::name(display_session_id(row)));
            cells.push(Cell::plain(row.agent.clone()));
            cells.push(Cell::name(truncate_label(project, MAX_LABEL_WIDTH)));
            if !options.compact {
                cells.push(Cell::metric(row.first_date.as_deref().unwrap_or("-")));
                cells.push(Cell::metric(row.last_date.as_deref().unwrap_or("-")));
                cells.push(Cell::metric(number(reqs)));
            }
            cells.push(Cell::metric(optional_number(row.tokens.total)));
            if !options.no_cost {
                cells.push(Cell::metric(format_cost(&row.cost)));
            }
            if !options.compact {
                cells.push(if row.partial {
                    Cell::styled("partial", STYLE_PARTIAL)
                } else {
                    Cell::plain(String::new())
                });
            }
            table.push(cells);
        } else {
            other_count = other_count.saturating_add(1);
            other_requests = other_requests.saturating_add(reqs);
            other_tokens.add(row.tokens.total);
            other_cost.add(&row.cost);
            other_partial |= row.partial;
        }
    }
    if other_count > 0 {
        let mut cells = Vec::with_capacity(columns.len());
        if show_bars {
            cells.push(Cell::bar(other_tokens.value, section_total_tokens, options.bar_size));
            cells.push(Cell::share(other_tokens.value, section_total_tokens));
        }
        cells.push(Cell::styled(format!("other ({} more)", number(other_count)), STYLE_DETAIL));
        cells.push(Cell::plain(String::new()));
        cells.push(Cell::plain(String::new()));
        if !options.compact {
            cells.push(Cell::plain(String::new()));
            cells.push(Cell::plain(String::new()));
            cells.push(Cell::metric(number(other_requests)));
        }
        cells.push(Cell::metric(optional_number(other_tokens.value)));
        if !options.no_cost {
            cells.push(Cell::metric(other_cost.format()));
        }
        if !options.compact {
            cells.push(if other_partial {
                Cell::styled("partial", STYLE_PARTIAL)
            } else {
                Cell::plain(String::new())
            });
        }
        table.push(cells);
    }
    if !rows.is_empty() {
        let mut footer = Vec::with_capacity(columns.len());
        if show_bars {
            footer.push(Cell::bar(sum_tokens.value, section_total_tokens, options.bar_size));
            footer.push(Cell::styled(
                format_share(sum_tokens.value, section_total_tokens).0,
                STYLE_TOTAL,
            ));
        }
        footer.push(Cell::styled(format!("TOTAL ({})", number(rows.len() as u64)), STYLE_TOTAL));
        footer.push(Cell::plain(String::new()));
        footer.push(Cell::plain(String::new()));
        if !options.compact {
            footer.push(Cell::plain(String::new()));
            footer.push(Cell::plain(String::new()));
            footer.push(Cell::styled(number(sum_requests), STYLE_TOTAL));
        }
        footer.push(Cell::styled(optional_number(sum_tokens.value), STYLE_TOTAL));
        if !options.no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(Cell::styled(footer_cost, STYLE_TOTAL));
        }
        if !options.compact {
            footer.push(if any_partial || !coverage_complete {
                Cell::styled("partial", STYLE_PARTIAL)
            } else {
                Cell::plain(String::new())
            });
        }
        table.set_footer(footer);
    }
    table.write_to(output, options.color);
}

fn write_agent_section(
    output: &mut String,
    section: &AgentReportSection,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
    leading_blank: &mut bool,
) {
    let color = options.color;
    if *leading_blank {
        let _ = writeln!(output);
    }
    *leading_blank = true;
    let divider = "=".repeat(72);
    let _ = writeln!(output, "{}", paint(&divider, STYLE_DETAIL, color));
    let banner = format!("AGENT: {}", section.agent.to_uppercase());
    let _ = writeln!(output, "{}", paint(&banner, STYLE_HEADING, color));
    let _ = writeln!(output, "{}", paint(&divider, STYLE_DETAIL, color));
    let _ = writeln!(output);
    write_summary_blocks(
        output,
        SummaryBlocks {
            totals: &section.totals,
            pricing: &section.pricing,
            cache: &section.cache,
            coverage: &section.coverage,
            sizes: &section.sizes,
        },
        options,
    );
    let total_requests = request_total(section.totals.requests);
    let mut inner_blank = true;
    write_breakdowns(output, &section.breakdowns, total_requests, options, top, &mut inner_blank);
    if !section.daily.rows.is_empty() {
        let _ = writeln!(output);
        let heading = daily_section_heading(&section.daily);
        let _ = writeln!(output, "{}", paint(&heading, STYLE_HEADING, color));
        write_daily_table(output, &section.daily.rows, None, options);
    }
    write_diagnostics(output, &section.diagnostics, color);
}

pub(crate) fn report(
    document: &ReportDocument,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
) -> String {
    let color = options.color;
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup report", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    if !document.views.is_empty() {
        let _ = writeln!(output, "Views {}", document.views.join(","));
    }
    let _ = writeln!(output);
    let total_requests = request_total(document.totals.requests);
    let mut leading_blank = false;
    if total_requests == 0 && document.coverage.complete && document.diagnostics.is_empty() {
        write_empty_hint(&mut output, &document.query);
        let _ = writeln!(output);
    }
    if view_enabled(document, "summary") {
        write_summary_blocks(
            &mut output,
            SummaryBlocks {
                totals: &document.totals,
                pricing: &document.pricing,
                cache: &document.cache,
                coverage: &document.coverage,
                sizes: &document.sizes,
            },
            options,
        );
        leading_blank = true;
    }
    if view_enabled(document, "breakdowns") {
        write_breakdowns(
            &mut output,
            &document.breakdowns,
            total_requests,
            options,
            top,
            &mut leading_blank,
        );
    }
    if view_enabled(document, "daily")
        && let Some(daily_section) = &document.daily
    {
        if leading_blank {
            let _ = writeln!(output);
        }
        leading_blank = true;
        let heading = daily_section_heading(daily_section);
        let _ = writeln!(output, "{}", paint(&heading, STYLE_HEADING, color));
        write_daily_table(&mut output, &daily_section.rows, None, options);
    }
    let rendered_agents = view_enabled(document, "agents") && !document.agents.is_empty();
    if rendered_agents && view_enabled(document, "summary") {
        write_diagnostics(&mut output, &document.diagnostics, color);
        if !document.diagnostics.is_empty() {
            leading_blank = true;
        }
    }
    if view_enabled(document, "agents") {
        for section in &document.agents {
            write_agent_section(&mut output, section, options, top, &mut leading_blank);
        }
    }
    if view_enabled(document, "sessions")
        && let Some(sessions_section) = &document.sessions
    {
        if leading_blank {
            let _ = writeln!(output);
        }
        if rendered_agents {
            let divider = "=".repeat(72);
            let _ = writeln!(output, "{}", paint(&divider, STYLE_DETAIL, color));
            let _ = writeln!(output, "{}", paint("COMBINED SESSIONS", STYLE_HEADING, color));
            let _ = writeln!(output, "{}", paint(&divider, STYLE_DETAIL, color));
            let _ = writeln!(output);
        } else {
            let _ = writeln!(output, "{}", paint("SESSIONS", STYLE_HEADING, color));
        }
        write_sessions_table(
            &mut output,
            &sessions_section.rows,
            None,
            document.coverage.complete,
            options,
            top,
        );
    }
    if !rendered_agents {
        write_diagnostics(&mut output, &document.diagnostics, color);
    }
    output
}

pub(crate) fn daily(document: &DailyDocument, options: RenderOptions) -> String {
    let color = options.color;
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup daily", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    write_daily_table(&mut output, &document.rows, Some(&document.pricing), options);
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, options);
    let _ = writeln!(output);
    write_coverage(&mut output, &document.coverage, color);
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

pub(crate) fn sessions(
    document: &SessionsDocument,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
) -> String {
    let color = options.color;
    let mut output = String::new();
    let _ = writeln!(output, "{}", paint("urollup sessions", STYLE_HEADING, color));
    write_query(&mut output, &document.query);
    let _ = writeln!(output);
    write_sessions_table(
        &mut output,
        &document.rows,
        Some(&document.pricing),
        document.coverage.complete,
        options,
        top,
    );
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    let _ = writeln!(output);
    write_pricing(&mut output, &document.pricing, options);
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

fn write_pricing(output: &mut String, pricing: &PricingSummary, options: RenderOptions) {
    let _ =
        writeln!(output, "{}", paint("COST (list-price estimate)", STYLE_HEADING, options.color));
    if !options.no_cost {
        let amounts = format_amounts(&pricing.known_amounts, !pricing.has_unpriced());
        let _ = writeln!(output, "Estimate  {amounts}");
    }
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

/// Recursively removes `known_amounts` keys from a serialized JSON value for `--no-cost`
/// while preserving all pricing coverage counts.
pub(crate) fn strip_known_amounts_json(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("known_amounts");
            for child in map.values_mut() {
                strip_known_amounts_json(child);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                strip_known_amounts_json(item);
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
}

fn write_markdown_summary_blocks(
    output: &mut String,
    heading_prefix: &str,
    summary: SummaryBlocks<'_>,
    no_cost: bool,
) {
    let total_requests = request_total(summary.totals.requests);
    let _ = writeln!(output, "\n{heading_prefix} Totals\n");
    let _ = writeln!(
        output,
        "- **Requests:** {} (owned {}, ambiguous {}, unknown {})",
        number(total_requests),
        number(summary.totals.requests.owned),
        number(summary.totals.requests.ambiguous),
        number(summary.totals.requests.unknown),
    );
    let _ = writeln!(
        output,
        "- **Tokens:** {} total ({} uncached input, {} cache read, {} cache write, {} output, {} reasoning)",
        optional_number(summary.totals.tokens.total),
        optional_number(summary.totals.tokens.uncached_input),
        optional_number(summary.totals.tokens.cache_read),
        optional_number(summary.totals.tokens.cache_write),
        optional_number(summary.totals.tokens.output),
        optional_number(summary.totals.tokens.reasoning),
    );
    write_markdown_pricing(output, heading_prefix, summary.pricing, no_cost);
    write_markdown_cache(output, heading_prefix, summary.cache);
    write_markdown_coverage(output, heading_prefix, summary.coverage);
    let _ = writeln!(output, "\n{heading_prefix} Request Sizes (inclusive input tokens)\n");
    let _ = writeln!(
        output,
        "- **Count:** {} · **p50:** {} · **p90:** {} · **p99:** {} · **max:** {}",
        number(summary.sizes.count),
        optional_number(summary.sizes.p50),
        optional_number(summary.sizes.p90),
        optional_number(summary.sizes.p99),
        optional_number(summary.sizes.max),
    );
}

fn write_markdown_breakdowns(
    output: &mut String,
    heading_prefix: &str,
    breakdowns: &BTreeMap<String, Vec<GroupRow>>,
    total_requests: u64,
    top: Option<NonZeroUsize>,
    no_cost: bool,
) {
    for (group, rows) in breakdowns {
        let _ = writeln!(output, "\n{heading_prefix} {} Breakdown\n", capitalize_group(group));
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
                let mut md_row = vec![
                    escape_md_cell(&truncate_label(&row.value, MAX_LABEL_WIDTH)),
                    number(reqs),
                    input(&row.tokens),
                    optional_number(row.tokens.output),
                    optional_number(row.tokens.total),
                ];
                if !no_cost {
                    md_row.push(format_cost(&row.cost));
                }
                md_rows.push(md_row);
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
            let mut md_row = vec![
                format!("other ({} more)", number(other_count)),
                other_requests_cell,
                optional_number(other_input.value),
                optional_number(other_output.value),
                optional_number(other_total.value),
            ];
            if !no_cost {
                md_row.push(other_cost.format());
            }
            md_rows.push(md_row);
        }
        if !rows.is_empty() {
            let footer_requests = if group == "model" && sum_requests != total_requests {
                "-".to_owned()
            } else {
                number(sum_requests)
            };
            let mut footer = vec![
                "**TOTAL**".to_owned(),
                format!("**{footer_requests}**"),
                format!("**{}**", optional_number(sum_input.value)),
                format!("**{}**", optional_number(sum_output.value)),
                format!("**{}**", optional_number(sum_total.value)),
            ];
            if !no_cost {
                footer.push(format!("**{}**", sum_cost.format()));
            }
            md_rows.push(footer);
        }
        let mut columns = vec![
            ("VALUE", Align::Left),
            ("REQUESTS", Align::Right),
            ("INPUT", Align::Right),
            ("OUTPUT", Align::Right),
            ("TOTAL", Align::Right),
        ];
        if !no_cost {
            columns.push(("COST", Align::Right));
        }
        write_markdown_table(output, &columns, &md_rows);
    }
}

fn write_markdown_daily_table(
    output: &mut String,
    rows: &[DailyRow],
    pricing_footer: Option<&PricingSummary>,
    no_cost: bool,
) {
    let mut md_rows: Vec<Vec<String>> = Vec::new();
    let mut sum_requests = 0_u64;
    let mut sum_uncached = OptionalSum::default();
    let mut sum_cache_read = OptionalSum::default();
    let mut sum_cache_write = OptionalSum::default();
    let mut sum_output = OptionalSum::default();
    let mut sum_total = OptionalSum::default();
    let mut sum_cost = CostRollup::default();
    for row in rows {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_uncached.add(row.tokens.uncached_input);
        sum_cache_read.add(row.tokens.cache_read);
        sum_cache_write.add(row.tokens.cache_write);
        sum_output.add(row.tokens.output);
        sum_total.add(row.tokens.total);
        sum_cost.add(&row.cost);
        let mut md_row = vec![
            escape_md_cell(row.date.as_deref().unwrap_or("unknown")),
            number(reqs),
            optional_number(row.tokens.uncached_input),
            optional_number(row.tokens.cache_read),
            optional_number(row.tokens.cache_write),
            optional_number(row.tokens.output),
            optional_number(row.tokens.total),
        ];
        if !no_cost {
            md_row.push(format_cost(&row.cost));
        }
        md_rows.push(md_row);
    }
    if !rows.is_empty() {
        let mut footer = vec![
            "**TOTAL**".to_owned(),
            format!("**{}**", number(sum_requests)),
            format!("**{}**", optional_number(sum_uncached.value)),
            format!("**{}**", optional_number(sum_cache_read.value)),
            format!("**{}**", optional_number(sum_cache_write.value)),
            format!("**{}**", optional_number(sum_output.value)),
            format!("**{}**", optional_number(sum_total.value)),
        ];
        if !no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(format!("**{footer_cost}**"));
        }
        md_rows.push(footer);
    }
    let mut columns = vec![
        ("DATE", Align::Left),
        ("REQUESTS", Align::Right),
        ("UNCACHED", Align::Right),
        ("CACHE READ", Align::Right),
        ("CACHE WRITE", Align::Right),
        ("OUTPUT", Align::Right),
        ("TOTAL", Align::Right),
    ];
    if !no_cost {
        columns.push(("COST", Align::Right));
    }
    write_markdown_table(output, &columns, &md_rows);
}

fn write_markdown_sessions_table(
    output: &mut String,
    rows: &[SessionRow],
    pricing_footer: Option<&PricingSummary>,
    coverage_complete: bool,
    top: Option<NonZeroUsize>,
    no_cost: bool,
) {
    let mut md_rows: Vec<Vec<String>> = Vec::new();
    let ordered = order_session_rows(rows, top);
    let visible_limit = top.map_or(ordered.len(), NonZeroUsize::get);
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut sum_cost = CostRollup::default();
    let mut any_partial = false;
    let mut other_count = 0_u64;
    let mut other_requests = 0_u64;
    let mut other_tokens = OptionalSum::default();
    let mut other_cost = CostRollup::default();
    let mut other_partial = false;
    for (index, row) in ordered.into_iter().enumerate() {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        sum_cost.add(&row.cost);
        any_partial |= row.partial;
        if index < visible_limit {
            let project = match row.thread {
                None => "-",
                Some(_) => row.project.as_deref().unwrap_or("unknown"),
            };
            let mut md_row = vec![
                escape_md_cell(&display_session_id(row)),
                escape_md_cell(&row.agent),
                escape_md_cell(&truncate_label(project, MAX_LABEL_WIDTH)),
                escape_md_cell(row.first_date.as_deref().unwrap_or("-")),
                escape_md_cell(row.last_date.as_deref().unwrap_or("-")),
                number(reqs),
                optional_number(row.tokens.total),
            ];
            if !no_cost {
                md_row.push(format_cost(&row.cost));
            }
            md_row.push(if row.partial { "partial".to_owned() } else { String::new() });
            md_rows.push(md_row);
        } else {
            other_count = other_count.saturating_add(1);
            other_requests = other_requests.saturating_add(reqs);
            other_tokens.add(row.tokens.total);
            other_cost.add(&row.cost);
            other_partial |= row.partial;
        }
    }
    if other_count > 0 {
        let mut md_row = vec![
            format!("other ({} more)", number(other_count)),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            number(other_requests),
            optional_number(other_tokens.value),
        ];
        if !no_cost {
            md_row.push(other_cost.format());
        }
        md_row.push(if other_partial { "partial".to_owned() } else { String::new() });
        md_rows.push(md_row);
    }
    if !rows.is_empty() {
        let mut footer = vec![
            format!("**TOTAL ({})**", number(rows.len() as u64)),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            format!("**{}**", number(sum_requests)),
            format!("**{}**", optional_number(sum_tokens.value)),
        ];
        if !no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(format!("**{footer_cost}**"));
        }
        footer.push(if any_partial || !coverage_complete {
            "**partial**".to_owned()
        } else {
            String::new()
        });
        md_rows.push(footer);
    }
    let mut columns = vec![
        ("SESSION", Align::Left),
        ("AGENT", Align::Left),
        ("PROJECT", Align::Left),
        ("FIRST", Align::Left),
        ("LAST", Align::Left),
        ("REQUESTS", Align::Right),
        ("TOKENS", Align::Right),
    ];
    if !no_cost {
        columns.push(("COST", Align::Right));
    }
    columns.push(("STATUS", Align::Left));
    write_markdown_table(output, &columns, &md_rows);
}

pub(crate) fn report_markdown(
    document: &ReportDocument,
    top: Option<NonZeroUsize>,
    no_cost: bool,
) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup report", &document.query);
    if !document.views.is_empty() {
        let _ = writeln!(output, "- **Views:** `{}`", document.views.join(","));
    }
    let total_requests = request_total(document.totals.requests);
    if total_requests == 0 && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    if view_enabled(document, "summary") {
        write_markdown_summary_blocks(
            &mut output,
            "##",
            SummaryBlocks {
                totals: &document.totals,
                pricing: &document.pricing,
                cache: &document.cache,
                coverage: &document.coverage,
                sizes: &document.sizes,
            },
            no_cost,
        );
    }
    if view_enabled(document, "breakdowns") {
        write_markdown_breakdowns(
            &mut output,
            "##",
            &document.breakdowns,
            total_requests,
            top,
            no_cost,
        );
    }
    if view_enabled(document, "daily")
        && let Some(daily_section) = &document.daily
    {
        let _ = writeln!(output, "\n## {}\n", daily_section_markdown_heading(daily_section));
        write_markdown_daily_table(&mut output, &daily_section.rows, None, no_cost);
    }
    let rendered_agents = view_enabled(document, "agents") && !document.agents.is_empty();
    if rendered_agents && view_enabled(document, "summary") {
        write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    }
    if view_enabled(document, "agents") {
        for section in &document.agents {
            let _ = writeln!(output, "\n---\n\n## Agent: {}", capitalize_group(&section.agent));
            write_markdown_summary_blocks(
                &mut output,
                "###",
                SummaryBlocks {
                    totals: &section.totals,
                    pricing: &section.pricing,
                    cache: &section.cache,
                    coverage: &section.coverage,
                    sizes: &section.sizes,
                },
                no_cost,
            );
            write_markdown_breakdowns(
                &mut output,
                "###",
                &section.breakdowns,
                request_total(section.totals.requests),
                top,
                no_cost,
            );
            if !section.daily.rows.is_empty() {
                let _ =
                    writeln!(output, "\n### {}\n", daily_section_markdown_heading(&section.daily));
                write_markdown_daily_table(&mut output, &section.daily.rows, None, no_cost);
            }
            write_markdown_diagnostics(&mut output, "###", &section.diagnostics);
        }
    }
    if view_enabled(document, "sessions")
        && let Some(sessions_section) = &document.sessions
    {
        if rendered_agents {
            let _ = writeln!(output, "\n---\n\n## Combined Sessions\n");
        } else {
            let _ = writeln!(output, "\n## Sessions\n");
        }
        write_markdown_sessions_table(
            &mut output,
            &sessions_section.rows,
            None,
            document.coverage.complete,
            top,
            no_cost,
        );
    }
    if !rendered_agents {
        write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    }
    output
}

pub(crate) fn daily_markdown(document: &DailyDocument, no_cost: bool) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup daily", &document.query);
    let _ = writeln!(output);
    write_markdown_daily_table(&mut output, &document.rows, Some(&document.pricing), no_cost);
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, "##", &document.pricing, no_cost);
    write_markdown_coverage(&mut output, "##", &document.coverage);
    write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    output
}

pub(crate) fn sessions_markdown(
    document: &SessionsDocument,
    top: Option<NonZeroUsize>,
    no_cost: bool,
) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup sessions", &document.query);
    let _ = writeln!(output);
    write_markdown_sessions_table(
        &mut output,
        &document.rows,
        Some(&document.pricing),
        document.coverage.complete,
        top,
        no_cost,
    );
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, "##", &document.pricing, no_cost);
    write_markdown_coverage(&mut output, "##", &document.coverage);
    write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    output
}

pub(crate) fn report_jsonl(
    document: &ReportDocument,
    no_cost: bool,
) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    let mut summary = serde_json::json!({
        "record": "summary",
        "schema_version": document.schema_version,
        "query": &document.query,
        "active_days": document.active_days,
        "session_count": document.session_count,
        "totals": &document.totals,
        "pricing": &document.pricing,
        "cache": &document.cache,
        "coverage": &document.coverage,
        "sizes": &document.sizes,
    });
    if let Some(map) = summary.as_object_mut() {
        if let Some(first_date) = &document.first_date {
            map.insert("first_date".to_owned(), serde_json::Value::String(first_date.clone()));
        }
        if let Some(last_date) = &document.last_date {
            map.insert("last_date".to_owned(), serde_json::Value::String(last_date.clone()));
        }
        if !document.views.is_empty() {
            map.insert("views".to_owned(), serde_json::json!(&document.views));
        }
        if let Some(daily_section) = &document.daily {
            map.insert(
                "daily_section".to_owned(),
                serde_json::json!({
                    "shown_days": daily_section.shown_days,
                    "total_days": daily_section.total_days,
                }),
            );
        }
    }
    push_jsonl_line(&mut out, summary, no_cost)?;
    for rows in document.breakdowns.values() {
        for row in rows {
            push_jsonl_record(&mut out, "breakdown", serde_json::to_value(row)?, no_cost)?;
        }
    }
    if let Some(daily_section) = &document.daily {
        for row in &daily_section.rows {
            push_jsonl_record(&mut out, "daily", serde_json::to_value(row)?, no_cost)?;
        }
    }
    for agent in &document.agents {
        let mut agent_summary = serde_json::json!({
            "record": "agent_summary",
            "agent": &agent.agent,
            "active_days": agent.active_days,
            "session_count": agent.session_count,
            "totals": &agent.totals,
            "pricing": &agent.pricing,
            "cache": &agent.cache,
            "coverage": &agent.coverage,
            "sizes": &agent.sizes,
            "daily_section": {
                "shown_days": agent.daily.shown_days,
                "total_days": agent.daily.total_days,
            },
        });
        if let Some(map) = agent_summary.as_object_mut() {
            if let Some(first_date) = &agent.first_date {
                map.insert("first_date".to_owned(), serde_json::Value::String(first_date.clone()));
            }
            if let Some(last_date) = &agent.last_date {
                map.insert("last_date".to_owned(), serde_json::Value::String(last_date.clone()));
            }
        }
        push_jsonl_line(&mut out, agent_summary, no_cost)?;
        for rows in agent.breakdowns.values() {
            for row in rows {
                let mut val = serde_json::to_value(row)?;
                if let Some(map) = val.as_object_mut() {
                    map.insert("agent".to_owned(), serde_json::Value::String(agent.agent.clone()));
                }
                push_jsonl_record(&mut out, "agent_breakdown", val, no_cost)?;
            }
        }
        for row in &agent.daily.rows {
            let mut val = serde_json::to_value(row)?;
            if let Some(map) = val.as_object_mut() {
                map.insert("agent".to_owned(), serde_json::Value::String(agent.agent.clone()));
            }
            push_jsonl_record(&mut out, "agent_daily", val, no_cost)?;
        }
        for diag in &agent.diagnostics {
            let mut val = serde_json::to_value(diag)?;
            if let Some(map) = val.as_object_mut() {
                map.insert("agent".to_owned(), serde_json::Value::String(agent.agent.clone()));
            }
            push_jsonl_record(&mut out, "agent_diagnostic", val, no_cost)?;
        }
    }
    if let Some(sessions_section) = &document.sessions {
        for row in &sessions_section.rows {
            push_jsonl_record(&mut out, "session", serde_json::to_value(row)?, no_cost)?;
        }
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?, no_cost)?;
    }
    Ok(out)
}

pub(crate) fn daily_jsonl(
    document: &DailyDocument,
    no_cost: bool,
) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    push_jsonl_line(
        &mut out,
        serde_json::json!({
            "record": "summary",
            "schema_version": document.schema_version,
            "query": &document.query,
            "pricing": &document.pricing,
            "coverage": &document.coverage,
        }),
        no_cost,
    )?;
    for row in &document.rows {
        push_jsonl_record(&mut out, "daily", serde_json::to_value(row)?, no_cost)?;
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?, no_cost)?;
    }
    Ok(out)
}

pub(crate) fn sessions_jsonl(
    document: &SessionsDocument,
    no_cost: bool,
) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    push_jsonl_line(
        &mut out,
        serde_json::json!({
            "record": "summary",
            "schema_version": document.schema_version,
            "query": &document.query,
            "pricing": &document.pricing,
            "coverage": &document.coverage,
        }),
        no_cost,
    )?;
    for row in &document.rows {
        push_jsonl_record(&mut out, "session", serde_json::to_value(row)?, no_cost)?;
    }
    for diag in &document.diagnostics {
        push_jsonl_record(&mut out, "diagnostic", serde_json::to_value(diag)?, no_cost)?;
    }
    Ok(out)
}

fn push_jsonl_record(
    out: &mut String,
    kind: &str,
    mut value: serde_json::Value,
    no_cost: bool,
) -> Result<(), serde_json::Error> {
    if let Some(map) = value.as_object_mut() {
        map.insert("record".to_owned(), serde_json::Value::String(kind.to_owned()));
    }
    push_jsonl_line(out, value, no_cost)
}

fn push_jsonl_line(
    out: &mut String,
    mut value: serde_json::Value,
    no_cost: bool,
) -> Result<(), serde_json::Error> {
    if no_cost {
        strip_known_amounts_json(&mut value);
    }
    out.push_str(&serde_json::to_string(&value)?);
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

fn write_markdown_pricing(
    output: &mut String,
    heading_prefix: &str,
    pricing: &PricingSummary,
    no_cost: bool,
) {
    let _ = writeln!(output, "\n{heading_prefix} Cost (list-price estimate)\n");
    let stale_note = if pricing.stale { "; stale" } else { "" };
    if no_cost {
        let _ = writeln!(
            output,
            "- **Table:** `{}` (reviewed `{}`{})",
            pricing.table, pricing.reviewed, stale_note
        );
    } else {
        let amounts = format_amounts(&pricing.known_amounts, !pricing.has_unpriced());
        let _ = writeln!(
            output,
            "- **Estimate:** {amounts} (table `{}` reviewed `{}`{})",
            pricing.table, pricing.reviewed, stale_note
        );
    }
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

fn write_markdown_cache(output: &mut String, heading_prefix: &str, cache: &CacheSummary) {
    let _ = writeln!(output, "\n{heading_prefix} Cache\n");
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

fn write_markdown_coverage(output: &mut String, heading_prefix: &str, coverage: &CoverageSummary) {
    let _ = writeln!(output, "\n{heading_prefix} Coverage\n");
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
    heading_prefix: &str,
    diagnostics: &[urollup_core::query::DiagnosticSummary],
) {
    if diagnostics.is_empty() {
        return;
    }
    let _ = writeln!(output, "\n{heading_prefix} Diagnostics\n");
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
        let _ = writeln!(
            output,
            "{} x{}: {}",
            paint(&diagnostic.code, STYLE_PARTIAL, color),
            diagnostic.count,
            diagnostic.detail
        );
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
            primary_model: None,
            requests: RequestCounts { owned: 1, ..RequestCounts::default() },
            tokens: TokenCounts { total: Some(5), ..TokenCounts::default() },
            cost: CostSummary::default(),
            cache: urollup_core::query::CacheSummary::default(),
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
        let table = sessions(&document, super::RenderOptions::default(), None);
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
        let jsonl = super::sessions_jsonl(&document, false).expect("sessions jsonl");
        let lines: Vec<serde_json::Value> =
            jsonl.lines().map(|line| serde_json::from_str(line).expect("valid jsonl")).collect();
        assert_eq!(lines[0]["record"], "summary");
        assert_eq!(lines[1]["record"], "session");
        assert!(lines[1].get("project").is_none(), "unowned JSONL row must omit absent project");
        assert_eq!(lines[3]["project"], "project");

        let top1 =
            sessions(&document, super::RenderOptions::default(), std::num::NonZeroUsize::new(1));
        assert!(top1.contains("other (2 more)"));
        assert!(top1.contains("TOTAL (3)"));

        let md_top1 = super::sessions_markdown(&document, std::num::NonZeroUsize::new(1), false);
        assert!(md_top1.contains("| other (2 more) |"));
        assert!(md_top1.contains("| **TOTAL (3)** |"));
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
            first_date: Some("2026-05-01".to_owned()),
            last_date: Some("2026-05-02".to_owned()),
            active_days: 2,
            session_count: 4,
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
            views: Vec::new(),
            daily: None,
            agents: Vec::new(),
            sessions: None,
        };

        let full = super::report(&doc, super::RenderOptions::default(), None);
        let beta_pos = full.find("beta").unwrap();
        let gamma_pos = full.find("gamma").unwrap();
        let delta_pos = full.find("delta").unwrap();
        let alpha_pos = full.find("alpha").unwrap();
        assert!(beta_pos < gamma_pos && gamma_pos < delta_pos && delta_pos < alpha_pos);

        let top2 = super::report(&doc, super::RenderOptions::default(), NonZeroUsize::new(2));
        assert!(top2.contains("beta"));
        assert!(top2.contains("gamma"));
        assert!(!top2.contains("delta"));
        assert!(!top2.contains("alpha"));
        assert!(top2.contains("other (2 more)"));
        assert!(top2.contains("$0.25")); // 0.10 + 0.15 rolled into other
        assert!(top2.contains("$1.00")); // total conserved

        // Colorized table and visual text (with bars) must strip byte-for-byte to their plain counterparts.
        let opts_plain_bars =
            super::RenderOptions { color: false, bar_size: 10, compact: false, no_cost: false };
        let opts_color_bars = super::RenderOptions { color: true, ..opts_plain_bars };
        let plain_bars = super::report(&doc, opts_plain_bars, NonZeroUsize::new(2));
        let color_bars = super::report(&doc, opts_color_bars, NonZeroUsize::new(2));
        assert!(color_bars.contains('\u{1b}'));
        assert!(plain_bars.contains("BAR"));
        assert!(plain_bars.contains("SHARE"));
        assert!(plain_bars.contains('█'));
        assert_eq!(strip_ansi(&color_bars), plain_bars);

        let opts_color_table =
            super::RenderOptions { color: true, ..super::RenderOptions::default() };
        let color_table = super::report(&doc, opts_color_table, NonZeroUsize::new(2));
        assert!(color_table.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_table), top2);

        // Compact + --no-cost hides REQUESTS/INPUT/OUTPUT/COST columns and Estimate line.
        let compact_nocost = super::report(
            &doc,
            super::RenderOptions { color: false, bar_size: 0, compact: true, no_cost: true },
            None,
        );
        assert!(!compact_nocost.contains("REQUESTS"));
        assert!(!compact_nocost.contains("COST\n"));
        assert!(!compact_nocost.contains("Estimate  "));
        assert!(compact_nocost.contains("Coverage  "));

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
        let multi_top1 =
            super::report(&multi_doc, super::RenderOptions::default(), NonZeroUsize::new(1));
        assert!(multi_top1.contains("other (2 more)         -"));

        let md = super::report_markdown(&multi_doc, NonZeroUsize::new(1), false);
        assert!(md.starts_with("# urollup report\n"));
        assert!(md.contains("| VALUE | REQUESTS | INPUT | OUTPUT | TOTAL | COST |"));
        assert!(md.contains("| other (2 more) | - |"));
        assert!(md.contains("| **TOTAL** | **-** |"));
        assert!(!md.contains('\u{1b}'));

        let jsonl = super::report_jsonl(&multi_doc, false).expect("jsonl");
        let lines: Vec<serde_json::Value> = jsonl
            .lines()
            .map(|line| serde_json::from_str(line).expect("each jsonl line is valid JSON"))
            .collect();
        assert_eq!(lines[0]["record"], "summary");
        assert_eq!(lines.iter().filter(|line| line["record"] == "breakdown").count(), 3);

        let jsonl_no_cost = super::report_jsonl(&multi_doc, true).expect("jsonl no-cost");
        for line in jsonl_no_cost.lines() {
            let parsed: serde_json::Value = serde_json::from_str(line).unwrap();
            assert!(!line.contains("\"known_amounts\""), "known_amounts must be omitted: {parsed}");
        }

        // Unknown token counts (`None`) beside known siblings must show `-` in SHARE, never `0.0%`.
        let mut unknown_row = row("missing-usage", 1, 0, "0.00");
        unknown_row.tokens = TokenCounts::default();
        let mut unknown_breakdowns = BTreeMap::new();
        unknown_breakdowns
            .insert("project".to_owned(), vec![row("known", 1, 100, "0.10"), unknown_row]);
        let unknown_doc = ReportDocument { breakdowns: unknown_breakdowns, ..multi_doc };
        let unknown_text = super::report(
            &unknown_doc,
            super::RenderOptions { color: false, bar_size: 8, compact: false, no_cost: false },
            None,
        );
        let unknown_line = unknown_text
            .lines()
            .find(|line| line.contains("missing-usage"))
            .expect("missing-usage row");
        assert!(unknown_line.contains("░░░░░░░░"), "{unknown_line}");
        assert!(!unknown_line.contains("0.0%"), "unknown usage must not show 0.0%: {unknown_line}");
        assert!(unknown_line.contains("     -  missing-usage"), "{unknown_line}");
    }

    #[test]
    fn daily_and_sessions_ansi_strip_parity_compact_and_no_cost() {
        use urollup_core::query::{DailyDocument, DailyRow, DiagnosticSummary};

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let daily_doc = DailyDocument {
            schema_version: 2,
            query: QueryMetadata::new("daily", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            rows: vec![
                DailyRow {
                    date: Some("2026-05-01".to_owned()),
                    requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                    tokens: TokenCounts {
                        uncached_input: Some(100),
                        output: Some(50),
                        total: Some(150),
                        ..TokenCounts::default()
                    },
                    cost: CostSummary::default(),
                },
                DailyRow {
                    date: None,
                    requests: RequestCounts { owned: 1, ..RequestCounts::default() },
                    tokens: TokenCounts::default(),
                    cost: CostSummary::default(),
                },
            ],
            diagnostics: vec![DiagnosticSummary {
                code: "corrupted-line".to_owned(),
                count: 1,
                detail: "truncated record".to_owned(),
            }],
        };
        let plain_daily = super::daily(
            &daily_doc,
            super::RenderOptions { color: false, bar_size: 10, compact: false, no_cost: false },
        );
        let color_daily = super::daily(
            &daily_doc,
            super::RenderOptions { color: true, bar_size: 10, compact: false, no_cost: false },
        );
        assert!(color_daily.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_daily), plain_daily);

        let compact_daily = super::daily(
            &daily_doc,
            super::RenderOptions { color: false, bar_size: 0, compact: true, no_cost: true },
        );
        assert!(!compact_daily.contains("UNCACHED"));
        assert!(!compact_daily.contains("COST\n"));
        assert!(!compact_daily.contains("Estimate  "));

        let sessions_doc = SessionsDocument {
            schema_version: 2,
            query: QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            rows: vec![SessionRow {
                thread: Some("thr-1".to_owned()),
                session: Some("sess-1".to_owned()),
                agent: "codex".to_owned(),
                project: Some("demo".to_owned()),
                primary_model: Some("gpt-5".to_owned()),
                requests: RequestCounts { owned: 1, ..RequestCounts::default() },
                tokens: TokenCounts { total: Some(100), ..TokenCounts::default() },
                cost: CostSummary::default(),
                cache: urollup_core::query::CacheSummary::default(),
                first_date: Some("2026-05-01".to_owned()),
                last_date: Some("2026-05-01".to_owned()),
                undated_requests: 0,
                partial: false,
            }],
            diagnostics: Vec::new(),
        };
        let plain_sessions = super::sessions(
            &sessions_doc,
            super::RenderOptions { color: false, bar_size: 10, compact: false, no_cost: false },
            std::num::NonZeroUsize::new(1),
        );
        let color_sessions = super::sessions(
            &sessions_doc,
            super::RenderOptions { color: true, bar_size: 10, compact: false, no_cost: false },
            std::num::NonZeroUsize::new(1),
        );
        assert!(color_sessions.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_sessions), plain_sessions);

        let compact_sessions = super::sessions(
            &sessions_doc,
            super::RenderOptions { color: false, bar_size: 0, compact: true, no_cost: true },
            None,
        );
        assert!(!compact_sessions.contains("FIRST"));
        assert!(!compact_sessions.contains("STATUS"));
        assert!(!compact_sessions.contains("Estimate  "));
    }

    #[test]
    fn multi_view_full_report_ansi_strip_parity_and_combined_sessions_divider() {
        use std::collections::BTreeMap;
        use std::num::NonZeroUsize;
        use urollup_core::query::{
            AgentReportSection, AggregateTotals, CacheSummary, DailyRow, DailySection,
            DiagnosticSummary, ReportDocument, SessionsSection, SideTotals, SizeSummary,
        };

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let totals = AggregateTotals {
            requests: RequestCounts { owned: 2, ..RequestCounts::default() },
            tokens: TokenCounts { total: Some(200), ..TokenCounts::default() },
            unresolved: SideTotals::default(),
            possible: SideTotals::default(),
        };
        let daily_section = DailySection {
            total_days: 20,
            shown_days: 1,
            rows: vec![DailyRow {
                date: Some("2026-05-01".to_owned()),
                requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                tokens: TokenCounts { total: Some(200), ..TokenCounts::default() },
                cost: CostSummary::default(),
            }],
        };
        let diag = DiagnosticSummary {
            code: "corrupted-line".to_owned(),
            count: 1,
            detail: "bad record".to_owned(),
        };
        let doc = ReportDocument {
            schema_version: 2,
            query: QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            first_date: Some("2026-05-01".to_owned()),
            last_date: Some("2026-05-01".to_owned()),
            active_days: 1,
            session_count: 1,
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            cache: CacheSummary::default(),
            diagnostics: vec![diag.clone()],
            totals: totals.clone(),
            breakdowns: BTreeMap::new(),
            sizes: SizeSummary::default(),
            views: vec![
                "summary".to_owned(),
                "breakdowns".to_owned(),
                "daily".to_owned(),
                "agents".to_owned(),
                "sessions".to_owned(),
            ],
            daily: Some(daily_section.clone()),
            agents: vec![AgentReportSection {
                agent: "codex".to_owned(),
                first_date: Some("2026-05-01".to_owned()),
                last_date: Some("2026-05-01".to_owned()),
                active_days: 1,
                session_count: 1,
                coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
                pricing: PricingSummary::default(),
                cache: CacheSummary::default(),
                diagnostics: vec![diag],
                totals,
                breakdowns: BTreeMap::new(),
                sizes: SizeSummary::default(),
                daily: daily_section,
            }],
            sessions: Some(SessionsSection {
                rows: vec![SessionRow {
                    thread: Some("thr-1".to_owned()),
                    session: Some("sess-1".to_owned()),
                    agent: "codex".to_owned(),
                    project: Some("demo".to_owned()),
                    primary_model: Some("gpt-5".to_owned()),
                    requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(200), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                    cache: CacheSummary::default(),
                    first_date: Some("2026-05-01".to_owned()),
                    last_date: Some("2026-05-01".to_owned()),
                    undated_requests: 0,
                    partial: false,
                }],
            }),
        };
        let plain = super::report(
            &doc,
            super::RenderOptions { color: false, bar_size: 10, compact: false, no_cost: false },
            NonZeroUsize::new(5),
        );
        let colored = super::report(
            &doc,
            super::RenderOptions { color: true, bar_size: 10, compact: false, no_cost: false },
            NonZeroUsize::new(5),
        );
        assert!(colored.contains('\u{1b}'));
        assert_eq!(strip_ansi(&colored), plain);
        assert!(plain.contains("COMBINED SESSIONS"), "{plain}");
        assert!(plain.find("DIAGNOSTICS").unwrap() < plain.find("AGENT: CODEX").unwrap());

        let md = super::report_markdown(&doc, NonZeroUsize::new(5), false);
        assert!(md.contains("---\n\n## Combined Sessions\n"), "{md}");
        assert!(md.find("## Diagnostics").unwrap() < md.find("## Agent: Codex").unwrap());

        let jsonl = super::report_jsonl(&doc, false).expect("multi-view jsonl");
        let lines: Vec<serde_json::Value> =
            jsonl.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        let first = &lines[0];
        assert_eq!(first["first_date"], "2026-05-01");
        assert_eq!(first["last_date"], "2026-05-01");
        assert_eq!(first["active_days"], 1);
        assert_eq!(first["session_count"], 1);
        assert_eq!(first["daily_section"]["shown_days"], 1);
        assert_eq!(first["daily_section"]["total_days"], 20);
        let agent_line = lines.iter().find(|line| line["record"] == "agent_summary").unwrap();
        assert_eq!(agent_line["first_date"], "2026-05-01");
        assert_eq!(agent_line["last_date"], "2026-05-01");
        assert_eq!(agent_line["active_days"], 1);
        assert_eq!(agent_line["session_count"], 1);
        let session_line = lines.iter().find(|line| line["record"] == "session").unwrap();
        assert_eq!(session_line["primary_model"], "gpt-5");
        assert_eq!(session_line["cache"]["requests_with_known_cache"], 0);
    }

    fn strip_ansi(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut chars = input.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' && chars.peek() == Some(&'[') {
                let _ = chars.next();
                for esc in chars.by_ref() {
                    if esc == 'm' {
                        break;
                    }
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    #[test]
    fn share_formatting_and_bar_math_handle_extremes() {
        assert_eq!(super::format_share(None, 100), ("-".to_owned(), true));
        assert_eq!(super::format_share(Some(0), 0), ("-".to_owned(), true));
        assert_eq!(super::format_share(Some(0), 100), ("0.0%".to_owned(), true));
        assert_eq!(super::format_share(Some(1), 10_000), ("<0.1%".to_owned(), true));
        // 0.94% displays as "0.9%" and stays dimmed; 0.96% rounds to "1.0%" and is not dimmed.
        assert_eq!(super::format_share(Some(94), 10_000), ("0.9%".to_owned(), true));
        assert_eq!(super::format_share(Some(96), 10_000), ("1.0%".to_owned(), false));
        assert_eq!(super::format_share(Some(100), 100), ("100.0%".to_owned(), false));
        assert_eq!(super::format_share(Some(150), 100), ("100.0%".to_owned(), false));
        assert_eq!(super::format_share(Some(1), 2), ("50.0%".to_owned(), false));
        assert_eq!(super::bar_filled(None, 100, 10), 0);
        assert_eq!(super::bar_filled(Some(0), 100, 10), 0);
        assert_eq!(super::bar_filled(Some(50), 100, 0), 0);
        assert_eq!(super::bar_filled(Some(50), 100, 1), 1);
        assert_eq!(super::bar_filled(Some(50), 100, 10), 5);
        assert_eq!(super::bar_filled(Some(100), 100, 10), 10);
        assert_eq!(super::bar_filled(Some(200), 100, 10), 10);
        assert_eq!(
            super::bar_filled(Some(u64::MAX), u64::MAX, super::MAX_BAR_SIZE),
            super::MAX_BAR_SIZE
        );
    }

    #[test]
    fn markdown_cell_escaping_neutralizes_pipes_html_and_controls() {
        assert_eq!(super::escape_md_cell("a|b\nc\td"), "a\\|b c d");
        assert_eq!(super::escape_md_cell("<synthetic>"), "&lt;synthetic&gt;");
        assert_eq!(super::escape_md_cell("a\\|b"), "a\\\\\\|b");
    }
}
