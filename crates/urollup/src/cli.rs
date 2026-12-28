//! Argument parsing, stream handling and exit translation for the `urollup` executable.
//!
//! [`run_for_process`] takes stdout and stderr as injected writers plus explicit
//! terminal capabilities, so stream and exit behavior is unit-testable without spawning
//! a process. stdout carries only requested data (help and version text count as
//! requested); every diagnostic goes to stderr.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::builder::styling::{AnsiColor, Style as AnsiStyle, Styles};
use clap::{Args, ColorChoice, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use urollup_core::accounting::pricing::builtin::builtin_price_table;
use urollup_core::accounting::pricing::overrides::load_price_table_with_overrides;
use urollup_core::adapters::discovery::DiscoveryEnvironment;
use urollup_core::adapters::{
    self, AdapterError, Decoding, Ingested, antigravity, claude_project, codex_rollout,
};
use urollup_core::cache::{self, CacheEntry, CachedSourceMeta, DiscoveryCache};
use urollup_core::ledger::admission::{Hold, MemoryAdmission};
use urollup_core::ledger::capacity::{
    ObservationCapacity, RamBudget, physical_memory_bytes, resolve_capacity,
};
use urollup_core::ledger::entities::Ownership;
use urollup_core::ledger::reconcile::ReconcileError;
use urollup_core::progress::{Progress, ProgressPhase};
use urollup_core::query::{
    GroupBy, LastDays, QueryMetadata, QuerySource, ReportOptions, ReportView, ResolvedTimeZone,
    ThreadWindowMap, TimeWindow, daily_with_pricing, populate_session_meta, report_with_pricing,
    sessions_with_pricing,
};
use urollup_core::selection::{
    Agent, CurrentEnvironment, Scope, SelectionError, SelectionQuery, SessionIndex,
    derive_agent_thread_id, project_matches_filter,
};
use urollup_core::sources::decode::strings_at;
use urollup_core::sources::manifest::Representation;
use urollup_core::sources::parallel;
use urollup_core::sources::reader::{self, LogicalSource, PeekLine, PeekLines, ReadOptions};
use urollup_core::sources::roots::{self, DiscoveredSource, Discovery, SourceFileMeta};

use crate::progress_line::{ProgressMode, ProgressPlan, TerminalFacts, should_draw};
use crate::progress_ticker::{ProgressIo, Ticker};

const STYLE_HEADING: AnsiStyle = AnsiColor::Cyan.on_default().bold();
const STYLE_ERROR: AnsiStyle = AnsiColor::Red.on_default().bold();
const STYLE_WARNING: AnsiStyle = AnsiColor::Yellow.on_default().bold();
const MAX_CATALOG_HEADER_BYTES: u64 = ReadOptions::DEFAULT_MAX_RECORD_BYTES as u64;
/// Bounded prefix peek window for uncached Claude files during `--since` pre-pruning.
const CLAUDE_SINCE_PEEK_BYTES: u64 = 64 * 1024;
const CLAUDE_SINCE_PEEK_LINES: usize = 32;
/// The longest line a catalog or classification peek buffers: one record.
const MAX_CATALOG_LINE: usize = ReadOptions::DEFAULT_MAX_RECORD_BYTES;
/// The environment variable that sets how many threads decode sources.
const JOBS_VARIABLE: &str = "UROLLUP_JOBS";
/// The most workers `UROLLUP_JOBS` may request, so a mistyped value cannot exhaust the
/// process's threads.
const MAX_JOBS: usize = 256;
/// The environment variable that prints privacy-safe run statistics to stderr.
const STATS_VARIABLE: &str = "UROLLUP_STATS";
/// The environment variable that sets the ingest RAM budget when `--max-ram` is omitted.
const MAX_RAM_VARIABLE: &str = "UROLLUP_MAX_RAM";
/// The environment variable carrying OS-separated additive source roots (ignored under
/// `--no-default-sources`).
const EXTRA_SOURCES_VARIABLE: &str = "UROLLUP_EXTRA_SOURCES";
const CLI_STYLES: Styles = Styles::styled()
    .header(STYLE_HEADING)
    .usage(STYLE_HEADING)
    .literal(AnsiColor::Green.on_default())
    .placeholder(AnsiColor::Cyan.on_default())
    .error(STYLE_ERROR)
    .valid(AnsiColor::Green.on_default())
    .invalid(AnsiColor::Yellow.on_default());

/// Whether the process streams are attached to interactive terminals.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TerminalContext {
    pub(crate) stdout_is_terminal: bool,
    pub(crate) stderr_is_terminal: bool,
}

/// Color-related environment state, separated from policy so tests do not mutate the
/// process environment.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ColorEnvironment {
    no_color: bool,
    force_color: bool,
}

impl ColorEnvironment {
    pub(crate) fn from_process() -> Self {
        Self {
            no_color: std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()),
            force_color: std::env::var_os("FORCE_COLOR")
                .is_some_and(|value| !value.is_empty() && value != "0"),
        }
    }
}

/// The process exit classes milestone 0.1 can produce.
///
/// The full contract in design §6.5 also defines 4 (exceeded threshold) and 130
/// (interrupted); those variants are added with the features that produce them, so no
/// variant exists that nothing returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Complete success.
    Success,
    /// Runtime failure, such as an I/O or write failure.
    Runtime,
    /// Invalid invocation or request.
    Usage,
    /// A required coverage condition was unmet (such as `--require-priced`).
    CoverageUnmet,
}

impl Exit {
    /// The numeric process exit status for this class.
    pub fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Runtime => 1,
            Self::Usage => 2,
            Self::CoverageUnmet => 3,
        }
    }
}

#[derive(Debug, Parser)]
// An explicit `bin_name` keeps help and usage text identical on every platform: clap would
// otherwise take it from argv[0], which is `urollup.exe` when Windows runs a full path.
#[command(name = "urollup", bin_name = "urollup", version, about, arg_required_else_help = true)]
struct Cli {
    /// Colorize human output: auto, always or never
    #[arg(long, value_enum, default_value_t = ColorWhen::Auto, global = true)]
    color: ColorWhen,

    /// Show interactive stderr progress: auto, always or never
    #[arg(long, value_enum, default_value_t = ProgressMode::Auto, global = true)]
    progress: ProgressMode,

    /// Disable the interactive progress indicator (equivalent to --progress never)
    #[arg(long, global = true)]
    no_progress: bool,

    #[command(subcommand)]
    command: Command,
}

/// When terminal styling should be enabled.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum ColorWhen {
    /// Style human output only when its destination is a terminal.
    #[default]
    Auto,
    /// Style human output even when its destination is redirected.
    Always,
    /// Never style output.
    Never,
}

#[derive(Clone, Debug, Subcommand)]
enum Command {
    /// Session report: totals, cost, cache, coverage, request sizes and separate breakdowns (default: --current, or --all with --source or --project)
    Report(ReportArgs),
    /// Calendar rollup by day (default: --all)
    Daily(DailyArgs),
    /// One row per session (default: --all)
    Sessions(SessionsArgs),
    /// Print or install the urollup agent skill
    Skill(SkillArgs),
}

