//! Deterministic, aligned terminal-table rendering for milestone 0.1 reports.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroUsize;

use clap::builder::styling::{AnsiColor, Style as AnsiStyle};

use urollup_core::accounting::money::Decimal;
use urollup_core::query::{
    AgentReportSection, AggregateTotals, CacheSummary, CostSummary, CoverageSummary, DailyDocument,
    DailyRow, DailySection, DiagnosticSummary, GroupRow, PricingSummary, ReportDocument,
    RequestCounts, SessionRow, SessionsDocument, SizeSummary, TokenCounts,
};

const STYLE_HEADING: AnsiStyle = AnsiColor::Cyan.on_default().bold();
const STYLE_NAME: AnsiStyle = AnsiColor::BrightCyan.on_default().bold();
const STYLE_BAR: AnsiStyle = AnsiColor::Green.on_default();
const STYLE_COMPLETE: AnsiStyle = AnsiColor::Green.on_default().bold();
const STYLE_PARTIAL: AnsiStyle = AnsiColor::Yellow.on_default().bold();
const STYLE_DETAIL: AnsiStyle = AnsiColor::BrightBlack.on_default();
const STYLE_TOTAL: AnsiStyle = AnsiStyle::new().bold();
const MAX_LABEL_WIDTH: usize = 40;
const MAX_MODEL_WIDTH: usize = 24;
const FRACTIONAL_BLOCKS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];

/// Default share-bar width in cells for `--format text`.
pub(crate) const DEFAULT_TEXT_BAR_SIZE: usize = 10;
/// Maximum share-bar width accepted by `--bar-size` (matches `fdu::MAX_BAR_SIZE`).
pub(crate) const MAX_BAR_SIZE: usize = 4096;

/// Whether human output emits ANSI color escape sequences.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ColorMode {
    #[default]
    Plain,
    Ansi,
}

impl ColorMode {
    pub(crate) const fn from_bool(enabled: bool) -> Self {
        if enabled { Self::Ansi } else { Self::Plain }
    }

    const fn enabled(self) -> bool {
        matches!(self, Self::Ansi)
    }
}

/// Column density for human tables.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TableDensity {
    #[default]
    Standard,
    Compact,
}

impl TableDensity {
    pub(crate) const fn from_compact(compact: bool) -> Self {
        if compact { Self::Compact } else { Self::Standard }
    }

    const fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }
}

/// Human presentation controls; machine formats ignore `color`, `bar_size`, `density`, `exact`,
/// and `explicit_groups`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RenderOptions {
    pub(crate) color: ColorMode,
    pub(crate) bar_size: usize,
    pub(crate) density: TableDensity,
    pub(crate) no_cost: bool,
    pub(crate) exact: bool,
    pub(crate) explicit_groups: bool,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
}

enum Cell {
    Plain { text: String, style: Option<AnsiStyle> },
    Bar { eighths: usize, width: usize },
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

