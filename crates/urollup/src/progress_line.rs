//! The one-line interactive progress indicator: gating rules and frame rendering.
//!
//! Adapted from fdu `crates/fdu/src/progress_line.rs` at `bd7de58de`; see PROVENANCE.md.
//!
//! Two pure decisions live here so unit tests can pin them without a terminal:
//! [`should_draw`], from `--progress`/`--no-progress` and [`TerminalFacts`], and
//! [`render_frame`], from a [`FrameFacts`] snapshot, elapsed duration, spinner step,
//! terminal width, and color setting. Nothing here writes to a stream; `progress_ticker`
//! owns redrawing and erasing on stderr.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, IsTerminal};
use std::time::Duration;

use clap::ValueEnum;
use clap::builder::styling::{AnsiColor, Style as AnsiStyle};
use urollup_core::progress::{ProgressPhase, ProgressScope, ProgressSnapshot};

use crate::cli::paint;

/// When the interactive progress indicator may be drawn, as `--progress` spells it.
///
/// Mirrors `--color`'s three values, with one deliberate difference: no value draws into
/// a pipe, a file, a log, or CI. `always` lifts only the machine-format suppression, for
/// a user who wants live progress on stderr while piping or watching JSON/YAML output at
/// an interactive terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(crate) enum ProgressMode {
    /// Draw at an interactive terminal for human formats (`table`, `text`) only.
    #[default]
    Auto,
    /// Draw for every output format, still only at an interactive terminal.
    Always,
    /// Never draw.
    Never,
}

/// Terminal facts about stderr, read once at process start and injected into tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TerminalFacts {
    /// Whether stderr is attached to a terminal.
    pub stderr_is_terminal: bool,
    /// `TERM` as set in the environment, or `None` when unset.
    pub term: Option<OsString>,
    /// Whether an unset or empty `TERM` still permits drawing (true on Windows consoles).
    pub term_may_be_unset: bool,
    /// `CI` as set in the environment, or `None` when unset.
    pub ci: Option<OsString>,
}

impl TerminalFacts {
    /// Reads terminal facts from the current process environment once.
    pub(crate) fn detect() -> Self {
        Self::from_stderr_and_env(
            io::stderr().is_terminal(),
            env::var_os("TERM"),
            env::var_os("CI"),
        )
    }

    /// Builds [`TerminalFacts`] from explicit TTY and environment values.
    pub(crate) fn from_stderr_and_env(
        stderr_is_terminal: bool,
        term: Option<OsString>,
        ci: Option<OsString>,
    ) -> Self {
        Self { stderr_is_terminal, term, term_may_be_unset: cfg!(windows), ci }
    }

    /// Whether a person is watching stderr at an interactive terminal that renders ANSI
    /// line-erase sequences.
    ///
    /// Stderr must be a terminal, `TERM` must be set and not `dumb` (or may be unset on
    /// Windows), and `CI` must be unset or empty.
    pub(crate) fn is_interactive(&self) -> bool {
        let term_allows = match self.term.as_deref().filter(|term| !term.is_empty()) {
            None => self.term_may_be_unset,
            Some(term) => term != "dumb",
        };
        self.stderr_is_terminal && term_allows && self.ci.as_deref().is_none_or(OsStr::is_empty)
    }
}

/// Resolves whether a run draws the progress indicator at all.
///
/// A non-interactive stderr never draws, regardless of `--progress`. Commands that do not
/// index sessions (`urollup skill`) never draw. Under `auto`, human formats (`table`,
/// `text`) draw while structured/document formats (`json`, `jsonl`, `yaml`, `markdown`)
/// stay silent; `always` lifts only the format suppression.
pub(crate) fn should_draw(
    mode: ProgressMode,
    terminal: &TerminalFacts,
    format_is_machine: bool,
    command_indexes: bool,
) -> bool {
    if !command_indexes || !terminal.is_interactive() {
        return false;
    }
    match mode {
        ProgressMode::Never => false,
        ProgressMode::Always => true,
        ProgressMode::Auto => !format_is_machine,
    }
}

/// Resolved indicator settings passed to the background ticker before work begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProgressPlan {
    /// Whether the ticker draws at all.
    pub draw: bool,
    /// Whether frames are painted with ANSI colors.
    pub color: bool,
}

/// The phase a run is in, as the frame names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Walking roots and narrowing session families.
    Discovering,
    /// Parallel decoding of session transcripts.
    Decoding,
    /// Constructing observations and reconciling requests.
    Reconciling,
    /// Building the cross-agent session index.
    Indexing,
    /// Selecting sessions, pricing, aggregating, and rendering.
    Summarizing,
}