#[cfg(test)]
impl Command {
    fn as_report(&self) -> Option<ReportCommand<'_>> {
        match self {
            Self::Report(args) => Some(ReportCommand::Report(args)),
            Self::Daily(args) => Some(ReportCommand::Daily(args)),
            Self::Sessions(args) => Some(ReportCommand::Sessions(args)),
            Self::Skill(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ReportCommand<'a> {
    Report(&'a ReportArgs),
    Daily(&'a DailyArgs),
    Sessions(&'a SessionsArgs),
}

impl<'a> ReportCommand<'a> {
    const fn name(self) -> &'static str {
        match self {
            Self::Report(_) => "report",
            Self::Daily(_) => "daily",
            Self::Sessions(_) => "sessions",
        }
    }

    const fn args(self) -> &'a SelectionArgs {
        match self {
            Self::Report(args) => &args.selection,
            Self::Daily(args) => &args.selection,
            Self::Sessions(args) => &args.selection,
        }
    }

    const fn defaults_to_all(self) -> bool {
        matches!(self, Self::Daily(_) | Self::Sessions(_))
    }
}

/// `skill` arguments: print the embedded agent skill, or install it for coding agents.
#[derive(Clone, Debug, Default, Args)]
struct SkillArgs {
    /// Install `SKILL.md` into `.agents/skills/urollup/` and `.claude/skills/urollup/` (project root by default, or `~` with `--user`)
    #[arg(long)]
    install: bool,

    /// With `--install`, write to user scope (`~/.agents/skills/urollup/` and `~/.claude/skills/urollup/`) instead of the project root
    #[arg(long, requires = "install", conflicts_with = "agent_base")]
    user: bool,

    /// With `--install`, write only under `<DIR>/skills/urollup/SKILL.md` (relative to the current directory)
    #[arg(long, value_name = "DIR", requires = "install", conflicts_with = "user")]
    agent_base: Option<PathBuf>,
}

/// Session selection shared by every milestone 0.1 report command.
#[derive(Clone, Debug, Default, Args)]
struct SelectionArgs {
    /// Select the session running this command from an exact agent environment signal
    #[arg(long)]
    current: bool,

    /// Select a native ID, analytical thr- ID, or transcript path; repeatable
    #[arg(long = "session", value_name = "SELECTOR")]
    sessions: Vec<OsString>,

    /// Read session selectors from a file (`-` for stdin), one per line (`#` comments and blank lines ignored); optional tab-delimited `<selector>\t<since>[\t<until>]` time bounds; repeatable
    #[arg(long = "sessions-from", value_name = "PATH")]
    sessions_from: Vec<PathBuf>,

    /// Select every discovered session
    #[arg(long)]
    all: bool,

    /// Include only selected threads or also their spawned subagent descendants
    #[arg(long, value_enum, value_name = "SCOPE")]
    scope: Option<ScopeArg>,

    /// Output formatting and visual presentation controls
    #[command(flatten)]
    output: OutputArgs,

    /// IANA timezone for calendar grouping; defaults to the system timezone
    #[arg(long, value_name = "ZONE")]
    timezone: Option<String>,

    /// Restrict selection to one or more agents; repeatable and comma-delimited
    #[arg(long = "agent", value_enum, value_delimiter = ',', value_name = "AGENT")]
    agents: Vec<AgentArg>,

    /// Restrict selection to one or more projects (supports `*` and `?` globs; use `unknown` for unattributed threads); repeatable and comma-delimited
    #[arg(long = "project", value_delimiter = ',', value_name = "PROJECT")]
    projects: Vec<String>,

    /// Exclude one or more projects (supports `*` and `?` globs; use `unknown` for unattributed threads); repeatable and comma-delimited
    #[arg(long = "exclude-project", value_delimiter = ',', value_name = "PROJECT")]
    exclude_projects: Vec<String>,

    /// Include usage at or after this local date (YYYY-MM-DD) or RFC 3339 timestamp
    #[arg(long, value_name = "DATE_OR_INSTANT")]
    since: Option<String>,

    /// Include usage through this local date (YYYY-MM-DD, inclusive) or before this RFC 3339 timestamp (exclusive)
    #[arg(long, value_name = "DATE_OR_INSTANT")]
    until: Option<String>,

    /// Add a source root or JSONL artifact; repeatable
    #[arg(long = "source", value_name = "PATH")]
    sources: Vec<PathBuf>,

    /// Read source paths from a file (`-` for stdin), one per line (`#` comments and blank lines ignored); repeatable
    #[arg(long = "sources-from", value_name = "PATH")]
    sources_from: Vec<PathBuf>,

    /// Read only paths named by --source (and --sources-from), ignoring default roots and `UROLLUP_EXTRA_SOURCES`
    #[arg(long)]
    no_default_sources: bool,

    /// Per-agent observation row ceiling sized from a byte budget (512M, 1.5G, 8GiB) or a percent of physical RAM (25%). Default: 25% of RAM, or 2 GiB if RAM cannot be read. `UROLLUP_MAX_RAM` sets the same value when this flag is omitted
    #[arg(long, value_name = "SIZE")]
    max_ram: Option<String>,

    /// Exact per-agent observation row ceiling (must be >= 1). When set with --max-ram, the stricter (smaller) ceiling wins
    #[arg(long, value_name = "N")]
    max_rows: Option<u64>,

    #[command(flatten)]
    cache: CacheArgs,

    #[command(flatten)]
    pricing: PricingArgs,
}

#[derive(Clone, Debug, Default, Args)]
struct CacheArgs {
    /// Disable reading and writing the local SQLite discovery metadata cache
    #[arg(long)]
    no_cache: bool,

    /// Clear and rebuild the local SQLite discovery metadata cache
    #[arg(long, conflicts_with = "no_cache")]
    rebuild_cache: bool,
}

#[derive(Clone, Debug, Default, Args)]
struct OutputArgs {
    /// Output format: table, text, markdown (md), json, jsonl or yaml
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    format: OutputFormat,

    /// Width of proportional share bars in human output (default: 10 for text, 0 for table; 0 hides bars)
    #[arg(long, value_name = "N")]
    bar_size: Option<usize>,

    /// Use narrow compact columns for small terminals (human formats only)
    #[arg(long)]
    compact: bool,

    /// Omit monetary cost amounts while keeping pricing coverage counts
    #[arg(long)]
    no_cost: bool,

    /// Show exact comma-separated token integers instead of scaled K/M/B/T units in human output
    #[arg(long)]
    exact: bool,
}

#[derive(Clone, Debug, Default, Args)]
struct PricingArgs {
    /// Load custom list-price override JSON file(s) (`urollup:PriceTable/v1`); repeatable
    #[arg(long = "prices", alias = "pricing-file", value_name = "PATH")]
    prices: Vec<PathBuf>,

    /// Exit with status 3 if any counted request or token lacks a matching list-price rate
    #[arg(long)]
    require_priced: bool,
}

/// `report` arguments: the shared selection plus multi-view sections and breakdowns.
///
/// `daily` and `sessions` do not take `--group-by`, so clap rejects it there as a usage
/// error instead of accepting a flag the rollups would ignore. Joint calendar and
/// dimension grouping is planned separately (uro-qvp1).
#[derive(Clone, Debug, Default, Args)]
struct ReportArgs {
    #[command(flatten)]
    selection: SelectionArgs,

    /// One separate breakdown per dimension; dimensions are never combined. Repeatable and comma-delimited. Default: every dimension
    // Help lists options by display order, then by long name. Clap numbers the flattened
    // selection from 0, so 16 is `--source`'s slot: `--group-by` follows `--timezone`,
    // `--agent`, `--project`, `--exclude-project`, `--since`, and `--until` and precedes
    // `--source`.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "DIMENSION", display_order = 16)]
    group_by: Vec<GroupByArg>,

    /// Select report sections from a single ingest pass; repeatable and comma-delimited (`full` = summary,breakdowns,daily,agents)
    #[arg(long, value_enum, value_delimiter = ',', value_name = "VIEW")]
    view: Vec<ReportViewArg>,

    /// Shorthand for `--view full` (summary, breakdowns, recent daily, and per-agent sections)
    #[arg(long, conflicts_with = "view")]
    full: bool,

    /// Limit embedded `daily` sections to the trailing N active dates, or `all` (default: 14 under `--full` when no time window is set)
    #[arg(long, value_name = "N|all")]
    last: Option<LastDaysArg>,

    /// Show only the top N rows per breakdown or sessions table (rolling remaining rows into an other row); JSON, JSONL and YAML output stay complete
    #[arg(long, value_name = "N")]
    top: Option<NonZeroUsize>,
}

/// `daily` arguments: the shared selection plus trailing-day limiting.
#[derive(Clone, Debug, Default, Args)]
struct DailyArgs {
    #[command(flatten)]
    selection: SelectionArgs,

    /// Keep only the trailing N active dates in the report timezone, or `all`
    #[arg(long, value_name = "N|all")]
    last: Option<LastDaysArg>,
}

/// `sessions` arguments: the shared selection plus top-N row limiting and opt-in metadata.
#[derive(Clone, Debug, Default, Args)]
struct SessionsArgs {
    #[command(flatten)]
    selection: SelectionArgs,

    /// Show only the top N sessions by token usage (rolling remaining rows into an other row); JSON/JSONL/YAML stay complete
    #[arg(long, value_name = "N")]
    top: Option<NonZeroUsize>,

    /// Include opt-in privacy-sensitive session metadata (`title`, `first_prompt`, `cwd`) in structured output via a bounded post-selection peek
    #[arg(long)]
    with_meta: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum ReportViewArg {
    Summary,
    Breakdowns,
    Daily,
    Agents,
    Sessions,
    Full,
}

impl From<ReportViewArg> for ReportView {
    fn from(value: ReportViewArg) -> Self {
        match value {
            ReportViewArg::Summary => Self::Summary,
            ReportViewArg::Breakdowns => Self::Breakdowns,
            ReportViewArg::Daily => Self::Daily,
            ReportViewArg::Agents => Self::Agents,
            ReportViewArg::Sessions => Self::Sessions,
            ReportViewArg::Full => Self::Full,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct LastDaysArg(LastDays);

impl std::str::FromStr for LastDaysArg {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("all") {
            return Ok(Self(LastDays::All));
        }
        let count = trimmed.parse::<NonZeroUsize>().map_err(|_| {
            format!("invalid --last value {raw:?}: expected a positive integer or 'all'")
        })?;
        Ok(Self(LastDays::Count(count)))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum AgentArg {
    Claude,
    Codex,
    Antigravity,
}

impl From<AgentArg> for Agent {
    fn from(value: AgentArg) -> Self {
        match value {
            AgentArg::Claude => Self::Claude,
            AgentArg::Codex => Self::Codex,
            AgentArg::Antigravity => Self::Antigravity,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum ScopeArg {
    #[value(name = "self")]
    SelfOnly,
    Descendants,
}

impl From<ScopeArg> for Scope {
    fn from(value: ScopeArg) -> Self {
        match value {
            ScopeArg::SelfOnly => Self::SelfOnly,
            ScopeArg::Descendants => Self::Descendants,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum OutputFormat {
    #[default]
    Table,
    Text,
    #[value(alias = "md")]
    Markdown,
    Json,
    Jsonl,
    Yaml,
}

impl OutputFormat {
    /// Whether this format is structured or document markup that must remain strictly
    /// ANSI-free and suppress interactive progress.
    const fn is_plain_only(self) -> bool {
        matches!(self, Self::Markdown | Self::Json | Self::Jsonl | Self::Yaml)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum GroupByArg {
    Agent,
    Project,
    Account,
    Model,
    Effort,
}

impl From<GroupByArg> for GroupBy {
    fn from(value: GroupByArg) -> Self {
        match value {
            GroupByArg::Agent => Self::Agent,
            GroupByArg::Project => Self::Project,
            GroupByArg::Account => Self::Account,
            GroupByArg::Model => Self::Model,
            GroupByArg::Effort => Self::Effort,
        }
    }
}

/// Parse `args` (including the program name), perform the command and return its exit
/// class.
///
/// Output written to `stdout` is flushed before a success is reported, so a failed write
/// can never be reported as success. A consumer that closes stdout after the output was
/// produced is still success (design §6.5).
#[cfg(test)]
fn run<I, T>(args: I, stdout: &mut dyn Write, stderr: &mut dyn Write) -> Exit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_with_context(args, stdout, stderr, TerminalContext::default(), ColorEnvironment::default())
}

#[cfg(test)]
fn run_with_stdin<I, T>(
    args: I,
    stdin: &mut dyn io::Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Exit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let terminals = TerminalContext::default();
    let facts = TerminalFacts::from_stderr_and_env(
        terminals.stderr_is_terminal,
        Some(OsString::from("xterm-256color")),
        None,
    );
    let never = Duration::from_secs(60 * 60);
    let progress_io = ProgressIo {
        out: Box::new(io::sink()),
        timing: crate::progress_ticker::Timing { delay: never, tick: never },
        width: || 80,
    };
    run_for_process(
        args,
        stdin,
        stdout,
        stderr,
        terminals,
        &facts,
        ColorEnvironment::default(),
        progress_io,
    )
}

/// Run with explicit terminal and environment capabilities (non-drawing inert progress
/// for unit tests that do not test the progress ticker directly).
#[cfg(test)]
pub(crate) fn run_with_context<I, T>(
    args: I,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    terminals: TerminalContext,
    color_environment: ColorEnvironment,
) -> Exit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let facts = TerminalFacts::from_stderr_and_env(
        terminals.stderr_is_terminal,
        Some(OsString::from("xterm-256color")),
        None,
    );
    let never = Duration::from_secs(60 * 60);
    let progress_io = ProgressIo {
        out: Box::new(io::sink()),
        timing: crate::progress_ticker::Timing { delay: never, tick: never },
        width: || 80,
    };
    let mut empty = io::empty();
    run_for_process(
        args,
        &mut empty,
        stdout,
        stderr,
        terminals,
        &facts,
        color_environment,
        progress_io,
    )
}

/// Run with explicit stdin, terminal facts, color environment, and progress ticker I/O.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_for_process<I, T>(
    args: I,
    stdin: &mut dyn io::Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    terminals: TerminalContext,
    terminal_facts: &TerminalFacts,
    color_environment: ColorEnvironment,
    progress_io: ProgressIo,
) -> Exit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    run_for_process_with_hook(
        args,
        stdin,
        stdout,
        stderr,
        ProcessEnvironment { terminals, terminal_facts, color_environment, progress_io },
        |_| {},
    )
}

struct ProcessEnvironment<'a> {
    terminals: TerminalContext,
    terminal_facts: &'a TerminalFacts,
    color_environment: ColorEnvironment,
    progress_io: ProgressIo,
}

fn run_for_process_with_hook<I, T>(
    args: I,
    stdin: &mut dyn io::Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    env: ProcessEnvironment<'_>,
    before_stop: impl FnOnce(&Ticker),
) -> Exit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let ProcessEnvironment { terminals, terminal_facts, color_environment, progress_io } = env;
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let requested_color = requested_color(&args);
    let machine_requested = machine_format_requested(&args);
    let command = Cli::command().styles(CLI_STYLES).color(ColorChoice::Always);
    let matches = match command.try_get_matches_from(&args) {
        Ok(matches) => matches,
        Err(error) => {
            return report_parse_outcome(
                &error,
                stdout,
                stderr,
                terminals,
                ColorContext {
                    when: requested_color,
                    machine: machine_requested,
                    environment: color_environment,
                },
            );
        }
    };
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = writeln!(stderr, "error: {error}");
            return Exit::Usage;
        }
    };
    let report_command = match &cli.command {
        Command::Skill(skill_args) => {
            let stderr_color =
                ColorContext { when: cli.color, machine: false, environment: color_environment }
                    .enabled(terminals.stderr_is_terminal);
            return execute_skill(skill_args, stdout, stderr, stderr_color);
        }
        Command::Report(args) => ReportCommand::Report(args),
        Command::Daily(args) => ReportCommand::Daily(args),
        Command::Sessions(args) => ReportCommand::Sessions(args),
    };
    let machine = report_command.args().output.format.is_plain_only();
    let stdout_color = ColorContext { when: cli.color, machine, environment: color_environment }
        .enabled(terminals.stdout_is_terminal);
    let stderr_color = ColorContext { when: cli.color, machine, environment: color_environment }
        .enabled(terminals.stderr_is_terminal);
    let progress_color =
        ColorContext { when: cli.color, machine: false, environment: color_environment }
            .enabled(terminals.stderr_is_terminal);
    let show_stats = match stats_requested(std::env::var_os(STATS_VARIABLE).as_deref()) {
        Ok(show_stats) => show_stats,
        Err(failure) => return report_failure(stderr, &failure, stderr_color),
    };
    let progress_mode = if cli.no_progress { ProgressMode::Never } else { cli.progress };
    let draw_progress = should_draw(progress_mode, terminal_facts, machine, true);
    let mut stats = Stats::default();
    let started = Instant::now();
    let (progress_handle, mut ticker) = if draw_progress {
        let handle = Progress::new();
        let plan = ProgressPlan { draw: true, color: progress_color };
        let ticker = Ticker::start(plan, handle.clone(), started, progress_io);
        (Some(handle), Some(ticker))
    } else {
        (None, None)
    };
    let result = execute(report_command, stdin, stdout_color, &mut stats, progress_handle.as_ref());
    let total = started.elapsed();
    if let Some(mut ticker) = ticker.take() {
        before_stop(&ticker);
        ticker.stop();
    }
    if show_stats {
        // Statistics are diagnostics: a closed stderr must not change the outcome.
        let _ = stderr.write_all(stats.render(total).as_bytes()).and_then(|()| stderr.flush());
    }
    match result {
        Ok(output) => {
            for warning in &output.warnings {
                let label = paint("warning:", STYLE_WARNING, stderr_color);
                let _ = writeln!(stderr, "{label} {warning}");
            }
            let write_exit = finish_stdout(
                stdout.write_all(output.text.as_bytes()).and_then(|()| stdout.flush()),
                stderr,
                stderr_color,
            );
            if write_exit != Exit::Success {
                return write_exit;
            }
            if let Some(message) = output.coverage_unmet {
                report_failure(
                    stderr,
                    &Failure { exit: Exit::CoverageUnmet, message },
                    stderr_color,
                )
            } else {
                Exit::Success
            }
        }
        Err(failure) => report_failure(stderr, &failure, stderr_color),
    }
}

/// Write a failure's diagnostic to stderr and return its exit class.
fn report_failure(stderr: &mut dyn Write, failure: &Failure, color: bool) -> Exit {
    let label = paint("error:", STYLE_ERROR, color);
    let _ = writeln!(stderr, "{label} {}", failure.message);
    failure.exit
}

struct Corpus {
    claude: Ingested,
    codex: Ingested,
    antigravity: Ingested,
    antigravity_roots: Vec<PathBuf>,
    included_agents: BTreeSet<Agent>,
    index: SessionIndex,
}

impl Corpus {
    #[allow(clippy::too_many_arguments)]
    fn discover(
        args: &SelectionArgs,
        explicit_sources: &[PathBuf],
        extra_sources: &[PathBuf],
        query: &SelectionQuery,
        window: TimeWindow,
        allowed_agents: &BTreeSet<Agent>,
        stats: &mut Stats,
        progress: Option<&Progress>,
    ) -> Result<(Self, Vec<String>), Failure> {
        let current_only_agent =
            if query.sessions.is_empty() { query.current.as_ref().map(|c| c.agent) } else { None };
        let include = |agent: Agent| {
            (allowed_agents.is_empty() || allowed_agents.contains(&agent))
                && current_only_agent.is_none_or(|only| only == agent)
        };
        let started = Instant::now();
        let workers = decoding_workers(std::env::var_os(JOBS_VARIABLE).as_deref())?;
        let capacity = ingest_capacity(
            args.max_ram.as_deref(),
            args.max_rows,
            std::env::var_os(MAX_RAM_VARIABLE).as_deref(),
            physical_memory_bytes,
        )?;
        stats.workers = Some(workers);
        // Open the local rebuildable SQLite discovery metadata cache unless `--no-cache`
        // was requested; any filesystem or SQLite error degrades cleanly to uncached mode.
        let mut cache_stats = (!args.cache.no_cache).then(CacheStats::default);
        let mut discovery_cache = if args.cache.no_cache {
            None
        } else if let Some(path) = cache::default_cache_path()
            && let Ok(cache) = DiscoveryCache::open(&path, args.cache.rebuild_cache)
        {
            Some(cache)
        } else {
            if let Some(cs) = &mut cache_stats {
                cs.degraded = true;
            }
            None
        };
        // One ledger for the invocation. Until process-wide admission is wired in, it
        // never refuses bytes and keeps the per-agent row ceiling. The peeks that classify
        // `--source` roots and catalog session families read on this thread under the
        // coordinating slot, which the first decode checkpoint releases.
        let admission = MemoryAdmission::unlimited().with_row_ceiling(capacity);
        admission
            .raise_hold(Hold::Coordinating, adapters::worker_slot(&[]))
            .map_err(|error| Failure::adapter(&error.into()))?;
        let environment = DiscoveryEnvironment::from_process();
        let (mut claude_roots, claude_missing_is_error) =
            if args.no_default_sources || !include(Agent::Claude) {
                (Vec::new(), false)
            } else {
                let selected = environment.claude_project_roots();
                let missing_is_error = selected.missing_is_error();
                (selected.roots, missing_is_error)
            };
        let (mut codex_roots, codex_missing_is_error) =
            if args.no_default_sources || !include(Agent::Codex) {
                (Vec::new(), false)
            } else {
                let selected = environment.codex_homes();
                let missing_is_error = selected.missing_is_error();
                (selected.roots, missing_is_error)
            };
        let (mut antigravity_roots, antigravity_missing_is_error) =
            if args.no_default_sources || !include(Agent::Antigravity) {
                (Vec::new(), false)
            } else {
                let selected = environment.antigravity_dirs();
                let missing_is_error = selected.missing_is_error();
                (selected.roots, missing_is_error)
            };
        if let Some(progress) = progress {
            progress.enter(ProgressPhase::Discovering);
        }
        let mut warnings = Vec::new();
        for source in explicit_sources {
            for explicit in classify_explicit_source(source, &admission)? {
                match explicit {
                    ExplicitDialect::Claude(root) if include(Agent::Claude) => {
                        claude_roots.push(root);
                    }
                    ExplicitDialect::Codex(root) if include(Agent::Codex) => {
                        codex_roots.push(root);
                    }
                    ExplicitDialect::Antigravity(root) if include(Agent::Antigravity) => {
                        antigravity_roots.push(root);
                    }
                    ExplicitDialect::UsageFreeLegacy(path) => {
                        warnings.push(format!(
                            "source {} contains only usage-free or unrecognized files; continuing with no usage counted from it",
                            path.display()
                        ));
                    }
                    ExplicitDialect::Claude(_)
                    | ExplicitDialect::Codex(_)
                    | ExplicitDialect::Antigravity(_) => {}
                }
            }
        }
        if !args.no_default_sources {
            for source in extra_sources {
                let classified =
                    classify_explicit_source(source, &admission).map_err(|err| Failure {
                        exit: err.exit,
                        message: format!("{EXTRA_SOURCES_VARIABLE}: {}", err.message),
                    })?;
                for explicit in classified {
                    match explicit {
                        ExplicitDialect::Claude(root) if include(Agent::Claude) => {
                            claude_roots.push(root);
                        }
                        ExplicitDialect::Codex(root) if include(Agent::Codex) => {
                            codex_roots.push(root);
                        }
                        ExplicitDialect::Antigravity(root) if include(Agent::Antigravity) => {
                            antigravity_roots.push(root);
                        }
                        ExplicitDialect::UsageFreeLegacy(path) => {
                            warnings.push(format!(
                                "{EXTRA_SOURCES_VARIABLE} source {} contains only usage-free or unrecognized files; continuing with no usage counted from it",
                                path.display()
                            ));
                        }
                        ExplicitDialect::Claude(_)
                        | ExplicitDialect::Codex(_)
                        | ExplicitDialect::Antigravity(_) => {}
                    }
                }
            }
        }
        let codex_roots = codex_rollout::rollout_roots(&codex_roots);
        let discover_count = usize::from(!claude_roots.is_empty())
            + usize::from(!codex_roots.is_empty())
            + usize::from(!antigravity_roots.is_empty());
        let mut discover_pos = 0_usize;
        if !claude_roots.is_empty() {
            if let Some(progress) = progress {
                progress.set_agent_scope(Agent::Claude, discover_pos, discover_count);
            }
            discover_pos += 1;
        }
        let fast_current = if query.sessions.is_empty() { query.current.as_ref() } else { None };
        let mut claude_fast = false;
        let mut claude_discovery = if !claude_roots.is_empty()
            && let Some(current) = fast_current.filter(|c| c.agent == Agent::Claude)
            && let Some(fast) =
                try_fast_discover_claude(&claude_roots, &current.selector, &admission)
        {
            claude_fast = true;
            stats.discovery_fast_path = Some(Agent::Claude.token());
            fast
        } else {
            roots::discover_with_progress(&claude_roots, progress)
        };
        if !codex_roots.is_empty() {
            if let Some(progress) = progress {
                progress.set_agent_scope(Agent::Codex, discover_pos, discover_count);
            }
            discover_pos += 1;
        }
        // Codex `--current` always runs a Codex-only walk (Claude and Antigravity are
        // already skipped via `current_only_agent`) and uses the warm discovery cache +
        // multi-line header peeking in `codex_catalog_sources_with_cache`, ensuring
        // incoming child/fork rollouts, `payload.session_id` rollouts, and multi-line
        // headers are never omitted under either `--scope self` or `--scope descendants`.
        let mut codex_discovery = roots::discover_with_progress(&codex_roots, progress);
        if !antigravity_roots.is_empty()
            && let Some(progress) = progress
        {
            progress.set_agent_scope(Agent::Antigravity, discover_pos, discover_count);
        }
        let mut ag_fast = false;
        let mut antigravity_discovery = if !antigravity_roots.is_empty()
            && let Some(current) = fast_current.filter(|c| c.agent == Agent::Antigravity)
            && let Some(fast) = try_fast_discover_antigravity(&antigravity_roots, &current.selector)
        {
            ag_fast = true;
            stats.discovery_fast_path = Some(Agent::Antigravity.token());
            fast
        } else {
            antigravity::discover_roots_with_progress(&antigravity_roots, progress)
        };
        // Every worker slot, the coordinating one included, carries the decoders of the
        // compressed sources discovery found.
        let slot =
            adapters::worker_slot(&[&claude_discovery, &codex_discovery, &antigravity_discovery]);
        admission
            .raise_hold(Hold::Coordinating, slot)
            .map_err(|error| Failure::adapter(&error.into()))?;

        let (claude_roots_fp, codex_roots_fp, ag_roots_fp) = if discovery_cache.is_some() {
            (
                cache::roots_fingerprint(&claude_roots),
                cache::roots_fingerprint(&codex_roots),
                cache::roots_fingerprint(&antigravity_roots),
            )
        } else {
            (String::new(), String::new(), String::new())
        };
        let claude_cached = load_cache_for_discovery(
            discovery_cache.as_ref(),
            Agent::Claude,
            &claude_roots_fp,
            &claude_discovery,
            cache_stats.as_mut(),
        );
        let codex_cached = load_cache_for_discovery(
            discovery_cache.as_ref(),
            Agent::Codex,
            &codex_roots_fp,
            &codex_discovery,
            cache_stats.as_mut(),
        );
        let ag_cached = load_cache_for_discovery(
            discovery_cache.as_ref(),
            Agent::Antigravity,
            &ag_roots_fp,
            &antigravity_discovery,
            cache_stats.as_mut(),
        );

        let mut header_upserts: Vec<CacheEntry> = Vec::new();
        let selection_narrowed = query.current.is_some() || !query.sessions.is_empty();
        narrow_discoveries_with_cache(
            &mut claude_discovery,
            &mut codex_discovery,
            &mut antigravity_discovery,
            &antigravity_roots,
            query,
            &admission,
            &claude_cached,
            &codex_cached,
        )?;
        let has_project_filter = !query.projects.is_empty() || !query.exclude_projects.is_empty();
        let mut codex_pruned_by_project = false;
        let mut ag_pruned_by_project = false;
        if has_project_filter && query.current.is_none() && query.sessions.is_empty() {
            let codex_before = codex_discovery.sources.len();
            let ag_before = antigravity_discovery.sources.len();
            let before = codex_before + ag_before;
            narrow_discoveries_by_project_with_cache(
                &mut claude_discovery,
                &mut codex_discovery,
                &mut antigravity_discovery,
                &antigravity_roots,
                &query.projects,
                &query.exclude_projects,
                &admission,
                &codex_cached,
                &codex_roots_fp,
                discovery_cache.is_some().then_some(&mut header_upserts),
            );
            codex_pruned_by_project = codex_discovery.sources.len() < codex_before;
            ag_pruned_by_project = antigravity_discovery.sources.len() < ag_before;
            let after = codex_discovery.sources.len() + antigravity_discovery.sources.len();
            if let Some(cs) = &mut cache_stats {
                cs.pruned = cs.pruned.saturating_add(before.saturating_sub(after) as u64);
            }
        }
        let mut claude_pruned_by_since = false;
        let mut codex_pruned_by_since = false;
        let mut ag_pruned_by_since = false;
        if let Some(since) = window.since
            && query.current.is_none()
            && query.sessions.is_empty()
        {
            let claude_before = claude_discovery.sources.len();
            let codex_before = codex_discovery.sources.len();
            let ag_before = antigravity_discovery.sources.len();
            let before = claude_before + codex_before + ag_before;
            let project_filter =
                has_project_filter.then_some((&query.projects, &query.exclude_projects));
            narrow_discoveries_by_since(
                &mut claude_discovery,
                &mut codex_discovery,
                &mut antigravity_discovery,
                &antigravity_roots,
                since.as_nanosecond(),
                project_filter,
                &admission,
                &claude_cached,
                &codex_cached,
                &ag_cached,
            );
            claude_pruned_by_since = claude_discovery.sources.len() < claude_before;
            codex_pruned_by_since = codex_discovery.sources.len() < codex_before;
            ag_pruned_by_since = antigravity_discovery.sources.len() < ag_before;
            let after = claude_discovery.sources.len()
                + codex_discovery.sources.len()
                + antigravity_discovery.sources.len();
            if let Some(cs) = &mut cache_stats {
                cs.pruned = cs.pruned.saturating_add(before.saturating_sub(after) as u64);
            }
        }
        stats.phase("discovery", started);
        let total_sources = u64::try_from(
            codex_discovery
                .sources
                .len()
                .saturating_add(claude_discovery.sources.len())
                .saturating_add(antigravity_discovery.sources.len()),
        )
        .unwrap_or(u64::MAX);
        if let Some(progress) = progress {
            progress.begin_decoding(total_sources);
        }
        let uninstrumented = Decoding::new(&admission, workers, slot);
        let decoding = match progress {
            Some(progress) => uninstrumented.with_progress(progress),
            None => uninstrumented,
        };
        // The threads decode runs on, which a budget can make fewer than the workers asked
        // for; with this ledger's unlimited budget, the same count.
        stats.workers = Some(decoding.threads());

        let codex_has_sources = !codex_discovery.sources.is_empty();
        let claude_has_sources = !claude_discovery.sources.is_empty();
        let antigravity_has_sources = !antigravity_discovery.sources.is_empty();
        let ingest_count = usize::from(codex_has_sources)
            + usize::from(claude_has_sources)
            + usize::from(antigravity_has_sources);
        let mut ingest_pos = 0_usize;

        // Only upsert full reconciled cache entries for an agent when this run reconciled
        // the full unpruned set of discovered roots (never a narrowed `--session`,
        // `--current`, pruned `--project`/`--exclude-project`/`--since`, or single-file
        // `--source` subset); rows are also scoped by `roots_fingerprint` so directory
        // `--source` subsets cannot poison full-root runs.
        let record_cache = discovery_cache.is_some();
        let record_codex_full = record_cache
            && !selection_narrowed
            && !codex_pruned_by_project
            && !codex_pruned_by_since
            && !codex_roots.iter().any(|r| r.is_file());
        let record_claude_full = record_cache
            && !selection_narrowed
            && !claude_fast
            && !claude_pruned_by_since
            && !claude_roots.iter().any(|r| r.is_file());
        let record_ag_full = record_cache
            && !selection_narrowed
            && !ag_fast
            && !ag_pruned_by_project
            && !ag_pruned_by_since
            && !antigravity_roots.iter().any(|r| r.is_file());
        let codex_fps =
            if record_codex_full { snapshot_fingerprints(&codex_discovery) } else { Vec::new() };
        let claude_fps =
            if record_claude_full { snapshot_fingerprints(&claude_discovery) } else { Vec::new() };
        let ag_fps =
            if record_ag_full { snapshot_fingerprints(&antigravity_discovery) } else { Vec::new() };
        let mut full_upserts: Vec<CacheEntry> = Vec::new();

        // Codex is the larger corpus. Index and drop each dialect's discovery tables before
        // the next starts, so the peak is one ingest working set plus compact ledgers.
        let mut index = SessionIndex::default();
        let mut index_elapsed = Duration::ZERO;

        if codex_has_sources {
            if let Some(progress) = progress {
                progress.set_agent_scope(Agent::Codex, ingest_pos, ingest_count);
                progress.enter(ProgressPhase::Decoding);
            }
            ingest_pos += 1;
        }
        let started = Instant::now();
        let mut codex = codex_rollout::ingest_discovery_with_admission(
            codex_discovery,
            codex_missing_is_error,
            if codex_has_sources { &decoding } else { &uninstrumented },
        )
        .map_err(|error| Failure::adapter(&error))?;
        stats.phase("codex_ingest", started);
        stats.agent("codex", &codex);
        if record_codex_full && !codex_fps.is_empty() {
            extract_cache_entries(
                Agent::Codex,
                &codex_roots_fp,
                &codex,
                &codex_fps,
                &mut full_upserts,
            );
        }
        if codex_has_sources && let Some(progress) = progress {
            progress.enter(ProgressPhase::Indexing);
        }
        let started = Instant::now();
        index.add(Agent::Codex, &codex).map_err(|error| Failure::selection(&error))?;
        codex.release_discovery();
        index_elapsed += started.elapsed();

        if claude_has_sources {
            if let Some(progress) = progress {
                progress.set_agent_scope(Agent::Claude, ingest_pos, ingest_count);
                progress.enter(ProgressPhase::Decoding);
            }
            ingest_pos += 1;
        }
        let started = Instant::now();
        let mut claude = claude_project::ingest_discovery_with_admission(
            claude_discovery,
            claude_missing_is_error,
            if claude_has_sources { &decoding } else { &uninstrumented },
        )
        .map_err(|error| Failure::adapter(&error))?;
        stats.phase("claude_ingest", started);
        stats.agent("claude", &claude);
        if record_claude_full && !claude_fps.is_empty() {
            extract_cache_entries(
                Agent::Claude,
                &claude_roots_fp,
                &claude,
                &claude_fps,
                &mut full_upserts,
            );
        }
        if claude_has_sources && let Some(progress) = progress {
            progress.enter(ProgressPhase::Indexing);
        }
        let started = Instant::now();
        index.add(Agent::Claude, &claude).map_err(|error| Failure::selection(&error))?;
        claude.release_discovery();
        index_elapsed += started.elapsed();

        if antigravity_has_sources && let Some(progress) = progress {
            progress.set_agent_scope(Agent::Antigravity, ingest_pos, ingest_count);
            progress.enter(ProgressPhase::Decoding);
        }
        let started = Instant::now();
        let mut antigravity = antigravity::ingest_discovery_with_admission(
            antigravity_discovery,
            &antigravity_roots,
            antigravity_missing_is_error,
            if antigravity_has_sources { &decoding } else { &uninstrumented },
        )
        .map_err(|error| Failure::adapter(&error))?;
        stats.phase("antigravity_ingest", started);
        stats.agent("antigravity", &antigravity);
        if record_ag_full && !ag_fps.is_empty() {
            extract_cache_entries(
                Agent::Antigravity,
                &ag_roots_fp,
                &antigravity,
                &ag_fps,
                &mut full_upserts,
            );
        }
        if antigravity_has_sources && let Some(progress) = progress {
            progress.enter(ProgressPhase::Indexing);
        }
        let started = Instant::now();
        index.add(Agent::Antigravity, &antigravity).map_err(|error| Failure::selection(&error))?;
        antigravity.release_discovery();
        index_elapsed += started.elapsed();

        if let Some(cache) = discovery_cache.as_mut() {
            if !full_upserts.is_empty()
                && cache.upsert_batch(&full_upserts).is_err()
                && let Some(cs) = &mut cache_stats
            {
                cs.degraded = true;
            }
            // Partial header-only peeks use `INSERT OR IGNORE` so they never clobber
            // complete reconciled rows or `may_have_external_copies = true` rows.
            if !header_upserts.is_empty()
                && cache.put_if_absent_batch(&header_upserts).is_err()
                && let Some(cs) = &mut cache_stats
            {
                cs.degraded = true;
            }
        }
        stats.cache = cache_stats;

        let included_agents = if let Some(only) = current_only_agent {
            BTreeSet::from([only])
        } else if allowed_agents.is_empty() {
            BTreeSet::from([Agent::Claude, Agent::Codex, Agent::Antigravity])
        } else {
            allowed_agents.clone()
        };
        stats.record("session_index", index_elapsed);
        if let Some(progress) = progress {
            if ingest_count != 1 {
                progress.set_all_scope();
            }
            progress.enter(ProgressPhase::Summarizing);
        }
        Ok((
            Self { claude, codex, antigravity, antigravity_roots, included_agents, index },
            warnings,
        ))
    }

    fn sources(&self) -> Vec<QuerySource<'_>> {
        let mut sources = Vec::with_capacity(self.included_agents.len());
        if self.included_agents.contains(&Agent::Claude) {
            sources.push(QuerySource { agent: Agent::Claude, ingested: &self.claude });
        }
        if self.included_agents.contains(&Agent::Codex) {
            sources.push(QuerySource { agent: Agent::Codex, ingested: &self.codex });
        }
        if self.included_agents.contains(&Agent::Antigravity) {
            sources.push(QuerySource { agent: Agent::Antigravity, ingested: &self.antigravity });
        }
        sources
    }
}

/// The number of threads that decode sources: `UROLLUP_JOBS` when it is set, otherwise
/// the core's default bound.
///
/// An empty value counts as unset, as it does for `NO_COLOR` and `FORCE_COLOR`. Anything
/// but a whole number from 1 to [`MAX_JOBS`] is a usage error.
fn decoding_workers(jobs: Option<&OsStr>) -> Result<NonZeroUsize, Failure> {
    let Some(jobs) = jobs.filter(|jobs| !jobs.is_empty()) else {
        return Ok(parallel::default_workers());
    };
    jobs.to_str()
        .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|text| text.parse::<NonZeroUsize>().ok())
        .filter(|workers| workers.get() <= MAX_JOBS)
        .ok_or_else(|| {
            Failure::usage(format!(
                "{JOBS_VARIABLE} must be a whole number of workers from 1 to {MAX_JOBS}, not {:?}",
                jobs.to_string_lossy()
            ))
        })
}

/// The per-agent observation ceiling: `--max-ram` (or `UROLLUP_MAX_RAM`) and `--max-rows`.
///
/// Empty `UROLLUP_MAX_RAM` counts as unset, as it does for `UROLLUP_JOBS`. `--max-ram`
/// replaces the environment value. `--max-rows` alone is an exact override of the 25% RAM
/// default; when both controls are set, the stricter (smaller) ceiling wins.
fn ingest_capacity(
    max_ram: Option<&str>,
    max_rows: Option<u64>,
    env_max_ram: Option<&OsStr>,
    physical_ram: impl FnOnce() -> Option<u64>,
) -> Result<ObservationCapacity, Failure> {
    let ram =
        if let Some(text) = max_ram {
            Some(parse_ram_budget(text)?)
        } else if let Some(value) = env_max_ram.filter(|value| !value.is_empty()) {
            let text = value.to_str().ok_or_else(|| {
                Failure::usage(format!(
                    "{MAX_RAM_VARIABLE} must be a UTF-8 byte size such as 512M or 25%, not {:?}",
                    value.to_string_lossy()
                ))
            })?;
            Some(RamBudget::parse(text).map_err(|error| {
                Failure::usage(format!("{MAX_RAM_VARIABLE} is invalid: {error}"))
            })?)
        } else {
            None
        };
    let physical_ram = match (ram, max_rows) {
        (Some(RamBudget::Percent(_)), _) | (None, None) => physical_ram(),
        (Some(RamBudget::Bytes(_)), _) | (None, Some(_)) => None,
    };
    resolve_capacity(ram, max_rows, physical_ram).map_err(|error| Failure::usage(error.to_string()))
}

fn parse_ram_budget(text: &str) -> Result<RamBudget, Failure> {
    RamBudget::parse(text).map_err(|error| Failure::usage(error.to_string()))
}

/// Whether `UROLLUP_STATS` asks for run statistics.
///
/// Only `1` enables them. An empty value counts as unset, as it does for `UROLLUP_JOBS`,
/// and `0` disables them; anything else is a usage error rather than a silent no.
fn stats_requested(value: Option<&OsStr>) -> Result<bool, Failure> {
    let Some(value) = value else { return Ok(false) };
    match value.as_encoded_bytes() {
        b"" | b"0" => Ok(false),
        b"1" => Ok(true),
        _ => Err(Failure::usage(format!(
            "{STATS_VARIABLE} must be 1 to print run statistics, or 0 or empty to disable them, not {:?}",
            value.to_string_lossy()
        ))),
    }
}

/// Privacy-safe measurements of one command, which `UROLLUP_STATS=1` prints to stderr.
///
/// Only phase names, wall times, the worker count and row counts are kept, never a path,
/// ID or model name, so the lines can be shared from a private corpus.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct CacheStats {
    hits: u64,
    misses: u64,
    pruned: u64,
    degraded: bool,
}

#[derive(Debug, Default)]
struct Stats {
    workers: Option<NonZeroUsize>,
    phases: Vec<(&'static str, Duration)>,
    agents: Vec<AgentStats>,
    cache: Option<CacheStats>,
    discovery_fast_path: Option<&'static str>,
}

/// Row counts from one agent's ingestion.
#[derive(Debug, Eq, PartialEq)]
struct AgentStats {
    agent: &'static str,
    sources: usize,
    observations: u64,
    requests: usize,
    limit_observations: usize,
    diagnostics: usize,
}

impl Stats {
    /// Records a phase that began at `started` and ends now.
    fn phase(&mut self, name: &'static str, started: Instant) {
        self.record(name, started.elapsed());
    }

    /// Records a phase whose duration was accumulated across non-contiguous steps.
    fn record(&mut self, name: &'static str, elapsed: Duration) {
        self.phases.push((name, elapsed));
    }

    fn agent(&mut self, agent: &'static str, ingested: &Ingested) {
        self.agents.push(AgentStats {
            agent,
            sources: ingested.manifest.entries.len(),
            observations: ingested.ledger.coverage.observations,
            requests: ingested.ledger.requests.len(),
            limit_observations: ingested.limit_observations.len(),
            diagnostics: ingested.ledger.diagnostics.len(),
        });
    }

    /// One `stats:` line per measurement in `key=value` form, ending with the command's
    /// total wall time. Phases that a failure prevented are absent.
    fn render(&self, total: Duration) -> String {
        let mut lines = String::new();
        if let Some(workers) = self.workers {
            let _ = writeln!(lines, "stats: workers={workers}");
        }
        for (name, elapsed) in &self.phases {
            let _ = writeln!(lines, "stats: phase={name} seconds={:.3}", elapsed.as_secs_f64());
        }
        if let Some(fast_path) = self.discovery_fast_path {
            let _ = writeln!(lines, "stats: discovery_fast_path={fast_path}");
        }
        if let Some(cache) = self.cache {
            let _ = writeln!(
                lines,
                "stats: cache hits={} misses={} pruned={} degraded={}",
                cache.hits,
                cache.misses,
                cache.pruned,
                u8::from(cache.degraded)
            );
        }
        for agent in &self.agents {
            let _ = writeln!(
                lines,
                "stats: agent={} sources={} observations={} requests={} limit_observations={} diagnostics={}",
                agent.agent,
                agent.sources,
                agent.observations,
                agent.requests,
                agent.limit_observations,
                agent.diagnostics
            );
        }
        let _ = writeln!(lines, "stats: total seconds={:.3}", total.as_secs_f64());
        lines
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum SourceFamily {
    Claude(String),
    Codex(String),
    Antigravity(String),
}

#[derive(Clone, Debug)]
struct CatalogSource {
    agent: Agent,
    /// The families whose selection keeps the source: its own connected component across
    /// all discovered roots and project directories.
    families: Vec<SourceFamily>,
    /// Native selectors that resolve to this source (for Claude subagents, both bare
    /// `<agent>` and qualified `<session>/<agent>`).
    native_selectors: Vec<OsString>,
    analytical_selector: String,
    /// For a Claude subagent transcript, the native and analytical IDs of the session it
    /// belongs to, which select it too: a copy is then read with that session even when
    /// the session's own transcript and directory are gone or lie in another project
    /// directory or root.
    session_selectors: Option<(OsString, String)>,
    paths: Vec<PathBuf>,
    /// Whether no file of the source had a readable header, so its family is unknown.
    unread: bool,
}

/// Indexed view over discovered [`CatalogSource`] entries so matching M selectors against
/// N sources runs in O(M + N) time and canonicalizes paths lazily at most once.
struct CatalogIndex<'a> {
    claude: &'a [CatalogSource],
    codex: &'a [CatalogSource],
    antigravity: &'a [CatalogSource],
    by_native: HashMap<&'a OsStr, Vec<&'a CatalogSource>>,
    by_analytical: HashMap<&'a str, Vec<&'a CatalogSource>>,
    by_path: HashMap<&'a Path, Vec<&'a CatalogSource>>,
    by_canonical: Option<HashMap<PathBuf, Vec<&'a CatalogSource>>>,
}

impl<'a> CatalogIndex<'a> {
    fn new(
        claude: &'a [CatalogSource],
        codex: &'a [CatalogSource],
        antigravity: &'a [CatalogSource],
    ) -> Self {
        let total = claude.len() + codex.len() + antigravity.len();
        let mut by_native: HashMap<&'a OsStr, Vec<&'a CatalogSource>> =
            HashMap::with_capacity(total);
        let mut by_analytical: HashMap<&'a str, Vec<&'a CatalogSource>> =
            HashMap::with_capacity(total);
        let mut by_path: HashMap<&'a Path, Vec<&'a CatalogSource>> = HashMap::with_capacity(total);

        for source in claude.iter().chain(codex).chain(antigravity) {
            for native in &source.native_selectors {
                by_native.entry(native.as_os_str()).or_default().push(source);
            }
            by_analytical.entry(source.analytical_selector.as_str()).or_default().push(source);
            if let Some((native, analytical)) = &source.session_selectors {
                by_native.entry(native.as_os_str()).or_default().push(source);
                by_analytical.entry(analytical.as_str()).or_default().push(source);
            }
            for path in &source.paths {
                by_path.entry(path.as_path()).or_default().push(source);
            }
        }
        Self { claude, codex, antigravity, by_native, by_analytical, by_path, by_canonical: None }
    }

    fn canonical_map(&mut self) -> &HashMap<PathBuf, Vec<&'a CatalogSource>> {
        let claude = self.claude;
        let codex = self.codex;
        let antigravity = self.antigravity;
        self.by_canonical.get_or_insert_with(|| {
            let mut map: HashMap<PathBuf, Vec<&'a CatalogSource>> = HashMap::new();
            for source in claude.iter().chain(codex).chain(antigravity) {
                for path in &source.paths {
                    if let Ok(canonical) = std::fs::canonicalize(path) {
                        map.entry(canonical).or_default().push(source);
                    }
                }
            }
            map
        })
    }

    fn matching_families(
        &mut self,
        selector: &OsStr,
        agent: Option<Agent>,
        out: &mut BTreeSet<SourceFamily>,
    ) -> bool {
        let mut matched = false;
        let mut collect = |candidates: &[&'a CatalogSource]| {
            for &source in candidates {
                if agent.is_none_or(|expected| source.agent == expected) {
                    matched = true;
                    out.extend(source.families.iter().cloned());
                }
            }
        };
        if let Some(candidates) = self.by_native.get(selector) {
            collect(candidates);
        }
        if let Some(text) = selector.to_str()
            && let Some(candidates) = self.by_analytical.get(text)
        {
            collect(candidates);
        }
        let selected_path = Path::new(selector);
        if let Some(candidates) = self.by_path.get(selected_path) {
            collect(candidates);
        }
        if let Ok(canonical) = std::fs::canonicalize(selected_path)
            && let Some(candidates) = self.canonical_map().get(&canonical)
        {
            collect(candidates);
        }
        matched
    }
}

/// Restrict discovery to session families named by exact native IDs or transcript paths.
///
/// Ordinary analytical IDs are derived from catalog native IDs. Analytical IDs for
/// inline Claude sidechains cannot be recovered without decoding the transcript, so an
/// unmatched `thr-` selector deliberately falls back to full ingestion. Family-level
/// retention keeps the records needed to reconcile copies and determine the final
/// descendant selection without reading unrelated runs.
#[cfg(test)]
fn narrow_discoveries(
    claude: &mut Discovery,
    codex: &mut Discovery,
    antigravity: &mut Discovery,
    antigravity_roots: &[PathBuf],
    query: &SelectionQuery,
    admission: &MemoryAdmission,
) -> Result<bool, Failure> {
    let empty = HashMap::new();
    narrow_discoveries_with_cache(
        claude,
        codex,
        antigravity,
        antigravity_roots,
        query,
        admission,
        &empty,
        &empty,
    )
}

#[allow(clippy::too_many_arguments)]
fn narrow_discoveries_with_cache(
    claude: &mut Discovery,
    codex: &mut Discovery,
    antigravity: &mut Discovery,
    antigravity_roots: &[PathBuf],
    query: &SelectionQuery,
    admission: &MemoryAdmission,
    claude_cached: &HashMap<PathBuf, CachedSourceMeta>,
    codex_cached: &HashMap<PathBuf, CachedSourceMeta>,
) -> Result<bool, Failure> {
    let mut selectors: Vec<(Option<Agent>, &OsStr)> = Vec::new();
    if let Some(current) = &query.current {
        selectors.push((Some(current.agent), &current.selector));
    }
    selectors.extend(query.sessions.iter().map(|selector| (None, selector.as_os_str())));
    if selectors.is_empty() {
        return Ok(false);
    }

    let needs_claude =
        selectors.iter().any(|(agent, _)| agent.is_none_or(|agent| agent == Agent::Claude));
    let needs_codex =
        selectors.iter().any(|(agent, _)| agent.is_none_or(|agent| agent == Agent::Codex));
    let needs_antigravity =
        selectors.iter().any(|(agent, _)| agent.is_none_or(|agent| agent == Agent::Antigravity));
    let claude_catalog: Vec<_> = if needs_claude {
        claude_catalog_sources(claude, admission, claude_cached)?
    } else {
        Vec::new()
    };
    let codex_catalog: Vec<_> = if needs_codex {
        codex_catalog_sources_with_cache(codex, admission, codex_cached)?
    } else {
        Vec::new()
    };
    let antigravity_catalog: Vec<_> = if needs_antigravity {
        antigravity_catalog_sources(antigravity, antigravity_roots)?
    } else {
        Vec::new()
    };
    let mut index = CatalogIndex::new(&claude_catalog, &codex_catalog, &antigravity_catalog);
    let mut selected_families = BTreeSet::new();
    for (agent, selector) in selectors {
        let matched = index.matching_families(selector, agent, &mut selected_families);
        if !matched && selector.to_str().is_some_and(|selector| selector.starts_with("thr-")) {
            return Ok(false);
        }
    }

    if needs_claude {
        retain_catalog_families(claude, claude_catalog, &selected_families);
    } else {
        claude.sources.clear();
    }
    if needs_codex {
        retain_catalog_families(codex, codex_catalog, &selected_families);
    } else {
        codex.sources.clear();
    }
    if needs_antigravity {
        retain_catalog_families(antigravity, antigravity_catalog, &selected_families);
    } else {
        antigravity.sources.clear();
    }
    Ok(true)
}

/// Sound pre-decode project narrowing for Codex and Antigravity: keeps every source family
/// that might contain a thread matching `projects` / `exclude_projects` (including any
/// source whose header or metadata is unreadable, missing `cwd`, or ambiguous) and drops
/// only families whose headers conclusively report non-matching projects.
///
/// Claude discoveries are intentionally **not** pre-decode dropped for `--project`: Claude
/// reconciliation performs corpus-wide `uuid`/`message.id` ownership deduplication
/// (`Owners::new`), cross-session `.meta.json` `toolUseId` spawn linkage, nested `progress`
/// `data.message.cwd` attribution, and multi-session continued subagent files. Leaving Claude
/// intact for full ingestion and filtering in post-index [`SessionIndex::select`] guarantees
/// exact `narrowed == unnarrowed` equivalence with zero risk of silent drops, overcounts, or
/// spurious diagnostics.
#[cfg(test)]
fn narrow_discoveries_by_project(
    claude: &mut Discovery,
    codex: &mut Discovery,
    antigravity: &mut Discovery,
    antigravity_roots: &[PathBuf],
    projects: &BTreeSet<String>,
    admission: &MemoryAdmission,
) {
    let empty_excl = BTreeSet::new();
    let empty_cache = HashMap::new();
    narrow_discoveries_by_project_with_cache(
        claude,
        codex,
        antigravity,
        antigravity_roots,
        projects,
        &empty_excl,
        admission,
        &empty_cache,
        "",
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn narrow_discoveries_by_project_with_cache(
    _claude: &mut Discovery,
    codex: &mut Discovery,
    antigravity: &mut Discovery,
    antigravity_roots: &[PathBuf],
    projects: &BTreeSet<String>,
    exclude_projects: &BTreeSet<String>,
    admission: &MemoryAdmission,
    codex_cached: &HashMap<PathBuf, CachedSourceMeta>,
    codex_roots_fp: &str,
    header_upserts: Option<&mut Vec<CacheEntry>>,
) {
    narrow_codex_by_project_with_cache(
        codex,
        projects,
        exclude_projects,
        admission,
        MAX_CATALOG_HEADER_BYTES.saturating_add(1),
        codex_cached,
        codex_roots_fp,
        header_upserts,
    );
    narrow_antigravity_by_project(antigravity, antigravity_roots, projects, exclude_projects);
}

#[derive(Debug, Eq, PartialEq)]
enum PeekedProject {
    /// Conclusive project name derived from the first `cwd` in the header window.
    Named(String),
    /// Header reached EOF (or complete `session_meta`) without a `cwd`, so project is `unknown`.
    Missing,
    /// Header could not be read or exhausted the peek window before proving a project.
    Unknown,
}

impl PeekedProject {
    fn may_match(&self, projects: &BTreeSet<String>, exclude_projects: &BTreeSet<String>) -> bool {
        match self {
            Self::Named(name) => project_matches_filter(name, projects, exclude_projects),
            Self::Missing => project_matches_filter("unknown", projects, exclude_projects),
            Self::Unknown => true,
        }
    }
}

fn connected_components(
    adjacency: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeMap<String, String> {
    let mut component_by_node = BTreeMap::new();
    let mut remaining: BTreeSet<String> = adjacency.keys().cloned().collect();
    while let Some(start) = remaining.first().cloned() {
        let mut members = BTreeSet::new();
        let mut queue = VecDeque::from([start]);
        while let Some(node) = queue.pop_front() {
            if !members.insert(node.clone()) {
                continue;
            }
            remaining.remove(&node);
            queue.extend(adjacency.get(&node).into_iter().flatten().cloned());
        }
        let Some(family) = members.first().cloned() else {
            continue;
        };
        component_by_node.extend(members.into_iter().map(|node| (node, family.clone())));
    }
    component_by_node
}

fn narrow_antigravity_by_project(
    discovery: &mut Discovery,
    app_data_roots: &[PathBuf],
    projects: &BTreeSet<String>,
    exclude_projects: &BTreeSet<String>,
) {
    if discovery.sources.is_empty() {
        return;
    }
    let Some(summary) = antigravity::summary_project_index(app_data_roots, discovery) else {
        return;
    };
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (child, parent) in &summary.parent_links {
        adjacency.entry(child.clone()).or_default().insert(parent.clone());
        adjacency.entry(parent.clone()).or_default().insert(child.clone());
    }
    let mut source_convs: Vec<(String, bool)> = Vec::with_capacity(discovery.sources.len());
    for source in &discovery.sources {
        let conv_id = antigravity::conversation_id_for_source(source);
        adjacency.entry(conv_id.clone()).or_default();
        let project =
            summary.projects.get(&conv_id).and_then(Option::as_deref).unwrap_or("unknown");
        let matches = project_matches_filter(project, projects, exclude_projects);
        source_convs.push((conv_id, matches));
    }
    let component_by_conv = connected_components(&adjacency);
    let mut matching_families: BTreeSet<String> = BTreeSet::new();
    for (conv_id, matches) in &source_convs {
        if *matches && let Some(family) = component_by_conv.get(conv_id) {
            matching_families.insert(family.clone());
        }
    }
    discovery.sources = std::mem::take(&mut discovery.sources)
        .into_iter()
        .zip(source_convs)
        .filter_map(|(source, (conv_id, matches))| {
            let keep = matches
                || component_by_conv
                    .get(&conv_id)
                    .is_some_and(|family| matching_families.contains(family));
            keep.then_some(source)
        })
        .collect();
}

#[cfg(test)]
fn narrow_codex_by_project(
    discovery: &mut Discovery,
    projects: &BTreeSet<String>,
    _wants_unknown: bool,
    admission: &MemoryAdmission,
) {
    let empty_excl = BTreeSet::new();
    let empty_cache = HashMap::new();
    narrow_codex_by_project_with_cache(
        discovery,
        projects,
        &empty_excl,
        admission,
        MAX_CATALOG_HEADER_BYTES.saturating_add(1),
        &empty_cache,
        "",
        None,
    );
}

#[cfg(test)]
fn narrow_codex_by_project_with_window(
    discovery: &mut Discovery,
    projects: &BTreeSet<String>,
    _wants_unknown: bool,
    admission: &MemoryAdmission,
    window: u64,
) {
    let empty_excl = BTreeSet::new();
    let empty_cache = HashMap::new();
    narrow_codex_by_project_with_cache(
        discovery,
        projects,
        &empty_excl,
        admission,
        window,
        &empty_cache,
        "",
        None,
    );
}

/// Collects every Codex thread ID linked to a cached rollout relative to its filename
/// `locator_thread` (including `thread_id`, `native_session`, and `parent_thread` when
/// distinct from `locator_thread`).
fn cached_codex_links(entry: &CachedSourceMeta, locator_thread: &str) -> BTreeSet<String> {
    let mut links: BTreeSet<String> = entry
        .linked_threads
        .iter()
        .filter(|linked| !linked.is_empty() && linked.as_str() != locator_thread)
        .cloned()
        .collect();
    if !entry.thread_id.is_empty() && entry.thread_id != locator_thread {
        links.insert(entry.thread_id.clone());
    }
    if let Some(sess) = &entry.native_session
        && !sess.is_empty()
        && sess != locator_thread
    {
        links.insert(sess.clone());
    }
    if let Some(parent) = &entry.parent_thread
        && !parent.is_empty()
        && parent != locator_thread
    {
        links.insert(parent.clone());
    }
    links
}

#[allow(clippy::too_many_arguments)]
fn narrow_codex_by_project_with_cache(
    discovery: &mut Discovery,
    projects: &BTreeSet<String>,
    exclude_projects: &BTreeSet<String>,
    admission: &MemoryAdmission,
    window: u64,
    codex_cached: &HashMap<PathBuf, CachedSourceMeta>,
    codex_roots_fp: &str,
    mut header_upserts: Option<&mut Vec<CacheEntry>>,
) {
    if discovery.sources.is_empty() {
        return;
    }
    let mut headers: Vec<(String, PeekedProject)> = Vec::with_capacity(discovery.sources.len());
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in &discovery.sources {
        let thread = codex_thread_from_locator(&source.locator);
        adjacency.entry(thread.clone()).or_default();
        let (links, peeked) = if let Some(cached) =
            source.canonical_primary_path().and_then(|p| codex_cached.get(p))
            && !cached.may_have_external_copies
            && let Some(project) = &cached.project
        {
            let peeked = match project {
                Some(name) => PeekedProject::Named(name.clone()),
                None => PeekedProject::Missing,
            };
            (cached_codex_links(cached, &thread), peeked)
        } else {
            let (links, peeked) = read_codex_project_header(source, &thread, admission, window);
            if peeked != PeekedProject::Unknown
                && let Some(upserts) = header_upserts.as_deref_mut()
                && let (Some(canonical), Some(file_meta)) =
                    (source.canonical_primary_path(), source.primary_meta)
            {
                let project = match &peeked {
                    PeekedProject::Named(name) => Some(Some(name.clone())),
                    PeekedProject::Missing => Some(None),
                    PeekedProject::Unknown => None,
                };
                upserts.push(CacheEntry {
                    roots_fingerprint: codex_roots_fp.to_owned(),
                    canonical_path: canonical.to_owned(),
                    file_meta,
                    data: CachedSourceMeta {
                        agent: Agent::Codex,
                        thread_id: thread.clone(),
                        native_session: None,
                        parent_thread: None,
                        linked_threads: links.iter().cloned().collect(),
                        project,
                        first_ts_ns: None,
                        last_ts_ns: None,
                        has_usage: false,
                        may_have_external_copies: false,
                        timestamps_complete: false,
                    },
                });
            }
            (links, peeked)
        };
        if peeked == PeekedProject::Unknown {
            // An unreadable, oversized, malformed, or window-exhausted rollout may link to
            // a parent or fork origin in another project whose `session_meta` was not
            // reached; bail out without dropping any Codex sources so lineage stays exact.
            return;
        }
        for linked in links {
            adjacency.entry(thread.clone()).or_default().insert(linked.clone());
            adjacency.entry(linked).or_default().insert(thread.clone());
        }
        headers.push((thread, peeked));
    }

    let component_by_thread = connected_components(&adjacency);

    let mut matching_families: BTreeSet<String> = BTreeSet::new();
    for (thread, peeked) in &headers {
        if peeked.may_match(projects, exclude_projects)
            && let Some(family) = component_by_thread.get(thread)
        {
            matching_families.insert(family.clone());
        }
    }

    discovery.sources = std::mem::take(&mut discovery.sources)
        .into_iter()
        .zip(headers)
        .filter_map(|(source, (thread, peeked))| {
            let keep = peeked.may_match(projects, exclude_projects)
                || component_by_thread
                    .get(&thread)
                    .is_some_and(|family| matching_families.contains(family));
            keep.then_some(source)
        })
        .collect();
}

enum CodexHeaderLine {
    Own(PeekedProject),
    Continue,
    Malformed,
}

fn read_codex_project_header(
    source: &DiscoveredSource,
    file_thread: &str,
    admission: &MemoryAdmission,
    window: u64,
) -> (BTreeSet<String>, PeekedProject) {
    reader::peek(&source.files, admission, |lines| {
        lines.set_window(window);
        let mut links = BTreeSet::new();
        loop {
            let next = lines.next_line(MAX_CATALOG_LINE).ok()?;
            match next {
                PeekLine::Complete(line) => {
                    match codex_header_links_and_project(line, file_thread, &mut links) {
                        CodexHeaderLine::Own(peeked) => return Some((links, peeked)),
                        CodexHeaderLine::Continue => {}
                        CodexHeaderLine::Malformed => {
                            return Some((links, PeekedProject::Unknown));
                        }
                    }
                }
                PeekLine::End => {
                    let peeked = if lines.window() == 0 {
                        PeekedProject::Unknown
                    } else {
                        PeekedProject::Missing
                    };
                    return Some((links, peeked));
                }
                PeekLine::Pending(_) | PeekLine::Oversized => {
                    return Some((links, PeekedProject::Unknown));
                }
            }
        }
    })
    .unwrap_or_else(|| (BTreeSet::new(), PeekedProject::Unknown))
}

fn codex_header_links_and_project(
    line: &[u8],
    file_thread: &str,
    links: &mut BTreeSet<String>,
) -> CodexHeaderLine {
    const PATHS: [&[&str]; 7] = [
        &["type"],
        &["payload", "id"],
        &["payload", "cwd"],
        &["payload", "session_id"],
        &["payload", "parent_thread_id"],
        &["payload", "forked_from_id"],
        &["payload", "source", "subagent", "thread_spawn", "parent_thread_id"],
    ];
    let Ok(strings) = strings_at(line, &PATHS) else {
        return CodexHeaderLine::Malformed;
    };
    let mut strings = strings.into_iter();
    if strings.next().flatten().as_deref() != Some("session_meta") {
        return CodexHeaderLine::Continue;
    }
    let id = strings.next().flatten();
    let cwd = strings.next().flatten();
    for linked in strings.flatten() {
        if !linked.is_empty() && linked != file_thread {
            links.insert(linked);
        }
    }
    if id.as_deref() == Some(file_thread) {
        let peeked = cwd
            .as_deref()
            .and_then(adapters::project_name_from_cwd)
            .map_or(PeekedProject::Missing, |project| PeekedProject::Named(project.to_owned()));
        return CodexHeaderLine::Own(peeked);
    }
    if let Some(foreign_id) = id
        && !foreign_id.is_empty()
    {
        links.insert(foreign_id);
    }
    CodexHeaderLine::Continue
}

fn retain_catalog_families(
    discovery: &mut Discovery,
    catalog: Vec<CatalogSource>,
    selected: &BTreeSet<SourceFamily>,
) {
    discovery.sources = std::mem::take(&mut discovery.sources)
        .into_iter()
        .zip(catalog)
        // A source whose header could not be read may belong to any family, so it is left
        // for ingest, which reads it or reports it as incomplete.
        .filter_map(|(source, catalog)| {
            (catalog.unread || catalog.families.iter().any(|family| selected.contains(family)))
                .then_some(source)
        })
        .collect();
}

fn claude_catalog_sources(
    discovery: &Discovery,
    admission: &MemoryAdmission,
    cached: &HashMap<PathBuf, CachedSourceMeta>,
) -> Result<Vec<CatalogSource>, Failure> {
    struct Entry<'a> {
        source: &'a DiscoveredSource,
        located_session: String,
        native_selectors: Vec<OsString>,
        identity_native: String,
        session: Option<String>,
        unread: bool,
    }

    let mut entries = Vec::with_capacity(discovery.sources.len());
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for source in &discovery.sources {
        let cached_entry = source
            .canonical_primary_path()
            .and_then(|p| cached.get(p))
            .filter(|entry| !entry.may_have_external_copies);
        let (mut located_session, mut agent_opt) = claude_project::source_location_ids(source);
        // Recognize standalone single-file subagent logs passed directly via `--source`
        // even when copied outside `<session>/subagents/` (`uro-hcgb`).
        if agent_opt.is_none() && source.root.is_file() {
            if let Some(entry) = cached_entry
                && let Some((sess, ag)) = entry.thread_id.split_once('/')
            {
                sess.clone_into(&mut located_session);
                agent_opt = Some(ag.to_owned());
            } else if let Some((sess, agent_id)) =
                read_claude_standalone_subagent(source, admission)
            {
                let fallback = located_session
                    .strip_prefix("agent-")
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                if let Some(ag) = agent_id.or(fallback) {
                    located_session = sess;
                    agent_opt = Some(ag);
                }
            }
        }

        adjacency.entry(located_session.clone()).or_default();

        let mut unread = false;
        let (native_selectors, identity_native, session) = match agent_opt {
            Some(agent) => {
                // A subagent transcript is the subagent of the first session its lines name
                // (design §3.4), so a copy under another session's directory joins that
                // session's connected component across ALL project directories and roots (`uro-4v0g`).
                let named_session = if let Some(entry) = cached_entry
                    && let Some(named) = &entry.native_session
                {
                    NamedSession::Named(named.clone())
                } else {
                    read_claude_named_session(source, admission)
                };
                let session = match named_session {
                    NamedSession::Named(named) => {
                        if named != located_session {
                            adjacency
                                .entry(located_session.clone())
                                .or_default()
                                .insert(named.clone());
                            adjacency
                                .entry(named.clone())
                                .or_default()
                                .insert(located_session.clone());
                        }
                        named
                    }
                    NamedSession::None => located_session.clone(),
                    NamedSession::Unknown => {
                        unread = true;
                        located_session.clone()
                    }
                };
                let identity_native = format!("{session}/{agent}");
                let mut native_selectors =
                    vec![OsString::from(&agent), OsString::from(&identity_native)];
                if located_session != session {
                    native_selectors.push(OsString::from(format!("{located_session}/{agent}")));
                }
                (native_selectors, identity_native, Some(session))
            }
            None => (vec![OsString::from(&located_session)], located_session.clone(), None),
        };
        entries.push(Entry {
            source,
            located_session,
            native_selectors,
            identity_native,
            session,
            unread,
        });
    }

    let component_by_session = connected_components(&adjacency);
    let analytical_id = |native: &str| {
        derive_agent_thread_id(Agent::Claude, native)
            .map(|id| id.to_string())
            .map_err(|error| Failure::runtime(error.to_string()))
    };

    entries
        .into_iter()
        .map(|entry| {
            let analytical_selector = analytical_id(&entry.identity_native)?;
            let session_selectors = match entry.session {
                Some(session) => {
                    let analytical = analytical_id(&session)?;
                    Some((OsString::from(session), analytical))
                }
                None => None,
            };
            let family = component_by_session
                .get(&entry.located_session)
                .cloned()
                .unwrap_or(entry.located_session);
            Ok(CatalogSource {
                agent: Agent::Claude,
                families: vec![SourceFamily::Claude(family)],
                native_selectors: entry.native_selectors,
                analytical_selector,
                session_selectors,
                paths: source_paths(entry.source),
                unread: entry.unread,
            })
        })
        .collect()
}

fn read_claude_standalone_subagent(
    source: &DiscoveredSource,
    admission: &MemoryAdmission,
) -> Option<(String, Option<String>)> {
    reader::peek(&source.files, admission, |lines| {
        lines.set_window(CLAUDE_SINCE_PEEK_BYTES);
        let mut pending_session: Option<String> = None;
        let mut sidechain_session: Option<String> = None;
        for _ in 0..CLAUDE_SINCE_PEEK_LINES {
            match lines.next_line(MAX_CATALOG_LINE).ok()? {
                PeekLine::Complete(line) => {
                    let Some(probe) = claude_project::probe_standalone_line(line) else {
                        continue;
                    };
                    match probe {
                        claude_project::StandaloneLineProbe::Sidechain { session, agent_id } => {
                            let resolved_session = session
                                .or_else(|| pending_session.clone())
                                .or_else(|| sidechain_session.clone());
                            if let Some(sess) = resolved_session {
                                if agent_id.is_some() {
                                    return Some((sess, agent_id));
                                }
                                sidechain_session.get_or_insert(sess);
                            }
                        }
                        claude_project::StandaloneLineProbe::MainRecord => {
                            return sidechain_session.map(|sess| (sess, None));
                        }
                        claude_project::StandaloneLineProbe::Metadata { session } => {
                            if let Some(sess) = session {
                                pending_session = Some(sess);
                            }
                        }
                    }
                }
                PeekLine::End | PeekLine::Pending(_) | PeekLine::Oversized => break,
            }
        }
        sidechain_session.map(|sess| (sess, None))
    })
}

/// What a Claude subagent transcript's lines say about the session it belongs to.
#[derive(Debug, Eq, PartialEq)]
enum NamedSession {
    /// The first session a line names.
    Named(String),
    /// No line names a session, so the transcript's directory decides.
    None,
    /// The window read ended before a line named a session, so the session is unknown.
    Unknown,
}

/// The first session a Claude subagent transcript's lines name, by the adapter's own line
/// rule ([`claude_project::line_session`]): the `sessionId` of the first complete line that
/// names one, within one record's worth of bytes. A source no file of which can be read is
/// left to its directory, as before this read existed; ingestion reports it.
fn read_claude_named_session(
    source: &DiscoveredSource,
    admission: &MemoryAdmission,
) -> NamedSession {
    reader::peek(&source.files, admission, |lines| {
        lines.set_window(MAX_CATALOG_HEADER_BYTES);
        loop {
            match lines.next_line(MAX_CATALOG_LINE).ok()? {
                PeekLine::Complete(line) => {
                    if let Some(named) = claude_project::line_session(line) {
                        return Some(NamedSession::Named(named));
                    }
                }
                // No line within the window is longer than the window, so none is
                // oversized; the end of the file, or an unfinished last line, which is not
                // a record yet, names nothing, and the end of the window leaves the session
                // unknown.
                PeekLine::End | PeekLine::Pending(_) | PeekLine::Oversized => {
                    return Some(if lines.window() == 0 {
                        NamedSession::Unknown
                    } else {
                        NamedSession::None
                    });
                }
            }
        }
    })
    .unwrap_or(NamedSession::None)
}

fn codex_catalog_sources_with_cache(
    discovery: &Discovery,
    admission: &MemoryAdmission,
    cached: &HashMap<PathBuf, CachedSourceMeta>,
) -> Result<Vec<CatalogSource>, Failure> {
    let mut headers = Vec::with_capacity(discovery.sources.len());
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in &discovery.sources {
        let thread = codex_thread_from_locator(&source.locator);
        adjacency.entry(thread.clone()).or_default();
        let links = if let Some(entry) = source.canonical_primary_path().and_then(|p| cached.get(p))
            && !entry.may_have_external_copies
        {
            Some(cached_codex_links(entry, &thread))
        } else {
            let (links, peeked) = read_codex_project_header(
                source,
                &thread,
                admission,
                MAX_CATALOG_HEADER_BYTES.saturating_add(1),
            );
            (peeked != PeekedProject::Unknown).then_some(links)
        };
        for linked in links.iter().flatten() {
            adjacency.entry(thread.clone()).or_default().insert(linked.clone());
            adjacency.entry(linked.clone()).or_default().insert(thread.clone());
        }
        headers.push((thread, source, links.is_none()));
    }

    let component_by_thread = connected_components(&adjacency);

    headers
        .into_iter()
        .map(|(thread, source, unread)| {
            let analytical_selector = derive_agent_thread_id(Agent::Codex, &thread)
                .map_err(|error| Failure::runtime(error.to_string()))?
                .to_string();
            Ok(CatalogSource {
                agent: Agent::Codex,
                families: vec![SourceFamily::Codex(
                    component_by_thread.get(&thread).cloned().unwrap_or_else(|| thread.clone()),
                )],
                native_selectors: vec![OsString::from(thread)],
                analytical_selector,
                session_selectors: None,
                paths: source_paths(source),
                unread,
            })
        })
        .collect()
}

fn antigravity_catalog_sources(
    discovery: &Discovery,
    app_data_roots: &[PathBuf],
) -> Result<Vec<CatalogSource>, Failure> {
    let parent_links = antigravity::summary_parent_links(app_data_roots, discovery);
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut conv_ids = Vec::with_capacity(discovery.sources.len());
    for source in &discovery.sources {
        let conv_id = antigravity::conversation_id_for_source(source);
        adjacency.entry(conv_id.clone()).or_default();
        if let Some(parent) = parent_links.get(&conv_id) {
            adjacency.entry(conv_id.clone()).or_default().insert(parent.clone());
            adjacency.entry(parent.clone()).or_default().insert(conv_id.clone());
        }
        conv_ids.push((conv_id, source));
    }

    let component_by_conv = connected_components(&adjacency);

    conv_ids
        .into_iter()
        .map(|(conv_id, source)| {
            let analytical_selector = derive_agent_thread_id(Agent::Antigravity, &conv_id)
                .map_err(|error| Failure::runtime(error.to_string()))?
                .to_string();
            Ok(CatalogSource {
                agent: Agent::Antigravity,
                families: vec![SourceFamily::Antigravity(
                    component_by_conv.get(&conv_id).cloned().unwrap_or_else(|| conv_id.clone()),
                )],
                native_selectors: vec![OsString::from(conv_id)],
                analytical_selector,
                session_selectors: None,
                paths: source_paths(source),
                unread: false,
            })
        })
        .collect()
}

/// Whether a source is verified to match (or not match) an active `--project` /
/// `--exclude-project` filter during `--since` pre-pruning, so pruning clean out-of-window
/// files can never empty `selected` and flip `source_is_active` to `false` when an agent
/// still carries kept sources, unreadable entries, or skipped links (`B3`).
#[derive(Clone, Copy, Eq, PartialEq)]
enum ProjectMatchHint {
    Guaranteed,
    Excluded,
    Unknown,
}

/// Sound component-level `--since` pre-pruning (`uro-43ad`).
///
/// Prunes a connected component only when EVERY member in that component has verified
/// metadata proving no usage at or after `since_ns`, no unverified cross-component copy
/// or lineage edge, and no missing parent/linked thread target in the current discovery.
/// When a project filter is active, also preserves `source_is_active` equivalence for
/// agents with kept sources, unreadable files, or skipped links.
#[allow(clippy::too_many_arguments)]
fn narrow_discoveries_by_since(
    claude: &mut Discovery,
    codex: &mut Discovery,
    antigravity: &mut Discovery,
    antigravity_roots: &[PathBuf],
    since_ns: i128,
    project_filter: Option<(&BTreeSet<String>, &BTreeSet<String>)>,
    admission: &MemoryAdmission,
    claude_cached: &HashMap<PathBuf, CachedSourceMeta>,
    codex_cached: &HashMap<PathBuf, CachedSourceMeta>,
    ag_cached: &HashMap<PathBuf, CachedSourceMeta>,
) {
    narrow_antigravity_by_since(
        antigravity,
        antigravity_roots,
        since_ns,
        project_filter,
        ag_cached,
    );
    narrow_codex_by_since(codex, since_ns, project_filter, admission, codex_cached);
    narrow_claude_by_since(claude, since_ns, project_filter, admission, claude_cached);
}

fn narrow_antigravity_by_since(
    discovery: &mut Discovery,
    app_data_roots: &[PathBuf],
    since_ns: i128,
    project_filter: Option<(&BTreeSet<String>, &BTreeSet<String>)>,
    cached: &HashMap<PathBuf, CachedSourceMeta>,
) {
    if discovery.sources.is_empty() || cached.is_empty() {
        return;
    }
    let Some(summary) = antigravity::summary_project_index(app_data_roots, discovery) else {
        return;
    };
    let discovered_nodes: BTreeSet<String> =
        discovery.sources.iter().map(antigravity::conversation_id_for_source).collect();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (child, parent) in &summary.parent_links {
        adjacency.entry(child.clone()).or_default().insert(parent.clone());
        adjacency.entry(parent.clone()).or_default().insert(child.clone());
    }
    let mut items: Vec<(String, bool, ProjectMatchHint)> =
        Vec::with_capacity(discovery.sources.len());
    for source in &discovery.sources {
        let conv_id = antigravity::conversation_id_for_source(source);
        adjacency.entry(conv_id.clone()).or_default();
        let entry = source.canonical_primary_path().and_then(|p| cached.get(p));
        let mut missing_link = summary
            .parent_links
            .get(&conv_id)
            .is_some_and(|parent| parent != &conv_id && !discovered_nodes.contains(parent));
        if let Some(entry) = entry {
            if let Some(parent) = &entry.parent_thread
                && !parent.is_empty()
                && parent != &conv_id
            {
                adjacency.entry(conv_id.clone()).or_default().insert(parent.clone());
                adjacency.entry(parent.clone()).or_default().insert(conv_id.clone());
                if !discovered_nodes.contains(parent) {
                    missing_link = true;
                }
            }
            for linked in &entry.linked_threads {
                if !linked.is_empty() && linked != &conv_id {
                    adjacency.entry(conv_id.clone()).or_default().insert(linked.clone());
                    adjacency.entry(linked.clone()).or_default().insert(conv_id.clone());
                    if !discovered_nodes.contains(linked) {
                        missing_link = true;
                    }
                }
            }
        }
        let clean = entry.is_some_and(|e| e.timestamps_complete && !e.may_have_external_copies);
        let pruneable = !missing_link
            && clean
            && entry.is_some_and(|e| match e.last_ts_ns {
                Some(last) => last < since_ns,
                None => !e.has_usage,
            });
        let hint = match project_filter {
            Some((projects, exclude_projects))
                if clean && entry.is_some_and(|e| e.project.is_some()) =>
            {
                let proj =
                    summary.projects.get(&conv_id).and_then(Option::as_deref).unwrap_or("unknown");
                if project_matches_filter(proj, projects, exclude_projects) {
                    ProjectMatchHint::Guaranteed
                } else {
                    ProjectMatchHint::Excluded
                }
            }
            _ => ProjectMatchHint::Unknown,
        };
        items.push((conv_id, pruneable, hint));
    }
    prune_by_component(discovery, &adjacency, items, project_filter.is_some());
}

fn narrow_codex_by_since(
    discovery: &mut Discovery,
    since_ns: i128,
    project_filter: Option<(&BTreeSet<String>, &BTreeSet<String>)>,
    admission: &MemoryAdmission,
    cached: &HashMap<PathBuf, CachedSourceMeta>,
) {
    if discovery.sources.is_empty() || cached.is_empty() {
        return;
    }
    let mut discovered_nodes: BTreeSet<String> = BTreeSet::new();
    for source in &discovery.sources {
        let thread = codex_thread_from_locator(&source.locator);
        discovered_nodes.insert(thread);
        if let Some(entry) = source.canonical_primary_path().and_then(|p| cached.get(p))
            && entry.timestamps_complete
            && !entry.may_have_external_copies
        {
            if !entry.thread_id.is_empty() {
                discovered_nodes.insert(entry.thread_id.clone());
            }
            if let Some(sess) = &entry.native_session
                && !sess.is_empty()
            {
                discovered_nodes.insert(sess.clone());
            }
        }
    }
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut items: Vec<(String, bool, ProjectMatchHint)> =
        Vec::with_capacity(discovery.sources.len());
    for source in &discovery.sources {
        let thread = codex_thread_from_locator(&source.locator);
        adjacency.entry(thread.clone()).or_default();
        let entry = source.canonical_primary_path().and_then(|p| cached.get(p));
        let links = if let Some(entry) = entry
            && !entry.may_have_external_copies
        {
            cached_codex_links(entry, &thread)
        } else {
            let (links, peeked) = read_codex_project_header(
                source,
                &thread,
                admission,
                MAX_CATALOG_HEADER_BYTES.saturating_add(1),
            );
            if peeked == PeekedProject::Unknown {
                // Unreadable, malformed, or window-exhausted header: lineage is unknown,
                // so bail out conservatively.
                return;
            }
            links
        };
        let mut missing_link = false;
        for linked in links {
            if !linked.is_empty() && linked != thread {
                if !discovered_nodes.contains(&linked) {
                    missing_link = true;
                }
                adjacency.entry(thread.clone()).or_default().insert(linked.clone());
                adjacency.entry(linked).or_default().insert(thread.clone());
            }
        }
        let clean = entry.is_some_and(|e| e.timestamps_complete && !e.may_have_external_copies);
        let pruneable = !missing_link
            && clean
            && entry.is_some_and(|e| match e.last_ts_ns {
                Some(last) => last < since_ns,
                None => !e.has_usage,
            });
        let hint = match (
            project_filter,
            entry.filter(|_| clean && !missing_link).and_then(|e| e.project.as_ref()),
        ) {
            (Some((projects, exclude_projects)), Some(proj)) => {
                if project_matches_filter(
                    proj.as_deref().unwrap_or("unknown"),
                    projects,
                    exclude_projects,
                ) {
                    ProjectMatchHint::Guaranteed
                } else {
                    ProjectMatchHint::Excluded
                }
            }
            _ => ProjectMatchHint::Unknown,
        };
        items.push((thread, pruneable, hint));
    }
    prune_by_component(discovery, &adjacency, items, project_filter.is_some());
}

fn narrow_claude_by_since(
    discovery: &mut Discovery,
    since_ns: i128,
    project_filter: Option<(&BTreeSet<String>, &BTreeSet<String>)>,
    admission: &MemoryAdmission,
    cached: &HashMap<PathBuf, CachedSourceMeta>,
) {
    if discovery.sources.is_empty() || cached.is_empty() {
        return;
    }
    let mut discovered_nodes: BTreeSet<String> = BTreeSet::new();
    let mut discovered_threads: BTreeSet<String> = BTreeSet::new();
    for source in &discovery.sources {
        let (located_session, agent_opt) = claude_project::source_location_ids(source);
        discovered_nodes.insert(located_session.clone());
        match agent_opt {
            Some(agent) => {
                discovered_threads.insert(format!("{located_session}/{agent}"));
            }
            None => {
                discovered_threads.insert(located_session);
            }
        }
        if let Some(entry) = source.canonical_primary_path().and_then(|p| cached.get(p))
            && entry.timestamps_complete
            && !entry.may_have_external_copies
        {
            if let Some(native_sess) = &entry.native_session
                && !native_sess.is_empty()
            {
                discovered_nodes.insert(native_sess.clone());
            }
            if !entry.thread_id.is_empty() {
                discovered_threads.insert(entry.thread_id.clone());
            }
        }
    }
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut items: Vec<(String, bool, ProjectMatchHint)> =
        Vec::with_capacity(discovery.sources.len());
    for source in &discovery.sources {
        let (located_session, _) = claude_project::source_location_ids(source);
        adjacency.entry(located_session.clone()).or_default();
        let entry = source.canonical_primary_path().and_then(|p| cached.get(p));
        if let Some(entry) = entry
            && entry.timestamps_complete
            && !entry.may_have_external_copies
        {
            let mut missing_link = false;
            if let Some(native_sess) = &entry.native_session
                && !native_sess.is_empty()
                && native_sess != &located_session
            {
                if !discovered_nodes.contains(native_sess) {
                    missing_link = true;
                }
                adjacency.entry(located_session.clone()).or_default().insert(native_sess.clone());
                adjacency.entry(native_sess.clone()).or_default().insert(located_session.clone());
            }
            if let Some(parent) = &entry.parent_thread
                && !parent.is_empty()
            {
                if !discovered_threads.contains(parent) {
                    missing_link = true;
                }
                let parent_session =
                    parent.split_once('/').map_or(parent.as_str(), |(sess, _)| sess);
                if !parent_session.is_empty() && parent_session != located_session {
                    adjacency
                        .entry(located_session.clone())
                        .or_default()
                        .insert(parent_session.to_owned());
                    adjacency
                        .entry(parent_session.to_owned())
                        .or_default()
                        .insert(located_session.clone());
                }
            }
            for linked in &entry.linked_threads {
                if !linked.is_empty() && linked != &located_session {
                    if !discovered_nodes.contains(linked) {
                        missing_link = true;
                    }
                    adjacency.entry(located_session.clone()).or_default().insert(linked.clone());
                    adjacency.entry(linked.clone()).or_default().insert(located_session.clone());
                }
            }
            let pruneable = !missing_link
                && match entry.last_ts_ns {
                    Some(last) => last < since_ns,
                    None => !entry.has_usage,
                };
            let hint = if missing_link {
                ProjectMatchHint::Unknown
            } else {
                match (project_filter, entry.project.as_ref()) {
                    (Some((projects, exclude_projects)), Some(proj)) => {
                        if project_matches_filter(
                            proj.as_deref().unwrap_or("unknown"),
                            projects,
                            exclude_projects,
                        ) {
                            ProjectMatchHint::Guaranteed
                        } else {
                            ProjectMatchHint::Excluded
                        }
                    }
                    _ => ProjectMatchHint::Unknown,
                }
            };
            items.push((located_session, pruneable, hint));
        } else {
            // For an uncached or unsafe Claude file, peek its prefix for any referenced
            // `sessionId` so a newly resumed/forked transcript pulls its original session
            // into the same connected component. If unreadable/oversized, bail out
            // conservatively.
            let Some(referenced) = peek_claude_referenced_sessions(source, admission) else {
                return;
            };
            for linked in referenced {
                if !linked.is_empty() && linked != located_session {
                    adjacency.entry(located_session.clone()).or_default().insert(linked.clone());
                    adjacency.entry(linked).or_default().insert(located_session.clone());
                }
            }
            items.push((located_session, false, ProjectMatchHint::Unknown));
        }
    }
    prune_by_component(discovery, &adjacency, items, project_filter.is_some());
}

fn peek_claude_referenced_sessions(
    source: &DiscoveredSource,
    admission: &MemoryAdmission,
) -> Option<BTreeSet<String>> {
    reader::peek(&source.files, admission, |lines| {
        lines.set_window(CLAUDE_SINCE_PEEK_BYTES);
        let mut sessions = BTreeSet::new();
        for _ in 0..=CLAUDE_SINCE_PEEK_LINES {
            match lines.next_line(MAX_CATALOG_LINE).ok()? {
                PeekLine::Complete(line) => {
                    if let Some(sess) = claude_project::line_session(line) {
                        sessions.insert(sess);
                    }
                }
                PeekLine::End => {
                    // Only complete when true EOF was reached before the byte window ran out.
                    return (lines.window() > 0).then_some(sessions);
                }
                PeekLine::Pending(_) | PeekLine::Oversized => return None,
            }
        }
        // More than `CLAUDE_SINCE_PEEK_LINES` lines remain; bail out conservatively so a
        // late foreign `sessionId` is never missed.
        None
    })
}

/// Drops sources whose connected component consists exclusively of `pruneable == true` members,
/// preserving `source_is_active` equivalence under `--project`/`--exclude-project` (`B3`).
fn prune_by_component(
    discovery: &mut Discovery,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    items: Vec<(String, bool, ProjectMatchHint)>,
    has_project_filter: bool,
) {
    let component_by_node = connected_components(adjacency);
    let mut keep_components: BTreeSet<String> = BTreeSet::new();
    for (node, pruneable, _) in &items {
        if !*pruneable && let Some(family) = component_by_node.get(node) {
            keep_components.insert(family.clone());
        }
    }
    let has_agent_activity_risk = !keep_components.is_empty()
        || !discovery.unreadable.is_empty()
        || !discovery.skipped_links.is_empty();
    if has_project_filter && has_agent_activity_risk {
        let kept_has_guaranteed_match = items.iter().any(|(node, _, hint)| {
            *hint == ProjectMatchHint::Guaranteed
                && component_by_node
                    .get(node)
                    .is_some_and(|family| keep_components.contains(family))
        });
        if !kept_has_guaranteed_match {
            // Retain one conclusively matching dropped component so `selected` stays
            // non-empty and `source_is_active` remains `true` for agent-level coverage,
            // gaps, and diagnostics; if none is conclusively matching, retain every
            // ambiguous (`Unknown`) component conservatively.
            let witness = items.iter().find_map(|(node, _, hint)| {
                (*hint == ProjectMatchHint::Guaranteed)
                    .then(|| component_by_node.get(node))
                    .flatten()
                    .filter(|family| !keep_components.contains(*family))
                    .cloned()
            });
            if let Some(family) = witness {
                keep_components.insert(family);
            } else {
                for (node, _, hint) in &items {
                    if *hint == ProjectMatchHint::Unknown
                        && let Some(family) = component_by_node.get(node)
                    {
                        keep_components.insert(family.clone());
                    }
                }
            }
        }
    }
    discovery.sources = std::mem::take(&mut discovery.sources)
        .into_iter()
        .zip(items)
        .filter_map(|(source, (node, pruneable, _))| {
            let keep = !pruneable
                || component_by_node
                    .get(&node)
                    .is_some_and(|family| keep_components.contains(family));
            keep.then_some(source)
        })
        .collect();
}

fn load_cache_for_discovery(
    cache: Option<&DiscoveryCache>,
    agent: Agent,
    roots_fingerprint: &str,
    discovery: &Discovery,
    cache_stats: Option<&mut CacheStats>,
) -> HashMap<PathBuf, CachedSourceMeta> {
    let Some(cache) = cache else {
        return HashMap::new();
    };
    if discovery.sources.is_empty() {
        return HashMap::new();
    }
    let keys: Vec<(&Path, SourceFileMeta)> = discovery
        .sources
        .iter()
        .filter_map(|source| Some((source.canonical_primary_path()?, source.primary_meta?)))
        .collect();
    if keys.is_empty() {
        return HashMap::new();
    }
    if let Ok(hits) = cache.get_many(agent, roots_fingerprint, &keys) {
        if let Some(cs) = cache_stats {
            let hit_count = hits.len() as u64;
            cs.hits = cs.hits.saturating_add(hit_count);
            cs.misses = cs.misses.saturating_add((keys.len() as u64).saturating_sub(hit_count));
        }
        hits
    } else {
        if let Some(cs) = cache_stats {
            cs.degraded = true;
        }
        HashMap::new()
    }
}

struct SourceFingerprint {
    primary_path: PathBuf,
    canonical_path: PathBuf,
    file_meta: SourceFileMeta,
    locator: String,
    is_single_file_root: bool,
}

fn snapshot_fingerprints(discovery: &Discovery) -> Vec<SourceFingerprint> {
    discovery
        .sources
        .iter()
        .filter_map(|source| {
            let (primary_path, _) = source.files.primary()?;
            let canonical_path = source.canonical_primary_path()?.to_owned();
            let file_meta = source.primary_meta?;
            Some(SourceFingerprint {
                primary_path: primary_path.to_owned(),
                canonical_path,
                file_meta,
                locator: source.locator.clone(),
                is_single_file_root: source.root.is_file(),
            })
        })
        .collect()
}

fn extract_cache_entries(
    agent: Agent,
    roots_fingerprint: &str,
    ingested: &Ingested,
    fingerprints: &[SourceFingerprint],
    out: &mut Vec<CacheEntry>,
) {
    if fingerprints.is_empty() {
        return;
    }

    // Map each source slot in `source_table` to its fingerprint index.
    let mut slot_to_fp: HashMap<u32, usize> = HashMap::new();
    let mut fp_has_source_id: Vec<bool> = vec![false; fingerprints.len()];
    let mut fp_to_snapshot_incomplete: Vec<bool> = vec![false; fingerprints.len()];
    let fp_index_by_path: HashMap<&Path, usize> =
        fingerprints.iter().enumerate().map(|(idx, fp)| (fp.primary_path.as_path(), idx)).collect();
    for source in &ingested.sources {
        let Some(&fp_idx) = fp_index_by_path.get(source.snapshot.file.path.as_path()) else {
            continue;
        };
        let incomplete = !source.snapshot.failures.is_empty()
            || !source.snapshot.changes.is_empty()
            || source.snapshot.cutoff.pending_tail.is_some()
            || source.snapshot.counters.malformed > 0;
        if incomplete {
            fp_to_snapshot_incomplete[fp_idx] = true;
        }
        if let Some(id) = &source.snapshot.source
            && let Some(slot) = ingested.ledger.source_table.index_of(&id.id)
        {
            slot_to_fp.insert(slot, fp_idx);
            fp_has_source_id[fp_idx] = true;
        }
    }

    // Per-thread native IDs, session IDs, and projects.
    let mut thread_native: HashMap<&urollup_core::ledger::identity::AnalyticalId, String> =
        HashMap::with_capacity(ingested.threads.len());
    let mut thread_session: HashMap<&urollup_core::ledger::identity::AnalyticalId, String> =
        HashMap::with_capacity(ingested.threads.len());
    let mut thread_project: HashMap<&urollup_core::ledger::identity::AnalyticalId, Option<String>> =
        HashMap::with_capacity(ingested.threads.len());
    let mut fp_threads: Vec<Vec<&urollup_core::ledger::identity::AnalyticalId>> =
        vec![Vec::new(); fingerprints.len()];
    let mut thread_to_fps: HashMap<&urollup_core::ledger::identity::AnalyticalId, Vec<usize>> =
        HashMap::new();

    for (id, thread) in &ingested.threads {
        let (native, session) = match agent {
            Agent::Claude => {
                let sess = thread.native_key.get("session_id").cloned();
                let nat = match (&sess, thread.native_key.get("agent_id")) {
                    (Some(s), Some(a)) => Some(format!("{s}/{a}")),
                    (Some(s), None) => Some(s.clone()),
                    _ => None,
                };
                (nat, sess)
            }
            Agent::Codex => {
                let t = thread.native_key.get("thread_id").cloned();
                (t.clone(), t)
            }
            Agent::Antigravity => {
                let c = thread.native_key.get("conversation_id").cloned();
                (c.clone(), c)
            }
            Agent::Pi => (None, None),
        };
        if let Some(nat) = native {
            thread_native.insert(id, nat);
        }
        if let Some(sess) = session {
            thread_session.insert(id, sess);
        }
        thread_project.insert(id, thread.project.value().cloned());

        let mut seen_fps = BTreeSet::new();
        for ev in &thread.evidence {
            if let Some(&fp_idx) = slot_to_fp.get(&ev.source)
                && seen_fps.insert(fp_idx)
            {
                fp_threads[fp_idx].push(id);
                thread_to_fps.entry(id).or_default().push(fp_idx);
            }
        }
    }

    // Per-fingerprint accumulated timestamps, usage, links, and safety flags.
    let mut fp_first_ts: Vec<Option<i128>> = vec![None; fingerprints.len()];
    let mut fp_last_ts: Vec<Option<i128>> = vec![None; fingerprints.len()];
    let mut fp_has_usage: Vec<bool> = vec![false; fingerprints.len()];
    let mut fp_links: Vec<BTreeSet<String>> = vec![BTreeSet::new(); fingerprints.len()];
    let mut fp_parent: Vec<Option<String>> = vec![None; fingerprints.len()];
    let mut fp_unsafe: Vec<bool> = fp_to_snapshot_incomplete;

    // Link related threads across their owning files.
    for rel in &ingested.relationships {
        let from_key = thread_session.get(&rel.from).or_else(|| thread_native.get(&rel.from));
        let to_key = thread_session.get(&rel.to).or_else(|| thread_native.get(&rel.to));
        if let (Some(from_k), Some(to_k)) = (from_key, to_key)
            && from_k != to_k
        {
            if let Some(fps) = thread_to_fps.get(&rel.from) {
                for &fp_idx in fps {
                    fp_links[fp_idx].insert(to_k.clone());
                }
            }
            if let Some(fps) = thread_to_fps.get(&rel.to) {
                for &fp_idx in fps {
                    fp_links[fp_idx].insert(from_k.clone());
                }
            }
        }
        // Record cross-file descendant parentage using full native thread IDs so
        // same-session Claude subagents (`S -> S/agent-1`, `S/agent-1 -> S/agent-2`)
        // retain their parent dependency even when `from_k == to_k`.
        if rel.kind.defines_descendants()
            && rel.from != rel.to
            && let Some(parent_native) = thread_native.get(&rel.from)
            && let Some(to_fps) = thread_to_fps.get(&rel.to)
        {
            let from_fps = thread_to_fps.get(&rel.from);
            for &fp_idx in to_fps {
                let parent_in_same_file = from_fps.is_some_and(|fps| fps.contains(&fp_idx));
                if !parent_in_same_file && fp_parent[fp_idx].is_none() {
                    fp_parent[fp_idx] = Some(parent_native.clone());
                }
            }
        }
    }

    // Accumulate request timestamps, usage flags, excluded copies, and cross-file
    // shared-request links.
    let mut counted_request_copies = 0_u64;
    for request in ingested.ledger.requests.values() {
        let mut cited_fps: BTreeSet<usize> = BTreeSet::new();
        let records = match &request.records {
            urollup_core::ledger::entities::RecordRefs::Empty => &[][..],
            urollup_core::ledger::entities::RecordRefs::One(ev) => std::slice::from_ref(ev),
            urollup_core::ledger::entities::RecordRefs::Many(evs) => evs,
        };
        for ev in records {
            if let Some(&fp_idx) = slot_to_fp.get(&ev.source) {
                cited_fps.insert(fp_idx);
            }
        }
        if cited_fps.is_empty()
            && let Ownership::Owned { thread } = &request.ownership
            && let Some(fps) = thread_to_fps.get(thread)
        {
            cited_fps.extend(fps.iter().copied());
        }
        let copies = request.copies();
        if !copies.is_empty() {
            counted_request_copies = counted_request_copies
                .saturating_add(u64::try_from(copies.len()).unwrap_or(u64::MAX));
            for ev in copies {
                if let Some(&fp_idx) = slot_to_fp.get(&ev.source) {
                    fp_unsafe[fp_idx] = true;
                }
            }
            for &fp_idx in &cited_fps {
                fp_unsafe[fp_idx] = true;
            }
        }
        let first_ns = request.first_seen.or(request.last_seen).map(|t| t.get().as_nanosecond());
        let last_ns = request.last_seen.or(request.first_seen).map(|t| t.get().as_nanosecond());
        let has_usage = request.usage.is_some();
        for &fp_idx in &cited_fps {
            if let Some(ns) = first_ns {
                fp_first_ts[fp_idx] = Some(fp_first_ts[fp_idx].map_or(ns, |cur| cur.min(ns)));
            }
            if let Some(ns) = last_ns {
                fp_last_ts[fp_idx] = Some(fp_last_ts[fp_idx].map_or(ns, |cur| cur.max(ns)));
            }
            if has_usage {
                fp_has_usage[fp_idx] = true;
            }
        }
        // Any request observed across multiple source files links their sessions/threads so
        // copy deduplication stays intact under `--since` pre-pruning.
        if cited_fps.len() > 1 {
            let mut shared_keys: BTreeSet<String> = BTreeSet::new();
            for &fp_idx in &cited_fps {
                for &tid in &fp_threads[fp_idx] {
                    if let Some(k) = thread_session.get(tid).or_else(|| thread_native.get(tid)) {
                        shared_keys.insert(k.clone());
                    }
                }
            }
            for &fp_idx in &cited_fps {
                for k in &shared_keys {
                    fp_links[fp_idx].insert(k.clone());
                }
            }
        }
    }

    // Adapter-level excluded copy regions (e.g. Codex forked-history copied regions) are
    // counted in `ledger.coverage.copies` without per-request copy records; mark every
    // linked/parented source unsafe to prune so `coverage.copies_excluded` stays exact.
    if ingested.ledger.coverage.copies > counted_request_copies {
        let mut marked_any = false;
        for fp_idx in 0..fingerprints.len() {
            if !fp_links[fp_idx].is_empty() || fp_parent[fp_idx].is_some() {
                fp_unsafe[fp_idx] = true;
                marked_any = true;
            }
        }
        if !marked_any {
            fp_unsafe.fill(true);
        }
    }

    // Mark every source contributing ANY diagnostic, CoverageGap, or ProviderLimitObservation
    // as unsafe to prune on `--since`, guaranteeing strict `cached == uncached` equivalence
    // for corpus-wide coverage, limit observations, and all diagnostic codes. Unattributed
    // corpus-level diagnostics/gaps (such as `FormatDrift`, which carries `subject = None`
    // and empty `evidence`) conservatively mark the batch unsafe so they are never dropped.
    for diag in &ingested.ledger.diagnostics {
        let mut attributed = false;
        for ev in &diag.evidence {
            if let Some(&fp_idx) = slot_to_fp.get(&ev.source) {
                fp_unsafe[fp_idx] = true;
                attributed = true;
            }
        }
        if let Some(subject) = &diag.subject
            && let Some(fps) = thread_to_fps.get(subject)
        {
            for &fp_idx in fps {
                fp_unsafe[fp_idx] = true;
                attributed = true;
            }
        }
        if !attributed {
            fp_unsafe.fill(true);
        }
    }
    for gap in &ingested.ledger.gaps {
        let mut attributed = false;
        for ev in &gap.evidence {
            if let Some(&fp_idx) = slot_to_fp.get(&ev.source) {
                fp_unsafe[fp_idx] = true;
                attributed = true;
            }
        }
        if let Some(thread) = &gap.thread
            && let Some(fps) = thread_to_fps.get(thread)
        {
            for &fp_idx in fps {
                fp_unsafe[fp_idx] = true;
                attributed = true;
            }
        }
        if !attributed {
            fp_unsafe.fill(true);
        }
    }
    for obs in ingested.limit_observations.iter().chain(&ingested.ledger.limit_observations) {
        if let Some(&fp_idx) = slot_to_fp.get(&obs.evidence.source) {
            fp_unsafe[fp_idx] = true;
        }
        if let Some(thread) = &obs.owner_thread
            && let Some(fps) = thread_to_fps.get(thread)
        {
            for &fp_idx in fps {
                fp_unsafe[fp_idx] = true;
            }
        }
    }

    for (fp_idx, fp) in fingerprints.iter().enumerate() {
        // Never cache sources that produced no readable snapshot identity (for example,
        // damaged/truncated compressed files or vanished files): they must remain unread
        // on future narrowed runs so ingest still reports them as `source-incomplete`.
        if !fp_has_source_id[fp_idx] {
            continue;
        }
        let (default_thread_id, default_session) = match agent {
            Agent::Codex => {
                let t = codex_thread_from_locator(&fp.locator);
                (t.clone(), None)
            }
            Agent::Claude => {
                let from_loc = if fp.is_single_file_root {
                    let mut dummy = LogicalSource::default();
                    dummy.insert(fp.primary_path.clone(), Representation::Plain);
                    claude_project::source_location_ids(&DiscoveredSource {
                        root: fp.primary_path.clone(),
                        locator: fp.locator.clone(),
                        files: dummy,
                        primary_meta: None,
                        canonical_primary: None,
                    })
                } else {
                    claude_project::source_location_ids(&DiscoveredSource {
                        root: PathBuf::new(),
                        locator: fp.locator.clone(),
                        files: LogicalSource::default(),
                        primary_meta: None,
                        canonical_primary: None,
                    })
                };
                match from_loc {
                    (sess, Some(ag)) => (format!("{sess}/{ag}"), Some(sess)),
                    (sess, None) => (sess.clone(), Some(sess)),
                }
            }
            Agent::Antigravity => {
                let conv = antigravity::classify_transcript_path(&fp.primary_path)
                    .map_or_else(|| fp.locator.clone(), |(c, _)| c);
                (conv, None)
            }
            Agent::Pi => (fp.locator.clone(), None),
        };

        fp_threads[fp_idx].sort_by(|left, right| {
            (thread_native.get(left), *left).cmp(&(thread_native.get(right), *right))
        });
        let primary_tid = fp_threads[fp_idx].first().copied();
        let thread_id = primary_tid
            .and_then(|tid| thread_native.get(tid).cloned())
            .unwrap_or(default_thread_id);
        let native_session =
            primary_tid.and_then(|tid| thread_session.get(tid).cloned()).or(default_session);

        // Conclusive project if every thread associated with this file agrees on one project.
        let mut distinct_projects: BTreeSet<Option<String>> = BTreeSet::new();
        for &tid in &fp_threads[fp_idx] {
            if let Some(proj) = thread_project.get(tid) {
                distinct_projects.insert(proj.clone());
            }
        }
        let project =
            if distinct_projects.len() == 1 { distinct_projects.into_iter().next() } else { None };

        let mut links = std::mem::take(&mut fp_links[fp_idx]);
        // Also link all distinct sessions mentioned inside this file (e.g. Claude resumes).
        for &tid in &fp_threads[fp_idx] {
            if let Some(sess) = thread_session.get(tid) {
                links.insert(sess.clone());
            }
        }
        links.remove(&thread_id);
        if let Some(sess) = &native_session {
            links.remove(sess);
        }

        out.push(CacheEntry {
            roots_fingerprint: roots_fingerprint.to_owned(),
            canonical_path: fp.canonical_path.clone(),
            file_meta: fp.file_meta,
            data: CachedSourceMeta {
                agent,
                thread_id,
                native_session,
                parent_thread: fp_parent[fp_idx].clone(),
                linked_threads: links.into_iter().collect(),
                project,
                first_ts_ns: fp_first_ts[fp_idx],
                last_ts_ns: fp_last_ts[fp_idx],
                has_usage: fp_has_usage[fp_idx],
                may_have_external_copies: fp_unsafe[fp_idx],
                timestamps_complete: true,
            },
        });
    }
}

/// Validates that `selector` is a single safe path component (no slashes, `..`, or NUL),
/// suitable for direct layout probing under `--current` (`uro-kxna`).
fn safe_single_component(selector: &OsStr) -> Option<&str> {
    let text = selector.to_str()?;
    if text.is_empty()
        || text == "."
        || text == ".."
        || text.starts_with("thr-")
        || text.contains(['/', '\\', '\0'])
    {
        return None;
    }
    Some(text)
}

/// Fast direct probe for Antigravity `--current` (`uro-kxna`): probes
/// `<brain>/<id>/.system_generated/logs/transcript*.jsonl*` directly for `selector` and
/// every conversation in its undirected family from `conversation_summaries.db` (parents,
/// ancestors, descendants, and siblings), falling back to a full root walk if not found or
/// if any metadata DB cannot be read.
fn try_fast_discover_antigravity(
    app_data_roots: &[PathBuf],
    selector: &OsStr,
) -> Option<Discovery> {
    let conv_id = safe_single_component(selector)?;
    let family = cache::antigravity_family_ids(app_data_roots, conv_id)?;
    let mut wanted_ids = BTreeSet::from([conv_id.to_owned()]);
    for id in family {
        safe_single_component(OsStr::new(&id))?;
        wanted_ids.insert(id);
    }

    let expanded = antigravity::transcript_roots(app_data_roots);
    let mut discovery = Discovery::default();
    let mut found_root_conv = false;
    let mut seen_files: BTreeSet<PathBuf> = BTreeSet::new();

    for root in &expanded {
        let root_meta = match fs::symlink_metadata(root) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                discovery.missing_roots.push(root.clone());
                continue;
            }
            Err(_) => return None,
        };
        if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
            return None;
        }
        let canonical_root = fs::canonicalize(root).ok()?;
        for cid in &wanted_ids {
            let conv_dir = root.join(cid);
            let sys_dir = conv_dir.join(".system_generated");
            let logs_dir = sys_dir.join("logs");
            for dir in [&conv_dir, &sys_dir, &logs_dir] {
                match fs::symlink_metadata(dir) {
                    Ok(meta) if meta.file_type().is_dir() => {}
                    Err(err) if err.kind() == io::ErrorKind::NotFound => break,
                    Ok(_) | Err(_) => return None,
                }
            }
            if !fs::symlink_metadata(&logs_dir).is_ok_and(|m| m.file_type().is_dir()) {
                continue;
            }
            let mut compact = LogicalSource::default();
            let mut compact_meta: [Option<SourceFileMeta>; 3] = [None, None, None];
            let mut compact_canon: [Option<PathBuf>; 3] = [None, None, None];
            let mut full = LogicalSource::default();
            let mut full_meta: [Option<SourceFileMeta>; 3] = [None, None, None];
            let mut full_canon: [Option<PathBuf>; 3] = [None, None, None];
            for (rep_idx, rep) in Representation::ALL.into_iter().enumerate() {
                let c_path = logs_dir.join(format!("transcript{}", rep.suffix()));
                if let Some((canon, meta)) =
                    probe_non_symlink_regular_under_root(&c_path, &canonical_root).ok()?
                    && seen_files.insert(canon.clone())
                {
                    compact_meta[rep_idx] = Some(meta);
                    compact_canon[rep_idx] = (canon != c_path).then_some(canon);
                    compact.insert(c_path, rep);
                }
                let f_path = logs_dir.join(format!("transcript_full{}", rep.suffix()));
                if let Some((canon, meta)) =
                    probe_non_symlink_regular_under_root(&f_path, &canonical_root).ok()?
                    && seen_files.insert(canon.clone())
                {
                    full_meta[rep_idx] = Some(meta);
                    full_canon[rep_idx] = (canon != f_path).then_some(canon);
                    full.insert(f_path, rep);
                }
            }
            let chosen = if compact.primary().is_some() {
                let locator = format!("{cid}/.system_generated/logs/transcript.jsonl");
                Some((locator, compact, compact_meta, compact_canon))
            } else if full.primary().is_some() {
                let locator = format!("{cid}/.system_generated/logs/transcript_full.jsonl");
                Some((locator, full, full_meta, full_canon))
            } else {
                None
            };
            if let Some((locator, files, metas, canons)) = chosen {
                if cid == conv_id {
                    found_root_conv = true;
                }
                let slot = files.primary().map(|(_, rep)| match rep {
                    Representation::Plain => 0,
                    Representation::Zstd => 1,
                    Representation::Gzip => 2,
                });
                discovery.sources.push(DiscoveredSource {
                    root: root.clone(),
                    locator,
                    files,
                    primary_meta: slot.and_then(|s| metas[s]),
                    canonical_primary: slot.and_then(|s| canons[s].clone()),
                });
            }
        }
    }

    if !found_root_conv {
        return None;
    }
    discovery
        .sources
        .sort_by(|left, right| (&left.root, &left.locator).cmp(&(&right.root, &right.locator)));
    Some(discovery)
}

/// Fast direct probe for Claude Code `--current` (`uro-kxna`): scans only top-level
/// `<root>/*` project directories for `<id>.jsonl*` and `<id>/subagents/*.jsonl*`,
/// falling back to a Claude-only root walk (still skipping Codex and Antigravity) if any
/// symlink is encountered, if other sessions have `subagents/` directories (where
/// cross-session copied subagents affecting lineage or nested-copy resolution could exist),
/// if any header peek truncates, or if any probed file references a foreign session.
fn try_fast_discover_claude(
    claude_roots: &[PathBuf],
    selector: &OsStr,
    admission: &MemoryAdmission,
) -> Option<Discovery> {
    let session_id = safe_single_component(selector)?;
    let mut discovery = Discovery::default();
    let mut seen_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut found_main = false;

    for root in claude_roots {
        let root_meta = match fs::symlink_metadata(root) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                discovery.missing_roots.push(root.clone());
                continue;
            }
            Err(_) => return None,
        };
        if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
            return None;
        }
        let canonical_root = fs::canonicalize(root).ok()?;
        // Check both `<root>` directly (when `--source` names a single project dir) and
        // each immediate child directory `<root>/<project>` (standard `~/.claude/projects`).
        let mut candidate_dirs = vec![root.clone()];
        let Ok(entries) = fs::read_dir(root) else { return None };
        let mut child_dirs: Vec<PathBuf> = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else { return None };
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).ok()?;
            if meta.file_type().is_symlink() {
                return None;
            }
            if meta.file_type().is_dir() {
                child_dirs.push(path);
            }
        }
        child_dirs.sort();
        candidate_dirs.extend(child_dirs);

        for dir in candidate_dirs {
            let Ok(dir_entries) = fs::read_dir(&dir) else { return None };
            for entry in dir_entries {
                let Ok(entry) = entry else { return None };
                let entry_path = entry.path();
                let meta = fs::symlink_metadata(&entry_path).ok()?;
                if meta.file_type().is_symlink() {
                    return None;
                }
                if meta.file_type().is_dir()
                    && entry_path.file_name().and_then(OsStr::to_str) != Some(session_id)
                {
                    match fs::symlink_metadata(entry_path.join("subagents")) {
                        Ok(_) => {
                            // Another session has a `subagents/` directory where a
                            // cross-session copied subagent belonging to `session_id`
                            // could live (affecting both `--scope descendants` and
                            // nested-copy resolution under `--scope self`); fall back to
                            // a Claude-only root walk.
                            return None;
                        }
                        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                        Err(_) => return None,
                    }
                }
            }

            let mut main_files = LogicalSource::default();
            let mut main_meta: [Option<SourceFileMeta>; 3] = [None, None, None];
            let mut main_canon: [Option<PathBuf>; 3] = [None, None, None];
            for (rep_idx, rep) in Representation::ALL.into_iter().enumerate() {
                let candidate = dir.join(format!("{session_id}{}", rep.suffix()));
                if let Some((canon, meta)) =
                    probe_non_symlink_regular_under_root(&candidate, &canonical_root).ok()?
                    && seen_files.insert(canon.clone())
                {
                    main_meta[rep_idx] = Some(meta);
                    main_canon[rep_idx] = (canon != candidate).then_some(canon);
                    main_files.insert(candidate, rep);
                }
            }
            if let Some((primary_path, rep)) = main_files.primary() {
                let relative = primary_path.strip_prefix(root).ok()?;
                let locator = roots::locator_for(relative);
                let slot = match rep {
                    Representation::Plain => 0,
                    Representation::Zstd => 1,
                    Representation::Gzip => 2,
                };
                found_main = true;
                discovery.sources.push(DiscoveredSource {
                    root: root.clone(),
                    locator,
                    files: main_files,
                    primary_meta: main_meta[slot],
                    canonical_primary: main_canon[slot].clone(),
                });
            }

            let session_dir = dir.join(session_id);
            match fs::symlink_metadata(&session_dir) {
                Ok(meta) if meta.file_type().is_dir() => {
                    let subagents_dir = session_dir.join("subagents");
                    match fs::symlink_metadata(&subagents_dir) {
                        Ok(sub_meta) if sub_meta.file_type().is_dir() => {
                            let sub_disc = roots::discover(std::slice::from_ref(&subagents_dir));
                            if !sub_disc.unreadable.is_empty() || !sub_disc.skipped_links.is_empty()
                            {
                                return None;
                            }
                            for sub_src in sub_disc.sources {
                                let Some((primary_path, _)) = sub_src.files.primary() else {
                                    continue;
                                };
                                if !fs::symlink_metadata(primary_path)
                                    .is_ok_and(|m| m.file_type().is_file())
                                {
                                    return None;
                                }
                                let Ok(canon) = fs::canonicalize(primary_path) else {
                                    return None;
                                };
                                if !canon.starts_with(&canonical_root)
                                    || !seen_files.insert(canon.clone())
                                {
                                    continue;
                                }
                                let relative = primary_path.strip_prefix(root).ok()?;
                                discovery.sources.push(DiscoveredSource {
                                    root: root.clone(),
                                    locator: roots::locator_for(relative),
                                    files: sub_src.files,
                                    primary_meta: sub_src.primary_meta,
                                    canonical_primary: sub_src.canonical_primary,
                                });
                            }
                        }
                        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                        Ok(_) | Err(_) => return None,
                    }
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Ok(_) | Err(_) => return None,
            }
        }
    }

    if !found_main {
        return None;
    }

    admission.raise_hold(Hold::Coordinating, adapters::worker_slot(&[&discovery])).ok()?;

    // Verify no probed file truncated its header peek or references a foreign session
    // (resumed/forked transcript or copied subagent); if any does, fall back to a full
    // Claude-only walk so cross-session dedup and lineage are exact.
    for source in &discovery.sources {
        match read_claude_named_session(source, admission) {
            NamedSession::Unknown => return None,
            NamedSession::Named(named) if named != session_id => return None,
            NamedSession::Named(_) | NamedSession::None => {}
        }
        let referenced = peek_claude_referenced_sessions(source, admission)?;
        if referenced.iter().any(|s| s != session_id) {
            return None;
        }
    }
    discovery
        .sources
        .sort_by(|left, right| (&left.root, &left.locator).cmp(&(&right.root, &right.locator)));
    Some(discovery)
}

/// Probes `path` as a non-symlink regular file under `canonical_root`:
/// - `Ok(Some((canon, meta)))`: regular non-symlink file inside `canonical_root`;
/// - `Ok(None)`: path does not exist;
/// - `Err(())`: symlink, non-regular file, outside root, or I/O error (caller falls back).
fn probe_non_symlink_regular_under_root(
    path: &Path,
    canonical_root: &Path,
) -> Result<Option<(PathBuf, SourceFileMeta)>, ()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    if !meta.file_type().is_file() {
        return Err(());
    }
    let canon = fs::canonicalize(path).map_err(|_| ())?;
    if !canon.starts_with(canonical_root) {
        return Err(());
    }
    Ok(Some((canon, SourceFileMeta::from_metadata(&meta))))
}