    fn bar(part: Option<u64>, scale: u64, width: usize) -> Self {
        Self::Bar { eighths: bar_eighths(part, scale, width), width }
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

    /// Whether this cell is a right-aligned numeric value with a trailing `+` lower-bound
    /// marker (such as `$142.50+` or `12.4M+`). Placing `+` in a 1-column overhang after
    /// the right-aligned column keeps all numeric digits and decimal points aligned.
    fn has_numeric_trailing_plus(&self, align: Align) -> bool {
        if !align_is_right(align) {
            return false;
        }
        match self {
            Self::Plain { text, .. } => text.strip_suffix('+').is_some_and(|body| {
                let digits_end = body.strip_suffix(['K', 'M', 'B', 'T', '%']).unwrap_or(body);
                digits_end.bytes().last().is_some_and(|byte| byte.is_ascii_digit())
            }),
            Self::Bar { .. } => false,
        }
    }

    fn write_padded(&self, output: &mut String, format: CellFormat) {
        let has_plus =
            format.row_kind == RowKind::Data && self.has_numeric_trailing_plus(format.align);
        let len = self.visible_width().saturating_sub(usize::from(has_plus));
        let pad = format.width.saturating_sub(len);
        match self {
            Self::Plain { text, style } => {
                let mut padded = String::with_capacity(text.len() + pad);
                match format.align {
                    Align::Left => {
                        padded.push_str(text);
                        if !format.omit_trailing_pad {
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
                    output.push_str(&paint(&padded, *style, format.color));
                } else {
                    output.push_str(&padded);
                }
                if format.plus_overhang && !has_plus && !format.omit_trailing_pad {
                    output.push(' ');
                }
            }
            Self::Bar { eighths, width: bar_width } => {
                let clamped = (*eighths).min(bar_width.saturating_mul(8));
                let full = clamped / 8;
                let rem = clamped % 8;
                let fractional = rem.checked_sub(1).and_then(|idx| FRACTIONAL_BLOCKS.get(idx));
                let filled_cells = full + usize::from(fractional.is_some());
                let empty = bar_width.saturating_sub(filled_cells);
                if align_is_right(format.align) {
                    for _ in 0..pad {
                        output.push(' ');
                    }
                }
                if format.color {
                    if filled_cells > 0 {
                        let mut filled_str = String::with_capacity(filled_cells * 3);
                        for _ in 0..full {
                            filled_str.push('█');
                        }
                        if let Some(&ch) = fractional {
                            filled_str.push(ch);
                        }
                        output.push_str(&paint(&filled_str, STYLE_BAR, true));
                    }
                    if empty > 0 {
                        output.push_str(&paint(&"░".repeat(empty), STYLE_BAR.dimmed(), true));
                    }
                } else {
                    for _ in 0..full {
                        output.push('█');
                    }
                    if let Some(&ch) = fractional {
                        output.push(ch);
                    }
                    for _ in 0..empty {
                        output.push('░');
                    }
                }
                if !align_is_right(format.align) && !format.omit_trailing_pad {
                    for _ in 0..pad {
                        output.push(' ');
                    }
                }
                if format.plus_overhang && !format.omit_trailing_pad {
                    output.push(' ');
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Header,
    Data,
}

#[derive(Clone, Copy)]
struct CellFormat {
    width: usize,
    align: Align,
    plus_overhang: bool,
    row_kind: RowKind,
    omit_trailing_pad: bool,
    color: bool,
}

const fn align_is_right(align: Align) -> bool {
    matches!(align, Align::Right)
}

fn bar_eighths(part: Option<u64>, scale: u64, width: usize) -> usize {
    let Some(part) = part else {
        return 0;
    };
    if scale == 0 || part == 0 || width == 0 {
        return 0;
    }
    let max_eighths = width.saturating_mul(8);
    if part >= scale {
        return max_eighths;
    }
    let scaled = u128::from(part).saturating_mul(max_eighths as u128).saturating_mul(2);
    let numerator = scaled.saturating_add(u128::from(scale));
    let denominator = u128::from(scale) * 2;
    let rounded = numerator / denominator;
    usize::try_from(rounded).unwrap_or(max_eighths).clamp(1, max_eighths)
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
        let mut plus_overhang = vec![false; cols];
        for row in self.rows.iter().chain(self.footer.iter()) {
            for (index, cell) in row.iter().enumerate().take(cols) {
                let align = self.align[index];
                let has_plus = cell.has_numeric_trailing_plus(align);
                let cell_width = cell.visible_width().saturating_sub(usize::from(has_plus));
                widths[index] = widths[index].max(cell_width);
                if has_plus {
                    plus_overhang[index] = true;
                }
            }
        }
        let header_cells: Vec<Cell> = self.headers.iter().map(|h| Cell::plain(*h)).collect();
        write_table_row(
            output,
            &header_cells,
            &widths,
            &self.align,
            &plus_overhang,
            RowKind::Header,
            color,
        );
        write_table_rule(output, &widths, &plus_overhang, color);
        for row in &self.rows {
            write_table_row(
                output,
                row,
                &widths,
                &self.align,
                &plus_overhang,
                RowKind::Data,
                color,
            );
        }
        if let Some(footer) = &self.footer {
            write_table_rule(output, &widths, &plus_overhang, color);
            write_table_row(
                output,
                footer,
                &widths,
                &self.align,
                &plus_overhang,
                RowKind::Data,
                color,
            );
        }
    }
}

fn write_table_row(
    output: &mut String,
    cells: &[Cell],
    widths: &[usize],
    align: &[Align],
    plus_overhang: &[bool],
    row_kind: RowKind,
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
        let omit_trailing_pad = index == last_non_empty;
        cell.write_padded(
            output,
            CellFormat {
                width: widths[index],
                align: align[index],
                plus_overhang: plus_overhang[index],
                row_kind,
                omit_trailing_pad,
                color,
            },
        );
    }
    output.push('\n');
}

fn write_table_rule(output: &mut String, widths: &[usize], plus_overhang: &[bool], color: bool) {
    let mut rule = String::new();
    let cols = widths.len();
    for (index, &width) in widths.iter().enumerate() {
        if index > 0 {
            rule.push_str("  ");
        }
        for _ in 0..width {
            rule.push('-');
        }
        if plus_overhang[index] && index + 1 < cols {
            rule.push(' ');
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
    first_date: Option<&'a str>,
    last_date: Option<&'a str>,
    active_days: u64,
    session_count: u64,
    totals: &'a AggregateTotals,
    pricing: &'a PricingSummary,
    cache: &'a CacheSummary,
    coverage: &'a CoverageSummary,
    sizes: &'a SizeSummary,
}

fn breakdown_rank(group: &str) -> u8 {
    match group {
        "agent" => 0,
        "model" => 1,
        "project" => 2,
        "effort" => 3,
        "account" => 4,
        _ => 5,
    }
}

fn ordered_breakdowns(
    breakdowns: &BTreeMap<String, Vec<GroupRow>>,
    explicit_groups: bool,
) -> Vec<(&str, &[GroupRow])> {
    let mut entries: Vec<(&str, &[GroupRow])> = breakdowns
        .iter()
        .filter(|(group, rows)| {
            explicit_groups
                || group.as_str() != "account"
                || rows.iter().any(|row| row.value != "unknown")
        })
        .map(|(group, rows)| (group.as_str(), rows.as_slice()))
        .collect();
    entries.sort_by(|(left, _), (right, _)| {
        breakdown_rank(left).cmp(&breakdown_rank(right)).then_with(|| left.cmp(right))
    });
    entries
}

fn format_period_summary(
    first_date: Option<&str>,
    last_date: Option<&str>,
    active_days: u64,
    session_count: u64,
    two_space_gap: bool,
) -> Option<(&'static str, String)> {
    let day_word = if active_days == 1 { "day" } else { "days" };
    let session_word = if session_count == 1 { "session" } else { "sessions" };
    let gap = if two_space_gap { "  " } else { " " };
    if let Some(first) = first_date {
        let last = last_date.unwrap_or(first);
        let dates = if first == last { first.to_owned() } else { format!("{first} .. {last}") };
        Some((
            "Period",
            format!(
                "{dates}{gap}({} active {day_word}, {} {session_word})",
                number(active_days),
                number(session_count),
            ),
        ))
    } else if session_count > 0 {
        Some(("Sessions", number(session_count)))
    } else {
        None
    }
}

fn format_averages(
    summary: SummaryBlocks<'_>,
    total_requests: u64,
    options: RenderOptions,
) -> Option<Vec<String>> {
    if total_requests == 0 {
        return None;
    }
    let total_tokens = summary.totals.tokens.total?;
    let avg_tokens = u64::try_from(
        (u128::from(total_tokens) * 2 + u128::from(total_requests))
            / (u128::from(total_requests) * 2),
    )
    .unwrap_or(u64::MAX);
    let mut parts = vec![format!("{} tok/req", format_tokens(avg_tokens, options.exact))];
    if !options.no_cost
        && summary.pricing.known_amounts.len() == 1
        && let Some((currency, &amount)) = summary.pricing.known_amounts.iter().next()
    {
        let unpriced_suffix = if summary.pricing.has_unpriced() { "+" } else { "" };
        if summary.active_days > 0 {
            let per_day = format_scaled_currency_quotient(currency, amount, 0, summary.active_days);
            parts.push(format!("{per_day}{unpriced_suffix}/day"));
        }
        if summary.pricing.priced_tokens > 0 {
            let per_million =
                format_scaled_currency_quotient(currency, amount, 6, summary.pricing.priced_tokens);
            parts.push(format!("{per_million}/M tok"));
        }
    }
    Some(parts)
}

fn write_summary_blocks(output: &mut String, summary: SummaryBlocks<'_>, options: RenderOptions) {
    let color = options.color.enabled();
    let total_requests = request_total(summary.totals.requests);
    let _ = writeln!(output, "{}", paint("TOTALS", STYLE_HEADING, color));
    if let Some((label, value)) = format_period_summary(
        summary.first_date,
        summary.last_date,
        summary.active_days,
        summary.session_count,
        true,
    ) {
        let _ = writeln!(output, "{label:<15}{value}");
    }
    if summary.totals.requests.ambiguous == 0 && summary.totals.requests.unknown == 0 {
        let _ = writeln!(output, "{:<15}{}", "Requests", number(total_requests));
    } else {
        let _ = writeln!(
            output,
            "{:<15}{} ({} owned, {} ambiguous, {} unknown)",
            "Requests",
            number(total_requests),
            number(summary.totals.requests.owned),
            number(summary.totals.requests.ambiguous),
            number(summary.totals.requests.unknown),
        );
    }
    write_tokens(output, &summary.totals.tokens, options.exact);
    if let Some(averages) = format_averages(summary, total_requests, options) {
        let _ = writeln!(output, "{:<15}{}", "Averages", averages.join("  "));
    }
    let _ = writeln!(output);
    write_pricing(output, summary.pricing, options);
    let _ = writeln!(output);
    write_cache(output, summary.cache, color);
    let _ = writeln!(output);
    write_coverage(output, summary.coverage, options);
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
        optional_tokens(summary.sizes.p50, options.exact),
        optional_tokens(summary.sizes.p90, options.exact),
        optional_tokens(summary.sizes.p99, options.exact),
        optional_tokens(summary.sizes.max, options.exact),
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
    let color = options.color.enabled();
    let compact = options.density.is_compact();
    for (group, rows) in ordered_breakdowns(breakdowns, options.explicit_groups) {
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
        if !compact {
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
                if !compact {
                    cells.push(Cell::metric(number(reqs)));
                    cells.push(Cell::metric(input(&row.tokens, options.exact)));
                    cells.push(Cell::metric(optional_tokens(row.tokens.output, options.exact)));
                }
                cells.push(Cell::metric(optional_tokens(row.tokens.total, options.exact)));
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
            if !compact {
                cells.push(Cell::metric(other_requests_cell));
                cells.push(Cell::metric(optional_tokens(other_input.value, options.exact)));
                cells.push(Cell::metric(optional_tokens(other_output.value, options.exact)));
            }
            cells.push(Cell::metric(optional_tokens(other_total.value, options.exact)));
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
            if !compact {
                footer.push(Cell::styled(footer_requests, STYLE_TOTAL));
                footer.push(Cell::styled(
                    optional_tokens(sum_input.value, options.exact),
                    STYLE_TOTAL,
                ));
                footer.push(Cell::styled(
                    optional_tokens(sum_output.value, options.exact),
                    STYLE_TOTAL,
                ));
            }
            footer.push(Cell::styled(optional_tokens(sum_total.value, options.exact), STYLE_TOTAL));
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
    let compact = options.density.is_compact();
    let mut columns = Vec::new();
    if show_bars {
        columns.push(("BAR", Align::Left));
        columns.push(("SHARE", Align::Right));
    }
    columns.push(("DATE", Align::Left));
    columns.push(("REQUESTS", Align::Right));
    if !compact {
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
    let peak_day_tokens: u64 = rows.iter().filter_map(|row| row.tokens.total).max().unwrap_or(0);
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
            cells.push(Cell::bar(row.tokens.total, peak_day_tokens, options.bar_size));
            cells.push(Cell::share(row.tokens.total, section_total_tokens));
        }
        cells.push(Cell::name(row.date.as_deref().unwrap_or("unknown")));
        cells.push(Cell::metric(number(reqs)));
        if !compact {
            cells.push(Cell::metric(optional_tokens(row.tokens.uncached_input, options.exact)));
            cells.push(Cell::metric(optional_tokens(row.tokens.cache_read, options.exact)));
            cells.push(Cell::metric(optional_tokens(row.tokens.cache_write, options.exact)));
            cells.push(Cell::metric(optional_tokens(row.tokens.output, options.exact)));
        }
        cells.push(Cell::metric(optional_tokens(row.tokens.total, options.exact)));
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
        if !compact {
            footer.push(Cell::styled(
                optional_tokens(sum_uncached.value, options.exact),
                STYLE_TOTAL,
            ));
            footer.push(Cell::styled(
                optional_tokens(sum_cache_read.value, options.exact),
                STYLE_TOTAL,
            ));
            footer.push(Cell::styled(
                optional_tokens(sum_cache_write.value, options.exact),
                STYLE_TOTAL,
            ));
            footer
                .push(Cell::styled(optional_tokens(sum_output.value, options.exact), STYLE_TOTAL));
        }
        footer.push(Cell::styled(optional_tokens(sum_total.value, options.exact), STYLE_TOTAL));
        if !options.no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(Cell::styled(footer_cost, STYLE_TOTAL));
        }
        table.set_footer(footer);
    }
    table.write_to(output, options.color.enabled());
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
    let compact = options.density.is_compact();
    let mut columns = Vec::new();
    if show_bars {
        columns.push(("BAR", Align::Left));
        columns.push(("SHARE", Align::Right));
    }
    columns.push(("SESSION", Align::Left));
    columns.push(("AGENT", Align::Left));
    columns.push(("PROJECT", Align::Left));
    if !compact {
        columns.push(("MODEL", Align::Left));
        columns.push(("FIRST", Align::Left));
        columns.push(("LAST", Align::Left));
        columns.push(("REQUESTS", Align::Right));
    }
    columns.push(("TOKENS", Align::Right));
    if !compact {
        columns.push(("CACHE", Align::Right));
    }
    if !options.no_cost {
        columns.push(("COST", Align::Right));
    }
    if !compact {
        columns.push(("STATUS", Align::Left));
    }
    let mut table = Table::new(&columns);
    let ordered = order_session_rows(rows, top);
    let visible_limit = top.map_or(ordered.len(), NonZeroUsize::get);
    let section_total_tokens: u64 =
        ordered.iter().filter_map(|row| row.tokens.total).fold(0_u64, u64::saturating_add);
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut sum_cache = CacheRollup::default();
    let mut sum_cost = CostRollup::default();
    let mut any_partial = false;
    let mut other_count = 0_u64;
    let mut other_requests = 0_u64;
    let mut other_tokens = OptionalSum::default();
    let mut other_cache = CacheRollup::default();
    let mut other_cost = CostRollup::default();
    let mut other_partial = false;
    for (index, row) in ordered.into_iter().enumerate() {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        sum_cache.add(&row.cache);
        sum_cost.add(&row.cost);
        any_partial |= row.partial;
        if index < visible_limit {
            // An unowned row is not a session, so it has no project to be unknown: `-`, as its
            // JSON row has no `project`. A thread whose project was not recorded is `unknown`.
            let project = match row.thread {
                None => "-",
                Some(_) => row.project.as_deref().unwrap_or("unknown"),
            };
            let model = row.primary_model.as_deref().unwrap_or("-");
            let mut cells = Vec::with_capacity(columns.len());
            if show_bars {
                cells.push(Cell::bar(row.tokens.total, section_total_tokens, options.bar_size));
                cells.push(Cell::share(row.tokens.total, section_total_tokens));
            }
            cells.push(Cell::name(display_session_id(row)));
            cells.push(Cell::plain(row.agent.clone()));
            cells.push(Cell::name(truncate_label(project, MAX_LABEL_WIDTH)));
            if !compact {
                cells.push(Cell::metric(truncate_label(model, MAX_MODEL_WIDTH)));
                cells.push(Cell::metric(row.first_date.as_deref().unwrap_or("-")));
                cells.push(Cell::metric(row.last_date.as_deref().unwrap_or("-")));
                cells.push(Cell::metric(number(reqs)));
            }
            cells.push(Cell::metric(optional_tokens(row.tokens.total, options.exact)));
            if !compact {
                cells.push(Cell::metric(format_cache_share(&row.cache)));
            }
            if !options.no_cost {
                cells.push(Cell::metric(format_cost(&row.cost)));
            }
            if !compact {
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
            other_cache.add(&row.cache);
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
        if !compact {
            cells.push(Cell::plain(String::new()));
            cells.push(Cell::plain(String::new()));
            cells.push(Cell::plain(String::new()));
            cells.push(Cell::metric(number(other_requests)));
        }
        cells.push(Cell::metric(optional_tokens(other_tokens.value, options.exact)));
        if !compact {
            cells.push(Cell::metric(other_cache.format()));
        }
        if !options.no_cost {
            cells.push(Cell::metric(other_cost.format()));
        }
        if !compact {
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
        if !compact {
            footer.push(Cell::plain(String::new()));
            footer.push(Cell::plain(String::new()));
            footer.push(Cell::plain(String::new()));
            footer.push(Cell::styled(number(sum_requests), STYLE_TOTAL));
        }
        footer.push(Cell::styled(optional_tokens(sum_tokens.value, options.exact), STYLE_TOTAL));
        if !compact {
            footer.push(Cell::styled(sum_cache.format(), STYLE_TOTAL));
        }
        if !options.no_cost {
            let footer_cost = match pricing_footer {
                Some(pricing) => format_amounts(&pricing.known_amounts, !pricing.has_unpriced()),
                None => sum_cost.format(),
            };
            footer.push(Cell::styled(footer_cost, STYLE_TOTAL));
        }
        if !compact {
            footer.push(if any_partial || !coverage_complete {
                Cell::styled("partial", STYLE_PARTIAL)
            } else {
                Cell::plain(String::new())
            });
        }
        table.set_footer(footer);
    }
    table.write_to(output, options.color.enabled());
}

fn write_agent_section(
    output: &mut String,
    section: &AgentReportSection,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
    leading_blank: &mut bool,
) {
    let color = options.color.enabled();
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
            first_date: section.first_date.as_deref(),
            last_date: section.last_date.as_deref(),
            active_days: section.active_days,
            session_count: section.session_count,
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
    let color = options.color.enabled();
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
                first_date: document.first_date.as_deref(),
                last_date: document.last_date.as_deref(),
                active_days: document.active_days,
                session_count: document.session_count,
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
        write_top_level_diagnostics(&mut output, &document.diagnostics, &document.agents, color);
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
    let color = options.color.enabled();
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
    write_coverage(&mut output, &document.coverage, options);
    write_diagnostics(&mut output, &document.diagnostics, color);
    output
}

pub(crate) fn sessions(
    document: &SessionsDocument,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
) -> String {
    let color = options.color.enabled();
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
    write_coverage(&mut output, &document.coverage, options);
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

#[derive(Default)]
struct CacheRollup {
    read: OptionalSum,
    input: OptionalSum,
}

impl CacheRollup {
    fn add(&mut self, cache: &CacheSummary) {
        if let (Some(read), Some(input)) = (cache.cache_read_tokens, cache.inclusive_input_tokens) {
            self.read.add(Some(read));
            self.input.add(Some(input));
        }
    }

    fn format(&self) -> String {
        format_cache_share_counts(self.read.value, self.input.value)
    }
}

fn format_cache_share_counts(read: Option<u64>, input: Option<u64>) -> String {
    match (read, input) {
        (Some(read), Some(input)) if input > 0 => {
            let tenths = (u128::from(read) * 2000 + u128::from(input)) / (u128::from(input) * 2);
            format!("{}.{}%", tenths / 10, tenths % 10)
        }
        _ => "-".to_owned(),
    }
}

fn format_cache_share(cache: &CacheSummary) -> String {
    format_cache_share_counts(cache.cache_read_tokens, cache.inclusive_input_tokens)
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
    if !query.projects.is_empty() {
        let _ = write!(output, "  Projects {}", query.projects.join(","));
    }
    if !query.exclude_projects.is_empty() {
        let _ = write!(output, "  Exclude projects {}", query.exclude_projects.join(","));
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
    if query.since.is_some()
        || query.until.is_some()
        || !query.agents.is_empty()
        || !query.projects.is_empty()
        || !query.exclude_projects.is_empty()
    {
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

fn write_tokens(output: &mut String, tokens: &TokenCounts, exact: bool) {
    let _ = writeln!(output, "Uncached input {}", optional_tokens(tokens.uncached_input, exact));
    let _ = writeln!(output, "Cache read     {}", optional_tokens(tokens.cache_read, exact));
    let _ = writeln!(output, "Cache write    {}", optional_tokens(tokens.cache_write, exact));
    let _ = writeln!(output, "Output         {}", optional_tokens(tokens.output, exact));
    let _ = writeln!(output, "Reasoning      {}", optional_tokens(tokens.reasoning, exact));
    let _ = writeln!(output, "Total tokens   {}", optional_tokens(tokens.total, exact));
}

fn format_pricing_token_coverage(pricing: &PricingSummary, exact: bool) -> String {
    let total_tokens = pricing.priced_tokens.saturating_add(pricing.unpriced_tokens);
    if total_tokens == 0 {
        return "(0 priced / 0 unpriced tokens)".to_owned();
    }
    let mut tenths = (u128::from(pricing.priced_tokens) * 2000 + u128::from(total_tokens))
        / (u128::from(total_tokens) * 2);
    if pricing.unpriced_tokens > 0 && tenths >= 1000 {
        tenths = 999;
    }
    format!(
        "({} / {} tokens, {}.{}%)",
        format_tokens(pricing.priced_tokens, exact),
        format_tokens(total_tokens, exact),
        tenths / 10,
        tenths % 10,
    )
}

fn write_pricing(output: &mut String, pricing: &PricingSummary, options: RenderOptions) {
    let _ = writeln!(
        output,
        "{}",
        paint("COST (list-price estimate)", STYLE_HEADING, options.color.enabled())
    );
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
    if !pricing.overrides.is_empty() {
        let entries: Vec<String> = pricing
            .overrides
            .iter()
            .map(|entry| {
                let short = entry.sha256.get(..12).unwrap_or(&entry.sha256);
                format!("{} (sha256:{short})", entry.version)
            })
            .collect();
        let _ = writeln!(output, "Overrides {}", entries.join(", "));
    }
    let total_priced = pricing.priced_requests.saturating_add(pricing.default_assumed_requests);
    let token_cov = format_pricing_token_coverage(pricing, options.exact);
    if pricing.default_assumed_requests > 0 {
        let _ = writeln!(
            output,
            "Coverage  {} priced ({} default-assumed)  {} partial  {} unpriced  {token_cov}",
            number(total_priced),
            number(pricing.default_assumed_requests),
            number(pricing.partially_priced_requests),
            number(pricing.unpriced_requests),
        );
    } else {
        let _ = writeln!(
            output,
            "Coverage  {} priced  {} partial  {} unpriced  {token_cov}",
            number(total_priced),
            number(pricing.partially_priced_requests),
            number(pricing.unpriced_requests),
        );
    }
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
    let share = format_cache_share(cache);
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

fn is_at_least_one_cent(whole: &str, frac: &str) -> bool {
    whole.bytes().any(|b| b != b'0')
        || frac.as_bytes().first().is_some_and(|&b| b != b'0')
        || frac.as_bytes().get(1).is_some_and(|&b| b != b'0')
}

fn format_currency_parts(currency: &str, whole: &str, frac: &str, is_zero: bool) -> String {
    let (rounded_whole, rounded_frac) = if is_zero {
        ("0".to_owned(), "00".to_owned())
    } else if is_at_least_one_cent(whole, frac) {
        round_half_up(whole, frac, 2)
    } else {
        let (w, f) = round_half_up(whole, frac, 4);
        if is_at_least_one_cent(&w, &f) { round_half_up(&w, &f, 2) } else { (w, f) }
    };
    let display = format!("{}.{rounded_frac}", insert_thousands_commas(&rounded_whole));
    if currency == "USD" { format!("${display}") } else { format!("{currency} {display}") }
}

fn format_decimal_currency(currency: &str, amount: Decimal) -> String {
    let text = amount.to_string();
    let (whole, frac) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let is_zero = whole.bytes().all(|b| b == b'0') && frac.bytes().all(|b| b == b'0');
    format_currency_parts(currency, whole, frac, is_zero)
}

/// Computes and formats `(amount * 10^decimal_shift) / divisor` using exact integer long
/// division to 5 fractional digits, then applies the uniform currency decimal rules.
fn format_scaled_currency_quotient(
    currency: &str,
    amount: Decimal,
    decimal_shift: usize,
    divisor: u64,
) -> String {
    if divisor == 0 {
        return format_currency_parts(currency, "0", "", true);
    }
    let text = amount.to_string();
    let (whole, frac) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let is_zero = whole.bytes().all(|b| b == b'0') && frac.bytes().all(|b| b == b'0');
    if is_zero {
        return format_currency_parts(currency, "0", "", true);
    }
    let take = decimal_shift.min(frac.len());
    let mut shifted_whole = String::with_capacity(whole.len().saturating_add(decimal_shift));
    shifted_whole.push_str(whole);
    shifted_whole.push_str(&frac[..take]);
    for _ in 0..decimal_shift.saturating_sub(frac.len()) {
        shifted_whole.push('0');
    }
    let shifted_frac = &frac[take..];

    let div = u128::from(divisor);
    let mut rem = 0_u128;
    let mut q_whole = String::new();
    for byte in shifted_whole.bytes() {
        rem = rem * 10 + u128::from(byte - b'0');
        let q = u8::try_from(rem / div).unwrap_or(0);
        rem %= div;
        if !q_whole.is_empty() || q > 0 {
            q_whole.push(char::from(b'0' + q));
        }
    }
    if q_whole.is_empty() {
        q_whole.push('0');
    }
    let mut q_frac = String::with_capacity(5);
    let frac_bytes = shifted_frac.as_bytes();
    for i in 0..5 {
        let digit = frac_bytes.get(i).copied().map_or(0, |b| b - b'0');
        rem = rem * 10 + u128::from(digit);
        let q = u8::try_from(rem / div).unwrap_or(0);
        rem %= div;
        q_frac.push(char::from(b'0' + q));
    }
    format_currency_parts(currency, &q_whole, &q_frac, false)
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

fn write_coverage(output: &mut String, coverage: &CoverageSummary, options: RenderOptions) {
    let color = options.color.enabled();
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
            optional_tokens(coverage.unowned_excluded.tokens.total, options.exact),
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
            let _ = write!(line, ", {} excluded tokens", format_tokens(tokens, options.exact));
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
    options: RenderOptions,
) {
    let total_requests = request_total(summary.totals.requests);
    let _ = writeln!(output, "\n{heading_prefix} Totals\n");
    if let Some((label, value)) = format_period_summary(
        summary.first_date,
        summary.last_date,
        summary.active_days,
        summary.session_count,
        false,
    ) {
        let _ = writeln!(output, "- **{label}:** {value}");
    }
    if summary.totals.requests.ambiguous == 0 && summary.totals.requests.unknown == 0 {
        let _ = writeln!(output, "- **Requests:** {}", number(total_requests));
    } else {
        let _ = writeln!(
            output,
            "- **Requests:** {} ({} owned, {} ambiguous, {} unknown)",
            number(total_requests),
            number(summary.totals.requests.owned),
            number(summary.totals.requests.ambiguous),
            number(summary.totals.requests.unknown),
        );
    }
    let _ = writeln!(
        output,
        "- **Tokens:** {} total ({} uncached input, {} cache read, {} cache write, {} output, {} reasoning)",
        optional_tokens(summary.totals.tokens.total, options.exact),
        optional_tokens(summary.totals.tokens.uncached_input, options.exact),
        optional_tokens(summary.totals.tokens.cache_read, options.exact),
        optional_tokens(summary.totals.tokens.cache_write, options.exact),
        optional_tokens(summary.totals.tokens.output, options.exact),
        optional_tokens(summary.totals.tokens.reasoning, options.exact),
    );
    if let Some(averages) = format_averages(summary, total_requests, options) {
        let _ = writeln!(output, "- **Averages:** {}", averages.join(" · "));
    }
    write_markdown_pricing(output, heading_prefix, summary.pricing, options);
    write_markdown_cache(output, heading_prefix, summary.cache);
    write_markdown_coverage(output, heading_prefix, summary.coverage, options);
    let _ = writeln!(output, "\n{heading_prefix} Request Sizes (inclusive input tokens)\n");
    let _ = writeln!(
        output,
        "- **Count:** {} · **p50:** {} · **p90:** {} · **p99:** {} · **max:** {}",
        number(summary.sizes.count),
        optional_tokens(summary.sizes.p50, options.exact),
        optional_tokens(summary.sizes.p90, options.exact),
        optional_tokens(summary.sizes.p99, options.exact),
        optional_tokens(summary.sizes.max, options.exact),
    );
}

fn write_markdown_breakdowns(
    output: &mut String,
    heading_prefix: &str,
    breakdowns: &BTreeMap<String, Vec<GroupRow>>,
    total_requests: u64,
    top: Option<NonZeroUsize>,
    options: RenderOptions,
) {
    let no_cost = options.no_cost;
    for (group, rows) in ordered_breakdowns(breakdowns, options.explicit_groups) {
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
                    input(&row.tokens, options.exact),
                    optional_tokens(row.tokens.output, options.exact),
                    optional_tokens(row.tokens.total, options.exact),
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
                optional_tokens(other_input.value, options.exact),
                optional_tokens(other_output.value, options.exact),
                optional_tokens(other_total.value, options.exact),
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
                format!("**{}**", optional_tokens(sum_input.value, options.exact)),
                format!("**{}**", optional_tokens(sum_output.value, options.exact)),
                format!("**{}**", optional_tokens(sum_total.value, options.exact)),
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
    options: RenderOptions,
) {
    let no_cost = options.no_cost;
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
            optional_tokens(row.tokens.uncached_input, options.exact),
            optional_tokens(row.tokens.cache_read, options.exact),
            optional_tokens(row.tokens.cache_write, options.exact),
            optional_tokens(row.tokens.output, options.exact),
            optional_tokens(row.tokens.total, options.exact),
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
            format!("**{}**", optional_tokens(sum_uncached.value, options.exact)),
            format!("**{}**", optional_tokens(sum_cache_read.value, options.exact)),
            format!("**{}**", optional_tokens(sum_cache_write.value, options.exact)),
            format!("**{}**", optional_tokens(sum_output.value, options.exact)),
            format!("**{}**", optional_tokens(sum_total.value, options.exact)),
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
    options: RenderOptions,
) {
    let no_cost = options.no_cost;
    let mut md_rows: Vec<Vec<String>> = Vec::new();
    let ordered = order_session_rows(rows, top);
    let visible_limit = top.map_or(ordered.len(), NonZeroUsize::get);
    let mut sum_requests = 0_u64;
    let mut sum_tokens = OptionalSum::default();
    let mut sum_cache = CacheRollup::default();
    let mut sum_cost = CostRollup::default();
    let mut any_partial = false;
    let mut other_count = 0_u64;
    let mut other_requests = 0_u64;
    let mut other_tokens = OptionalSum::default();
    let mut other_cache = CacheRollup::default();
    let mut other_cost = CostRollup::default();
    let mut other_partial = false;
    for (index, row) in ordered.into_iter().enumerate() {
        let reqs = request_total(row.requests);
        sum_requests = sum_requests.saturating_add(reqs);
        sum_tokens.add(row.tokens.total);
        sum_cache.add(&row.cache);
        sum_cost.add(&row.cost);
        any_partial |= row.partial;
        if index < visible_limit {
            let project = match row.thread {
                None => "-",
                Some(_) => row.project.as_deref().unwrap_or("unknown"),
            };
            let model = row.primary_model.as_deref().unwrap_or("-");
            let mut md_row = vec![
                escape_md_cell(&display_session_id(row)),
                escape_md_cell(&row.agent),
                escape_md_cell(&truncate_label(project, MAX_LABEL_WIDTH)),
                escape_md_cell(&truncate_label(model, MAX_MODEL_WIDTH)),
                escape_md_cell(row.first_date.as_deref().unwrap_or("-")),
                escape_md_cell(row.last_date.as_deref().unwrap_or("-")),
                number(reqs),
                optional_tokens(row.tokens.total, options.exact),
                format_cache_share(&row.cache),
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
            other_cache.add(&row.cache);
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
            String::new(),
            number(other_requests),
            optional_tokens(other_tokens.value, options.exact),
            other_cache.format(),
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
            String::new(),
            format!("**{}**", number(sum_requests)),
            format!("**{}**", optional_tokens(sum_tokens.value, options.exact)),
            format!("**{}**", sum_cache.format()),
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
        ("MODEL", Align::Left),
        ("FIRST", Align::Left),
        ("LAST", Align::Left),
        ("REQUESTS", Align::Right),
        ("TOKENS", Align::Right),
        ("CACHE", Align::Right),
    ];
    if !no_cost {
        columns.push(("COST", Align::Right));
    }
    columns.push(("STATUS", Align::Left));
    write_markdown_table(output, &columns, &md_rows);
}

pub(crate) fn report_markdown(
    document: &ReportDocument,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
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
                first_date: document.first_date.as_deref(),
                last_date: document.last_date.as_deref(),
                active_days: document.active_days,
                session_count: document.session_count,
                totals: &document.totals,
                pricing: &document.pricing,
                cache: &document.cache,
                coverage: &document.coverage,
                sizes: &document.sizes,
            },
            options,
        );
    }
    if view_enabled(document, "breakdowns") {
        write_markdown_breakdowns(
            &mut output,
            "##",
            &document.breakdowns,
            total_requests,
            top,
            options,
        );
    }
    if view_enabled(document, "daily")
        && let Some(daily_section) = &document.daily
    {
        let _ = writeln!(output, "\n## {}\n", daily_section_markdown_heading(daily_section));
        write_markdown_daily_table(&mut output, &daily_section.rows, None, options);
    }
    let rendered_agents = view_enabled(document, "agents") && !document.agents.is_empty();
    if rendered_agents && view_enabled(document, "summary") {
        write_markdown_top_level_diagnostics(
            &mut output,
            "##",
            &document.diagnostics,
            &document.agents,
        );
    }
    if view_enabled(document, "agents") {
        for section in &document.agents {
            let _ = writeln!(output, "\n---\n\n## Agent: {}", capitalize_group(&section.agent));
            write_markdown_summary_blocks(
                &mut output,
                "###",
                SummaryBlocks {
                    first_date: section.first_date.as_deref(),
                    last_date: section.last_date.as_deref(),
                    active_days: section.active_days,
                    session_count: section.session_count,
                    totals: &section.totals,
                    pricing: &section.pricing,
                    cache: &section.cache,
                    coverage: &section.coverage,
                    sizes: &section.sizes,
                },
                options,
            );
            write_markdown_breakdowns(
                &mut output,
                "###",
                &section.breakdowns,
                request_total(section.totals.requests),
                top,
                options,
            );
            if !section.daily.rows.is_empty() {
                let _ =
                    writeln!(output, "\n### {}\n", daily_section_markdown_heading(&section.daily));
                write_markdown_daily_table(&mut output, &section.daily.rows, None, options);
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
            options,
        );
    }
    if !rendered_agents {
        write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    }
    output
}

pub(crate) fn daily_markdown(document: &DailyDocument, options: RenderOptions) -> String {
    let mut output = String::new();
    write_markdown_query_header(&mut output, "# urollup daily", &document.query);
    let _ = writeln!(output);
    write_markdown_daily_table(&mut output, &document.rows, Some(&document.pricing), options);
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, "##", &document.pricing, options);
    write_markdown_coverage(&mut output, "##", &document.coverage, options);
    write_markdown_diagnostics(&mut output, "##", &document.diagnostics);
    output
}

pub(crate) fn sessions_markdown(
    document: &SessionsDocument,
    options: RenderOptions,
    top: Option<NonZeroUsize>,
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
        options,
    );
    if document.rows.is_empty() && document.coverage.complete && document.diagnostics.is_empty() {
        let _ = writeln!(output);
        write_empty_hint(&mut output, &document.query);
    }
    write_markdown_pricing(&mut output, "##", &document.pricing, options);
    write_markdown_coverage(&mut output, "##", &document.coverage, options);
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
    if !query.projects.is_empty() {
        let _ = write!(output, " · **Projects:** `{}`", query.projects.join(","));
    }
    if !query.exclude_projects.is_empty() {
        let _ = write!(output, " · **Exclude projects:** `{}`", query.exclude_projects.join(","));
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
    options: RenderOptions,
) {
    let _ = writeln!(output, "\n{heading_prefix} Cost (list-price estimate)\n");
    let stale_note = if pricing.stale { "; stale" } else { "" };
    if options.no_cost {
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
    if !pricing.overrides.is_empty() {
        let entries: Vec<String> = pricing
            .overrides
            .iter()
            .map(|entry| {
                let short = entry.sha256.get(..12).unwrap_or(&entry.sha256);
                format!("`{}` (`sha256:{short}`)", entry.version)
            })
            .collect();
        let _ = writeln!(output, "- **Overrides:** {}", entries.join(", "));
    }
    let total_priced = pricing.priced_requests.saturating_add(pricing.default_assumed_requests);
    let token_cov = format_pricing_token_coverage(pricing, options.exact);
    if pricing.default_assumed_requests > 0 {
        let _ = writeln!(
            output,
            "- **Coverage:** {} priced ({} default-assumed) · {} partial · {} unpriced {token_cov}",
            number(total_priced),
            number(pricing.default_assumed_requests),
            number(pricing.partially_priced_requests),
            number(pricing.unpriced_requests),
        );
    } else {
        let _ = writeln!(
            output,
            "- **Coverage:** {} priced · {} partial · {} unpriced {token_cov}",
            number(total_priced),
            number(pricing.partially_priced_requests),
            number(pricing.unpriced_requests),
        );
    }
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
    let share = format_cache_share(cache);
    let _ = writeln!(
        output,
        "- **Requests:** {} cache-read · {} cache-write ({} known / {} unknown cache) · **Read share:** {share}",
        number(cache.requests_with_cache_read),
        number(cache.requests_with_cache_write),
        number(cache.requests_with_known_cache),
        number(cache.requests_with_unknown_cache),
    );
}

fn write_markdown_coverage(
    output: &mut String,
    heading_prefix: &str,
    coverage: &CoverageSummary,
    options: RenderOptions,
) {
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
            optional_tokens(coverage.unowned_excluded.tokens.total, options.exact),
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
            let _ = write!(line, ", {} excluded tokens", format_tokens(tokens, options.exact));
        }
        let _ = writeln!(output, "{line}");
    }
}

fn diagnostics_covered_by_agents(
    diagnostics: &[DiagnosticSummary],
    agents: &[AgentReportSection],
) -> Option<usize> {
    let mut agent_counts: BTreeMap<&str, u64> = BTreeMap::new();
    let mut agents_with_diags = 0_usize;
    for section in agents {
        if !section.diagnostics.is_empty() {
            agents_with_diags += 1;
        }
        for diag in &section.diagnostics {
            let entry = agent_counts.entry(diag.code.as_str()).or_insert(0);
            *entry = entry.saturating_add(diag.count);
        }
    }
    let all_covered = diagnostics
        .iter()
        .all(|diag| agent_counts.get(diag.code.as_str()).copied() == Some(diag.count));
    (all_covered && agents_with_diags > 0).then_some(agents_with_diags)
}

fn diagnostics_rollup_notice(code_count: usize, agent_count: usize) -> String {
    let code_word = if code_count == 1 { "code" } else { "codes" };
    let agent_word = if agent_count == 1 { "agent" } else { "agents" };
    format!(
        "{} {code_word} across {} {agent_word} (see per-agent sections below)",
        number(code_count as u64),
        number(agent_count as u64),
    )
}

fn write_markdown_top_level_diagnostics(
    output: &mut String,
    heading_prefix: &str,
    diagnostics: &[DiagnosticSummary],
    agents: &[AgentReportSection],
) {
    if diagnostics.is_empty() {
        return;
    }
    if let Some(agent_count) = diagnostics_covered_by_agents(diagnostics, agents) {
        let _ = writeln!(output, "\n{heading_prefix} Diagnostics\n");
        let _ = writeln!(output, "- {}", diagnostics_rollup_notice(diagnostics.len(), agent_count));
    } else {
        write_markdown_diagnostics(output, heading_prefix, diagnostics);
    }
}

fn write_markdown_diagnostics(
    output: &mut String,
    heading_prefix: &str,
    diagnostics: &[DiagnosticSummary],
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

fn write_top_level_diagnostics(
    output: &mut String,
    diagnostics: &[DiagnosticSummary],
    agents: &[AgentReportSection],
    color: bool,
) {
    if diagnostics.is_empty() {
        return;
    }
    if let Some(agent_count) = diagnostics_covered_by_agents(diagnostics, agents) {
        let _ = writeln!(output);
        let _ = writeln!(output, "{}", paint("DIAGNOSTICS", STYLE_HEADING, color));
        let _ = writeln!(output, "{}", diagnostics_rollup_notice(diagnostics.len(), agent_count));
    } else {
        write_diagnostics(output, diagnostics, color);
    }
}

fn write_diagnostics(output: &mut String, diagnostics: &[DiagnosticSummary], color: bool) {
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

fn input(tokens: &TokenCounts, exact: bool) -> String {
    optional_tokens(inclusive_input_value(tokens), exact)
}

fn format_tokens(value: u64, exact: bool) -> String {
    const UNITS: [(u128, char); 4] =
        [(1_000, 'K'), (1_000_000, 'M'), (1_000_000_000, 'B'), (1_000_000_000_000, 'T')];
    if exact || value < 10_000 {
        return number(value);
    }
    let v = u128::from(value);
    for (index, &(unit, suffix)) in UNITS.iter().enumerate() {
        if let Some(&(_, next_suffix)) = UNITS.get(index + 1) {
            if v >= unit * 1_000 {
                continue;
            }
            if v < unit * 10 {
                let hundredths = (v * 100 + unit / 2) / unit;
                if hundredths < 1_000 {
                    return format!("{}.{:02}{suffix}", hundredths / 100, hundredths % 100);
                }
                return format!("10.0{suffix}");
            }
            let tenths = (v * 10 + unit / 2) / unit;
            if tenths < 10_000 {
                return format!("{}.{}{suffix}", tenths / 10, tenths % 10);
            }
            return format!("1.00{next_suffix}");
        }
        if v < unit * 10 {
            let hundredths = (v * 100 + unit / 2) / unit;
            if hundredths < 1_000 {
                return format!("{}.{:02}{suffix}", hundredths / 100, hundredths % 100);
            }
            return format!("10.0{suffix}");
        }
        let tenths = (v * 10 + unit / 2) / unit;
        return format!("{}.{}{suffix}", tenths / 10, tenths % 10);
    }
    number(value)
}

fn optional_tokens(value: Option<u64>, exact: bool) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format_tokens(v, exact))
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
        assert_eq!(super::format_decimal_currency("EUR", dec("0")), "EUR 0.00");
        assert_eq!(super::format_decimal_currency("USD", dec("0.00001")), "$0.0000");
        assert_eq!(super::format_decimal_currency("USD", dec("0.0042")), "$0.0042");
        assert_eq!(super::format_decimal_currency("USD", dec("0.00425")), "$0.0043");
        assert_eq!(super::format_decimal_currency("USD", dec("0.00994")), "$0.0099");
        assert_eq!(super::format_decimal_currency("USD", dec("0.00995")), "$0.01");
        assert_eq!(super::format_decimal_currency("USD", dec("0.00999")), "$0.01");
        assert_eq!(super::format_decimal_currency("USD", dec("0.01")), "$0.01");
        assert_eq!(super::format_decimal_currency("USD", dec("0.0395985")), "$0.04");
        assert_eq!(super::format_decimal_currency("USD", dec("0.066")), "$0.07");
        assert_eq!(super::format_decimal_currency("USD", dec("0.14875")), "$0.15");
        assert_eq!(super::format_decimal_currency("USD", dec("0.184")), "$0.18");
        assert_eq!(super::format_decimal_currency("USD", dec("0.99999")), "$1.00");
        assert_eq!(super::format_decimal_currency("USD", dec("1.5")), "$1.50");
        assert_eq!(super::format_decimal_currency("USD", dec("2.124")), "$2.12");
        assert_eq!(super::format_decimal_currency("USD", dec("9.99999")), "$10.00");
        assert_eq!(super::format_decimal_currency("USD", dec("10.005")), "$10.01");
        assert_eq!(super::format_decimal_currency("USD", dec("23.124")), "$23.12");
        assert_eq!(super::format_decimal_currency("USD", dec("1600.2421")), "$1,600.24");
        assert_eq!(super::format_decimal_currency("USD", dec("123456.784")), "$123,456.78");
        assert_eq!(super::format_decimal_currency("EUR", dec("0.25")), "EUR 0.25");
        assert_eq!(super::format_decimal_currency("EUR", dec("1234.567")), "EUR 1,234.57");

        // Exact scaled quotient formatting (daily average, $/M tok, and boundary divisors).
        assert_eq!(
            super::format_scaled_currency_quotient("USD", dec("12000.00"), 0, 30),
            "$400.00"
        );
        assert_eq!(
            super::format_scaled_currency_quotient("USD", dec("12000.00"), 6, 24_000_000_000),
            "$0.50"
        );
        assert_eq!(super::format_scaled_currency_quotient("USD", dec("0.0199"), 0, 2), "$0.01");
        assert_eq!(super::format_scaled_currency_quotient("USD", dec("0.0084"), 0, 2), "$0.0042");
        assert_eq!(super::format_scaled_currency_quotient("USD", dec("0"), 6, 1000), "$0.00");
        assert_eq!(super::format_scaled_currency_quotient("USD", dec("10"), 0, 0), "$0.00");
        assert_eq!(
            super::format_scaled_currency_quotient("USD", dec("10"), 0, u64::MAX),
            "$0.0000"
        );
        assert_eq!(super::format_scaled_currency_quotient("EUR", dec("10"), 0, 3), "EUR 3.33");
    }

    #[test]
    fn formats_tokens_with_human_scaling_exact_override_and_rounding_promotions() {
        assert_eq!(super::format_tokens(0, false), "0");
        assert_eq!(super::format_tokens(789, false), "789");
        assert_eq!(super::format_tokens(2_930, false), "2,930");
        assert_eq!(super::format_tokens(9_999, false), "9,999");
        assert_eq!(super::format_tokens(10_000, false), "10.0K");
        assert_eq!(super::format_tokens(164_449, false), "164.4K");
        assert_eq!(super::format_tokens(164_450, false), "164.5K");
        assert_eq!(super::format_tokens(999_949, false), "999.9K");
        assert_eq!(super::format_tokens(999_950, false), "1.00M");
        assert_eq!(super::format_tokens(1_234_567, false), "1.23M");
        assert_eq!(super::format_tokens(1_235_000, false), "1.24M");
        assert_eq!(super::format_tokens(9_994_999, false), "9.99M");
        assert_eq!(super::format_tokens(9_995_000, false), "10.0M");
        assert_eq!(super::format_tokens(456_700_000, false), "456.7M");
        assert_eq!(super::format_tokens(999_949_999, false), "999.9M");
        assert_eq!(super::format_tokens(999_950_000, false), "1.00B");
        assert_eq!(super::format_tokens(4_560_000_000, false), "4.56B");
        assert_eq!(super::format_tokens(250_000_000_000, false), "250.0B");
        assert_eq!(super::format_tokens(999_949_999_999, false), "999.9B");
        assert_eq!(super::format_tokens(999_950_000_000, false), "1.00T");
        assert_eq!(super::format_tokens(1_000_000_000_000, false), "1.00T");
        assert_eq!(super::format_tokens(9_995_000_000_000, false), "10.0T");
        assert_eq!(super::format_tokens(12_340_000_000_000, false), "12.3T");
        assert_eq!(super::format_tokens(u64::MAX, false), "18446744.1T");

        // `--exact` preserves full comma-separated integers at every magnitude.
        assert_eq!(super::format_tokens(10_000, true), "10,000");
        assert_eq!(super::format_tokens(999_950, true), "999,950");
        assert_eq!(super::format_tokens(250_000_000_000, true), "250,000,000,000");
        assert_eq!(super::format_tokens(u64::MAX, true), "18,446,744,073,709,551,615");
        assert_eq!(super::optional_tokens(None, false), "-");
        assert_eq!(super::optional_tokens(Some(12_345), false), "12.3K");
        assert_eq!(super::optional_tokens(Some(12_345), true), "12,345");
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
            source_path: None,
            source_paths: Vec::new(),
            parent_thread: None,
            parent_session: None,
            meta: None,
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
            "SESSION        AGENT   PROJECT  MODEL  FIRST       LAST        REQUESTS  TOKENS  CACHE  COST  STATUS"
        ));
        assert!(table.contains(
            "unowned        claude  -        -      2026-09-04  2026-09-05         1       5      -     -"
        ));
        assert!(table.contains(
            "00000000…0001  claude  unknown  -      2026-09-04  2026-09-05         1       5      -     -"
        ));
        assert!(table.contains(
            "00000000…0002  claude  project  -      2026-09-04  2026-09-05         1       5      -     -"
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

        let md_top1 = super::sessions_markdown(
            &document,
            super::RenderOptions::default(),
            std::num::NonZeroUsize::new(1),
        );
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
            super::RenderOptions { bar_size: 10, ..super::RenderOptions::default() };
        let opts_color_bars =
            super::RenderOptions { color: super::ColorMode::Ansi, ..opts_plain_bars };
        let plain_bars = super::report(&doc, opts_plain_bars, NonZeroUsize::new(2));
        let color_bars = super::report(&doc, opts_color_bars, NonZeroUsize::new(2));
        assert!(color_bars.contains('\u{1b}'));
        assert!(plain_bars.contains("BAR"));
        assert!(plain_bars.contains("SHARE"));
        assert!(plain_bars.contains('█'));
        assert_eq!(strip_ansi(&color_bars), plain_bars);

        let opts_color_table = super::RenderOptions {
            color: super::ColorMode::Ansi,
            ..super::RenderOptions::default()
        };
        let color_table = super::report(&doc, opts_color_table, NonZeroUsize::new(2));
        assert!(color_table.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_table), top2);

        // Compact + --no-cost hides REQUESTS/INPUT/OUTPUT/COST columns and Estimate line.
        let compact_nocost = super::report(
            &doc,
            super::RenderOptions {
                density: super::TableDensity::Compact,
                no_cost: true,
                ..super::RenderOptions::default()
            },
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

        let md = super::report_markdown(
            &multi_doc,
            super::RenderOptions::default(),
            NonZeroUsize::new(1),
        );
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
            super::RenderOptions { bar_size: 8, ..super::RenderOptions::default() },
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
            super::RenderOptions { bar_size: 10, ..super::RenderOptions::default() },
        );
        let color_daily = super::daily(
            &daily_doc,
            super::RenderOptions {
                color: super::ColorMode::Ansi,
                bar_size: 10,
                ..super::RenderOptions::default()
            },
        );
        assert!(color_daily.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_daily), plain_daily);

        let compact_daily = super::daily(
            &daily_doc,
            super::RenderOptions {
                density: super::TableDensity::Compact,
                no_cost: true,
                ..super::RenderOptions::default()
            },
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
                source_path: None,
                source_paths: Vec::new(),
                parent_thread: None,
                parent_session: None,
                meta: None,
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
            super::RenderOptions { bar_size: 10, ..super::RenderOptions::default() },
            std::num::NonZeroUsize::new(1),
        );
        let color_sessions = super::sessions(
            &sessions_doc,
            super::RenderOptions {
                color: super::ColorMode::Ansi,
                bar_size: 10,
                ..super::RenderOptions::default()
            },
            std::num::NonZeroUsize::new(1),
        );
        assert!(color_sessions.contains('\u{1b}'));
        assert_eq!(strip_ansi(&color_sessions), plain_sessions);

        let compact_sessions = super::sessions(
            &sessions_doc,
            super::RenderOptions {
                density: super::TableDensity::Compact,
                no_cost: true,
                ..super::RenderOptions::default()
            },
            None,
        );
        assert!(!compact_sessions.contains("MODEL"));
        assert!(!compact_sessions.contains("FIRST"));
        assert!(!compact_sessions.contains("CACHE"));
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
                    source_path: None,
                    source_paths: Vec::new(),
                    parent_thread: None,
                    parent_session: None,
                    meta: None,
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
            super::RenderOptions { bar_size: 10, ..super::RenderOptions::default() },
            NonZeroUsize::new(5),
        );
        let colored = super::report(
            &doc,
            super::RenderOptions {
                color: super::ColorMode::Ansi,
                bar_size: 10,
                ..super::RenderOptions::default()
            },
            NonZeroUsize::new(5),
        );
        assert!(colored.contains('\u{1b}'));
        assert_eq!(strip_ansi(&colored), plain);
        assert!(plain.contains("COMBINED SESSIONS"), "{plain}");
        assert!(plain.find("DIAGNOSTICS").unwrap() < plain.find("AGENT: CODEX").unwrap());
        assert!(
            plain.contains("1 code across 1 agent (see per-agent sections below)"),
            "covered top-level diagnostics must collapse to notice:\n{plain}"
        );

        let md =
            super::report_markdown(&doc, super::RenderOptions::default(), NonZeroUsize::new(5));
        assert!(md.contains("---\n\n## Combined Sessions\n"), "{md}");
        assert!(md.find("## Diagnostics").unwrap() < md.find("## Agent: Codex").unwrap());
        assert!(md.contains("- 1 code across 1 agent (see per-agent sections below)"), "{md}");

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
        assert_eq!(super::bar_eighths(None, 100, 10), 0);
        assert_eq!(super::bar_eighths(Some(0), 100, 10), 0);
        assert_eq!(super::bar_eighths(Some(50), 100, 0), 0);
        assert_eq!(super::bar_eighths(Some(1), 1_000_000, 10), 1);
        assert_eq!(super::bar_eighths(Some(50), 100, 1), 4);
        assert_eq!(super::bar_eighths(Some(50), 100, 10), 40);
        assert_eq!(super::bar_eighths(Some(100), 100, 10), 80);
        assert_eq!(super::bar_eighths(Some(200), 100, 10), 80);
        assert_eq!(
            super::bar_eighths(Some(u64::MAX), u64::MAX, super::MAX_BAR_SIZE),
            super::MAX_BAR_SIZE * 8
        );
    }

    #[test]
    fn markdown_cell_escaping_neutralizes_pipes_html_and_controls() {
        assert_eq!(super::escape_md_cell("a|b\nc\td"), "a\\|b c d");
        assert_eq!(super::escape_md_cell("<synthetic>"), "&lt;synthetic&gt;");
        assert_eq!(super::escape_md_cell("a\\|b"), "a\\\\\\|b");
    }

    #[test]
    fn breakdowns_follow_analytical_order_and_smart_account_suppression() {
        use std::collections::BTreeMap;
        use urollup_core::query::{
            AggregateTotals, CacheSummary, GroupRow, ReportDocument, SideTotals, SizeSummary,
        };

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let make_row = |group: &str, value: &str, tokens: u64| GroupRow {
            group: group.to_owned(),
            value: value.to_owned(),
            requests: RequestCounts { owned: 1, ..RequestCounts::default() },
            tokens: TokenCounts { total: Some(tokens), ..TokenCounts::default() },
            cost: CostSummary::default(),
        };
        let mut breakdowns = BTreeMap::new();
        breakdowns.insert("account".to_owned(), vec![make_row("account", "unknown", 100)]);
        breakdowns.insert("agent".to_owned(), vec![make_row("agent", "codex", 100)]);
        breakdowns.insert("effort".to_owned(), vec![make_row("effort", "high", 100)]);
        breakdowns.insert("model".to_owned(), vec![make_row("model", "gpt-5", 100)]);
        breakdowns.insert("project".to_owned(), vec![make_row("project", "demo", 100)]);
        breakdowns.insert("z_custom".to_owned(), vec![make_row("z_custom", "val", 100)]);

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
            diagnostics: Vec::new(),
            breakdowns: breakdowns.clone(),
            sizes: SizeSummary::default(),
            totals: AggregateTotals {
                requests: RequestCounts { owned: 1, ..RequestCounts::default() },
                tokens: TokenCounts { total: Some(100), ..TokenCounts::default() },
                unresolved: SideTotals::default(),
                possible: SideTotals::default(),
            },
            views: Vec::new(),
            daily: None,
            agents: Vec::new(),
            sessions: None,
        };

        // Default (`explicit_groups = false`): analytical order and all-unknown account suppressed.
        let text = super::report(&doc, super::RenderOptions::default(), None);
        assert!(!text.contains("ACCOUNT BREAKDOWN"), "{text}");
        let agent_i = text.find("AGENT BREAKDOWN").unwrap();
        let model_i = text.find("MODEL BREAKDOWN").unwrap();
        let project_i = text.find("PROJECT BREAKDOWN").unwrap();
        let effort_i = text.find("EFFORT BREAKDOWN").unwrap();
        let custom_i = text.find("Z_CUSTOM BREAKDOWN").unwrap();
        assert!(agent_i < model_i && model_i < project_i && project_i < effort_i);
        assert!(effort_i < custom_i);

        let md = super::report_markdown(&doc, super::RenderOptions::default(), None);
        assert!(!md.contains("## Account Breakdown"), "{md}");
        let md_agent = md.find("## Agent Breakdown").unwrap();
        let md_model = md.find("## Model Breakdown").unwrap();
        let md_project = md.find("## Project Breakdown").unwrap();
        let md_effort = md.find("## Effort Breakdown").unwrap();
        let md_custom = md.find("## Z_custom Breakdown").unwrap();
        assert!(md_agent < md_model && md_model < md_project && md_project < md_effort);
        assert!(md_effort < md_custom);

        // Explicit `--group-by account` keeps all-unknown ACCOUNT breakdown after effort.
        let explicit_opts =
            super::RenderOptions { explicit_groups: true, ..super::RenderOptions::default() };
        let explicit_text = super::report(&doc, explicit_opts, None);
        let acct_i = explicit_text.find("ACCOUNT BREAKDOWN").unwrap();
        assert!(explicit_text.find("EFFORT BREAKDOWN").unwrap() < acct_i);
        assert!(acct_i < explicit_text.find("Z_CUSTOM BREAKDOWN").unwrap());

        let explicit_md = super::report_markdown(&doc, explicit_opts, None);
        assert!(explicit_md.contains("## Account Breakdown"), "{explicit_md}");

        // Any non-unknown account keeps ACCOUNT breakdown even when `explicit_groups = false`.
        let mut known_breakdowns = breakdowns;
        known_breakdowns.insert(
            "account".to_owned(),
            vec![make_row("account", "unknown", 40), make_row("account", "work-acct", 60)],
        );
        let known_doc = ReportDocument { breakdowns: known_breakdowns, ..doc };
        let known_text = super::report(&known_doc, super::RenderOptions::default(), None);
        assert!(known_text.contains("ACCOUNT BREAKDOWN"), "{known_text}");
        assert!(known_text.contains("work-acct"), "{known_text}");

        // JSONL preserves all breakdowns including all-unknown account.
        let jsonl = super::report_jsonl(&known_doc, false).unwrap();
        assert!(jsonl.contains("\"group\":\"account\""));
    }

    #[test]
    fn fractional_bars_and_peak_scaled_daily_histograms_render_accurately() {
        use urollup_core::query::{DailyDocument, DailyRow};

        // Verify all 7 fractional block glyphs render cleanly at 1/8..7/8 of a 1-cell bar.
        let expected_glyphs = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];
        for (idx, glyph) in expected_glyphs.iter().enumerate() {
            let cell = super::Cell::Bar { eighths: idx + 1, width: 1 };
            let mut plain = String::new();
            cell.write_padded(
                &mut plain,
                super::CellFormat {
                    width: 1,
                    align: super::Align::Left,
                    plus_overhang: false,
                    row_kind: super::RowKind::Data,
                    omit_trailing_pad: true,
                    color: false,
                },
            );
            assert_eq!(plain, glyph.to_string());
            let mut colored = String::new();
            cell.write_padded(
                &mut colored,
                super::CellFormat {
                    width: 1,
                    align: super::Align::Left,
                    plus_overhang: false,
                    row_kind: super::RowKind::Data,
                    omit_trailing_pad: true,
                    color: true,
                },
            );
            assert_eq!(strip_ansi(&colored), plain);
        }

        // Peak-scaled DAILY bars: busiest day fills bar width while SHARE stays % of total.
        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let daily_doc = DailyDocument {
            schema_version: 2,
            query: QueryMetadata::new("daily", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            rows: vec![
                DailyRow {
                    date: Some("2026-05-01".to_owned()),
                    requests: RequestCounts { owned: 10, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(40_000), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                },
                DailyRow {
                    date: Some("2026-05-02".to_owned()),
                    requests: RequestCounts { owned: 5, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(20_000), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                },
                DailyRow {
                    date: Some("2026-05-03".to_owned()),
                    requests: RequestCounts { owned: 1, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(40_000), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                },
                DailyRow {
                    date: Some("2026-05-04".to_owned()),
                    requests: RequestCounts { owned: 1, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(100), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                },
            ],
            diagnostics: Vec::new(),
        };
        let opts = super::RenderOptions { bar_size: 10, ..super::RenderOptions::default() };
        let rendered = super::daily(&daily_doc, opts);
        let day1 = rendered.lines().find(|line| line.contains("2026-05-01")).unwrap();
        let day2 = rendered.lines().find(|line| line.contains("2026-05-02")).unwrap();
        let day4 = rendered.lines().find(|line| line.contains("2026-05-04")).unwrap();
        let total = rendered.lines().rfind(|line| line.contains("TOTAL")).unwrap();
        assert!(day1.contains("██████████"), "peak day must fill bar: {day1}");
        assert!(day1.contains("40.0%"), "share stays % of total: {day1}");
        assert!(day2.contains("█████░░░░░"), "half-peak day gets half bar: {day2}");
        assert!(day2.contains("20.0%"), "{day2}");
        assert!(day4.contains("▏░░░░░░░░░"), "tiny positive day gets 1/8 block: {day4}");
        assert!(total.contains("██████████"), "TOTAL footer bar stays full: {total}");
        assert!(total.contains("100.0%"), "{total}");

        // Scaled tokens vs `--exact` toggle in daily table.
        assert!(day1.contains("40.0K"), "{day1}");
        let exact_rendered = super::daily(&daily_doc, super::RenderOptions { exact: true, ..opts });
        let exact_day1 = exact_rendered.lines().find(|line| line.contains("2026-05-01")).unwrap();
        assert!(exact_day1.contains("40,000"), "{exact_day1}");
    }

    #[test]
    fn executive_totals_pricing_coverage_and_deduplicated_diagnostics() {
        use std::collections::BTreeMap;
        use urollup_core::accounting::money::Decimal;
        use urollup_core::query::{
            AgentReportSection, AggregateTotals, CacheSummary, DailySection, DiagnosticSummary,
            ReportDocument, SideTotals, SizeSummary,
        };

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let pricing = PricingSummary {
            table: "urollup-2026.12".to_owned(),
            reviewed: "2026-12-07".to_owned(),
            stale: false,
            overrides: Vec::new(),
            known_amounts: BTreeMap::from([(
                "USD".to_owned(),
                "12000.00".parse::<Decimal>().unwrap(),
            )]),
            priced_requests: 1_000,
            default_assumed_requests: 500,
            partially_priced_requests: 10,
            unpriced_requests: 2,
            unknown_usage_requests: 0,
            priced_tokens: 24_000_000_000,
            unpriced_tokens: 1,
            unpriced_reasons: BTreeMap::new(),
        };
        let diag_a = DiagnosticSummary {
            code: "corrupted-line".to_owned(),
            count: 3,
            detail: "truncated".to_owned(),
        };
        let diag_b = DiagnosticSummary {
            code: "source-incomplete".to_owned(),
            count: 1,
            detail: "eof".to_owned(),
        };
        let doc = ReportDocument {
            schema_version: 2,
            query: QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone),
            first_date: Some("2026-01-01".to_owned()),
            last_date: Some("2026-01-30".to_owned()),
            active_days: 30,
            session_count: 40,
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: pricing.clone(),
            cache: CacheSummary::default(),
            diagnostics: vec![diag_a.clone(), diag_b.clone()],
            totals: AggregateTotals {
                requests: RequestCounts { owned: 100_000, ambiguous: 0, unknown: 0 },
                tokens: TokenCounts {
                    uncached_input: Some(20_000),
                    total: Some(24_000_000_000),
                    ..TokenCounts::default()
                },
                unresolved: SideTotals::default(),
                possible: SideTotals::default(),
            },
            breakdowns: BTreeMap::new(),
            sizes: SizeSummary {
                count: 100_000,
                p50: Some(150_000),
                p90: Some(250_000),
                p99: Some(500_000),
                max: Some(1_000_000),
            },
            views: vec!["summary".to_owned(), "agents".to_owned()],
            daily: None,
            agents: vec![
                AgentReportSection {
                    agent: "claude".to_owned(),
                    first_date: None,
                    last_date: None,
                    active_days: 0,
                    session_count: 3,
                    coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
                    pricing: PricingSummary {
                        priced_requests: 5,
                        default_assumed_requests: 0,
                        priced_tokens: 50_000,
                        unpriced_tokens: 0,
                        ..PricingSummary::default()
                    },
                    cache: CacheSummary::default(),
                    diagnostics: vec![DiagnosticSummary { count: 2, ..diag_a.clone() }],
                    totals: AggregateTotals {
                        requests: RequestCounts { owned: 5, ambiguous: 1, unknown: 2 },
                        tokens: TokenCounts { total: Some(50_000), ..TokenCounts::default() },
                        unresolved: SideTotals::default(),
                        possible: SideTotals::default(),
                    },
                    breakdowns: BTreeMap::new(),
                    sizes: SizeSummary::default(),
                    daily: DailySection::default(),
                },
                AgentReportSection {
                    agent: "codex".to_owned(),
                    first_date: Some("2026-01-01".to_owned()),
                    last_date: Some("2026-01-01".to_owned()),
                    active_days: 1,
                    session_count: 1,
                    coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
                    pricing: PricingSummary::default(),
                    cache: CacheSummary::default(),
                    diagnostics: vec![DiagnosticSummary { count: 1, ..diag_a }, diag_b],
                    totals: AggregateTotals {
                        requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                        tokens: TokenCounts { total: Some(3), ..TokenCounts::default() },
                        unresolved: SideTotals::default(),
                        possible: SideTotals::default(),
                    },
                    breakdowns: BTreeMap::new(),
                    sizes: SizeSummary::default(),
                    daily: DailySection::default(),
                },
            ],
            sessions: None,
        };

        let text = super::report(&doc, super::RenderOptions::default(), None);
        assert!(
            text.contains("Period         2026-01-01 .. 2026-01-30  (30 active days, 40 sessions)"),
            "{text}"
        );
        assert!(text.contains("Requests       100,000\n"), "{text}");
        assert!(text.contains("Total tokens   24.0B\n"), "{text}");
        assert!(
            text.contains("Averages       240.0K tok/req  $400.00+/day  $0.50/M tok"),
            "{text}"
        );
        // 3 tokens / 2 requests rounds half-up to 2 tok/req (not truncated to 1).
        assert!(text.contains("Averages       2 tok/req\n"), "{text}");
        // Unpriced token count of 1 caps percentage at 99.9% (never rounds to 100.0%).
        assert!(
            text.contains(
                "Coverage  1,500 priced (500 default-assumed)  10 partial  2 unpriced  (24.0B / 24.0B tokens, 99.9%)"
            ),
            "{text}"
        );
        // Per-agent section with 0 default-assumed omits parenthetical and shows 100.0%.
        assert!(
            text.contains(
                "Coverage  5 priced  0 partial  0 unpriced  (50.0K / 50.0K tokens, 100.0%)"
            ),
            "{text}"
        );
        // Undated agent with sessions shows Sessions line and expanded Requests line.
        assert!(text.contains("Sessions       3\n"), "{text}");
        assert!(text.contains("Requests       8 (5 owned, 1 ambiguous, 2 unknown)\n"), "{text}");
        // Single-day agent uses singular "1 active day, 1 session".
        assert!(text.contains("Period         2026-01-01  (1 active day, 1 session)"), "{text}");
        // Deduplicated top-level diagnostics across 2 agents.
        assert!(text.contains("2 codes across 2 agents (see per-agent sections below)"), "{text}");
        // Request sizes use scaled tokens by default.
        assert!(text.contains("p50 150.0K  p90 250.0K  p99 500.0K  max 1.00M"), "{text}");

        // `--exact` formats Averages tok/req with exact comma-separated integers in text & Markdown.
        let exact_opts = super::RenderOptions { exact: true, ..super::RenderOptions::default() };
        let exact_text = super::report(&doc, exact_opts, None);
        assert!(
            exact_text.contains("Averages       240,000 tok/req  $400.00+/day  $0.50/M tok"),
            "{exact_text}"
        );
        let exact_md = super::report_markdown(&doc, exact_opts, None);
        assert!(
            exact_md.contains("- **Averages:** 240,000 tok/req · $400.00+/day · $0.50/M tok"),
            "{exact_md}"
        );

        // `--no-cost` omits cost averages while keeping tok/req.
        let nocost_text = super::report(
            &doc,
            super::RenderOptions { no_cost: true, ..super::RenderOptions::default() },
            None,
        );
        assert!(nocost_text.contains("Averages       240.0K tok/req\n"), "{nocost_text}");

        // Markdown matches executive totals, capped 99.9%, and deduplicated diagnostics.
        let md = super::report_markdown(&doc, super::RenderOptions::default(), None);
        assert!(
            md.contains("- **Period:** 2026-01-01 .. 2026-01-30 (30 active days, 40 sessions)"),
            "{md}"
        );
        assert!(md.contains("- **Requests:** 100,000\n"), "{md}");
        assert!(md.contains("- **Averages:** 240.0K tok/req · $400.00+/day · $0.50/M tok"), "{md}");
        assert!(
            md.contains(
                "- **Coverage:** 1,500 priced (500 default-assumed) · 10 partial · 2 unpriced (24.0B / 24.0B tokens, 99.9%)"
            ),
            "{md}"
        );
        assert!(md.contains("- 2 codes across 2 agents (see per-agent sections below)"), "{md}");

        // Uncovered top-level diagnostic falls back to full listing.
        let mut uncovered = doc;
        uncovered.diagnostics.push(DiagnosticSummary {
            code: "top-only".to_owned(),
            count: 1,
            detail: "global issue".to_owned(),
        });
        let uncovered_text = super::report(&uncovered, super::RenderOptions::default(), None);
        assert!(uncovered_text.contains("top-only x1: global issue"), "{uncovered_text}");
        assert!(!uncovered_text.contains("see per-agent sections below"), "{uncovered_text}");
    }

    #[test]
    fn sessions_table_renders_model_truncation_and_exact_rolled_up_cache_shares() {
        use urollup_core::query::CacheSummary;

        let timezone = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
        let long_model = "claude-opus-4-6-20260901-super-long-suffix";
        let make_session =
            |id: &str, model: Option<&str>, tokens: u64, read: Option<u64>, input: Option<u64>| {
                SessionRow {
                    thread: Some(format!("thr-{id}")),
                    session: Some(id.to_owned()),
                    agent: "claude".to_owned(),
                    project: Some("proj".to_owned()),
                    primary_model: model.map(str::to_owned),
                    source_path: None,
                    source_paths: Vec::new(),
                    parent_thread: None,
                    parent_session: None,
                    meta: None,
                    requests: RequestCounts { owned: 2, ..RequestCounts::default() },
                    tokens: TokenCounts { total: Some(tokens), ..TokenCounts::default() },
                    cost: CostSummary::default(),
                    cache: CacheSummary {
                        cache_read_tokens: read,
                        inclusive_input_tokens: input,
                        ..CacheSummary::default()
                    },
                    first_date: Some("2026-05-01".to_owned()),
                    last_date: Some("2026-05-01".to_owned()),
                    undated_requests: 0,
                    partial: false,
                }
            };
        let document = SessionsDocument {
            schema_version: 2,
            query: QueryMetadata::new("sessions", "all", Scope::SelfOnly, &timezone),
            coverage: CoverageSummary { complete: true, ..CoverageSummary::default() },
            pricing: PricingSummary::default(),
            rows: vec![
                make_session("s-top", Some(long_model), 50_000, Some(977), Some(1_000)),
                make_session("s-mid", Some("gpt-5"), 20_000, Some(500), Some(1_000)),
                make_session("s-low", None, 10_000, Some(100), Some(1_000)),
            ],
            diagnostics: Vec::new(),
        };

        // Top 1 rolls s-mid + s-low into `other (2 more)` with cache = (500+100)/(1000+1000) = 30.0%
        // and TOTAL with cache = (977+500+100)/3000 = 1577/3000 = 52.6%.
        let table = super::sessions(
            &document,
            super::RenderOptions::default(),
            std::num::NonZeroUsize::new(1),
        );
        let truncated = super::truncate_label(long_model, 24);
        assert_eq!(truncated.chars().count(), 24);
        assert!(table.contains(&truncated), "{table}");
        assert!(table.contains("97.7%"), "{table}");
        assert!(table.contains("50.0K"), "{table}");
        let other_line = table.lines().find(|line| line.contains("other (2 more)")).unwrap();
        assert!(other_line.contains("30.0%"), "{other_line}");
        assert!(other_line.contains("30.0K"), "{other_line}");
        let total_line = table.lines().find(|line| line.contains("TOTAL (3)")).unwrap();
        assert!(total_line.contains("52.6%"), "{total_line}");
        assert!(total_line.contains("80.0K"), "{total_line}");

        let md = super::sessions_markdown(
            &document,
            super::RenderOptions::default(),
            std::num::NonZeroUsize::new(1),
        );
        assert!(md.contains("| SESSION | AGENT | PROJECT | MODEL | FIRST | LAST | REQUESTS | TOKENS | CACHE | COST | STATUS |"), "{md}");
        assert!(md.contains("97.7%"), "{md}");
        assert!(md.contains("| 30.0% |"), "{md}");
        assert!(md.contains("| **52.6%** |"), "{md}");
    }

    #[test]
    fn right_aligned_trailing_plus_hangs_after_column_to_preserve_decimal_alignment() {
        // Case 1: trailing '+' in the last column (e.g., report breakdown / daily COST).
        let mut last_col =
            super::Table::new(&[("MODEL", super::Align::Left), ("COST", super::Align::Right)]);
        last_col.push(vec![super::Cell::name("alpha"), super::Cell::metric("$142.50")]);
        last_col.push(vec![super::Cell::name("beta"), super::Cell::metric("$1,234.56+")]);
        last_col.push(vec![super::Cell::name("gamma"), super::Cell::metric("-")]);
        last_col.set_footer(vec![
            super::Cell::styled("TOTAL", super::STYLE_TOTAL),
            super::Cell::styled("$1,377.06+", super::STYLE_TOTAL),
        ]);
        let mut plain = String::new();
        last_col.write_to(&mut plain, false);
        assert_eq!(
            plain,
            concat!(
                "MODEL       COST\n",
                "-----  ---------\n",
                "alpha    $142.50\n",
                "beta   $1,234.56+\n",
                "gamma          -\n",
                "-----  ---------\n",
                "TOTAL  $1,377.06+\n",
            )
        );
        let mut colored = String::new();
        last_col.write_to(&mut colored, true);
        assert_eq!(strip_ansi(&colored), plain);

        // Case 2: trailing '+' in a middle column before STATUS (some rows empty STATUS).
        let mut mid_col = super::Table::new(&[
            ("SESSION", super::Align::Left),
            ("COST", super::Align::Right),
            ("STATUS", super::Align::Left),
        ]);
        mid_col.push(vec![
            super::Cell::name("s-1"),
            super::Cell::metric("$142.50"),
            super::Cell::plain(""),
        ]);
        mid_col.push(vec![
            super::Cell::name("s-2"),
            super::Cell::metric("$12.00"),
            super::Cell::styled("partial", super::STYLE_PARTIAL),
        ]);
        mid_col.push(vec![
            super::Cell::name("s-3"),
            super::Cell::metric("$1,234.56+"),
            super::Cell::styled("partial", super::STYLE_PARTIAL),
        ]);
        mid_col.set_footer(vec![
            super::Cell::styled("TOTAL", super::STYLE_TOTAL),
            super::Cell::styled("$1,389.06+", super::STYLE_TOTAL),
            super::Cell::styled("partial", super::STYLE_PARTIAL),
        ]);
        let mut mid_plain = String::new();
        mid_col.write_to(&mut mid_plain, false);
        assert_eq!(
            mid_plain,
            concat!(
                "SESSION       COST   STATUS\n",
                "-------  ---------   -------\n",
                "s-1        $142.50\n",
                "s-2         $12.00   partial\n",
                "s-3      $1,234.56+  partial\n",
                "-------  ---------   -------\n",
                "TOTAL    $1,389.06+  partial\n",
            )
        );
        // Every decimal point in COST lands on the exact same column index.
        let dot_columns: Vec<usize> = mid_plain.lines().filter_map(|line| line.find('.')).collect();
        assert_eq!(dot_columns, vec![15, 15, 15, 15]);
        // Every non-empty STATUS starts on the exact same column index.
        let status_columns: Vec<usize> = mid_plain
            .lines()
            .filter_map(|line| line.find("partial").or_else(|| line.find("STATUS")))
            .collect();
        assert_eq!(status_columns, vec![21, 21, 21, 21]);
        // No line carries trailing whitespace.
        for line in mid_plain.lines() {
            assert!(!line.ends_with(' '), "trailing whitespace in {line:?}");
        }
        let mut mid_colored = String::new();
        mid_col.write_to(&mut mid_colored, true);
        assert_eq!(strip_ansi(&mid_colored), mid_plain);
    }

    #[test]
    fn has_numeric_trailing_plus_requires_right_align_and_digit_before_optional_unit() {
        for numeric in
            ["$142.50+", "$1+", "12.4M+", "100K+", "2.5B+", "1.0T+", "99.9%+", "EUR 1.23+, $4.56+"]
        {
            let cell = super::Cell::metric(numeric);
            assert!(
                cell.has_numeric_trailing_plus(super::Align::Right),
                "expected right-aligned {numeric:?} to overhang",
            );
            assert!(
                !cell.has_numeric_trailing_plus(super::Align::Left),
                "expected left-aligned {numeric:?} not to overhang",
            );
        }

        for non_numeric in
            ["+", "c++", "OK+", "COST+", "RAM+", "USB+", "M+", "%+", "10KK+", "$142.50", ""]
        {
            let cell = super::Cell::plain(non_numeric);
            assert!(
                !cell.has_numeric_trailing_plus(super::Align::Right),
                "expected right-aligned {non_numeric:?} not to overhang",
            );
        }

        for left_label in ["gpt-5+", "c++"] {
            let cell = super::Cell::name(left_label);
            assert!(
                !cell.has_numeric_trailing_plus(super::Align::Left),
                "expected left-aligned {left_label:?} not to overhang",
            );
        }

        let bar = super::Cell::Bar { eighths: 4, width: 2 };
        assert!(!bar.has_numeric_trailing_plus(super::Align::Right));
    }

    #[test]
    fn right_aligned_trailing_plus_edge_cases_preserve_column_alignment() {
        // Right-aligned headers ending in '+' (including digit+'+' like "P99+" and unit+'+' like
        // "COST+") must never overhang: width measurement and rendering share full header width.
        let mut header_plus_no_data = super::Table::new(&[
            ("NAME", super::Align::Left),
            ("P99+", super::Align::Right),
            ("COST+", super::Align::Right),
            ("STATUS", super::Align::Left),
        ]);
        header_plus_no_data.push(vec![
            super::Cell::name("gpt-5+"),
            super::Cell::metric("12"),
            super::Cell::plain("OK+"),
            super::Cell::plain("ok"),
        ]);
        header_plus_no_data.push(vec![
            super::Cell::name("c++"),
            super::Cell::plain("+"),
            super::Cell::plain("c++"),
            super::Cell::plain("ok"),
        ]);
        let mut out = String::new();
        header_plus_no_data.write_to(&mut out, false);
        assert_eq!(
            out,
            concat!(
                "NAME    P99+  COST+  STATUS\n",
                "------  ----  -----  ------\n",
                "gpt-5+    12    OK+  ok\n",
                "c++        +    c++  ok\n",
            )
        );

        // Right-aligned header ending in digit+'+' over data rows that DO overhang '+'.
        let mut header_plus_with_data = super::Table::new(&[
            ("NAME", super::Align::Left),
            ("P99+", super::Align::Right),
            ("STATUS", super::Align::Left),
        ]);
        header_plus_with_data.push(vec![
            super::Cell::name("a"),
            super::Cell::metric("100"),
            super::Cell::plain("ok"),
        ]);
        header_plus_with_data.push(vec![
            super::Cell::name("b"),
            super::Cell::metric("12345+"),
            super::Cell::plain("partial"),
        ]);
        let mut out_header_data = String::new();
        header_plus_with_data.write_to(&mut out_header_data, false);
        assert_eq!(
            out_header_data,
            concat!(
                "NAME   P99+   STATUS\n",
                "----  -----   -------\n",
                "a       100   ok\n",
                "b     12345+  partial\n",
            )
        );

        // Header wider than numeric body with '+', plus an empty cell in a plus_overhang middle
        // column followed by a non-empty next column.
        let mut wide_header_and_empty = super::Table::new(&[
            ("ITEM", super::Align::Left),
            ("COST", super::Align::Right),
            ("NOTE", super::Align::Left),
        ]);
        wide_header_and_empty.push(vec![
            super::Cell::name("a"),
            super::Cell::metric("$1+"),
            super::Cell::plain("low"),
        ]);
        wide_header_and_empty.push(vec![
            super::Cell::name("b"),
            super::Cell::metric("$1"),
            super::Cell::plain("exact"),
        ]);
        wide_header_and_empty.push(vec![
            super::Cell::name("c"),
            super::Cell::plain(""),
            super::Cell::plain("blank-cost"),
        ]);
        let mut out_wide = String::new();
        wide_header_and_empty.write_to(&mut out_wide, false);
        assert_eq!(
            out_wide,
            concat!(
                "ITEM  COST   NOTE\n",
                "----  ----   ----------\n",
                "a       $1+  low\n",
                "b       $1   exact\n",
                "c            blank-cost\n",
            )
        );

        // Scaled token/percentage '+' cells and multi-currency partial costs align cleanly.
        let mut scaled_and_multi = super::Table::new(&[
            ("ROW", super::Align::Left),
            ("TOKENS", super::Align::Right),
            ("CACHE", super::Align::Right),
            ("COST", super::Align::Right),
        ]);
        scaled_and_multi.push(vec![
            super::Cell::name("r1"),
            super::Cell::metric("8.2M"),
            super::Cell::metric("95.0%"),
            super::Cell::metric("EUR 1.00, $4.00"),
        ]);
        scaled_and_multi.push(vec![
            super::Cell::name("r2"),
            super::Cell::metric("12.4M+"),
            super::Cell::metric("99.9%+"),
            super::Cell::metric("EUR 1.23+, $4.56+"),
        ]);
        let mut out_scaled = String::new();
        scaled_and_multi.write_to(&mut out_scaled, false);
        assert_eq!(
            out_scaled,
            concat!(
                "ROW  TOKENS   CACHE               COST\n",
                "---  ------   -----   ----------------\n",
                "r1     8.2M   95.0%    EUR 1.00, $4.00\n",
                "r2    12.4M+  99.9%+  EUR 1.23+, $4.56+\n",
            )
        );

        for rendered in [&out, &out_header_data, &out_wide, &out_scaled] {
            for line in rendered.lines() {
                assert!(!line.ends_with(' '), "trailing whitespace in {line:?}");
            }
        }
        let mut scaled_colored = String::new();
        scaled_and_multi.write_to(&mut scaled_colored, true);
        assert_eq!(strip_ansi(&scaled_colored), out_scaled);
    }

    #[test]
    fn query_header_and_empty_hint_render_projects_in_human_and_markdown() {
        let utc = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC");
        let query = QueryMetadata::new("report", "all", Scope::SelfOnly, &utc)
            .with_agents(vec!["codex".to_owned()])
            .with_projects(vec!["fdu".to_owned(), "squares".to_owned()]);
        let mut human = String::new();
        super::write_query(&mut human, &query);
        super::write_empty_hint(&mut human, &query);
        assert!(human.contains("Agents codex  Projects fdu,squares"), "{human}");
        assert!(
            human.contains("No matching sessions or requests found for the requested filter."),
            "{human}"
        );

        let mut md = String::new();
        super::write_markdown_query_header(&mut md, "# urollup report", &query);
        assert!(md.contains("· **Agents:** `codex` · **Projects:** `fdu,squares`"), "{md}");

        let excl_query = QueryMetadata::new("report", "all", Scope::SelfOnly, &utc)
            .with_exclude_projects(vec!["tmp-*".to_owned(), "unknown".to_owned()]);
        let mut excl_human = String::new();
        super::write_query(&mut excl_human, &excl_query);
        super::write_empty_hint(&mut excl_human, &excl_query);
        assert!(excl_human.contains("Exclude projects tmp-*,unknown"), "{excl_human}");
        assert!(
            excl_human.contains("No matching sessions or requests found for the requested filter."),
            "{excl_human}"
        );
        let mut excl_md = String::new();
        super::write_markdown_query_header(&mut excl_md, "# urollup report", &excl_query);
        assert!(excl_md.contains("· **Exclude projects:** `tmp-*,unknown`"), "{excl_md}");
    }
}