impl Phase {
    /// Width of the longest phase word (`Discovering` / `Reconciling` / `Summarizing`).
    const PADDED_WIDTH: usize = 11;

    const fn word(self) -> &'static str {
        match self {
            Self::Discovering => "Discovering",
            Self::Decoding => "Decoding",
            Self::Reconciling => "Reconciling",
            Self::Indexing => "Indexing",
            Self::Summarizing => "Summarizing",
        }
    }
}

/// Pure display inputs for one progress frame, mapped from [`ProgressSnapshot`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FrameFacts {
    /// Current pipeline phase.
    pub phase: Phase,
    /// Active scope label (for example `codex (1/3)`, `claude`, or `all`).
    pub scope: Option<String>,
    /// Fixed column width reserved for `scope` when padded, so switching agents never
    /// shifts subsequent columns horizontally.
    pub scope_width: usize,
    /// Directories walked during discovery.
    pub dirs: u64,
    /// Logical source files discovered during root walks.
    pub sources_discovered: u64,
    /// Decoded source count and known total sources, once discovery finishes.
    pub decode: Option<(u64, u64)>,
    /// On-disk bytes of decoded sources so far.
    pub bytes_read: u64,
    /// Complete JSONL records scanned across decoded sources so far.
    pub records: u64,
    /// Reconciled threads/sessions accumulated so far.
    pub sessions: u64,
    /// Reconciled logical requests accumulated so far.
    pub requests: u64,
}

/// Formats a [`ProgressScope`] for the frame's leading scope slot.
pub(crate) fn format_scope(scope: ProgressScope) -> String {
    match scope {
        ProgressScope::All => "all".to_owned(),
        ProgressScope::Agent { agent, position, count } => {
            if count > 1 {
                format!("{} ({}/{count})", agent.token(), position.saturating_add(1))
            } else {
                agent.token().to_owned()
            }
        }
    }
}

/// Fixed width reserved for the scope slot: wide enough for `antigravity (3/3)` (17
/// columns) in multi-agent runs so agent transitions never shift later segments, or the
/// exact label width in single-agent runs where the scope never changes.
fn scope_fixed_width(scope: Option<ProgressScope>, label: Option<&str>) -> usize {
    match (scope, label) {
        (Some(ProgressScope::All), _) => SCOPE_MULTI_AGENT_WIDTH,
        (Some(ProgressScope::Agent { count, .. }), _) if count > 1 => SCOPE_MULTI_AGENT_WIDTH,
        (Some(ProgressScope::Agent { .. }), Some(text)) => text_columns(text),
        (Some(ProgressScope::Agent { .. }), None) | (None, _) => 0,
    }
}

/// Maps a core [`ProgressSnapshot`] into [`FrameFacts`], returning `None` while the handle
/// is still in [`ProgressPhase::Starting`].
pub(crate) fn frame_facts(snapshot: &ProgressSnapshot) -> Option<FrameFacts> {
    let phase = match snapshot.phase {
        ProgressPhase::Starting => return None,
        ProgressPhase::Discovering => Phase::Discovering,
        ProgressPhase::Decoding => Phase::Decoding,
        ProgressPhase::Reconciling => Phase::Reconciling,
        ProgressPhase::Indexing => Phase::Indexing,
        ProgressPhase::Summarizing => Phase::Summarizing,
    };
    let scope = snapshot.scope.map(format_scope);
    let scope_width = scope_fixed_width(snapshot.scope, scope.as_deref());
    Some(FrameFacts {
        phase,
        scope,
        scope_width,
        dirs: snapshot.dirs,
        sources_discovered: snapshot.sources_discovered,
        decode: snapshot.decode,
        bytes_read: snapshot.bytes_read,
        records: snapshot.records,
        sessions: snapshot.sessions,
        requests: snapshot.requests,
    })
}

/// Braille dots spinner matching `fdu`, one cell per redraw.
const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Narrowest width a scope label may be elided to before falling back to minimal mode.
const MIN_SCOPE_COLUMNS: usize = 10;

/// Below this terminal width, only the spinner and phase word are drawn.
const MIN_FULL_WIDTH: usize = 20;

/// Fixed column width for file/session counts (`999,999`).
const SHORT_COUNT_COLUMNS: usize = 7;

/// Fixed column width for directory counts (`99,999`).
const DIR_COUNT_COLUMNS: usize = 6;

/// Fixed column width for large record/request counts (`9,999,999`).
const WIDE_COUNT_COLUMNS: usize = 9;

/// Fixed column width for binary byte sizes (`1023 GiB`).
const BYTES_COLUMNS: usize = 8;

/// Fixed column width for elapsed duration (`999.9 s`).
const ELAPSED_COLUMNS: usize = 7;