fn source_paths(source: &DiscoveredSource) -> Vec<PathBuf> {
    source.files.files().map(|(path, _)| path.to_owned()).collect()
}

fn codex_thread_from_locator(locator: &str) -> String {
    let name = Path::new(locator)
        .file_name()
        .map_or_else(|| locator.to_owned(), |name| name.to_string_lossy().into_owned());
    let stem = name.strip_suffix(".jsonl").unwrap_or(&name);
    if let Some((base, _rollout)) = stem.rsplit_once('_') {
        return base.get(base.len().saturating_sub(36)..).unwrap_or(base).to_owned();
    }
    stem.get(stem.len().saturating_sub(36)..).unwrap_or(stem).to_owned()
}

enum ExplicitDialect {
    Claude(PathBuf),
    Codex(PathBuf),
    Antigravity(PathBuf),
    /// An explicit `--source` directory holding only usage-free legacy or unrecognized
    /// files (e.g. 2025 usage-free legacy Codex JSON or message-only JSONL); emits a
    /// non-fatal diagnostic and continues with no counted sources (`uro-gfl1`).
    UsageFreeLegacy(PathBuf),
}

fn is_legacy_log_filename(path: &Path) -> bool {
    if Representation::of_path(path).is_some() {
        return true;
    }
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

/// Bounded non-symlink check for whether `dir` contains at least one legacy log-like
/// regular file (`.json`, `.jsonl`, `.jsonl.gz`, `.jsonl.zst`), stopping at the first
/// match and never following symlinks out of `dir`.
fn dir_has_legacy_log_file(dir: &Path) -> bool {
    const MAX_DIRS: usize = 10_000;
    let Ok(canonical_root) = fs::canonicalize(dir) else { return false };
    let mut stack = vec![dir.to_owned()];
    let mut seen = BTreeSet::from([canonical_root.clone()]);
    let mut visited = 0_usize;
    while let Some(current) = stack.pop() {
        visited += 1;
        if visited > MAX_DIRS {
            return false;
        }
        let Ok(entries) = fs::read_dir(&current) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            let ft = meta.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_file() && is_legacy_log_filename(&path) {
                return true;
            }
            if ft.is_dir()
                && let Ok(canon) = fs::canonicalize(&path)
                && canon.starts_with(&canonical_root)
                && seen.insert(canon)
            {
                stack.push(path);
            }
        }
    }
    false
}

fn classify_explicit_source(
    source: &Path,
    admission: &MemoryAdmission,
) -> Result<Vec<ExplicitDialect>, Failure> {
    let mut standard_roots = Vec::new();
    if source.join("projects").is_dir() {
        standard_roots.push(ExplicitDialect::Claude(source.join("projects")));
    }
    let has_codex_subdir = |name: &str| {
        let candidate = source.join(name);
        candidate.is_dir()
            || std::fs::symlink_metadata(&candidate).is_ok_and(|meta| meta.file_type().is_symlink())
    };
    if has_codex_subdir("sessions") || has_codex_subdir("archived_sessions") {
        standard_roots.push(ExplicitDialect::Codex(source.to_owned()));
    }
    let is_brain_dir = source.is_dir()
        && (source.file_name().is_some_and(|name| name == "brain")
            || std::fs::canonicalize(source)
                .is_ok_and(|path| path.file_name().is_some_and(|name| name == "brain")));
    if source.join("brain").is_dir()
        || source.join(".system_generated").join("logs").is_dir()
        || is_brain_dir
    {
        standard_roots.push(ExplicitDialect::Antigravity(source.to_owned()));
    }
    if !standard_roots.is_empty() {
        return Ok(standard_roots);
    }

    let discovery = roots::discover(&[source.to_owned()]);
    if let Some(missing) = discovery.missing_roots.first() {
        return Err(Failure::runtime(format!("source root does not exist: {}", missing.display())));
    }
    // Only fail on an unreadable explicit root itself when no readable sources exist under
    // it; unreadable subdirectories inside a readable root degrade to coverage gaps (`uro-57db`).
    if discovery.sources.is_empty()
        && let Some(unreadable) = discovery.unreadable.first()
    {
        return Err(Failure::runtime(format!(
            "cannot inspect source path {}: {:?}",
            unreadable.path.display(),
            unreadable.kind
        )));
    }
    // The coordinating slot carries the decoders these peeks build.
    admission
        .raise_hold(Hold::Coordinating, adapters::worker_slot(&[&discovery]))
        .map_err(|error| Failure::adapter(&error.into()))?;
    let mut dialect = None;
    for discovered in &discovery.sources {
        // A source that cannot be read, or that holds only records no dialect claims, such
        // as a lone title record, says nothing about the root; the other files decide it,
        // and ingest reports an unreadable one.
        let Some(candidate) = reader::peek(&discovered.files, admission, |lines| {
            classify_records(lines, MAX_CATALOG_HEADER_BYTES)
        }) else {
            continue;
        };
        if dialect.replace(candidate).is_some_and(|previous| previous != candidate) {
            return Err(Failure::runtime(format!(
                "source {} contains multiple agent dialects; pass each agent root separately",
                source.display()
            )));
        }
    }
    match dialect {
        Some(Agent::Claude) => Ok(vec![ExplicitDialect::Claude(source.to_owned())]),
        Some(Agent::Codex) => Ok(vec![ExplicitDialect::Codex(source.to_owned())]),
        Some(Agent::Antigravity) => Ok(vec![ExplicitDialect::Antigravity(source.to_owned())]),
        Some(Agent::Pi) => Err(Failure::usage("Pi source input is not supported yet")),
        None if source.is_dir()
            && (!discovery.sources.is_empty() || dir_has_legacy_log_file(source)) =>
        {
            Ok(vec![ExplicitDialect::UsageFreeLegacy(source.to_owned())])
        }
        None => Err(Failure::runtime(format!(
            "source {} contains no readable Claude Code, Codex or Antigravity JSONL records",
            source.display()
        ))),
    }
}