/// Fixed column width for cumulative file throughput (`99,999`).
const RATE_FILES_COLUMNS: usize = 6;

/// Fixed column width for cumulative byte throughput (`999.9 MiB/s`).
const RATE_BYTES_COLUMNS: usize = 11;

/// Fixed column width for multi-agent scope labels (`antigravity (3/3)` = 17 columns).
const SCOPE_MULTI_AGENT_WIDTH: usize = 17;

const STYLE_SPINNER: AnsiStyle = AnsiColor::Cyan.on_default();
const STYLE_SCOPE: AnsiStyle = AnsiColor::BrightCyan.on_default().bold();
const STYLE_PHASE: AnsiStyle = AnsiStyle::new().bold();
const STYLE_BOLD: AnsiStyle = AnsiStyle::new().bold();
const STYLE_DIM: AnsiStyle = AnsiColor::BrightBlack.on_default();

/// Formats an integer with ASCII thousands separators (`1_234_567` -> `"1,234,567"`).
pub(crate) fn human_count(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Formats a byte count in binary IEC units (`B`, `KiB`, `MiB`, `GiB`, `TiB`, `PiB`)
/// matching `fdu::report_format::human_bytes`.
pub(crate) fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut unit_index = 0_usize;
    let mut divisor = 1_u128;
    let value = u128::from(bytes);
    while unit_index + 1 < UNITS.len() && value >= divisor * 1024 {
        divisor *= 1024;
        unit_index += 1;
    }
    // One decimal place below 10.0, whole units at 10 and above (same rule as fdu).
    let tenths = (value.saturating_mul(10).saturating_add(divisor / 2)) / divisor;
    if tenths < 100 {
        format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit_index])
    } else {
        let whole = (value.saturating_add(divisor / 2)) / divisor;
        if whole >= 1024 && unit_index + 1 < UNITS.len() {
            format!("1.0 {}", UNITS[unit_index + 1])
        } else {
            format!("{whole} {}", UNITS[unit_index])
        }
    }
}

/// Style for a byte size, matching `fdu`'s palette: dim for zero, bold at 1 GiB and above.
fn byte_style(bytes: u64) -> Option<AnsiStyle> {
    if bytes == 0 {
        Some(STYLE_DIM)
    } else if bytes >= 1_073_741_824 {
        Some(STYLE_BOLD)
    } else {
        None
    }
}

/// Formats elapsed duration as one-decimal seconds (`0.6 s`, `12.4 s`), matching `fdu`.
pub(crate) fn progress_duration(duration: Duration) -> String {
    format!("{} s", scaled_decimal(duration.as_nanos(), 1_000_000_000, 1))
}

/// Rounds an integer ratio to a fixed number of decimal places without floating-point drift.
fn scaled_decimal(value: u128, unit: u128, precision: u32) -> String {
    let factor = 10_u128.pow(precision);
    let scaled = value.saturating_mul(factor).saturating_add(unit / 2) / unit;
    let whole = scaled / factor;
    let fraction = scaled % factor;
    let width = usize::try_from(precision).unwrap_or(1);
    format!("{whole}.{fraction:0width$}")
}

/// Whole percentage that never reaches `100` before `done >= total`.
fn whole_percent(done: u64, total: u64) -> u64 {
    if total == 0 {
        return 100;
    }
    let done = done.min(total);
    u64::try_from(u128::from(done) * 100 / u128::from(total)).unwrap_or(100)
}

/// Cumulative decode throughput shown only after five seconds, matching `fdu`.
fn decode_rates(facts: &FrameFacts, elapsed: Duration) -> Option<(String, String)> {
    if elapsed <= Duration::from_secs(5)
        || !matches!(facts.phase, Phase::Decoding | Phase::Reconciling)
    {
        return None;
    }
    let (done, _) = facts.decode?;
    if done == 0 {
        return None;
    }
    let nanos = elapsed.as_nanos();
    if nanos == 0 {
        return None;
    }
    let files_per_sec = u64::try_from(
        u128::from(done).saturating_mul(1_000_000_000).saturating_add(nanos / 2) / nanos,
    )
    .unwrap_or(u64::MAX);
    let mib_unit = 1_048_576_u128;
    let gib_unit = 1_073_741_824_u128;
    let bytes_per_sec =
        u128::from(facts.bytes_read).saturating_mul(1_000_000_000).saturating_add(nanos / 2)
            / nanos;
    let mib_tenths = bytes_per_sec.saturating_mul(10).saturating_add(mib_unit / 2) / mib_unit;
    let byte_rate = if mib_tenths >= 10_240 {
        format!("{} GiB/s", scaled_decimal(bytes_per_sec, gib_unit, 1))
    } else {
        format!("{}.{} MiB/s", mib_tenths / 10, mib_tenths % 10)
    };
    Some((human_count(files_per_sec), byte_rate))
}

const fn char_columns(c: char) -> usize {
    if c.is_ascii() { 1 } else { 2 }
}

fn text_columns(text: &str) -> usize {
    text.chars().map(char_columns).sum()
}

fn elide_middle(text: &str, target: usize) -> String {
    let budget = target.saturating_sub(1);
    let tail_budget = budget / 2;
    let head_budget = budget - tail_budget;

    let mut head = String::new();
    let mut head_cols = 0;
    for c in text.chars() {
        if head_cols + char_columns(c) > head_budget {
            break;
        }
        head.push(c);
        head_cols += char_columns(c);
    }
    let mut tail = Vec::new();
    let mut tail_cols = 0;
    for c in text.chars().rev() {
        if tail_cols + char_columns(c) > tail_budget {
            break;
        }
        tail.push(c);
        tail_cols += char_columns(c);
    }
    let tail: String = tail.into_iter().rev().collect();
    format!("{head}…{tail}")
}

#[derive(Clone, Debug)]
enum FactsSlot {
    None,
    Discovery {
        files: String,
        dirs: Option<String>,
    },
    Decode {
        percent: String,
        done: String,
        total: String,
        bytes: Option<(String, Option<AnsiStyle>)>,
        records: Option<String>,
    },
    Summary {
        sessions: String,
        requests: Option<String>,
        bytes: Option<(String, Option<AnsiStyle>)>,
    },
}

impl FactsSlot {
    fn drop_secondary(&mut self) {
        match self {
            Self::None => {}
            Self::Discovery { dirs, .. } => *dirs = None,
            Self::Decode { records, .. } => *records = None,
            Self::Summary { requests, .. } => *requests = None,
        }
    }

    fn drop_bytes(&mut self) {
        match self {
            Self::None | Self::Discovery { .. } => {}
            Self::Decode { bytes, .. } | Self::Summary { bytes, .. } => *bytes = None,
        }
    }
}

#[derive(Clone, Debug)]
struct Slots {
    spinner: char,
    scope: Option<String>,
    scope_width: usize,
    scope_padded: bool,
    phase: &'static str,
    phase_padded: bool,
    aligned: bool,
    facts: FactsSlot,
    elapsed: Option<String>,
    rates: Option<(String, String)>,
}

impl Slots {
    fn full(facts: &FrameFacts, elapsed: Duration, step: usize) -> Self {
        let bytes_slot = || Some((human_bytes(facts.bytes_read), byte_style(facts.bytes_read)));
        let facts_slot = match facts.phase {
            Phase::Discovering => {
                if facts.dirs == 0 && facts.sources_discovered == 0 {
                    FactsSlot::None
                } else {
                    FactsSlot::Discovery {
                        files: human_count(facts.sources_discovered),
                        dirs: Some(human_count(facts.dirs)),
                    }
                }
            }
            Phase::Decoding | Phase::Reconciling => match facts.decode {
                Some((done, total)) if total > 0 => FactsSlot::Decode {
                    percent: format!("{:>3}%", whole_percent(done, total)),
                    done: human_count(done),
                    total: human_count(total),
                    bytes: bytes_slot(),
                    records: (facts.records > 0).then(|| human_count(facts.records)),
                },
                _ => FactsSlot::None,
            },
            Phase::Indexing | Phase::Summarizing => {
                if facts.sessions > 0 || facts.requests > 0 {
                    FactsSlot::Summary {
                        sessions: human_count(facts.sessions),
                        requests: Some(human_count(facts.requests)),
                        bytes: bytes_slot(),
                    }
                } else if let Some((done, total)) = facts.decode
                    && total > 0
                {
                    FactsSlot::Decode {
                        percent: format!("{:>3}%", whole_percent(done, total)),
                        done: human_count(done),
                        total: human_count(total),
                        bytes: bytes_slot(),
                        records: (facts.records > 0).then(|| human_count(facts.records)),
                    }
                } else {
                    FactsSlot::None
                }
            }
        };
        Self {
            spinner: SPINNER[step % SPINNER.len()],
            scope: facts.scope.clone(),
            scope_width: facts.scope_width,
            scope_padded: true,
            phase: facts.phase.word(),
            phase_padded: true,
            aligned: true,
            facts: facts_slot,
            elapsed: Some(progress_duration(elapsed)),
            rates: decode_rates(facts, elapsed),
        }
    }

    fn minimal(phase: Phase, step: usize) -> Self {
        Self {
            spinner: SPINNER[step % SPINNER.len()],
            scope: None,
            scope_width: 0,
            scope_padded: false,
            phase: phase.word(),
            phase_padded: false,
            aligned: false,
            facts: FactsSlot::None,
            elapsed: None,
            rates: None,
        }
    }