/// Classifies decoded records by the first recognized record type. `None` when none of
/// the first 100 records belongs to a supported dialect, or when the records cannot be
/// read, a record within `max_line_bytes` included, so such a file decides nothing.
fn classify_records(lines: &mut PeekLines<'_>, max_line_bytes: u64) -> Option<Agent> {
    let limit = usize::try_from(max_line_bytes).unwrap_or(usize::MAX);
    for _ in 0..100 {
        // Each line is read within `max_line_bytes` and its terminator, and counts against
        // the limit with its terminator, so a line of exactly `max_line_bytes` is too long.
        lines.set_window(max_line_bytes.saturating_add(1));
        let line = match lines.next_line(limit).ok()? {
            PeekLine::End => break,
            PeekLine::Complete(line) if line.len() < limit => line,
            PeekLine::Pending(Some(line)) => line,
            PeekLine::Complete(_) | PeekLine::Oversized | PeekLine::Pending(None) => return None,
        };
        let Ok(kind) = strings_at(line, &[&["type"]]) else { continue };
        let kind = kind.into_iter().next().flatten();
        let kind = kind.as_deref();
        if matches!(
            kind,
            Some(
                "session_meta"
                    | "turn_context"
                    | "token_usage_record"
                    | "compacted"
                    | "event_msg"
                    | "response_item"
            )
        ) {
            return Some(Agent::Codex);
        }
        if matches!(
            kind,
            Some(
                "assistant"
                    | "user"
                    | "progress"
                    | "system"
                    | "summary"
                    | "queue-operation"
                    | "file-history-snapshot"
                    | "attachment"
                    | "bridge-session"
                    | "custom-title"
            )
        ) {
            return Some(Agent::Claude);
        }
        if matches!(
            kind,
            Some(
                "PLANNER_RESPONSE"
                    | "USER_INPUT"
                    | "SYSTEM_MESSAGE"
                    | "GENERIC"
                    | "ERROR_MESSAGE"
                    | "CHECKPOINT"
            )
        ) {
            return Some(Agent::Antigravity);
        }
    }
    None
}

#[derive(Debug)]
struct Failure {
    exit: Exit,
    message: String,
}

impl Failure {
    fn usage(message: impl Into<String>) -> Self {
        Self { exit: Exit::Usage, message: message.into() }
    }

    fn runtime(message: impl Into<String>) -> Self {
        Self { exit: Exit::Runtime, message: message.into() }
    }

    fn adapter(error: &AdapterError) -> Self {
        if matches!(error, AdapterError::Reconcile(ReconcileError::CapacityExceeded { .. })) {
            return Self::runtime(format!(
                "{error}; raise --max-ram / --max-rows or pass narrower --source roots with --no-default-sources"
            ));
        }
        Self::runtime(error.to_string())
    }

    fn selection(error: &SelectionError) -> Self {
        let exit = match error {
            SelectionError::UnknownSelector(_)
            | SelectionError::ConflictingThread(_)
            | SelectionError::UnsavedSession { .. } => Exit::Runtime,
            SelectionError::AmbiguousSelector { .. }
            | SelectionError::NoSelector
            | SelectionError::CurrentNotDetected
            | SelectionError::AmbiguousCurrent(_)
            | SelectionError::UnsupportedAgent(_)
            | SelectionError::HookJson { .. }
            | SelectionError::HookField(_)
            | SelectionError::HookMismatch => Exit::Usage,
        };
        Self { exit, message: error.to_string() }
    }
}

#[derive(Debug)]
struct CommandOutput {
    text: String,
    coverage_unmet: Option<String>,
    warnings: Vec<String>,
}

fn execute_skill(
    args: &SkillArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    stderr_color: bool,
) -> Exit {
    let rendered = crate::skill_install::render_skill(urollup_core::VERSION);
    if !args.install {
        return finish_stdout(
            stdout.write_all(rendered.as_bytes()).and_then(|()| stdout.flush()),
            stderr,
            stderr_color,
        );
    }
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => {
            return report_failure(
                stderr,
                &Failure::runtime(format!("cannot read the current directory: {error}")),
                stderr_color,
            );
        }
    };
    install_skill_from(args, &rendered, &cwd, stdout, stderr, stderr_color)
}

fn install_skill_from(
    args: &SkillArgs,
    rendered: &str,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    stderr_color: bool,
) -> Exit {
    let user_home = if args.user {
        match crate::skill_install::resolve_user_home() {
            Ok(home) => Some(home),
            Err(message) => {
                return report_failure(stderr, &Failure::runtime(message), stderr_color);
            }
        }
    } else {
        None
    };
    let scope = if let Some(base) = args.agent_base.as_deref() {
        crate::skill_install::TargetScope::AgentBase(base)
    } else if let Some(home) = user_home.as_deref() {
        crate::skill_install::TargetScope::User(home)
    } else {
        crate::skill_install::TargetScope::Project
    };
    let targets = crate::skill_install::targets(cwd, scope);
    let write_outcomes = |out: &mut dyn Write, outcomes: &[crate::skill_install::Outcome]| {
        for outcome in outcomes {
            writeln!(
                out,
                "{} {}",
                outcome.action,
                crate::skill_install::display_path(&outcome.path, cwd)
            )?;
        }
        out.flush()
    };
    match crate::skill_install::install(rendered, &targets) {
        Ok(outcomes) => finish_stdout(write_outcomes(stdout, &outcomes), stderr, stderr_color),
        Err(crate::skill_install::InstallError::Foreign(path)) => report_failure(
            stderr,
            &Failure::usage(format!(
                "refusing to overwrite {}: urollup did not generate it (move or remove it and rerun)",
                crate::skill_install::display_path(&path, cwd)
            )),
            stderr_color,
        ),
        Err(crate::skill_install::InstallError::Io { path, source, completed }) => {
            let _ = write_outcomes(stdout, &completed);
            report_failure(
                stderr,
                &Failure::runtime(format!(
                    "cannot install the skill at {}: {source}",
                    crate::skill_install::display_path(&path, cwd)
                )),
                stderr_color,
            )
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ParsedSessionSelector {
    selector: OsString,
    window: Option<TimeWindow>,
}

fn extra_sources_from_env(value: Option<&OsStr>) -> Vec<PathBuf> {
    let Some(raw) = value.filter(|v| !v.is_empty()) else {
        return Vec::new();
    };
    std::env::split_paths(raw).filter(|path| !path.as_os_str().is_empty()).collect()
}

/// Maximum byte size accepted from `--sessions-from` or `--sources-from` (file or stdin).
const MAX_LIST_INPUT_BYTES: u64 = 16 * 1024 * 1024;

fn read_list_input(
    path: &Path,
    stdin: &mut dyn io::Read,
    flag: &str,
) -> Result<(String, String), Failure> {
    read_list_input_with_limit(path, stdin, flag, MAX_LIST_INPUT_BYTES)
}

fn read_list_input_with_limit(
    path: &Path,
    stdin: &mut dyn io::Read,
    flag: &str,
    max_bytes: u64,
) -> Result<(String, String), Failure> {
    if path == Path::new("-") {
        let mut bytes = Vec::new();
        Read::take(stdin, max_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|error| Failure::runtime(format!("cannot read {flag} from stdin: {error}")))?;
        if (bytes.len() as u64) > max_bytes {
            return Err(Failure::usage(format!(
                "{flag} stdin input exceeds maximum size of {max_bytes} bytes"
            )));
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| Failure::usage(format!("{flag} stdin input is not valid UTF-8")))?;
        Ok((text, format!("{flag} -")))
    } else {
        let meta = fs::metadata(path).map_err(|error| {
            Failure::runtime(format!("cannot read {flag} file {}: {error}", path.display()))
        })?;
        if !meta.is_file() {
            return Err(Failure::usage(format!(
                "{flag} path {} must be a regular file",
                path.display()
            )));
        }
        if meta.len() > max_bytes {
            return Err(Failure::usage(format!(
                "{flag} file {} exceeds maximum size of {max_bytes} bytes",
                path.display()
            )));
        }
        let file = fs::File::open(path).map_err(|error| {
            Failure::runtime(format!("cannot read {flag} file {}: {error}", path.display()))
        })?;
        let opened_meta = file.metadata().map_err(|error| {
            Failure::runtime(format!("cannot read {flag} file {}: {error}", path.display()))
        })?;
        if !opened_meta.is_file() {
            return Err(Failure::usage(format!(
                "{flag} path {} must be a regular file",
                path.display()
            )));
        }
        let mut bytes = Vec::new();
        file.take(max_bytes.saturating_add(1)).read_to_end(&mut bytes).map_err(|error| {
            Failure::runtime(format!("cannot read {flag} file {}: {error}", path.display()))
        })?;
        if (bytes.len() as u64) > max_bytes {
            return Err(Failure::usage(format!(
                "{flag} file {} exceeds maximum size of {max_bytes} bytes",
                path.display()
            )));
        }
        let text = String::from_utf8(bytes).map_err(|_| {
            Failure::usage(format!("{flag} file {} is not valid UTF-8", path.display()))
        })?;
        Ok((text, path.display().to_string()))
    }
}

fn load_sources_from_lists(
    inline: &[PathBuf],
    sources_from: &[PathBuf],
    stdin: &mut dyn io::Read,
) -> Result<(Vec<PathBuf>, usize), Failure> {
    let mut resolved = inline.to_vec();
    let mut from_list_count = 0_usize;
    for path in sources_from {
        let (content, _origin) = read_list_input(path, stdin, "--sources-from")?;
        for line in content.lines() {
            let raw = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            resolved.push(PathBuf::from(trimmed));
            from_list_count += 1;
        }
    }
    Ok((resolved, from_list_count))
}

fn load_sessions_from_lists(
    inline: &[OsString],
    sessions_from: &[PathBuf],
    timezone: &ResolvedTimeZone,
    stdin: &mut dyn io::Read,
) -> Result<(Vec<ParsedSessionSelector>, usize), Failure> {
    let mut entries: Vec<ParsedSessionSelector> = inline
        .iter()
        .cloned()
        .map(|selector| ParsedSessionSelector { selector, window: None })
        .collect();
    let mut from_list_count = 0_usize;
    for path in sessions_from {
        let (content, origin) = read_list_input(path, stdin, "--sessions-from")?;
        for (idx, line) in content.lines().enumerate() {
            let line_no = idx + 1;
            let raw = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = raw.split('\t').collect();
            if parts.len() > 3 {
                return Err(Failure::usage(format!(
                    "{origin}:{line_no}: expected at most 3 tab-separated columns (<selector>[\\t<since>[\\t<until>]]), found {}",
                    parts.len()
                )));
            }
            let selector = parts[0].trim();
            if selector.is_empty() {
                return Err(Failure::usage(format!("{origin}:{line_no}: empty session selector")));
            }
            let since = parts.get(1).map(|s| s.trim()).filter(|s| !s.is_empty());
            let until = parts.get(2).map(|s| s.trim()).filter(|s| !s.is_empty());
            let window = if since.is_some() || until.is_some() {
                Some(
                    TimeWindow::parse(since, until, timezone)
                        .map_err(|error| Failure::usage(format!("{origin}:{line_no}: {error}")))?,
                )
            } else {
                None
            };
            entries.push(ParsedSessionSelector { selector: OsString::from(selector), window });
            from_list_count += 1;
        }
    }
    Ok((entries, from_list_count))
}

fn execute(
    command: ReportCommand<'_>,
    stdin: &mut dyn io::Read,
    color: bool,
    stats: &mut Stats,
    progress: Option<&Progress>,
) -> Result<CommandOutput, Failure> {
    let args = command.args();
    let stdin_count = args
        .sessions_from
        .iter()
        .chain(&args.sources_from)
        .filter(|path| path.as_path() == Path::new("-"))
        .count();
    if stdin_count > 1 {
        return Err(Failure::usage(
            "stdin ('-') can only be specified once across --sessions-from and --sources-from",
        ));
    }
    let bar_size = args.output.bar_size.unwrap_or(if args.output.format == OutputFormat::Text {
        crate::render::DEFAULT_TEXT_BAR_SIZE
    } else {
        0
    });
    if bar_size > crate::render::MAX_BAR_SIZE {
        return Err(Failure::usage(format!(
            "--bar-size must be at most {}, not {bar_size}",
            crate::render::MAX_BAR_SIZE
        )));
    }
    if let ReportCommand::Report(report_args) = command
        && report_args.last.is_some()
    {
        let has_daily_view = report_args.full
            || report_args.view.iter().any(|view| {
                matches!(view, ReportViewArg::Daily | ReportViewArg::Agents | ReportViewArg::Full)
            });
        if !has_daily_view {
            return Err(Failure::usage(
                "--last on `report` requires `--full` or `--view` including `daily` or `agents`",
            ));
        }
    }
    let explicit_groups = matches!(
        command,
        ReportCommand::Report(report_args) if !report_args.group_by.is_empty()
    );
    let render_options = crate::render::RenderOptions {
        color: crate::render::ColorMode::from_bool(color),
        bar_size,
        density: crate::render::TableDensity::from_compact(args.output.compact),
        no_cost: args.output.no_cost,
        exact: args.output.exact,
        explicit_groups,
    };
    let custom_price_table = if args.pricing.prices.is_empty() {
        None
    } else {
        Some(
            load_price_table_with_overrides(builtin_price_table(), &args.pricing.prices)
                .map_err(|error| Failure::usage(error.to_string()))?,
        )
    };
    let price_table = custom_price_table.as_ref().unwrap_or_else(|| builtin_price_table());
    let timezone = ResolvedTimeZone::resolve(args.timezone.as_deref())
        .map_err(|error| Failure::usage(error.to_string()))?;
    let window = TimeWindow::parse(args.since.as_deref(), args.until.as_deref(), &timezone)
        .map_err(|error| Failure::usage(error.to_string()))?;
    let (effective_sources, sources_from_count) =
        load_sources_from_lists(&args.sources, &args.sources_from, stdin)?;
    if !args.sources_from.is_empty() && sources_from_count == 0 && args.sources.is_empty() {
        return Err(Failure::usage("--sources-from did not contain any source paths"));
    }
    let extra_sources = if args.no_default_sources {
        Vec::new()
    } else {
        extra_sources_from_env(std::env::var_os(EXTRA_SOURCES_VARIABLE).as_deref())
    };
    let (selector_entries, from_list_count) =
        load_sessions_from_lists(&args.sessions, &args.sessions_from, &timezone, stdin)?;
    if !args.sessions_from.is_empty()
        && from_list_count == 0
        && args.sessions.is_empty()
        && !args.current
        && !args.all
    {
        return Err(Failure::usage("--sessions-from did not contain any session selectors"));
    }
    let effective_sessions: Vec<OsString> =
        selector_entries.iter().map(|entry| entry.selector.clone()).collect();
    let allowed_agents: BTreeSet<Agent> = args.agents.iter().copied().map(Agent::from).collect();
    let mut allowed_projects = BTreeSet::new();
    for raw in &args.projects {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(Failure::usage("--project requires a non-empty project name"));
        }
        allowed_projects.insert(trimmed.to_owned());
    }
    let mut excluded_projects = BTreeSet::new();
    for raw in &args.exclude_projects {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(Failure::usage("--exclude-project requires a non-empty project name"));
        }
        excluded_projects.insert(trimmed.to_owned());
    }
    let explicit_selection = args.current || !effective_sessions.is_empty() || args.all;
    let defaults_to_all = command.defaults_to_all()
        || !effective_sources.is_empty()
        || !allowed_projects.is_empty()
        || !excluded_projects.is_empty();
    let wants_current = args.current || (!explicit_selection && !defaults_to_all);
    let wants_all = args.all || (!explicit_selection && defaults_to_all);
    let current = if wants_current {
        let env = CurrentEnvironment::from_process();
        match env.detect(&allowed_agents) {
            Ok(detected) => Some(detected),
            Err(SelectionError::CurrentNotDetected) if !allowed_agents.is_empty() => {
                match env.detect(&BTreeSet::new()) {
                    Ok(detected) => {
                        return Err(Failure::usage(format!(
                            "current session is from {}, which is excluded by --agent",
                            detected.agent.token()
                        )));
                    }
                    Err(SelectionError::AmbiguousCurrent(agents)) => {
                        let names: Vec<_> = agents.iter().map(|agent| agent.token()).collect();
                        return Err(Failure::usage(format!(
                            "current session signals are from {}, which are excluded by --agent",
                            names.join(", ")
                        )));
                    }
                    Err(other) => return Err(Failure::selection(&other)),
                }
            }
            Err(error) => return Err(Failure::selection(&error)),
        }
    } else {
        None
    };
    let scope = args.scope.map_or_else(
        || {
            if wants_current || !effective_sessions.is_empty() {
                Scope::Descendants
            } else {
                Scope::SelfOnly
            }
        },
        Scope::from,
    );
    let query = SelectionQuery {
        current,
        sessions: effective_sessions,
        all: wants_all,
        projects: allowed_projects.clone(),
        exclude_projects: excluded_projects.clone(),
        scope: Some(scope),
        ..SelectionQuery::default()
    };
    let selection_name = selection_name(&query);
    let (corpus, warnings) = Corpus::discover(
        args,
        &effective_sources,
        &extra_sources,
        &query,
        window,
        &allowed_agents,
        stats,
        progress,
    )?;
    let started = Instant::now();
    let selected = corpus.index.select(&query).map_err(|error| Failure::selection(&error))?;
    let per_thread_windows = if selector_entries.iter().any(|entry| entry.window.is_some()) {
        let mut map: ThreadWindowMap =
            selected.iter().cloned().map(|id| (id, Vec::new())).collect();
        if let Some(current) = &query.current {
            let root_id = corpus
                .index
                .resolve_for_agent(&current.selector, current.agent)
                .map_err(|error| Failure::selection(&error))?;
            let subtree = if scope == Scope::Descendants {
                corpus.index.with_descendants(BTreeSet::from([root_id]))
            } else {
                BTreeSet::from([root_id])
            };
            for tid in subtree {
                if let Some(slot) = map.get_mut(&tid)
                    && !slot.contains(&window)
                {
                    slot.push(window);
                }
            }
        }
        let resolved_ids = corpus
            .index
            .resolve_all(&query.sessions)
            .map_err(|error| Failure::selection(&error))?;
        for (root_id, entry) in resolved_ids.into_iter().zip(&selector_entries) {
            let effective_window = match entry.window {
                Some(sel_win) => window.intersect(sel_win),
                None => Some(window),
            };
            let Some(effective_window) = effective_window else {
                continue;
            };
            let subtree = if scope == Scope::Descendants {
                corpus.index.with_descendants(BTreeSet::from([root_id]))
            } else {
                BTreeSet::from([root_id])
            };
            for tid in subtree {
                if let Some(slot) = map.get_mut(&tid)
                    && !slot.contains(&effective_window)
                {
                    slot.push(effective_window);
                }
            }
        }
        map
    } else {
        ThreadWindowMap::new()
    };
    let all = query.all
        && query.current.is_none()
        && query.sessions.is_empty()
        && query.projects.is_empty()
        && query.exclude_projects.is_empty();
    let sources = corpus.sources();
    let agent_tokens: Vec<String> =
        allowed_agents.iter().map(|agent| agent.token().to_owned()).collect();
    let project_tokens: Vec<String> = allowed_projects.into_iter().collect();
    let exclude_project_tokens: Vec<String> = excluded_projects.into_iter().collect();
    let metadata = QueryMetadata::new(command.name(), selection_name, scope, &timezone)
        .with_agents(agent_tokens)
        .with_projects(project_tokens)
        .with_exclude_projects(exclude_project_tokens)
        .with_time_window(args.since.clone(), args.until.clone(), window)
        .with_per_thread_windows(per_thread_windows);

    let (mut output, pricing) = match command {
        ReportCommand::Report(report_args) => {
            let groups: BTreeSet<GroupBy> =
                report_args.group_by.iter().copied().map(GroupBy::from).collect();
            let mut views: BTreeSet<ReportView> =
                report_args.view.iter().copied().map(ReportView::from).collect();
            if report_args.full {
                views.insert(ReportView::Full);
            }
            let options =
                ReportOptions { groups, views, last_days: report_args.last.map(|arg| arg.0) };
            let document = report_with_pricing(
                &sources,
                &corpus.index,
                &selected,
                all,
                metadata,
                &timezone,
                &options,
                price_table,
            )
            .map_err(|error| Failure::runtime(error.to_string()))?;
            let text = match args.output.format {
                OutputFormat::Table | OutputFormat::Text => {
                    crate::render::report(&document, render_options, report_args.top)
                }
                OutputFormat::Markdown => {
                    crate::render::report_markdown(&document, render_options, report_args.top)
                }
                OutputFormat::Json => if args.output.no_cost {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    crate::render::strip_known_amounts_json(&mut value);
                    serde_json::to_string_pretty(&value)
                } else {
                    serde_json::to_string_pretty(&document)
                }
                .map_err(|error| Failure::runtime(error.to_string()))?,
                OutputFormat::Jsonl => crate::render::report_jsonl(&document, args.output.no_cost)
                    .map_err(|error| Failure::runtime(error.to_string()))?,
                OutputFormat::Yaml => {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    if args.output.no_cost {
                        crate::render::strip_known_amounts_json(&mut value);
                    }
                    crate::yaml::value_to_yaml(&value)
                }
            };
            (text, document.pricing)
        }
        ReportCommand::Daily(daily_args) => {
            let document = daily_with_pricing(
                &sources,
                &corpus.index,
                &selected,
                all,
                metadata,
                &timezone,
                daily_args.last.map(|arg| arg.0),
                price_table,
            )
            .map_err(|error| Failure::runtime(error.to_string()))?;
            let text = match args.output.format {
                OutputFormat::Table | OutputFormat::Text => {
                    crate::render::daily(&document, render_options)
                }
                OutputFormat::Markdown => crate::render::daily_markdown(&document, render_options),
                OutputFormat::Json => if args.output.no_cost {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    crate::render::strip_known_amounts_json(&mut value);
                    serde_json::to_string_pretty(&value)
                } else {
                    serde_json::to_string_pretty(&document)
                }
                .map_err(|error| Failure::runtime(error.to_string()))?,
                OutputFormat::Jsonl => crate::render::daily_jsonl(&document, args.output.no_cost)
                    .map_err(|error| Failure::runtime(error.to_string()))?,
                OutputFormat::Yaml => {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    if args.output.no_cost {
                        crate::render::strip_known_amounts_json(&mut value);
                    }
                    crate::yaml::value_to_yaml(&value)
                }
            };
            (text, document.pricing)
        }
        ReportCommand::Sessions(sessions_args) => {
            let mut document = sessions_with_pricing(
                &sources,
                &corpus.index,
                &selected,
                all,
                metadata,
                &timezone,
                price_table,
            )
            .map_err(|error| Failure::runtime(error.to_string()))?;
            if sessions_args.with_meta
                && matches!(
                    args.output.format,
                    OutputFormat::Json | OutputFormat::Jsonl | OutputFormat::Yaml
                )
            {
                populate_session_meta(&mut document.rows, &corpus.index, &corpus.antigravity_roots);
            }
            let text = match args.output.format {
                OutputFormat::Table | OutputFormat::Text => {
                    crate::render::sessions(&document, render_options, sessions_args.top)
                }
                OutputFormat::Markdown => {
                    crate::render::sessions_markdown(&document, render_options, sessions_args.top)
                }
                OutputFormat::Json => if args.output.no_cost {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    crate::render::strip_known_amounts_json(&mut value);
                    serde_json::to_string_pretty(&value)
                } else {
                    serde_json::to_string_pretty(&document)
                }
                .map_err(|error| Failure::runtime(error.to_string()))?,
                OutputFormat::Jsonl => {
                    crate::render::sessions_jsonl(&document, args.output.no_cost)
                        .map_err(|error| Failure::runtime(error.to_string()))?
                }
                OutputFormat::Yaml => {
                    let mut value = serde_json::to_value(&document)
                        .map_err(|error| Failure::runtime(error.to_string()))?;
                    if args.output.no_cost {
                        crate::render::strip_known_amounts_json(&mut value);
                    }
                    crate::yaml::value_to_yaml(&value)
                }
            };
            (text, document.pricing)
        }
    };
    if !output.ends_with('\n') {
        output.push('\n');
    }
    let coverage_unmet = if args.pricing.require_priced && pricing.has_unpriced() {
        Some(format!(
            "pricing coverage unmet (--require-priced): {} unpriced request(s), {} partially priced request(s), {} unpriced token(s)",
            pricing.unpriced_requests, pricing.partially_priced_requests, pricing.unpriced_tokens
        ))
    } else {
        None
    };
    stats.phase("query_render", started);
    Ok(CommandOutput { text: output, coverage_unmet, warnings })
}

fn selection_name(query: &SelectionQuery) -> String {
    let mut parts = Vec::new();
    if query.current.is_some() {
        parts.push("current");
    }
    if !query.sessions.is_empty() {
        parts.push("session");
    }
    if query.all {
        parts.push("all");
    }
    parts.join("+")
}

/// Render clap's help, version or usage-error outcome to the stream it belongs on.
fn report_parse_outcome(
    error: &clap::Error,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    terminals: TerminalContext,
    color: ColorContext,
) -> Exit {
    let rendered = error.render();
    if error.use_stderr() {
        let rendered = styled_text(&rendered, color.enabled(terminals.stderr_is_terminal));
        // A closed stderr must not change a status that is already decided.
        let _ = stderr.write_all(rendered.as_bytes()).and_then(|()| stderr.flush());
        return Exit::Usage;
    }
    let rendered = styled_text(&rendered, color.enabled(terminals.stdout_is_terminal));
    // `--help` and `--version` are requested data, so they go to stdout.
    finish_stdout(
        stdout.write_all(rendered.as_bytes()).and_then(|()| stdout.flush()),
        stderr,
        color.enabled(terminals.stderr_is_terminal),
    )
}

fn requested_color(args: &[OsString]) -> ColorWhen {
    let mut arguments = args.iter().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            break;
        }
        if argument == "--color" {
            return arguments.next().and_then(|value| color_value(value)).unwrap_or_default();
        }
        if let Some(value) = argument.to_str().and_then(|value| value.strip_prefix("--color=")) {
            return color_value(OsStr::new(value)).unwrap_or_default();
        }
    }
    ColorWhen::Auto
}