    fn segments(&self) -> Vec<(String, Option<AnsiStyle>)> {
        let mut segments =
            vec![(self.spinner.to_string(), Some(STYLE_SPINNER)), (" ".to_owned(), None)];
        if let Some(scope) = &self.scope {
            segments.push((scope.clone(), Some(STYLE_SCOPE)));
            let pad = if self.scope_padded {
                self.scope_width.saturating_sub(text_columns(scope))
            } else {
                0
            };
            if pad > 0 {
                segments.push((" ".repeat(pad), None));
            }
            segments.push((" · ".to_owned(), Some(STYLE_DIM)));
        }
        segments.push((self.phase.to_owned(), Some(STYLE_PHASE)));
        if self.phase_padded {
            let padding = Phase::PADDED_WIDTH.saturating_sub(self.phase.len());
            if padding > 0 {
                segments.push((" ".repeat(padding), None));
            }
        }
        let align = |text: &str, columns: usize| {
            if self.aligned { format!("{text:>columns$}") } else { text.to_owned() }
        };
        match &self.facts {
            FactsSlot::None => {}
            FactsSlot::Discovery { files, dirs } => {
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((align(files, SHORT_COUNT_COLUMNS), None));
                segments.push((" files".to_owned(), Some(STYLE_DIM)));
                if let Some(dirs) = dirs {
                    segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                    segments.push((align(dirs, DIR_COUNT_COLUMNS), None));
                    segments.push((" dirs".to_owned(), Some(STYLE_DIM)));
                }
            }
            FactsSlot::Decode { percent, done, total, bytes, records } => {
                let done = align(done, total.chars().count());
                let percent_text =
                    if self.aligned { percent.clone() } else { percent.trim().to_owned() };
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((percent_text, None));
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((done, None));
                segments.push((" / ".to_owned(), Some(STYLE_DIM)));
                segments.push((total.clone(), None));
                segments.push((" files".to_owned(), Some(STYLE_DIM)));
                if let Some((bytes_text, style)) = bytes {
                    segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                    segments.push((align(bytes_text, BYTES_COLUMNS), *style));
                }
                if let Some(records) = records {
                    segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                    segments.push((align(records, WIDE_COUNT_COLUMNS), None));
                    segments.push((" records".to_owned(), Some(STYLE_DIM)));
                }
            }
            FactsSlot::Summary { sessions, requests, bytes } => {
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((align(sessions, SHORT_COUNT_COLUMNS), None));
                segments.push((" sessions".to_owned(), Some(STYLE_DIM)));
                if let Some(requests) = requests {
                    segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                    segments.push((align(requests, WIDE_COUNT_COLUMNS), None));
                    segments.push((" requests".to_owned(), Some(STYLE_DIM)));
                }
                if let Some((bytes_text, style)) = bytes {
                    segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                    segments.push((align(bytes_text, BYTES_COLUMNS), *style));
                }
            }
        }
        if let Some(elapsed) = &self.elapsed {
            segments.push((" · ".to_owned(), Some(STYLE_DIM)));
            segments.push((align(elapsed, ELAPSED_COLUMNS), Some(STYLE_DIM)));
            if let Some((files_rate, bytes_rate)) = &self.rates {
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((
                    format!("{} files/s", align(files_rate, RATE_FILES_COLUMNS)),
                    Some(STYLE_DIM),
                ));
                segments.push((" · ".to_owned(), Some(STYLE_DIM)));
                segments.push((align(bytes_rate, RATE_BYTES_COLUMNS), Some(STYLE_DIM)));
            }
        }
        segments
    }

    fn render(&self, color: bool) -> String {
        let mut out = String::new();
        let mut run: Option<(String, Option<AnsiStyle>)> = None;
        for (text, style) in self.segments() {
            match &mut run {
                Some((current, current_style)) if *current_style == style => {
                    current.push_str(&text);
                }
                _ => {
                    if let Some((current, current_style)) = run.take() {
                        out.push_str(&paint_segment(&current, current_style, color));
                    }
                    run = Some((text, style));
                }
            }
        }
        if let Some((current, current_style)) = run {
            out.push_str(&paint_segment(&current, current_style, color));
        }
        out
    }

    fn columns(&self) -> usize {
        let plain = self.render(false);
        // Count the spinner cell as 1 column (braille U+2800..U+28FF is narrow) and every
        // other non-ASCII char conservatively as 2 columns except middle dot `·` and `…`.
        plain
            .chars()
            .map(|c| {
                if c.is_ascii() || c == '·' || c == '…' || ('\u{2800}'..='\u{28ff}').contains(&c)
                {
                    1
                } else {
                    2
                }
            })
            .sum()
    }
}

fn paint_segment(text: &str, style: Option<AnsiStyle>, color: bool) -> String {
    match style {
        Some(style) => paint(text, style, color),
        None => text.to_owned(),
    }
}

/// Renders one single-line progress frame that fits inside `width` without wrapping.
///
/// Always leaves the final terminal column empty (`width.saturating_sub(1)`) so terminals
/// do not auto-wrap onto a second line. When the full frame exceeds that budget, it
/// shrinks deterministically while keeping fixed-width numeric alignment as long as
/// possible: optional throughput rates drop first, then secondary counters
/// (`records`/`dirs`/`requests`), then scope/phase padding, then bytes, then numeric
/// alignment, then scope elision, and finally minimal `spinner + phase`.
///
/// The returned string omits the leading `\r\x1b[2K`; `progress_ticker` prepends it.
pub(crate) fn render_frame(
    facts: &FrameFacts,
    elapsed: Duration,
    step: usize,
    width: usize,
    color: bool,
) -> String {
    let limit = width.saturating_sub(1);
    let mut slots = Slots::full(facts, elapsed, step);

    if slots.columns() > limit {
        slots.rates = None;
    }
    if slots.columns() > limit {
        slots.facts.drop_secondary();
    }
    if slots.columns() > limit {
        slots.scope_padded = false;
        slots.phase_padded = false;
    }
    if slots.columns() > limit {
        slots.facts.drop_bytes();
    }
    if slots.columns() > limit {
        slots.aligned = false;
    }
    if slots.columns() > limit
        && let Some(scope) = &slots.scope
    {
        let excess = slots.columns() - limit;
        let occupied = text_columns(scope);
        let target = occupied.saturating_sub(excess).max(MIN_SCOPE_COLUMNS);
        if target < occupied {
            slots.scope = Some(elide_middle(scope, target));
        }
    }
    if width < MIN_FULL_WIDTH || slots.columns() > limit {
        slots = Slots::minimal(facts.phase, step);
    }
    if slots.columns() > limit {
        return slots.render(false).chars().take(limit).collect();
    }
    slots.render(color)
}

#[cfg(test)]
mod tests {
    use urollup_core::selection::Agent;

    use super::*;

    fn interactive() -> TerminalFacts {
        TerminalFacts {
            stderr_is_terminal: true,
            term: Some(OsString::from("xterm-256color")),
            term_may_be_unset: false,
            ci: None,
        }
    }

    fn every_terminal() -> Vec<(TerminalFacts, bool)> {
        let mut readings = Vec::new();
        for stderr_is_terminal in [false, true] {
            for term in [None, Some("dumb"), Some(""), Some("xterm-256color")] {
                for term_may_be_unset in [false, true] {
                    for ci in [None, Some(""), Some("true")] {
                        let facts = TerminalFacts {
                            stderr_is_terminal,
                            term: term.map(OsString::from),
                            term_may_be_unset,
                            ci: ci.map(OsString::from),
                        };
                        let term_unset = term.is_none_or(str::is_empty);
                        let term_allows =
                            term == Some("xterm-256color") || (term_unset && term_may_be_unset);
                        let is_interactive =
                            stderr_is_terminal && term_allows && ci != Some("true");
                        readings.push((facts, is_interactive));
                    }
                }
            }
        }
        readings
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn decode_facts(phase: Phase) -> FrameFacts {
        FrameFacts {
            phase,
            scope: Some("codex (1/3)".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 84,
            sources_discovered: 2_860,
            decode: Some((1_204, 2_860)),
            bytes_read: 438_304_768, // 418 MiB
            records: 412_309,
            sessions: 0,
            requests: 0,
        }
    }

    #[test]
    fn interactive_gating_covers_every_terminal_combination() {
        for (facts, is_interactive) in every_terminal() {
            assert_eq!(facts.is_interactive(), is_interactive, "{facts:?}");
            for mode in [ProgressMode::Auto, ProgressMode::Always, ProgressMode::Never] {
                for machine in [false, true] {
                    for indexes in [false, true] {
                        let expected = is_interactive
                            && indexes
                            && match mode {
                                ProgressMode::Never => false,
                                ProgressMode::Always => true,
                                ProgressMode::Auto => !machine,
                            };
                        assert_eq!(
                            should_draw(mode, &facts, machine, indexes),
                            expected,
                            "{facts:?} {mode:?} machine={machine} indexes={indexes}"
                        );
                    }
                }
            }
        }
        assert!(interactive().is_interactive());
        assert!(!TerminalFacts::default().is_interactive());
    }

    #[test]
    fn whole_percent_never_rounds_to_100_before_completion() {
        assert_eq!(whole_percent(0, 100), 0);
        assert_eq!(whole_percent(999, 1_000), 99);
        assert_eq!(whole_percent(1_000, 1_000), 100);
        assert_eq!(whole_percent(1_050, 1_000), 100);
        assert_eq!(whole_percent(0, 0), 100);
    }

    #[test]
    fn human_bytes_and_counts_format_cleanly() {
        assert_eq!(human_count(0), "0");
        assert_eq!(human_count(999), "999");
        assert_eq!(human_count(1_000), "1,000");
        assert_eq!(human_count(1_234_567), "1,234,567");
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1_536), "1.5 KiB");
        assert_eq!(human_bytes(438_304_768), "418 MiB");
        assert_eq!(human_bytes(1_932_735_283), "1.8 GiB");
        assert_eq!(human_bytes(41_070_624_768), "38 GiB");
        // Half-up rounding boundaries promote to the next unit instead of printing 1024.
        assert_eq!(human_bytes(1_023 * 1_024 + 410), "1023 KiB"); // ~1023.4 KiB
        assert_eq!(human_bytes(1_023 * 1_024 + 511), "1023 KiB");
        assert_eq!(human_bytes(1_023 * 1_024 + 512), "1.0 MiB"); // 1023.5 KiB
        assert_eq!(human_bytes(1_023 * 1_048_576 + 524_287), "1023 MiB");
        assert_eq!(human_bytes(1_023 * 1_048_576 + 524_288), "1.0 GiB"); // 1023.5 MiB
        assert_eq!(human_bytes(1_023 * 1_073_741_824 + 536_870_912), "1.0 TiB"); // 1023.5 GiB
    }