fn color_value(value: &OsStr) -> Option<ColorWhen> {
    match value.to_str()? {
        "auto" => Some(ColorWhen::Auto),
        "always" => Some(ColorWhen::Always),
        "never" => Some(ColorWhen::Never),
        _ => None,
    }
}

fn is_plain_only_format_token(value: &OsStr) -> bool {
    value.to_str().is_some_and(|text| {
        matches!(text.to_ascii_lowercase().as_str(), "json" | "jsonl" | "yaml" | "markdown" | "md")
    })
}

fn machine_format_requested(args: &[OsString]) -> bool {
    let mut arguments = args.iter().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            break;
        }
        if argument == "--format" {
            return arguments.next().is_some_and(|value| is_plain_only_format_token(value));
        }
        if let Some(value) = argument.to_str().and_then(|value| value.strip_prefix("--format=")) {
            return is_plain_only_format_token(OsStr::new(value));
        }
    }
    false
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ColorContext {
    when: ColorWhen,
    machine: bool,
    environment: ColorEnvironment,
}

impl ColorContext {
    fn enabled(self, destination_is_terminal: bool) -> bool {
        if self.machine || self.when == ColorWhen::Never || self.environment.no_color {
            return false;
        }
        match self.when {
            ColorWhen::Always => true,
            ColorWhen::Auto if self.environment.force_color => true,
            ColorWhen::Auto => destination_is_terminal,
            ColorWhen::Never => false,
        }
    }
}

fn styled_text(rendered: &clap::builder::StyledStr, color: bool) -> String {
    let rendered = if color { rendered.ansi().to_string() } else { rendered.to_string() };
    let mut output = String::with_capacity(rendered.len());
    for line in rendered.split_inclusive('\n') {
        let (content, newline) =
            line.strip_suffix('\n').map_or((line, ""), |content| (content, "\n"));
        output.push_str(content.trim_end_matches([' ', '\t']));
        output.push_str(newline);
    }
    output
}

pub(crate) fn paint(text: &str, style: AnsiStyle, color: bool) -> String {
    if color { format!("{style}{text}{style:#}") } else { text.to_owned() }
}