    #[test]
    fn decode_rates_promotes_rounded_mib_threshold_to_gib() {
        let mut facts = decode_facts(Phase::Decoding);
        // 1023.95 MiB/s rounded to one decimal would be 1024.0 MiB/s; promote to 1.0 GiB/s.
        facts.bytes_read = 6 * 1_073_689_396;
        let (_, promoted) = decode_rates(&facts, ms(6_000)).expect("rates after 5 s");
        assert_eq!(promoted, "1.0 GiB/s");

        // Just below 1023.95 MiB/s stays in MiB/s.
        facts.bytes_read = 6 * 1_073_689_395;
        let (_, below) = decode_rates(&facts, ms(6_000)).expect("rates after 5 s");
        assert_eq!(below, "1023.9 MiB/s");
    }

    #[test]
    fn every_phase_renders_consistent_fdu_style_slots() {
        let discovering = FrameFacts {
            phase: Phase::Discovering,
            scope: Some("codex (1/3)".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 84,
            sources_discovered: 1_240,
            decode: None,
            bytes_read: 0,
            records: 0,
            sessions: 0,
            requests: 0,
        };
        assert_eq!(
            render_frame(&discovering, ms(600), 0, 120, false),
            "⠋ codex (1/3)       · Discovering ·   1,240 files ·     84 dirs ·   0.6 s"
        );

        let decoding = decode_facts(Phase::Decoding);
        assert_eq!(
            render_frame(&decoding, ms(3_100), 2, 120, false),
            "⠹ codex (1/3)       · Decoding    ·  42% · 1,204 / 2,860 files ·  418 MiB ·   412,309 records ·   3.1 s"
        );

        // After 5 seconds, cumulative throughput rates appear when width permits.
        assert_eq!(
            render_frame(&decoding, ms(6_000), 4, 150, false),
            "⠼ codex (1/3)       · Decoding    ·  42% · 1,204 / 2,860 files ·  418 MiB ·   412,309 records ·   6.0 s ·    201 files/s ·  69.7 MiB/s"
        );

        let reconciling = decode_facts(Phase::Reconciling);
        assert_eq!(
            render_frame(&reconciling, ms(4_200), 5, 120, false),
            "⠴ codex (1/3)       · Reconciling ·  42% · 1,204 / 2,860 files ·  418 MiB ·   412,309 records ·   4.2 s"
        );

        let summarizing = FrameFacts {
            phase: Phase::Summarizing,
            scope: Some("all".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 142,
            sources_discovered: 3_990,
            decode: Some((3_990, 3_990)),
            bytes_read: 3_113_851_289, // 2.9 GiB
            records: 1_304_220,
            sessions: 3_412,
            requests: 184_920,
        };
        assert_eq!(
            render_frame(&summarizing, ms(11_200), 7, 120, false),
            "⠧ all               · Summarizing ·   3,412 sessions ·   184,920 requests ·  2.9 GiB ·  11.2 s"
        );
    }

    #[test]
    fn fixed_width_segments_stay_aligned_across_agent_and_counter_updates() {
        let bullet_positions = |frame: &str| -> Vec<usize> {
            frame.chars().enumerate().filter_map(|(i, c)| (c == '·').then_some(i)).collect()
        };
        let early = FrameFacts {
            phase: Phase::Decoding,
            scope: Some("codex (1/3)".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 10,
            sources_discovered: 30_085,
            decode: Some((5, 30_085)),
            bytes_read: 512,
            records: 42,
            sessions: 0,
            requests: 0,
        };
        let mid = FrameFacts {
            phase: Phase::Decoding,
            scope: Some("claude (2/3)".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 40,
            sources_discovered: 30_085,
            decode: Some((4_865, 30_085)),
            bytes_read: 12 * 1_073_741_824,
            records: 412_309,
            sessions: 0,
            requests: 0,
        };
        let late = FrameFacts {
            phase: Phase::Reconciling,
            scope: Some("antigravity (3/3)".to_owned()),
            scope_width: SCOPE_MULTI_AGENT_WIDTH,
            dirs: 80,
            sources_discovered: 30_085,
            decode: Some((30_085, 30_085)),
            bytes_read: 24 * 1_073_741_824,
            records: 3_982_110,
            sessions: 0,
            requests: 0,
        };
        let f1 = render_frame(&early, ms(600), 0, 150, false);
        let f2 = render_frame(&mid, ms(22_900), 1, 150, false);
        let f3 = render_frame(&late, ms(142_300), 2, 150, false);
        // Leading 6 bullets (scope, phase, %, files, bytes, records -> elapsed) stay fixed.
        assert_eq!(&bullet_positions(&f1)[..6], &bullet_positions(&f2)[..6], "{f1}\n{f2}");
        assert_eq!(&bullet_positions(&f2)[..6], &bullet_positions(&f3)[..6], "{f2}\n{f3}");
        // Rates also stay fixed-width once both frames are past the 5 s threshold.
        assert_eq!(bullet_positions(&f2), bullet_positions(&f3), "{f2}\n{f3}");
    }

    #[test]
    fn colored_frame_uses_urollup_and_fdu_palette() {
        const CYAN: &str = "\u{1b}[36m";
        const BOLD: &str = "\u{1b}[1m";
        const DIM: &str = "\u{1b}[90m";
        const RESET: &str = "\u{1b}[0m";
        let scope_style = format!("{STYLE_SCOPE}");
        let scope_reset = format!("{STYLE_SCOPE:#}");

        let facts = FrameFacts {
            phase: Phase::Discovering,
            scope: Some("claude".to_owned()),
            scope_width: "claude".len(),
            dirs: 0,
            sources_discovered: 0,
            decode: None,
            bytes_read: 0,
            records: 0,
            sessions: 0,
            requests: 0,
        };
        assert_eq!(
            render_frame(&facts, ms(600), 0, 100, true),
            format!(
                "{CYAN}⠋{RESET} {scope_style}claude{scope_reset}{DIM} · {RESET}{BOLD}Discovering{RESET}{DIM} ·   0.6 s{RESET}"
            )
        );
    }

    #[test]
    fn frame_shrinks_cleanly_across_widths_and_never_wraps() {
        let decoding = decode_facts(Phase::Decoding);
        for width in [150, 140, 110, 90, 80, 70, 55, 40, 25, 18, 10, 4] {
            let plain = render_frame(&decoding, ms(6_000), 2, width, false);
            assert!(
                plain.chars().count() < width,
                "width={width} exceeded by {}: {plain:?}",
                plain.chars().count()
            );
        }
        // At 80 columns, rates + records + scope/phase padding drop while keeping fixed-width numeric slots and consistent bullets.
        assert_eq!(
            render_frame(&decoding, ms(6_000), 2, 80, false),
            "⠹ codex (1/3) · Decoding ·  42% · 1,204 / 2,860 files ·  418 MiB ·   6.0 s"
        );
        // Below 20 columns, minimal spinner + phase (truncated if narrower than the word).
        assert_eq!(render_frame(&decoding, ms(6_000), 2, 18, false), "⠹ Decoding");
        assert_eq!(render_frame(&decoding, ms(6_000), 2, 6, false), "⠹ Dec");
    }

    #[test]
    fn scope_formats_single_and_multi_agent_labels() {
        assert_eq!(
            format_scope(ProgressScope::Agent { agent: Agent::Codex, position: 0, count: 1 }),
            "codex"
        );
        assert_eq!(
            format_scope(ProgressScope::Agent { agent: Agent::Claude, position: 1, count: 3 }),
            "claude (2/3)"
        );
        assert_eq!(format_scope(ProgressScope::All), "all");
    }
}