/// Classify the result of writing and flushing stdout after the required work succeeded.
fn finish_stdout(result: io::Result<()>, stderr: &mut dyn Write, color: bool) -> Exit {
    match result {
        Ok(()) => Exit::Success,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Exit::Success,
        Err(error) => {
            let label = paint("error:", STYLE_ERROR, color);
            let _ = writeln!(stderr, "{label} failed to write output: {error}");
            Exit::Runtime
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::io::{self, Write};
    use std::num::NonZeroUsize;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{
        Agent, AgentStats, Cli, ColorContext, ColorEnvironment, ColorWhen, Command, Exit,
        ExplicitDialect, Failure, MAX_JOBS, OutputFormat, ProcessEnvironment, Progress,
        ProgressPhase, ReportArgs, ScopeArg, Stats, TerminalContext, TerminalFacts,
        classify_explicit_source, classify_records, codex_thread_from_locator, decoding_workers,
        derive_agent_thread_id, execute, ingest_capacity, narrow_discoveries, run,
        run_for_process_with_hook, run_with_context, stats_requested,
    };
    use crate::progress_ticker::{ERASE_LINE, ProgressIo, SharedBuffer, Timing};
    use clap::Parser;
    use urollup_core::adapters::{AdapterError, claude_project, codex_rollout};
    use urollup_core::ledger::admission::MemoryAdmission;
    use urollup_core::ledger::reconcile::ReconcileError;
    use urollup_core::selection::{CurrentSession, Scope, SelectionQuery, SessionIndex};
    use urollup_core::sources::manifest::Representation;
    use urollup_core::sources::reader::LogicalSource;
    use urollup_core::sources::{reader, roots};

    /// An admission that never refuses, as the CLI passes until process-wide admission is
    /// wired in.
    fn unlimited() -> MemoryAdmission {
        MemoryAdmission::unlimited()
    }

    /// Classifies one file's records, reading lines of at most `max_line_bytes`.
    fn classify_file(path: &std::path::Path, max_line_bytes: u64) -> Option<Agent> {
        let representation = Representation::of_path(path).expect("a source file name");
        let mut files = LogicalSource::default();
        files.insert(path.to_owned(), representation);
        reader::peek(&files, &unlimited(), |lines| classify_records(lines, max_line_bytes))
    }

    struct Outcome {
        exit: Exit,
        stdout: String,
        stderr: String,
    }

    fn invoke(args: &[&str]) -> Outcome {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let command_line = std::iter::once("urollup").chain(args.iter().copied());
        let exit = run(command_line, &mut stdout, &mut stderr);
        Outcome {
            exit,
            stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
        }
    }

    fn invoke_with_context(
        args: Vec<OsString>,
        terminals: TerminalContext,
        environment: ColorEnvironment,
    ) -> Outcome {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = run_with_context(args, &mut stdout, &mut stderr, terminals, environment);
        Outcome {
            exit,
            stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
        }
    }

    fn fixture_report_args(extra: &[&str]) -> Vec<OsString> {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../urollup-core/tests/fixtures/claude-project/nested-null-tool-input");
        ["urollup", "report", "--source"]
            .into_iter()
            .map(OsString::from)
            .chain(std::iter::once(source.into_os_string()))
            .chain(["--no-default-sources"].into_iter().map(OsString::from))
            .chain(extra.iter().copied().map(OsString::from))
            .collect()
    }

    /// A writer whose every write fails with one error kind.
    struct FailingWriter(io::ErrorKind);

    impl Write for FailingWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(self.0))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(self.0))
        }
    }

    #[test]
    fn exit_codes_follow_the_design_contract() {
        assert_eq!(Exit::Success.code(), 0);
        assert_eq!(Exit::Runtime.code(), 1);
        assert_eq!(Exit::Usage.code(), 2);
        assert_eq!(Exit::CoverageUnmet.code(), 3);
    }

    #[test]
    fn version_goes_to_stdout_and_matches_the_core() {
        let outcome = invoke(&["--version"]);
        assert_eq!(outcome.exit, Exit::Success);
        assert_eq!(outcome.stdout, format!("urollup {}\n", urollup_core::VERSION));
        assert_eq!(outcome.stderr, "");
    }

    #[test]
    fn help_goes_to_stdout_and_lists_the_commands() {
        let outcome = invoke(&["--help"]);
        assert_eq!(outcome.exit, Exit::Success);
        for command in ["report", "daily", "sessions", "skill"] {
            assert!(outcome.stdout.contains(command), "help lacks {command}:\n{}", outcome.stdout);
        }
        assert_eq!(outcome.stderr, "");
    }

    #[test]
    fn automatic_color_follows_the_destination_stream() {
        let help = invoke_with_context(
            ["urollup", "--help"].into_iter().map(OsString::from).collect(),
            TerminalContext { stdout_is_terminal: true, stderr_is_terminal: false },
            ColorEnvironment::default(),
        );
        assert!(help.stdout.contains("\u{1b}["), "{:?}", help.stdout);
        assert_eq!(help.stderr, "");

        let redirected = invoke_with_context(
            ["urollup", "--help"].into_iter().map(OsString::from).collect(),
            TerminalContext::default(),
            ColorEnvironment::default(),
        );
        assert!(!redirected.stdout.contains("\u{1b}["), "{:?}", redirected.stdout);

        let error = invoke_with_context(
            ["urollup", "not-a-command"].into_iter().map(OsString::from).collect(),
            TerminalContext { stdout_is_terminal: false, stderr_is_terminal: true },
            ColorEnvironment::default(),
        );
        assert!(error.stderr.contains("\u{1b}["), "{:?}", error.stderr);
        assert_eq!(error.stdout, "");
    }

    #[test]
    fn explicit_and_environment_color_controls_have_stable_precedence() {
        let always = invoke_with_context(
            ["urollup", "--color", "always", "--help"].into_iter().map(OsString::from).collect(),
            TerminalContext::default(),
            ColorEnvironment::default(),
        );
        assert!(always.stdout.contains("\u{1b}["), "{:?}", always.stdout);

        let no_color = invoke_with_context(
            ["urollup", "--color", "always", "--help"].into_iter().map(OsString::from).collect(),
            TerminalContext { stdout_is_terminal: true, stderr_is_terminal: true },
            ColorEnvironment { no_color: true, force_color: true },
        );
        assert!(!no_color.stdout.contains("\u{1b}["), "{:?}", no_color.stdout);

        let forced = invoke_with_context(
            ["urollup", "--help"].into_iter().map(OsString::from).collect(),
            TerminalContext::default(),
            ColorEnvironment { no_color: false, force_color: true },
        );
        assert!(forced.stdout.contains("\u{1b}["), "{:?}", forced.stdout);

        let never = ColorContext {
            when: ColorWhen::Never,
            machine: false,
            environment: ColorEnvironment { no_color: false, force_color: true },
        };
        assert!(!never.enabled(true));
    }

    #[test]
    fn machine_output_is_plain_and_suppresses_progress() {
        let terminals = TerminalContext { stdout_is_terminal: true, stderr_is_terminal: true };
        let color_env = ColorEnvironment { no_color: false, force_color: true };
        let immediate = Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) };

        // Default `--progress auto` suppresses progress on machine formats.
        let shared_stderr = SharedBuffer::default();
        let mut stdout = Vec::new();
        let mut stderr = shared_stderr.clone();
        let exit = run_for_process_with_hook(
            fixture_report_args(&["--format", "json", "--color", "always"]),
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
            ProcessEnvironment {
                terminals,
                terminal_facts: &interactive_terminal_facts(),
                color_environment: color_env,
                progress_io: ProgressIo {
                    out: Box::new(shared_stderr.clone()),
                    timing: immediate,
                    width: || 120,
                },
            },
            |ticker| {
                let _ = ticker.wait_for_frame(Duration::from_secs(5));
            },
        );
        assert_eq!(exit, Exit::Success);
        let stdout_text = String::from_utf8(stdout).expect("utf8");
        assert!(!stdout_text.contains("\u{1b}["), "{stdout_text:?}");
        assert_eq!(shared_stderr.text(), "");
        serde_json::from_str::<serde_json::Value>(&stdout_text).expect("plain JSON output");

        // Explicit `--progress always --format json` draws only on stderr while keeping stdout plain JSON.
        let shared_stderr = SharedBuffer::default();
        let mut stdout = Vec::new();
        let mut stderr = shared_stderr.clone();
        let exit = run_for_process_with_hook(
            fixture_report_args(&["--progress", "always", "--format", "json", "--color", "always"]),
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
            ProcessEnvironment {
                terminals,
                terminal_facts: &interactive_terminal_facts(),
                color_environment: color_env,
                progress_io: ProgressIo {
                    out: Box::new(shared_stderr.clone()),
                    timing: immediate,
                    width: || 120,
                },
            },
            |ticker| {
                assert!(
                    ticker.wait_for_frame(Duration::from_secs(5)),
                    "expected a drawn progress frame under --progress always"
                );
            },
        );
        assert_eq!(exit, Exit::Success);
        let stdout_text = String::from_utf8(stdout).expect("utf8");
        assert!(!stdout_text.contains("\u{1b}["), "{stdout_text:?}");
        assert!(!stdout_text.contains(ERASE_LINE), "{stdout_text:?}");
        serde_json::from_str::<serde_json::Value>(&stdout_text).expect("plain JSON output");
        let stderr_text = shared_stderr.text();
        assert!(stderr_text.starts_with(ERASE_LINE), "{stderr_text:?}");
        assert!(stderr_text.ends_with(ERASE_LINE), "{stderr_text:?}");
        let frames: Vec<&str> = stderr_text.split(ERASE_LINE).collect();
        assert!(frames.len() >= 3 && !frames[1].is_empty(), "{frames:?}");
    }

    #[test]
    fn terminal_tables_share_the_color_policy() {
        let terminals = TerminalContext { stdout_is_terminal: true, stderr_is_terminal: false };
        let colored =
            invoke_with_context(fixture_report_args(&[]), terminals, ColorEnvironment::default());
        assert_eq!(colored.exit, Exit::Success);
        assert!(colored.stdout.contains("\u{1b}["), "{:?}", colored.stdout);
        assert_eq!(colored.stderr, "");

        let plain = invoke_with_context(
            fixture_report_args(&["--color", "always"]),
            terminals,
            ColorEnvironment { no_color: true, force_color: true },
        );
        assert_eq!(plain.exit, Exit::Success);
        assert!(!plain.stdout.contains("\u{1b}["), "{:?}", plain.stdout);
        assert_eq!(plain.stderr, "");
    }

    fn interactive_terminal_facts() -> TerminalFacts {
        TerminalFacts {
            stderr_is_terminal: true,
            term: Some(OsString::from("xterm-256color")),
            term_may_be_unset: false,
            ci: None,
        }
    }

    #[test]
    fn interactive_table_progress_is_stderr_only_and_cleans_up() {
        let terminals = TerminalContext { stdout_is_terminal: true, stderr_is_terminal: true };
        let immediate = Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) };

        // Disabled via `--no-progress` or `--progress never` emits nothing on stderr.
        for extra in [
            &["--no-progress", "--color", "never"][..],
            &["--progress", "never", "--color", "never"][..],
        ] {
            let shared_stderr = SharedBuffer::default();
            let mut stdout = Vec::new();
            let mut stderr = shared_stderr.clone();
            let exit = run_for_process_with_hook(
                fixture_report_args(extra),
                &mut io::empty(),
                &mut stdout,
                &mut stderr,
                ProcessEnvironment {
                    terminals,
                    terminal_facts: &interactive_terminal_facts(),
                    color_environment: ColorEnvironment::default(),
                    progress_io: ProgressIo {
                        out: Box::new(shared_stderr.clone()),
                        timing: immediate,
                        width: || 120,
                    },
                },
                |ticker| {
                    let _ = ticker.wait_for_frame(Duration::from_secs(5));
                },
            );
            assert_eq!(exit, Exit::Success);
            assert_eq!(shared_stderr.text(), "");
            assert!(String::from_utf8(stdout).expect("utf8").starts_with("urollup report\n"));
        }

        // Redirected stderr or CI never draws, even with `--progress always`.
        for facts in [
            TerminalFacts { stderr_is_terminal: false, ..interactive_terminal_facts() },
            TerminalFacts { ci: Some(OsString::from("true")), ..interactive_terminal_facts() },
            TerminalFacts { term: Some(OsString::from("dumb")), ..interactive_terminal_facts() },
        ] {
            let shared_stderr = SharedBuffer::default();
            let mut stdout = Vec::new();
            let mut stderr = shared_stderr.clone();
            let exit = run_for_process_with_hook(
                fixture_report_args(&["--progress", "always", "--color", "never"]),
                &mut io::empty(),
                &mut stdout,
                &mut stderr,
                ProcessEnvironment {
                    terminals: TerminalContext {
                        stdout_is_terminal: true,
                        stderr_is_terminal: facts.stderr_is_terminal,
                    },
                    terminal_facts: &facts,
                    color_environment: ColorEnvironment::default(),
                    progress_io: ProgressIo {
                        out: Box::new(shared_stderr.clone()),
                        timing: immediate,
                        width: || 120,
                    },
                },
                |ticker| {
                    let _ = ticker.wait_for_frame(Duration::from_secs(5));
                },
            );
            assert_eq!(exit, Exit::Success);
            assert_eq!(shared_stderr.text(), "");
        }

        // Interactive table run with immediate timing deterministically draws only on stderr and ends erased.
        let shared_stderr = SharedBuffer::default();
        let mut stdout = Vec::new();
        let mut stderr = shared_stderr.clone();
        let exit = run_for_process_with_hook(
            fixture_report_args(&["--color", "never"]),
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
            ProcessEnvironment {
                terminals,
                terminal_facts: &interactive_terminal_facts(),
                color_environment: ColorEnvironment::default(),
                progress_io: ProgressIo {
                    out: Box::new(shared_stderr.clone()),
                    timing: immediate,
                    width: || 120,
                },
            },
            |ticker| {
                assert!(
                    ticker.wait_for_frame(Duration::from_secs(5)),
                    "expected a drawn progress frame on interactive table run"
                );
            },
        );
        assert_eq!(exit, Exit::Success);
        let stdout_text = String::from_utf8(stdout).expect("utf8");
        assert!(stdout_text.starts_with("urollup report\n"), "{stdout_text}");
        assert!(!stdout_text.contains(ERASE_LINE));
        let stderr_text = shared_stderr.text();
        assert!(stderr_text.starts_with(ERASE_LINE), "{stderr_text:?}");
        assert!(stderr_text.ends_with(ERASE_LINE), "{stderr_text:?}");
        let frames: Vec<&str> = stderr_text.split(ERASE_LINE).collect();
        assert!(frames.len() >= 3 && !frames[1].is_empty(), "{frames:?}");
    }

    #[test]
    fn progress_cleans_up_before_runtime_diagnostics() {
        let cases = [
            // Fails during reconciliation after discovery and decoding leave `Starting`.
            fixture_report_args(&["--max-rows", "1", "--color", "never"]),
            // Fails during early explicit `--source` classification after entering `Discovering`.
            [
                "urollup",
                "report",
                "--source",
                "/urollup-test/missing-source",
                "--no-default-sources",
                "--color",
                "never",
            ]
            .into_iter()
            .map(OsString::from)
            .collect::<Vec<_>>(),
        ];
        for args in cases {
            let shared_stderr = SharedBuffer::default();
            let mut stdout = Vec::new();
            let mut stderr = shared_stderr.clone();
            let exit = run_for_process_with_hook(
                args,
                &mut io::empty(),
                &mut stdout,
                &mut stderr,
                ProcessEnvironment {
                    terminals: TerminalContext {
                        stdout_is_terminal: true,
                        stderr_is_terminal: true,
                    },
                    terminal_facts: &interactive_terminal_facts(),
                    color_environment: ColorEnvironment::default(),
                    progress_io: ProgressIo {
                        out: Box::new(shared_stderr.clone()),
                        timing: Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) },
                        width: || 120,
                    },
                },
                |ticker| {
                    assert!(
                        ticker.wait_for_frame(Duration::from_secs(5)),
                        "expected a drawn progress frame before runtime diagnostic"
                    );
                },
            );
            assert_eq!(exit, Exit::Runtime);
            assert!(stdout.is_empty());
            let stderr_text = shared_stderr.text();
            let (before_error, after_error) =
                stderr_text.split_once("error:").expect("runtime diagnostic on stderr");
            assert!(before_error.starts_with(ERASE_LINE), "{stderr_text:?}");
            assert!(before_error.ends_with(ERASE_LINE), "{stderr_text:?}");
            let frames: Vec<&str> = before_error.split(ERASE_LINE).collect();
            assert!(frames.len() >= 3 && !frames[1].is_empty(), "{frames:?}");
            assert!(!after_error.contains(ERASE_LINE), "{stderr_text:?}");
        }
    }

    #[test]
    fn progress_handle_records_exact_end_to_end_counts_across_fixtures() {
        let cli = Cli::try_parse_from(fixture_report_args(&["--color", "never"]))
            .expect("fixture args parse");
        let progress = Progress::new();
        let mut stats = Stats::default();
        let output = execute(
            cli.command.as_report().expect("report"),
            &mut io::empty(),
            false,
            &mut stats,
            Some(&progress),
        )
        .expect("fixture report succeeds");
        assert!(output.text.starts_with("urollup report\n"));

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.phase, ProgressPhase::Summarizing);
        assert!(snapshot.dirs >= 1, "{snapshot:?}");
        assert!(snapshot.sources_discovered >= 1, "{snapshot:?}");
        let expected_sources: u64 =
            stats.agents.iter().map(|agent| u64::try_from(agent.sources).unwrap_or(0)).sum();
        let expected_requests: u64 =
            stats.agents.iter().map(|agent| u64::try_from(agent.requests).unwrap_or(0)).sum();
        assert_eq!(snapshot.decode, Some((expected_sources, expected_sources)));
        assert!(snapshot.bytes_read > 0, "{snapshot:?}");
        assert!(snapshot.records > 0, "{snapshot:?}");
        assert!(snapshot.sessions > 0, "{snapshot:?}");
        assert_eq!(snapshot.requests, expected_requests);
    }

    #[test]
    fn a_bare_invocation_is_a_usage_error_on_stderr() {
        let outcome = invoke(&[]);
        assert_eq!(outcome.exit, Exit::Usage);
        assert_eq!(outcome.stdout, "");
        assert!(outcome.stderr.contains("Usage: urollup"), "{}", outcome.stderr);
    }

    #[test]
    fn an_unknown_command_is_a_usage_error_on_stderr() {
        let outcome = invoke(&["weekly-ish"]);
        assert_eq!(outcome.exit, Exit::Usage);
        assert_eq!(outcome.stdout, "");
        assert!(outcome.stderr.starts_with("error:"), "{}", outcome.stderr);
    }

    #[test]
    fn report_accepts_milestone_selection_flags() {
        let cli = Cli::try_parse_from([
            "urollup",
            "report",
            "--current",
            "--session",
            "native-one",
            "--session",
            "thr-two",
            "--all",
            "--scope",
            "descendants",
            "--source",
            "logs",
            "--no-default-sources",
        ])
        .expect("selection flags parse");
        let Command::Report(ReportArgs { selection, group_by, top, view, full, last }) =
            cli.command
        else {
            panic!("expected report command");
        };
        assert!(group_by.is_empty());
        assert!(top.is_none());
        assert!(view.is_empty());
        assert!(!full);
        assert!(last.is_none());
        assert!(selection.current);
        assert_eq!(selection.sessions, ["native-one", "thr-two"]);
        assert!(selection.all);
        assert_eq!(selection.scope, Some(ScopeArg::Descendants));
        assert_eq!(selection.sources, [PathBuf::from("logs")]);
        assert!(selection.no_default_sources);
        assert_eq!(selection.output.format, OutputFormat::Table);
    }

    #[test]
    fn every_report_command_exposes_selection_help() {
        for command in ["report", "daily", "sessions"] {
            let outcome = invoke(&[command, "--help"]);
            assert_eq!(outcome.exit, Exit::Success, "{command}");
            for flag in [
                "--current",
                "--session",
                "--all",
                "--scope",
                "--source",
                "--no-default-sources",
                "--format",
                "--timezone",
                "--color",
                "--progress",
                "--no-progress",
            ] {
                assert!(outcome.stdout.contains(flag), "{command} help lacks {flag}");
            }
        }
    }

    #[test]
    fn daily_and_sessions_reject_group_by_as_a_usage_error() {
        // Joint calendar and dimension grouping is not implemented (uro-qvp1), so a
        // grouping flag on a rollup must fail rather than print ungrouped rows.
        for command in ["daily", "sessions"] {
            let outcome = invoke(&[
                command,
                "--all",
                "--no-default-sources",
                "--timezone",
                "UTC",
                "--group-by",
                "model",
            ]);
            assert_eq!(outcome.exit, Exit::Usage, "{command}: {}", outcome.stdout);
            assert_eq!(outcome.stdout, "", "{command}");
            assert!(
                outcome.stderr.starts_with("error: unexpected argument '--group-by' found"),
                "{command}: {}",
                outcome.stderr
            );
            for flag in ["--full", "--view"] {
                let extra = if flag == "--view" {
                    invoke(&[command, "--all", "--no-default-sources", flag, "summary"])
                } else {
                    invoke(&[command, "--all", "--no-default-sources", flag])
                };
                assert_eq!(extra.exit, Exit::Usage, "{command} {flag}: {}", extra.stdout);
            }
        }
        // `daily` rejects `--top`, while `sessions` accepts positive `--top` and rejects `--last`.
        let daily_top =
            invoke(&["daily", "--all", "--no-default-sources", "--timezone", "UTC", "--top", "5"]);
        assert_eq!(daily_top.exit, Exit::Usage);
        assert!(daily_top.stderr.starts_with("error: unexpected argument '--top' found"));

        let sessions_last = invoke(&[
            "sessions",
            "--all",
            "--no-default-sources",
            "--timezone",
            "UTC",
            "--last",
            "5",
        ]);
        assert_eq!(sessions_last.exit, Exit::Usage);
        assert!(sessions_last.stderr.starts_with("error: unexpected argument '--last' found"));

        let sessions_top = invoke(&[
            "sessions",
            "--all",
            "--no-default-sources",
            "--timezone",
            "UTC",
            "--top",
            "5",
        ]);
        assert_eq!(sessions_top.exit, Exit::Success);
        let sessions_zero_top =
            invoke(&["sessions", "--all", "--no-default-sources", "--top", "0"]);
        assert_eq!(sessions_zero_top.exit, Exit::Usage);
        // `report` accepts `--group-by agent` and positive `--top`, and rejects `--top 0`.
        let parsed =
            Cli::try_parse_from(["urollup", "report", "--group-by", "agent", "--top", "3"])
                .expect("agent group and positive top parse");
        let Command::Report(ReportArgs { group_by, top, .. }) = parsed.command else {
            panic!("expected report command");
        };
        assert_eq!(group_by, vec![super::GroupByArg::Agent]);
        assert_eq!(top, NonZeroUsize::new(3));

        let zero_top = invoke(&["report", "--all", "--no-default-sources", "--top", "0"]);
        assert_eq!(zero_top.exit, Exit::Usage);
    }

    #[test]
    fn help_describes_report_groups_as_separate_breakdowns_without_tools() {
        let root = invoke(&["--help"]);
        assert!(!root.stdout.contains("tools"), "{}", root.stdout);
        let report = invoke(&["report", "--help"]);
        assert_eq!(report.exit, Exit::Success);
        assert!(!report.stdout.contains("tools"), "{}", report.stdout);
        assert!(report.stdout.contains("--group-by"), "{}", report.stdout);
        assert!(report.stdout.contains("never combined"), "{}", report.stdout);
        for command in ["daily", "sessions"] {
            let help = invoke(&[command, "--help"]);
            assert_eq!(help.exit, Exit::Success, "{command}");
            assert!(!help.stdout.contains("--group-by"), "{command}: {}", help.stdout);
        }
    }

    #[test]
    fn explicit_sources_detect_fixture_roots_and_compressed_artifacts() {
        let fixtures =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
        let claude = classify_explicit_source(
            &fixtures.join("claude-project/nested-null-tool-input"),
            &unlimited(),
        )
        .expect("Claude fixture is detected");
        assert!(matches!(claude.as_slice(), [ExplicitDialect::Claude(_)]));

        let compressed = fixtures.join(
            "codex-rollout/zst-twin/sessions/2026/09/08/\
             rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl.zst",
        );
        let codex = classify_explicit_source(&compressed, &unlimited())
            .expect("Codex artifact is detected");
        assert!(matches!(codex.as_slice(), [ExplicitDialect::Codex(path)] if path == &compressed));
    }

    #[test]
    fn explicit_artifact_classification_bounds_plain_and_decoded_compressed_lines() {
        let root = tempfile::tempdir().unwrap();
        let line =
            format!("{}\n", serde_json::json!({"type": "assistant", "padding": "x".repeat(128)}));
        let plain = root.path().join("oversized.jsonl");
        fs::write(&plain, &line).unwrap();
        let compressed = root.path().join("oversized.jsonl.zst");
        fs::write(&compressed, zstd::stream::encode_all(line.as_bytes(), 1).unwrap()).unwrap();
        let gzipped = root.path().join("oversized.jsonl.gz");
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(line.as_bytes()).unwrap();
        fs::write(&gzipped, encoder.finish().unwrap()).unwrap();

        for path in [plain, compressed, gzipped] {
            // A record longer than the bound is not buffered, so it decides nothing.
            assert_eq!(classify_file(&path, 32), None, "{}", path.display());
            assert_eq!(classify_file(&path, 1024), Some(Agent::Claude), "{}", path.display());
        }
    }

    #[test]
    fn explicit_claude_root_ignores_transcripts_without_dialect_records() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join("aaaa.jsonl"),
            "{\"type\":\"unknown-title\",\"sessionId\":\"aaaa\"}\n",
        )
        .unwrap();
        fs::write(
            project.join("bbbb.jsonl"),
            "{\"type\":\"custom-title\",\"sessionId\":\"bbbb\"}\n",
        )
        .unwrap();
        fs::write(project.join("cccc.jsonl"), "{\"type\":\"user\",\"sessionId\":\"cccc\"}\n")
            .unwrap();

        let classified = classify_explicit_source(&project, &unlimited()).unwrap();
        assert!(
            matches!(classified.as_slice(), [ExplicitDialect::Claude(path)] if path == &project)
        );
        assert_eq!(classify_file(&project.join("aaaa.jsonl"), 1024), None);
        assert_eq!(classify_file(&project.join("bbbb.jsonl"), 1024), Some(Agent::Claude));
    }

    #[test]
    fn exact_claude_selection_prunes_unrelated_sessions_before_ingestion() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("projects/project");
        let subagents = project.join("selected-session/subagents");
        fs::create_dir_all(&subagents).unwrap();
        fs::write(
            project.join("selected-session.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"uuid-main","sessionId":"selected-session","requestId":"request-main","cwd":"/workspace/project","timestamp":"2026-09-16T12:00:00Z","message":{"id":"message-main","model":"claude-test","usage":{"input_tokens":2,"output_tokens":3},"content":[]}}"#,
                "\n"
            ),
        )
        .unwrap();
        fs::write(
            subagents.join("agent-child.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"uuid-child","sessionId":"selected-session","requestId":"request-child","cwd":"/workspace/project","timestamp":"2026-09-16T12:01:00Z","message":{"id":"message-child","model":"claude-test","usage":{"input_tokens":5,"output_tokens":7},"content":[]}}"#,
                "\n"
            ),
        )
        .unwrap();
        // A third request in an unrelated session would appear if selection read it.
        fs::write(
            project.join("unrelated-session.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"uuid-other","sessionId":"unrelated-session","requestId":"request-other","cwd":"/workspace/project","timestamp":"2026-09-16T12:02:00Z","message":{"id":"message-other","model":"claude-test","usage":{"input_tokens":11,"output_tokens":13},"content":[]}}"#,
                "\n"
            ),
        )
        .unwrap();

        let original = roots::discover(&[root.path().join("projects")]);
        assert_eq!(original.sources.len(), 3);
        let mut analytical_claude = original.clone();
        let mut analytical_codex = roots::Discovery::default();
        let analytical_query = SelectionQuery {
            sessions: vec![OsString::from(
                derive_agent_thread_id(Agent::Claude, "selected-session").unwrap().to_string(),
            )],
            scope: Some(Scope::Descendants),
            ..SelectionQuery::default()
        };
        let mut analytical_ag = roots::Discovery::default();
        assert!(
            narrow_discoveries(
                &mut analytical_claude,
                &mut analytical_codex,
                &mut analytical_ag,
                &[],
                &analytical_query,
                &unlimited()
            )
            .unwrap()
        );
        assert_eq!(analytical_claude.sources.len(), 2);

        let mut claude = original;
        let mut codex = roots::Discovery::default();
        let mut ag = roots::Discovery::default();
        let query = SelectionQuery {
            current: Some(CurrentSession {
                agent: Agent::Claude,
                selector: OsString::from("selected-session"),
            }),
            scope: Some(Scope::Descendants),
            ..SelectionQuery::default()
        };

        assert!(
            narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                .unwrap()
        );
        assert_eq!(claude.sources.len(), 2);

        let ingested = claude_project::ingest_discovery(claude, false).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &ingested).unwrap();
        let selected = index.select(&query).unwrap();
        assert_eq!(selected.len(), 2, "the main session brings its child into scope");
        assert_eq!(ingested.ledger.requests.len(), 2);
    }

    /// The `claude-project/resumed-subagent-copy` case: `ORIGINAL` has a subagent, and
    /// `RESUMED` resumes it, holds a byte-identical copy of that subagent's transcript
    /// (`COPY`) and has a subagent of its own (`NEW`).
    mod subagent_copy {
        use std::ffi::OsString;
        use std::fs;
        use std::path::{Path, PathBuf};

        use urollup_core::accounting::totals::selection_totals;
        use urollup_core::adapters::claude_project;
        use urollup_core::ledger::identity::AnalyticalId;
        use urollup_core::selection::{Scope, SelectionQuery, SessionIndex};
        use urollup_core::sources::roots;

        use super::super::{Agent, derive_agent_thread_id, narrow_discoveries};
        use super::unlimited;

        pub(super) const ORIGINAL: &str = "00000000-0000-4000-8000-001800000001";
        pub(super) const RESUMED: &str = "00000000-0000-4000-8000-001800000002";
        pub(super) const PROJECT: &str = "projects/-Users-example-project";
        pub(super) const COPY: &str =
            "00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180001.jsonl";
        pub(super) const NEW: &str =
            "00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180002.jsonl";

        pub(super) fn copy_dir(from: &Path, to: &Path) {
            fs::create_dir_all(to).unwrap();
            for entry in fs::read_dir(from).unwrap() {
                let path = entry.unwrap().path();
                let target = to.join(path.file_name().unwrap());
                if path.is_dir() {
                    copy_dir(&path, &target);
                } else {
                    fs::copy(&path, &target).unwrap();
                }
            }
        }

        pub(super) fn fixture() -> PathBuf {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../urollup-core/tests/fixtures/claude-project/resumed-subagent-copy")
        }

        /// A writable copy of the case.
        pub(super) fn case() -> tempfile::TempDir {
            let root = tempfile::tempdir().unwrap();
            copy_dir(&fixture(), root.path());
            root
        }

        pub(super) fn thread(native: &str) -> AnalyticalId {
            derive_agent_thread_id(Agent::Claude, native).unwrap()
        }

        /// The original session and its copied subagent.
        pub(super) fn original_subtree() -> std::collections::BTreeSet<AnalyticalId> {
            [thread(ORIGINAL), thread(&format!("{ORIGINAL}/a0000000000180001"))].into()
        }

        /// Narrows discovery of `roots` to `selector` and requires that it keeps the files
        /// `kept`, given relative to `base`, and that the selected threads and their totals
        /// equal whole history's. Returns the selected threads.
        pub(super) fn narrowed_selection(
            base: &Path,
            roots: &[PathBuf],
            selector: &str,
            kept: &[String],
        ) -> std::collections::BTreeSet<AnalyticalId> {
            let discovery = roots::discover(roots);
            let whole = claude_project::ingest_discovery(discovery.clone(), false).unwrap();
            let mut whole_index = SessionIndex::default();
            whole_index.add(Agent::Claude, &whole).unwrap();

            let query = SelectionQuery {
                sessions: vec![OsString::from(selector)],
                scope: Some(Scope::Descendants),
                ..SelectionQuery::default()
            };
            let mut claude = discovery;
            let mut codex = roots::Discovery::default();
            let mut ag = roots::Discovery::default();
            assert!(
                narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                    .unwrap(),
                "{selector} narrows discovery"
            );
            let mut files: Vec<_> = claude
                .sources
                .iter()
                .map(|source| {
                    source.root.join(&source.locator).strip_prefix(base).unwrap().to_owned()
                })
                .collect();
            files.sort();
            let mut kept: Vec<_> = kept.iter().map(PathBuf::from).collect();
            kept.sort();
            assert_eq!(files, kept, "{selector}");

            let narrowed = claude_project::ingest_discovery(claude, false).unwrap();
            let mut index = SessionIndex::default();
            index.add(Agent::Claude, &narrowed).unwrap();
            let selected = index.select(&query).unwrap();
            assert_eq!(selected, whole_index.select(&query).unwrap(), "{selector}");
            assert_eq!(
                selection_totals(&narrowed.ledger, &selected).unwrap(),
                selection_totals(&whole.ledger, &selected).unwrap(),
                "{selector}: exact selection agrees with whole history"
            );
            selected
        }
    }

    #[test]
    fn exact_selection_keeps_a_copied_subagent_with_the_session_its_lines_name() {
        use subagent_copy::{COPY, NEW, ORIGINAL, PROJECT, RESUMED};

        let root = subagent_copy::case();
        // Cleanup took the original subagent transcript but left its session's transcript,
        // so only the resumed session's directory still holds the subagent.
        fs::remove_dir_all(root.path().join(PROJECT).join(ORIGINAL)).unwrap();
        let roots = [root.path().join("projects")];
        let in_project = |path: &str| format!("{PROJECT}/{path}");

        // `COPY` links `ORIGINAL` and `RESUMED` into one session-ID connected component
        // (`uro-4v0g`), so selecting either session retains the full support family.
        let family = [
            in_project(&format!("{ORIGINAL}.jsonl")),
            in_project(&format!("{RESUMED}.jsonl")),
            in_project(COPY),
            in_project(NEW),
        ];
        let selected = subagent_copy::narrowed_selection(root.path(), &roots, ORIGINAL, &family);
        assert_eq!(selected, subagent_copy::original_subtree());
        subagent_copy::narrowed_selection(root.path(), &roots, RESUMED, &family);
    }

    #[test]
    fn exact_selection_reads_a_copied_subagent_after_its_session_is_deleted() {
        use subagent_copy::{COPY, NEW, ORIGINAL, PROJECT, RESUMED};

        let root = subagent_copy::case();
        // Cleanup deleted the whole original session, which the newer resumed session and
        // its copy of the subagent outlive.
        let project = root.path().join(PROJECT);
        fs::remove_file(project.join(format!("{ORIGINAL}.jsonl"))).unwrap();
        fs::remove_dir_all(project.join(ORIGINAL)).unwrap();
        let roots = [root.path().join("projects")];
        let kept = [
            format!("{PROJECT}/{RESUMED}.jsonl"),
            format!("{PROJECT}/{COPY}"),
            format!("{PROJECT}/{NEW}"),
        ];

        // The native and analytical IDs of the deleted session select the same subtree.
        let analytical = subagent_copy::thread(ORIGINAL).to_string();
        for selector in [ORIGINAL, analytical.as_str()] {
            let selected = subagent_copy::narrowed_selection(root.path(), &roots, selector, &kept);
            assert_eq!(selected, subagent_copy::original_subtree(), "{selector}");
        }
    }

    #[test]
    fn exact_selection_reads_a_copied_subagent_whose_session_lies_elsewhere() {
        use subagent_copy::{COPY, NEW, ORIGINAL, PROJECT, RESUMED};

        // The resumed session lies in another project directory, and cleanup took the
        // original subagent transcript.
        let root = subagent_copy::case();
        let other = "projects/-Users-example-other";
        fs::create_dir_all(root.path().join(other)).unwrap();
        for name in [format!("{RESUMED}.jsonl"), RESUMED.to_owned()] {
            fs::rename(root.path().join(PROJECT).join(&name), root.path().join(other).join(&name))
                .unwrap();
        }
        fs::remove_dir_all(root.path().join(PROJECT).join(ORIGINAL)).unwrap();
        let kept_other = [
            format!("{PROJECT}/{ORIGINAL}.jsonl"),
            format!("{other}/{RESUMED}.jsonl"),
            format!("{other}/{COPY}"),
            format!("{other}/{NEW}"),
        ];
        let orig_path = root.path().join(PROJECT).join(format!("{ORIGINAL}.jsonl"));
        let orig_thr = subagent_copy::thread(ORIGINAL).to_string();
        let sub_native = format!("{ORIGINAL}/a0000000000180001");
        let sub_thr = subagent_copy::thread(&sub_native).to_string();
        for selector in [ORIGINAL, orig_path.to_str().unwrap(), orig_thr.as_str()] {
            let selected = subagent_copy::narrowed_selection(
                root.path(),
                &[root.path().join("projects")],
                selector,
                &kept_other,
            );
            assert_eq!(selected, subagent_copy::original_subtree(), "{selector}");
        }
        for selector in ["a0000000000180001", sub_native.as_str(), sub_thr.as_str()] {
            let selected = subagent_copy::narrowed_selection(
                root.path(),
                &[root.path().join("projects")],
                selector,
                &kept_other,
            );
            assert_eq!(
                selected,
                std::collections::BTreeSet::from([subagent_copy::thread(&sub_native)]),
                "{selector}"
            );
        }

        // The two sessions lie under different roots, as the two default roots allow: the
        // first holds only the original session's transcript, the second only the resumed
        // session.
        let base = tempfile::tempdir().unwrap();
        let (first, second) = (base.path().join("first"), base.path().join("second"));
        subagent_copy::copy_dir(&subagent_copy::fixture(), &first);
        subagent_copy::copy_dir(&subagent_copy::fixture(), &second);
        fs::remove_dir_all(first.join(PROJECT).join(ORIGINAL)).unwrap();
        fs::remove_file(first.join(PROJECT).join(format!("{RESUMED}.jsonl"))).unwrap();
        fs::remove_dir_all(first.join(PROJECT).join(RESUMED)).unwrap();
        fs::remove_file(second.join(PROJECT).join(format!("{ORIGINAL}.jsonl"))).unwrap();
        fs::remove_dir_all(second.join(PROJECT).join(ORIGINAL)).unwrap();
        let kept_roots = [
            format!("first/{PROJECT}/{ORIGINAL}.jsonl"),
            format!("second/{PROJECT}/{RESUMED}.jsonl"),
            format!("second/{PROJECT}/{COPY}"),
            format!("second/{PROJECT}/{NEW}"),
        ];
        let first_orig_path = first.join(PROJECT).join(format!("{ORIGINAL}.jsonl"));
        for selector in [ORIGINAL, first_orig_path.to_str().unwrap(), orig_thr.as_str()] {
            let selected = subagent_copy::narrowed_selection(
                base.path(),
                &[first.join("projects"), second.join("projects")],
                selector,
                &kept_roots,
            );
            assert_eq!(selected, subagent_copy::original_subtree(), "{selector}");
        }
        for selector in ["a0000000000180001", sub_native.as_str(), sub_thr.as_str()] {
            let selected = subagent_copy::narrowed_selection(
                base.path(),
                &[first.join("projects"), second.join("projects")],
                selector,
                &kept_roots,
            );
            assert_eq!(
                selected,
                std::collections::BTreeSet::from([subagent_copy::thread(&sub_native)]),
                "{selector}"
            );
        }
    }

    #[test]
    fn codex_native_and_path_selection_keep_the_whole_session_family() {
        let fixtures =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
        let root = fixtures.join("codex-rollout/paginated-subagent");
        let codex_roots = codex_rollout::rollout_roots(&[root]);
        let original = roots::discover(&codex_roots);
        assert_eq!(original.sources.len(), 2);
        let parent = OsString::from("019f0000-0000-7000-8000-000700000001");

        for selector in [
            parent.clone(),
            OsString::from(
                derive_agent_thread_id(Agent::Codex, parent.to_str().unwrap()).unwrap().to_string(),
            ),
            original.sources[0]
                .files
                .primary()
                .expect("fixture has a primary representation")
                .0
                .as_os_str()
                .to_owned(),
        ] {
            let mut claude = roots::Discovery::default();
            let mut codex = original.clone();
            let query = SelectionQuery {
                sessions: vec![selector],
                scope: Some(Scope::Descendants),
                ..SelectionQuery::default()
            };
            let mut ag = roots::Discovery::default();
            assert!(
                narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                    .unwrap()
            );
            assert_eq!(codex.sources.len(), 2);
            let ingested = codex_rollout::ingest_discovery(codex, true).unwrap();
            let mut index = SessionIndex::default();
            index.add(Agent::Codex, &ingested).unwrap();
            assert_eq!(index.select(&query).unwrap().len(), 2);
        }
    }

    #[test]
    fn codex_catalog_reads_compressed_session_headers() {
        let fixtures =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
        let compressed = fixtures.join(
            "codex-rollout/zst-twin/sessions/2026/09/08/\
             rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl.zst",
        );
        let mut claude = roots::Discovery::default();
        let mut codex = roots::discover(std::slice::from_ref(&compressed));
        let query = SelectionQuery {
            sessions: vec![OsString::from("019f0000-0000-7000-8000-001000000001")],
            ..SelectionQuery::default()
        };

        let mut ag = roots::Discovery::default();
        assert!(
            narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                .unwrap()
        );
        assert_eq!(codex.sources.len(), 1);
        codex_rollout::ingest_discovery(codex, true).unwrap();
    }

    #[test]
    fn codex_catalog_connects_parent_and_fork_edges_without_session_id() {
        let root = tempfile::tempdir().unwrap();
        let sessions = root.path().join("sessions/2026/09/16");
        fs::create_dir_all(&sessions).unwrap();
        let parent = "019f0000-0000-7000-8000-002000000001";
        let child = "019f0000-0000-7000-8000-002000000002";
        let fork = "019f0000-0000-7000-8000-002000000003";
        let write_meta = |name: &str, payload: serde_json::Value| {
            fs::write(
                sessions.join(name),
                format!(
                    "{}\n",
                    serde_json::json!({
                        "timestamp": "2026-09-16T12:00:00Z",
                        "type": "session_meta",
                        "payload": payload,
                    })
                ),
            )
            .unwrap();
        };
        write_meta(
            &format!("rollout-2026-09-16T12-00-00-{parent}.jsonl"),
            serde_json::json!({"id": parent, "cwd": "/workspace/project"}),
        );
        write_meta(
            &format!("rollout-2026-09-16T12-01-00-{child}.jsonl"),
            serde_json::json!({
                "id": child,
                "parent_thread_id": parent,
                "cwd": "/workspace/project",
            }),
        );
        write_meta(
            &format!("rollout-2026-09-16T12-02-00-{fork}.jsonl"),
            serde_json::json!({
                "id": fork,
                "forked_from_id": child,
                "cwd": "/workspace/project",
            }),
        );

        let mut claude = roots::Discovery::default();
        let codex_roots = codex_rollout::rollout_roots(&[root.path().to_owned()]);
        let mut codex = roots::discover(&codex_roots);
        let query = SelectionQuery {
            sessions: vec![OsString::from(parent)],
            scope: Some(Scope::Descendants),
            ..SelectionQuery::default()
        };

        let mut ag = roots::Discovery::default();
        assert!(
            narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                .unwrap()
        );
        assert_eq!(codex.sources.len(), 3, "spawn and fork links form one support family");
        let ingested = codex_rollout::ingest_discovery(codex, true).unwrap();
        let mut index = SessionIndex::default();
        index.add(Agent::Codex, &ingested).unwrap();
        assert_eq!(
            index.select(&query).unwrap().len(),
            2,
            "fork support is ingested but fork is not a descendant"
        );
    }

    /// `contents` as a zstd frame that declares a 16 MiB window, past a worker slot's 8 MiB,
    /// so it decodes under the large-record permit.
    fn wide_window(contents: &[u8]) -> Vec<u8> {
        assert!(contents.len() > 1024, "a frame larger than its window is multi-segment");
        let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 3).unwrap();
        encoder.window_log(10).unwrap();
        encoder.include_contentsize(true).unwrap();
        encoder.set_pledged_src_size(Some(contents.len() as u64)).unwrap();
        encoder.write_all(contents).unwrap();
        let mut frame = encoder.finish().unwrap();
        // The window descriptor follows the magic number and the frame header descriptor.
        frame[5] = 14 << 3;
        frame
    }

    #[test]
    fn wide_window_sources_peek_as_their_plain_twins() {
        let root = tempfile::tempdir().unwrap();
        let header = serde_json::json!({"type": "session_meta", "payload": {
            "id": "t", "session_id": "s", "parent_thread_id": "p", "forked_from_id": "f",
            "source": {"subagent": {"thread_spawn": {"parent_thread_id": "q"}}}}});
        let mut codex = format!("{header}\n");
        let mut claude = String::new();
        for i in 0..5_000 {
            codex.push_str(
                &serde_json::json!({"type": "response_item", "payload": {"i": i}}).to_string(),
            );
            codex.push('\n');
            let session = if i == 0 { serde_json::Value::Null } else { "named".into() };
            let record =
                serde_json::json!({"type": "user", "uuid": format!("u{i}"), "sessionId": session});
            claude.push_str(&record.to_string());
            claude.push('\n');
        }
        let source = |name: &str, representation: Representation| {
            let path = root.path().join(format!("{name}{}", representation.suffix()));
            let mut files = LogicalSource::default();
            files.insert(path, representation);
            roots::DiscoveredSource {
                root: root.path().to_owned(),
                locator: name.to_owned(),
                files,
                primary_meta: None,
                canonical_primary: None,
            }
        };
        let admission = unlimited();
        for (name, text) in [("codex", codex), ("claude", claude)] {
            let plain = source(name, Representation::Plain);
            let wide = source(name, Representation::Zstd);
            fs::write(plain.files.primary().unwrap().0, &text).unwrap();
            fs::write(wide.files.primary().unwrap().0, wide_window(text.as_bytes())).unwrap();
            let (plain_path, wide_path) =
                (plain.files.primary().unwrap().0, wide.files.primary().unwrap().0);
            let codex_window = super::MAX_CATALOG_HEADER_BYTES.saturating_add(1);
            assert_eq!(
                super::read_codex_project_header(&wide, "t", &admission, codex_window),
                super::read_codex_project_header(&plain, "t", &admission, codex_window),
                "{name}"
            );
            assert_eq!(
                super::read_claude_named_session(&wide, &admission),
                super::read_claude_named_session(&plain, &admission),
                "{name}"
            );
            assert_eq!(classify_file(wide_path, 1024), classify_file(plain_path, 1024), "{name}");
        }
        let codex = source("codex", Representation::Zstd);
        assert_eq!(
            super::read_codex_project_header(
                &codex,
                "t",
                &admission,
                super::MAX_CATALOG_HEADER_BYTES.saturating_add(1),
            ),
            (
                ["f", "p", "q", "s"].map(str::to_owned).into_iter().collect(),
                super::PeekedProject::Missing
            )
        );
        assert_eq!(
            super::read_claude_named_session(&source("claude", Representation::Zstd), &admission),
            super::NamedSession::Named("named".to_owned())
        );
        assert_eq!(classify_file(codex.files.primary().unwrap().0, 1024), Some(Agent::Codex));
    }

    #[test]
    fn codex_catalog_keeps_rollouts_whose_discovered_header_cannot_be_read() {
        let root = tempfile::tempdir().unwrap();
        let sessions = root.path().join("sessions/2026/09/16");
        fs::create_dir_all(&sessions).unwrap();
        let thread = |n: u32| format!("019f0000-0000-7000-8000-0030000000{n:02}");
        let rollout =
            |n: u32| sessions.join(format!("rollout-2026-09-16T12-00-00-{}.jsonl", thread(n)));
        let header = |n: u32, parent: Option<u32>| {
            let mut payload = serde_json::json!({"id": thread(n), "cwd": "/workspace/project"});
            if let Some(parent) = parent {
                payload["parent_thread_id"] = serde_json::json!(thread(parent));
            }
            format!(
                "{}\n",
                serde_json::json!({
                    "timestamp": "2026-09-16T12:00:00Z",
                    "type": "session_meta",
                    "payload": payload,
                })
            )
        };
        // 1 has children 2 and 6, and 2 has child 3; 4 is unrelated.
        for (n, parent) in [(1, None), (2, Some(1)), (3, Some(2)), (4, None), (6, Some(1))] {
            fs::write(rollout(n), header(n, parent)).unwrap();
        }
        // An interrupted compressor left nothing readable.
        fs::write(rollout(5).with_extension("jsonl.gz"), b"").unwrap();

        let codex_roots = codex_rollout::rollout_roots(&[root.path().to_owned()]);
        let discovered = roots::discover(&codex_roots);
        assert_eq!(discovered.sources.len(), 6);
        // After discovery `zstd --rm` compresses 2, whose header alone links 1 to 3, and 6
        // expires.
        fs::write(
            rollout(2).with_extension("jsonl.zst"),
            zstd::stream::encode_all(header(2, Some(1)).as_bytes(), 1).unwrap(),
        )
        .unwrap();
        fs::remove_file(rollout(2)).unwrap();
        fs::remove_file(rollout(6)).unwrap();

        let mut claude = roots::Discovery::default();
        let mut codex = discovered;
        let query = SelectionQuery {
            sessions: vec![OsString::from(thread(1))],
            scope: Some(Scope::Descendants),
            ..SelectionQuery::default()
        };
        let mut ag = roots::Discovery::default();
        assert!(
            narrow_discoveries(&mut claude, &mut codex, &mut ag, &[], &query, &unlimited())
                .unwrap()
        );
        let kept: Vec<String> =
            codex.sources.iter().map(|source| codex_thread_from_locator(&source.locator)).collect();
        assert_eq!(
            kept,
            [thread(1), thread(2), thread(3), thread(5), thread(6)],
            "the compressed child's header is read from its new file, and rollouts with no \
             readable header are left for ingest to read or report"
        );
    }

    #[test]
    fn jobs_default_when_unset_and_accept_whole_numbers_in_range() {
        let default = urollup_core::sources::parallel::default_workers();
        assert_eq!(decoding_workers(None).unwrap(), default);
        assert_eq!(decoding_workers(Some(OsStr::new(""))).unwrap(), default);
        for (value, expected) in [("1", 1), ("8", 8), ("012", 12), ("256", MAX_JOBS)] {
            assert_eq!(decoding_workers(Some(OsStr::new(value))).unwrap().get(), expected);
        }
    }

    #[test]
    fn jobs_outside_the_range_or_not_whole_numbers_are_usage_errors() {
        for value in ["0", "257", "-1", "+4", " 4", "4 ", "1.5", "four", "99999999999999999999999"]
        {
            let failure = decoding_workers(Some(OsStr::new(value))).unwrap_err();
            assert_eq!(failure.exit, Exit::Usage, "{value:?}");
            assert!(
                failure.message.starts_with("UROLLUP_JOBS must be a whole number"),
                "{value:?}"
            );
            assert!(failure.message.contains(&format!("{value:?}")), "{}", failure.message);
        }
    }

    #[test]
    fn stats_are_off_unless_the_variable_is_one() {
        assert!(!stats_requested(None).unwrap());
        assert!(!stats_requested(Some(OsStr::new(""))).unwrap());
        assert!(!stats_requested(Some(OsStr::new("0"))).unwrap());
        assert!(stats_requested(Some(OsStr::new("1"))).unwrap());
    }

    #[test]
    fn other_stats_values_are_usage_errors() {
        for value in ["2", "01", " 1", "1 ", "true", "yes"] {
            let failure = stats_requested(Some(OsStr::new(value))).unwrap_err();
            assert_eq!(failure.exit, Exit::Usage, "{value:?}");
            assert!(failure.message.starts_with("UROLLUP_STATS must be 1"), "{value:?}");
            assert!(failure.message.contains(&format!("{value:?}")), "{}", failure.message);
        }
    }

    #[test]
    fn stats_render_phases_workers_and_counts_as_key_value_lines() {
        let stats = Stats {
            workers: NonZeroUsize::new(8),
            phases: vec![
                ("discovery", Duration::from_millis(41)),
                ("claude_ingest", Duration::from_micros(11_203_400)),
            ],
            agents: vec![AgentStats {
                agent: "claude",
                sources: 2920,
                observations: 350_112,
                requests: 176_634,
                limit_observations: 3,
                diagnostics: 7,
            }],
            ..Stats::default()
        };
        assert_eq!(
            stats.render(Duration::from_millis(11_250)),
            concat!(
                "stats: workers=8\n",
                "stats: phase=discovery seconds=0.041\n",
                "stats: phase=claude_ingest seconds=11.203\n",
                "stats: agent=claude sources=2920 observations=350112 requests=176634 ",
                "limit_observations=3 diagnostics=7\n",
                "stats: total seconds=11.250\n",
            )
        );
        assert_eq!(Stats::default().render(Duration::ZERO), "stats: total seconds=0.000\n");
    }

    #[test]
    fn a_command_records_every_phase_and_both_agents() {
        let cli = Cli::try_parse_from(fixture_report_args(&["--format", "json"])).unwrap();
        let mut stats = Stats::default();
        execute(cli.command.as_report().unwrap(), &mut io::empty(), false, &mut stats, None)
            .unwrap();

        assert!(stats.workers.is_some());
        let phases: Vec<_> = stats.phases.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            phases,
            [
                "discovery",
                "codex_ingest",
                "claude_ingest",
                "antigravity_ingest",
                "session_index",
                "query_render",
            ]
        );
        let [codex, claude, antigravity] = stats.agents.as_slice() else {
            panic!("expected one row per agent: {:?}", stats.agents);
        };
        assert_eq!(
            (claude.agent, codex.agent, antigravity.agent),
            ("claude", "codex", "antigravity")
        );
        assert!(claude.sources > 0 && claude.requests > 0, "{claude:?}");
        assert!(claude.observations >= u64::try_from(claude.requests).unwrap(), "{claude:?}");
        assert_eq!(codex.sources, 0);
        assert_eq!(codex.observations, 0);
        assert_eq!(antigravity.sources, 0);
        assert_eq!(antigravity.observations, 0);
    }

    #[test]
    fn explicit_capacity_does_not_probe_physical_memory() {
        for (ram, rows, env) in [
            (None, Some(10), None),
            (Some("1G"), None, None),
            (Some("1G"), Some(10), None),
            (None, None, Some(OsStr::new("512M"))),
            (Some("1G"), None, Some(OsStr::new("25%"))),
        ] {
            let capacity = ingest_capacity(ram, rows, env, || {
                panic!("explicit capacity must not invoke a potentially slow RAM probe")
            });
            assert!(capacity.is_ok());
        }
    }

    #[test]
    fn ingest_capacity_defaults_to_25_percent_or_2_gib_fallback() {
        let fallback = ingest_capacity(None, None, None, || None).unwrap();
        assert_eq!(fallback.label(), "2 GiB");
        let ram = ingest_capacity(None, None, None, || Some(32 << 30)).unwrap();
        assert_eq!(ram.label(), "25% of RAM (8 GiB)");
    }

    #[test]
    fn ingest_capacity_parses_sizes_percents_and_prefers_the_stricter_control() {
        let eight = ingest_capacity(Some("8G"), None, None, || Some(32 << 30)).unwrap();
        assert_eq!(eight.label(), "8 GiB");
        let rows = ingest_capacity(Some("8G"), Some(10), None, || Some(32 << 30)).unwrap();
        assert_eq!(rows.label(), "10 rows");
        let override_rows = ingest_capacity(None, Some(10), None, || Some(32 << 30)).unwrap();
        assert_eq!(override_rows.label(), "10 rows");
        let flag_beats_env =
            ingest_capacity(Some("1G"), None, Some(OsStr::new("8G")), || None).unwrap();
        assert_eq!(flag_beats_env.label(), "1 GiB");
        let env = ingest_capacity(None, None, Some(OsStr::new("512M")), || None).unwrap();
        assert_eq!(env.label(), "512 MiB");
        let unknown_percent = ingest_capacity(Some("25%"), None, None, || None).unwrap_err();
        assert_eq!(unknown_percent.exit, Exit::Usage);
        assert!(unknown_percent.message.contains("physical RAM is unknown"), "{unknown_percent:?}");
    }

    #[test]
    fn a_tiny_max_rows_ceiling_fails_a_fixture_with_the_capacity_diagnostic() {
        let cli =
            Cli::try_parse_from(fixture_report_args(&["--max-rows", "1", "--format", "json"]))
                .unwrap();
        let error = execute(
            cli.command.as_report().unwrap(),
            &mut io::empty(),
            false,
            &mut Stats::default(),
            None,
        )
        .unwrap_err();
        assert_eq!(error.exit, Exit::Runtime);
        assert!(
            error.message.contains("exceed the reconciliation capacity of 1 compact rows (1 rows)"),
            "{}",
            error.message
        );
        assert!(
            error.message.contains("pass narrower --source roots with --no-default-sources"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_capacity_failure_exits_one_and_suggests_narrower_sources() {
        let error = AdapterError::Reconcile(ReconcileError::CapacityExceeded {
            observations: 9_000_001,
            maximum: 9_000_000,
            limit: "8 GiB".into(),
        });
        let failure = Failure::adapter(&error);
        assert_eq!(failure.exit, Exit::Runtime);
        assert_eq!(
            failure.message,
            "9000001 request observations exceed the reconciliation capacity of 9000000 compact \
             rows (8 GiB); raise --max-ram / --max-rows or pass narrower --source roots with --no-default-sources"
        );
    }

    #[test]
    fn a_closed_stdout_after_complete_output_is_success() {
        let mut stderr = Vec::new();
        let mut stdout = FailingWriter(io::ErrorKind::BrokenPipe);
        let exit = run(["urollup", "--version"], &mut stdout, &mut stderr);
        assert_eq!(exit, Exit::Success);
        assert!(stderr.is_empty());
    }

    #[test]
    fn any_other_stdout_write_failure_is_a_runtime_failure() {
        let mut stderr = Vec::new();
        let mut stdout = FailingWriter(io::ErrorKind::Other);
        let exit = run(["urollup", "--version"], &mut stdout, &mut stderr);
        assert_eq!(exit, Exit::Runtime);
        let diagnostic = String::from_utf8(stderr).expect("stderr is UTF-8");
        assert!(diagnostic.starts_with("error: failed to write output"), "{diagnostic}");
    }

    #[test]
    fn explicit_antigravity_brain_and_conversation_dirs_ignore_scratch_jsonl() {
        let root = tempfile::tempdir().expect("tempdir");
        let conv = root.path().join("brain/conv-direct-test");
        let logs = conv.join(".system_generated/logs");
        let scratch = conv.join("scratch");
        fs::create_dir_all(&logs).expect("logs dir");
        fs::create_dir_all(&scratch).expect("scratch dir");
        fs::write(
            logs.join("transcript.jsonl"),
            concat!(
                r#"{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-12-01T10:00:00Z","#,
                r#""model":"gemini-2.5-pro","input_tokens":100,"cache_read_tokens":20,"output_tokens":30}"#,
                "\n"
            ),
        )
        .expect("write transcript");
        // A stray Claude-shaped JSONL inside scratch/ must not confuse dialect detection.
        fs::write(
            scratch.join("notes.jsonl"),
            r#"{"type":"assistant","sessionId":"stray","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":1}}}"#,
        )
        .expect("write stray scratch");

        for explicit in [root.path().join("brain"), conv.clone()] {
            let cli = Cli::try_parse_from([
                "urollup",
                "report",
                "--no-default-sources",
                "--source",
                explicit.to_str().expect("utf8 path"),
                "--format",
                "json",
            ])
            .expect("parse args");
            let output = execute(
                cli.command.as_report().unwrap(),
                &mut io::empty(),
                false,
                &mut Stats::default(),
                None,
            )
            .expect("direct brain/ or conversation dir ingests cleanly");
            let json: serde_json::Value = serde_json::from_str(&output.text).expect("valid json");
            assert_eq!(json["totals"]["requests"]["owned"], 1, "for {explicit:?}: {}", output.text);
            assert_eq!(json["totals"]["tokens"]["total"], 150, "for {explicit:?}: {}", output.text);
        }
    }

    #[test]
    fn a_closed_stderr_does_not_change_the_exit_class() {
        let mut stdout = Vec::new();
        let mut stderr = FailingWriter(io::ErrorKind::BrokenPipe);
        assert_eq!(run(["urollup", "not-a-command"], &mut stdout, &mut stderr), Exit::Usage);
        assert_eq!(run(["urollup"], &mut stdout, &mut stderr), Exit::Usage);
    }

    #[test]
    fn narrow_discoveries_indexes_many_selectors_in_linear_time() {
        use std::collections::BTreeSet;

        use urollup_core::adapters::antigravity;
        use urollup_core::sources::roots::Discovery;

        let root = tempfile::tempdir().expect("tempdir");
        let logs_dir = root.path().join("brain");
        let mut selectors = Vec::new();
        let mut expected_locators = BTreeSet::new();
        for i in 0..1_500_u32 {
            let conv = format!("11111111-1111-4111-8111-{i:012x}");
            let dir = logs_dir.join(&conv).join(".system_generated/logs");
            fs::create_dir_all(&dir).expect("logs dir");
            let file = dir.join("transcript.jsonl");
            fs::write(&file, "\n").expect("write transcript");
            if i % 3 == 0 {
                let selector = match i % 9 {
                    0 => OsString::from(
                        derive_agent_thread_id(Agent::Antigravity, &conv)
                            .expect("analytical id")
                            .to_string(),
                    ),
                    3 => OsString::from(conv.clone()),
                    _ => file.into_os_string(),
                };
                selectors.push(selector);
                expected_locators.insert(format!("{conv}/.system_generated/logs/transcript.jsonl"));
            }
        }

        let mut claude = Discovery::default();
        let mut codex = Discovery::default();
        let mut ag = antigravity::discover_roots(&[root.path().to_path_buf()]);
        assert_eq!(ag.sources.len(), 1_500);

        let query = SelectionQuery { sessions: selectors, ..SelectionQuery::default() };
        let narrowed = narrow_discoveries(
            &mut claude,
            &mut codex,
            &mut ag,
            &[root.path().to_path_buf()],
            &query,
            &unlimited(),
        )
        .expect("narrow succeeds");
        assert!(narrowed);
        let kept: BTreeSet<String> = ag.sources.iter().map(|s| s.locator.clone()).collect();
        assert_eq!(kept, expected_locators);
    }

    #[test]
    fn narrow_discoveries_handles_canonical_paths_cross_agent_current_and_thr_fallback() {
        use std::collections::BTreeSet;

        use urollup_core::adapters::antigravity;
        use urollup_core::selection::CurrentSession;
        use urollup_core::sources::roots::Discovery;

        let root = tempfile::tempdir().expect("tempdir");

        // Two Antigravity conversations (a and b) plus one Claude session (c).
        let conv_a = "11111111-1111-4111-8111-00000000000a";
        let conv_b = "11111111-1111-4111-8111-00000000000b";
        let ag_root = root.path().join("ag");
        let dir_a = ag_root.join("brain").join(conv_a).join(".system_generated/logs");
        let dir_b = ag_root.join("brain").join(conv_b).join(".system_generated/logs");
        fs::create_dir_all(&dir_a).expect("dir_a");
        fs::create_dir_all(&dir_b).expect("dir_b");
        let sub_a = dir_a.join("sub");
        fs::create_dir_all(&sub_a).expect("sub_a");
        let file_a = dir_a.join("transcript.jsonl");
        let file_b = dir_b.join("transcript.jsonl");
        fs::write(&file_a, "\n").expect("write a");
        fs::write(&file_b, "\n").expect("write b");

        let claude_root = root.path().join("claude");
        let claude_session = "22222222-2222-4222-8222-00000000000c";
        let claude_dir = claude_root.join("projects/-Users-example-project");
        fs::create_dir_all(&claude_dir).expect("claude_dir");
        let claude_file = claude_dir.join(format!("{claude_session}.jsonl"));
        fs::write(
            &claude_file,
            format!("{{\"sessionId\":\"{claude_session}\",\"type\":\"user\"}}\n"),
        )
        .expect("write claude");
        let claude_projects = claude_root.join("projects");

        // 1. Canonical-path fallback when `by_path` misses (non-canonical `..` and symlink).
        let non_canonical_a = sub_a.join("../transcript.jsonl");
        assert_ne!(non_canonical_a, file_a);
        #[cfg(unix)]
        let selector_b = {
            let link_b = root.path().join("link-b.jsonl");
            std::os::unix::fs::symlink(&file_b, &link_b).expect("symlink");
            link_b.into_os_string()
        };
        #[cfg(not(unix))]
        let selector_b = {
            let sub_b = dir_b.join("sub");
            fs::create_dir_all(&sub_b).expect("sub_b");
            sub_b.join("../transcript.jsonl").into_os_string()
        };

        {
            let mut claude = roots::discover(std::slice::from_ref(&claude_projects));
            let mut codex = Discovery::default();
            let mut ag = antigravity::discover_roots(std::slice::from_ref(&ag_root));
            let query = SelectionQuery {
                sessions: vec![non_canonical_a.into_os_string(), selector_b],
                ..SelectionQuery::default()
            };
            let narrowed = narrow_discoveries(
                &mut claude,
                &mut codex,
                &mut ag,
                std::slice::from_ref(&ag_root),
                &query,
                &unlimited(),
            )
            .expect("canonical narrow succeeds");
            assert!(narrowed);
            assert!(claude.sources.is_empty(), "unrelated Claude source is dropped");
            let kept: BTreeSet<_> = ag.sources.iter().map(|s| s.locator.clone()).collect();
            assert_eq!(
                kept,
                BTreeSet::from([
                    format!("{conv_a}/.system_generated/logs/transcript.jsonl"),
                    format!("{conv_b}/.system_generated/logs/transcript.jsonl"),
                ])
            );
        }

        // 2. Cross-agent `--current` filtering inside `CatalogIndex`: both Claude and
        // Antigravity are indexed (because `query.sessions` selects `conv_a`), while
        // `query.current` targets `Agent::Antigravity` with Claude's native ID, so Claude's
        // source must NOT match `query.current` and must be dropped.
        {
            let mut claude = roots::discover(std::slice::from_ref(&claude_projects));
            let mut codex = Discovery::default();
            let mut ag = antigravity::discover_roots(std::slice::from_ref(&ag_root));
            let query = SelectionQuery {
                current: Some(CurrentSession {
                    agent: Agent::Antigravity,
                    selector: OsString::from(claude_session),
                }),
                sessions: vec![OsString::from(conv_a)],
                ..SelectionQuery::default()
            };
            let narrowed = narrow_discoveries(
                &mut claude,
                &mut codex,
                &mut ag,
                std::slice::from_ref(&ag_root),
                &query,
                &unlimited(),
            )
            .expect("cross-agent current narrow succeeds");
            assert!(narrowed);
            assert!(
                claude.sources.is_empty(),
                "Agent::Antigravity --current must not retain a Claude source"
            );
            let kept: BTreeSet<_> = ag.sources.iter().map(|s| s.locator.clone()).collect();
            assert_eq!(
                kept,
                BTreeSet::from([format!("{conv_a}/.system_generated/logs/transcript.jsonl")])
            );
        }

        // 3. Mixed-batch unmatched `thr-` selector falls back (`Ok(false)`) without mutating
        // any `Discovery`.
        {
            let mut claude = roots::discover(std::slice::from_ref(&claude_projects));
            let mut codex = Discovery::default();
            let mut ag = antigravity::discover_roots(std::slice::from_ref(&ag_root));
            let orig_claude: Vec<_> = claude.sources.iter().map(|s| s.locator.clone()).collect();
            let orig_ag: Vec<_> = ag.sources.iter().map(|s| s.locator.clone()).collect();
            assert_eq!(orig_claude.len(), 1);
            assert_eq!(orig_ag.len(), 2);

            let query = SelectionQuery {
                sessions: vec![
                    OsString::from(conv_a),
                    OsString::from("thr-v1-00000000000000000000000000"),
                ],
                ..SelectionQuery::default()
            };
            let narrowed = narrow_discoveries(
                &mut claude,
                &mut codex,
                &mut ag,
                std::slice::from_ref(&ag_root),
                &query,
                &unlimited(),
            )
            .expect("mixed thr- fallback succeeds");
            assert!(!narrowed, "unmatched thr- selector must trigger full-ingest fallback");
            let after_claude: Vec<_> = claude.sources.iter().map(|s| s.locator.clone()).collect();
            let after_ag: Vec<_> = ag.sources.iter().map(|s| s.locator.clone()).collect();
            assert_eq!(after_claude, orig_claude);
            assert_eq!(after_ag, orig_ag);
        }
    }

    #[test]
    fn project_narrowing_preserves_claude_subagents_codex_worktrees_and_antigravity_worktrees() {
        use std::collections::BTreeSet;

        use urollup_core::adapters::antigravity;
        use urollup_core::sources::roots;

        let sandbox = tempfile::tempdir().expect("tempdir");

        // Claude: main in `squares`, subagent in `squares/packing` (must stay!), unrelated `other`.
        let claude_root = sandbox.path().join("claude/projects");
        let sq_sub = claude_root.join("-Users-dev-wrk-squares/sess-sq/subagents");
        let oth_dir = claude_root.join("-Users-dev-wrk-other");
        fs::create_dir_all(&sq_sub).expect("claude sq dirs");
        fs::create_dir_all(&oth_dir).expect("claude oth dir");
        fs::write(
            claude_root.join("-Users-dev-wrk-squares/sess-sq.jsonl"),
            r#"{"type":"assistant","uuid":"u1","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":50}}}
"#,
        )
        .expect("write claude sq main");
        fs::write(
            sq_sub.join("agent-sub1.jsonl"),
            r#"{"type":"assistant","uuid":"u2","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares/packing","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":20}}}
"#,
        )
        .expect("write claude sq sub");
        fs::write(
            oth_dir.join("sess-oth.jsonl"),
            r#"{"type":"assistant","uuid":"u3","sessionId":"sess-oth","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:02:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":999,"output_tokens":999}}}
"#,
        )
        .expect("write claude oth");

        // Codex: worktree rollout for `squares` + unrelated `other` rollout.
        let codex_root = sandbox.path().join("codex/sessions/2026/10/23");
        fs::create_dir_all(&codex_root).expect("codex dir");
        let sq_id = "019c9611-9b8f-7583-aef3-000000000001";
        let oth_id = "019c9611-9b8f-7583-aef3-000000000002";
        fs::write(
            codex_root.join(format!("rollout-2026-10-23T10-00-00-{sq_id}.jsonl")),
            format!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{sq_id}","cwd":"/Users/dev/.codex/worktrees/ab12/squares"}}}}
"#
            ),
        )
        .expect("write codex sq");
        fs::write(
            codex_root.join(format!("rollout-2026-10-23T10-01-00-{oth_id}.jsonl")),
            format!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{oth_id}","cwd":"/Users/dev/wrk/other"}}}}
"#
            ),
        )
        .expect("write codex oth");

        // Antigravity: without conversation_summaries.db, projects resolve to `unknown`.
        let ag_root = sandbox.path().join("antigravity");
        let ag_unk = "11111111-1111-4111-8111-000000000101";
        let ag_dir = ag_root.join("brain").join(ag_unk).join(".system_generated/logs");
        fs::create_dir_all(&ag_dir).expect("ag dir");
        fs::write(
            ag_dir.join("transcript.jsonl"),
            r#"{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-12-09T10:00:00Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":100,"output_tokens":25}
"#,
        )
        .expect("write ag");

        let mut claude_disc = roots::discover(&[claude_root]);
        let mut codex_disc = roots::discover(&[sandbox.path().join("codex")]);
        let mut ag_disc = antigravity::discover_roots(std::slice::from_ref(&ag_root));
        assert_eq!(claude_disc.sources.len(), 3);
        assert_eq!(codex_disc.sources.len(), 2);
        assert_eq!(ag_disc.sources.len(), 1);

        super::narrow_discoveries_by_project(
            &mut claude_disc,
            &mut codex_disc,
            &mut ag_disc,
            std::slice::from_ref(&ag_root),
            &BTreeSet::from(["squares".to_owned()]),
            &unlimited(),
        );
        assert_eq!(
            claude_disc.sources.len(),
            3,
            "Claude discovery stays intact for corpus-wide reconciliation; post-index selection filters by project"
        );
        assert_eq!(codex_disc.sources.len(), 1, "keeps only squares worktree rollout");
        assert_eq!(
            ag_disc.sources.len(),
            0,
            "drops unattributed Antigravity when unknown not requested"
        );

        let mut ag_unk_disc = antigravity::discover_roots(std::slice::from_ref(&ag_root));
        super::narrow_discoveries_by_project(
            &mut roots::Discovery::default(),
            &mut roots::Discovery::default(),
            &mut ag_unk_disc,
            std::slice::from_ref(&ag_root),
            &BTreeSet::from(["unknown".to_owned()]),
            &unlimited(),
        );
        assert_eq!(
            ag_unk_disc.sources.len(),
            1,
            "keeps unattributed Antigravity when unknown requested"
        );
    }

    #[test]
    fn codex_project_narrowing_bails_out_when_any_source_header_is_unknown() {
        use std::collections::BTreeSet;
        use urollup_core::sources::roots;

        let sandbox = tempfile::tempdir().expect("tempdir");
        let day_dir = sandbox.path().join("codex/sessions/2026/10/23");
        fs::create_dir_all(&day_dir).expect("codex dir");

        let parent_id = "019c9611-9b8f-7583-aef3-000000000701";
        let child_id = "019c9611-9b8f-7583-aef3-000000000702";
        fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-00-00-{parent_id}.jsonl")),
            format!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent_id}","cwd":"/Users/dev/wrk/other"}}}}
"#
            ),
        )
        .expect("write parent");

        // Case 1: Window exhausts before child's own `session_meta`.
        let padding = "x".repeat(220);
        fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"turn_context","timestamp":"2026-10-23T10:00:00Z","payload":{{"note":"{pad}"}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","parent_thread_id":"{parent}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                    "\n",
                ),
                pad = padding,
                child = child_id,
                parent = parent_id,
            ),
        )
        .expect("write padded child");

        let mut disc = roots::discover(&[sandbox.path().join("codex")]);
        assert_eq!(disc.sources.len(), 2);
        super::narrow_codex_by_project_with_window(
            &mut disc,
            &BTreeSet::from(["squares".to_owned()]),
            false,
            &unlimited(),
            200,
        );
        assert_eq!(
            disc.sources.len(),
            2,
            "window exhaustion on any Codex source must bail out and retain parent in other project"
        );

        // Case 2: Malformed JSON line before child's own `session_meta`.
        fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
            format!(
                concat!(
                    "{{not-json\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","parent_thread_id":"{parent}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                    "\n",
                ),
                child = child_id,
                parent = parent_id,
            ),
        )
        .expect("write malformed child");

        let mut disc = roots::discover(&[sandbox.path().join("codex")]);
        assert_eq!(disc.sources.len(), 2);
        super::narrow_codex_by_project(
            &mut disc,
            &BTreeSet::from(["squares".to_owned()]),
            false,
            &unlimited(),
        );
        assert_eq!(
            disc.sources.len(),
            2,
            "malformed header on any Codex source must bail out and retain all Codex sources"
        );
    }

    #[test]
    fn sessions_from_and_sources_from_support_stdin_and_reject_invalid_inputs() {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let root = sandbox.path().join("claude/projects/-Users-dev-proj");
        fs::create_dir_all(&root).expect("dir");
        fs::write(
            root.join("s1.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"u1","sessionId":"s1","requestId":"r1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":10}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u2","sessionId":"s1","requestId":"r2","cwd":"/Users/dev/proj","timestamp":"2026-10-05T14:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":20}}}"#,
                "\n"
            ),
        )
        .expect("write s1");

        // `--sources-from -` reads paths from injected stdin, ignoring comments and blanks.
        let stdin_sources = format!("\n  # remote mirror\n{}\n\n", root.display());
        let mut cursor = io::Cursor::new(stdin_sources.as_bytes());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--sources-from",
                "-",
                "--no-default-sources",
                "--no-cache",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Success, "{}", String::from_utf8_lossy(&stderr));
        let doc: serde_json::Value = serde_json::from_slice(&stdout).expect("json");
        assert_eq!(doc["totals"]["tokens"]["total"], 330);

        // `--sessions-from -` reads tab-delimited selector bounds from stdin.
        let stdin_sessions = "# slice s1\ns1\t2026-10-05T12:00:00Z\n";
        let mut cursor = io::Cursor::new(stdin_sessions.as_bytes());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--source",
                root.to_str().unwrap(),
                "--no-default-sources",
                "--no-cache",
                "--sessions-from",
                "-",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Success, "{}", String::from_utf8_lossy(&stderr));
        let doc: serde_json::Value = serde_json::from_slice(&stdout).expect("json");
        assert_eq!(doc["totals"]["tokens"]["total"], 220);

        // Passing `-` twice (across --sessions-from and --sources-from) fails with Exit::Usage (2).
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--sources-from",
                "-",
                "--sessions-from",
                "-",
                "--no-default-sources",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr).contains("stdin ('-') can only be specified once"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );

        // Too many tab-separated columns -> Exit::Usage (2).
        let mut cursor = io::Cursor::new(&b"s1\t2026-10-05\t2026-10-06\textra\n"[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--source",
                root.to_str().unwrap(),
                "--no-default-sources",
                "--sessions-from",
                "-",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr).contains("at most 3 tab-separated columns"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );

        // Invalid timestamp in `--sessions-from` -> Exit::Usage (2).
        let mut cursor = io::Cursor::new(&b"s1\tnot-a-timestamp\n"[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--source",
                root.to_str().unwrap(),
                "--no-default-sources",
                "--sessions-from",
                "-",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);

        // Comment-only `--sessions-from` without another selector -> Exit::Usage (2).
        let mut cursor = io::Cursor::new(&b"# only comment\n\n"[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--source",
                root.to_str().unwrap(),
                "--no-default-sources",
                "--sessions-from",
                "-",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
    }

    #[test]
    fn extra_sources_from_env_parses_os_path_list_and_skips_empty_entries() {
        assert!(super::extra_sources_from_env(None).is_empty());
        assert!(super::extra_sources_from_env(Some(OsStr::new(""))).is_empty());
        let joined = std::env::join_paths([PathBuf::from("/a/claude"), PathBuf::from("/b/codex")])
            .expect("join_paths");
        assert_eq!(
            super::extra_sources_from_env(Some(&joined)),
            vec![PathBuf::from("/a/claude"), PathBuf::from("/b/codex")]
        );
    }

    #[test]
    fn sources_from_rejects_empty_and_comment_only_lists_with_usage_exit() {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let empty_file = sandbox.path().join("empty.txt");
        fs::write(&empty_file, "# only a comment\n   \n").expect("write comment-only file");

        // Comment-only `--sources-from <file>` on `report` must exit 2 instead of falling
        // through to `--current` detection.
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--sources-from",
                empty_file.to_str().unwrap(),
                "--no-default-sources",
                "--no-cache",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr)
                .contains("--sources-from did not contain any source paths"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );

        // Empty `--sources-from -` via stdin also exits 2.
        let mut cursor = io::Cursor::new(&b"\n\t\n"[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            ["urollup", "report", "--sources-from", "-", "--no-default-sources", "--no-cache"],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr)
                .contains("--sources-from did not contain any source paths"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );
    }

    #[test]
    fn read_list_input_rejects_oversized_and_non_regular_inputs_with_usage_exit() {
        let sandbox = tempfile::tempdir().expect("tempdir");

        // Oversized stdin exceeds MAX_LIST_INPUT_BYTES -> Exit::Usage (2).
        let oversized = vec![b'a'; usize::try_from(super::MAX_LIST_INPUT_BYTES + 1).unwrap()];
        let mut cursor = io::Cursor::new(oversized.as_slice());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            ["urollup", "report", "--sources-from", "-", "--no-default-sources", "--no-cache"],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr).contains("exceeds maximum size"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );

        // Oversized file via `read_list_input_with_limit` -> Exit::Usage (2).
        let list_file = sandbox.path().join("list.txt");
        fs::write(&list_file, "0123456789abcdef").expect("write list");
        let mut empty_stdin = io::Cursor::new(&b""[..]);
        let err =
            super::read_list_input_with_limit(&list_file, &mut empty_stdin, "--sources-from", 8)
                .expect_err("must reject file over byte cap");
        assert_eq!(err.exit, Exit::Usage);
        assert!(err.message.contains("exceeds maximum size"), "{}", err.message);

        // Directory passed as list file -> Exit::Usage (2).
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "report",
                "--sources-from",
                sandbox.path().to_str().unwrap(),
                "--no-default-sources",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Usage);
        assert!(
            String::from_utf8_lossy(&stderr).contains("must be a regular file"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );

        // FIFO passed as list file -> Exit::Usage (2) without blocking.
        #[cfg(unix)]
        {
            let fifo = sandbox.path().join("list.fifo");
            let made = std::process::Command::new("mkfifo").arg(&fifo).status().unwrap();
            assert!(made.success(), "mkfifo creates FIFO");
            let mut cursor = io::Cursor::new(&b""[..]);
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            let exit = super::run_with_stdin(
                [
                    "urollup",
                    "report",
                    "--sessions-from",
                    fifo.to_str().unwrap(),
                    "--no-default-sources",
                ],
                &mut cursor,
                &mut stdout,
                &mut stderr,
            );
            assert_eq!(exit, Exit::Usage);
            assert!(
                String::from_utf8_lossy(&stderr).contains("must be a regular file"),
                "{}",
                String::from_utf8_lossy(&stderr)
            );
        }
    }

    #[test]
    fn sessions_with_meta_cli_respects_antigravity_source_root_boundary_and_human_format_gate() {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let ag_home = sandbox.path().join("antigravity");
        let brain_root = ag_home.join("brain");
        let conv_id = "44444444-4444-4444-8444-000000000001";
        let logs_dir = brain_root.join(conv_id).join(".system_generated/logs");
        fs::create_dir_all(&logs_dir).expect("logs dir");
        fs::write(
            logs_dir.join("transcript.jsonl"),
            concat!(
                r#"{"type":"USER_INPUT","step_index":0,"created_at":"2026-10-05T10:00:00Z","content":"Scoped CLI prompt"}"#,
                "\n",
                r#"{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-10-05T10:00:05Z","model":"gemini-4-neon-high","input_tokens":40,"cache_read_tokens":0,"output_tokens":10}"#,
                "\n"
            ),
        )
        .expect("write transcript");

        let parent_db = ag_home.join("conversation_summaries.db");
        let db = rusqlite::Connection::open(&parent_db).expect("open db");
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
        .expect("create table");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file://localhost/Users/dev/secret?v=1#top\"]', '', 'Outside Root Title')",
            [conv_id],
        )
        .expect("insert row");
        drop(db);

        #[cfg(unix)]
        std::os::unix::fs::symlink(&parent_db, brain_root.join("conversation_summaries.db"))
            .expect("create escaping symlink");

        // Passing `--source <tmp>/antigravity/brain` must NOT escape to parent DB or follow
        // the escaping symlink inside `brain`.
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "sessions",
                "--source",
                brain_root.to_str().unwrap(),
                "--no-default-sources",
                "--no-cache",
                "--with-meta",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Success, "{}", String::from_utf8_lossy(&stderr));
        let doc: serde_json::Value = serde_json::from_slice(&stdout).expect("json");
        let meta = &doc["rows"][0]["meta"];
        assert_eq!(meta["first_prompt"], "Scoped CLI prompt");
        assert!(meta.get("title").is_none() || meta["title"].is_null(), "got {meta}");
        assert!(meta.get("cwd").is_none() || meta["cwd"].is_null(), "got {meta}");

        // Passing `--source <tmp>/antigravity` DOES allow its contained DB and decodes
        // `file://localhost/...?v=1#top`.
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "sessions",
                "--source",
                ag_home.to_str().unwrap(),
                "--no-default-sources",
                "--no-cache",
                "--with-meta",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Success, "{}", String::from_utf8_lossy(&stderr));
        let doc: serde_json::Value = serde_json::from_slice(&stdout).expect("json");
        let meta = &doc["rows"][0]["meta"];
        assert_eq!(meta["title"], "Outside Root Title");
        assert_eq!(meta["cwd"], "/Users/dev/secret");

        // Human format (`--format table --with-meta`) succeeds cleanly while skipping meta peeks.
        let mut cursor = io::Cursor::new(&b""[..]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = super::run_with_stdin(
            [
                "urollup",
                "sessions",
                "--source",
                ag_home.to_str().unwrap(),
                "--no-default-sources",
                "--no-cache",
                "--with-meta",
                "--format",
                "table",
                "--timezone",
                "UTC",
            ],
            &mut cursor,
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit, Exit::Success, "{}", String::from_utf8_lossy(&stderr));
        let rendered = String::from_utf8_lossy(&stdout);
        assert!(!rendered.contains("Outside Root Title"), "{rendered}");
    }
}
