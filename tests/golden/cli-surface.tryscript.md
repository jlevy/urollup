---
sandbox: true
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  LANG: C
  LC_ALL: C
  NO_COLOR: "1"
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
  TZ: UTC
---
# CLI Surface

The milestone 0.1 CLI defines the command surface, selection defaults and exit contract
(design §6.5). Run these sessions with `make golden`; never regenerate them without
reading the diff.

## Version Is Exact and on Stdout

```console
$ urollup --version
urollup 0.1.0
? 0
```

## Help Lists the Milestone 0.1 Commands

```console
$ urollup --help
Trustworthy token, cost and usage rollups from Claude Code, Codex and Antigravity session logs

Usage: urollup [OPTIONS] <COMMAND>

Commands:
  report    Session report: totals, cost, cache, coverage, request sizes and separate breakdowns (default: --current, or --all with --source or --project)
  daily     Calendar rollup by day (default: --all)
  sessions  One row per session (default: --all)
  skill     Print or install the urollup agent skill
  help      Print this message or the help of the given subcommand(s)

Options:
      --color <COLOR>
          Colorize human output: auto, always or never

          Possible values:
          - auto:   Style human output only when its destination is a terminal
          - always: Style human output even when its destination is redirected
          - never:  Never style output

          [default: auto]

      --progress <PROGRESS>
          Show interactive stderr progress: auto, always or never

          Possible values:
          - auto:   Draw at an interactive terminal for human formats (`table`, `text`) only
          - always: Draw for every output format, still only at an interactive terminal
          - never:  Never draw

          [default: auto]

      --no-progress
          Disable the interactive progress indicator (equivalent to --progress never)

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version
? 0
```

## Report Defaults to the Current Session

```console
$ urollup report
! error: current session was not detected; use --session or --all
? 2
```

With no current-agent environment variable, the default is a usage error rather than an
implicit all-sessions report.

## Rollups Default to All Sessions

```console
$ urollup daily --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE  REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT  TOTAL  COST
----  --------  --------  ----------  -----------  ------  -----  ----

No Claude Code, Codex, or Antigravity logs found (pass --source <PATH> or check default log directories).

COST (list-price estimate)
Estimate  -
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  0 priced  0 partial  0 unpriced  (0 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

```console
$ urollup sessions --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION  AGENT  PROJECT  MODEL  FIRST  LAST  REQUESTS  TOKENS  CACHE  COST  STATUS
-------  -----  -------  -----  -----  ----  --------  ------  -----  ----  ------

No Claude Code, Codex, or Antigravity logs found (pass --source <PATH> or check default log directories).

COST (list-price estimate)
Estimate  -
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  0 priced  0 partial  0 unpriced  (0 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

## Only Report Takes `--group-by`

`report` prints one separate breakdown per dimension, each summing to the totals on its
own; it never combines dimensions.

```console
$ urollup report -h
Session report: totals, cost, cache, coverage, request sizes and separate breakdowns (default: --current, or --all with --source or --project)

Usage: urollup report [OPTIONS]

Options:
      --color <COLOR>              Colorize human output: auto, always or never [default: auto] [possible values: auto, always, never]
      --current                    Select the session running this command from an exact agent environment signal
      --progress <PROGRESS>        Show interactive stderr progress: auto, always or never [default: auto] [possible values: auto, always, never]
      --session <SELECTOR>         Select a native ID, analytical thr- ID, or transcript path; repeatable
      --no-progress                Disable the interactive progress indicator (equivalent to --progress never)
      --sessions-from <PATH>       Read session selectors from a file (`-` for stdin), one per line (`#` comments and blank lines ignored); optional tab-delimited `<selector>\t<since>[\t<until>]` time bounds; repeatable
      --all                        Select every discovered session
      --scope <SCOPE>              Include only selected threads or also their spawned subagent descendants [possible values: self, descendants]
      --format <FORMAT>            Output format: table, text, markdown (md), json, jsonl or yaml [default: table] [possible values: table, text, markdown, json, jsonl, yaml]
      --bar-size <N>               Width of proportional share bars in human output (default: 10 for text, 0 for table; 0 hides bars)
      --compact                    Use narrow compact columns for small terminals (human formats only)
      --no-cost                    Omit monetary cost amounts while keeping pricing coverage counts
      --exact                      Show exact comma-separated token integers instead of scaled K/M/B/T units in human output
      --timezone <ZONE>            IANA timezone for calendar grouping; defaults to the system timezone
      --agent <AGENT>              Restrict selection to one or more agents; repeatable and comma-delimited [possible values: claude, codex, antigravity]
      --project <PROJECT>          Restrict selection to one or more projects (supports `*` and `?` globs; use `unknown` for unattributed threads); repeatable and comma-delimited
      --exclude-project <PROJECT>  Exclude one or more projects (supports `*` and `?` globs; use `unknown` for unattributed threads); repeatable and comma-delimited
      --since <DATE_OR_INSTANT>    Include usage at or after this local date (YYYY-MM-DD) or RFC 3339 timestamp
      --until <DATE_OR_INSTANT>    Include usage through this local date (YYYY-MM-DD, inclusive) or before this RFC 3339 timestamp (exclusive)
      --group-by <DIMENSION>       One separate breakdown per dimension; dimensions are never combined. Repeatable and comma-delimited. Default: every dimension [possible values: agent, project, account, model, effort]
      --source <PATH>              Add a source root or JSONL artifact; repeatable
      --sources-from <PATH>        Read source paths from a file (`-` for stdin), one per line (`#` comments and blank lines ignored); repeatable
      --no-default-sources         Read only paths named by --source (and --sources-from), ignoring default roots and `UROLLUP_EXTRA_SOURCES`
      --max-ram <SIZE>             Per-agent observation row ceiling sized from a byte budget (512M, 1.5G, 8GiB) or a percent of physical RAM (25%). Default: 25% of RAM, or 2 GiB if RAM cannot be read. `UROLLUP_MAX_RAM` sets the same value when this flag is omitted
      --max-rows <N>               Exact per-agent observation row ceiling (must be >= 1). When set with --max-ram, the stricter (smaller) ceiling wins
      --no-cache                   Disable reading and writing the local SQLite discovery metadata cache
      --rebuild-cache              Clear and rebuild the local SQLite discovery metadata cache
      --prices <PATH>              Load custom list-price override JSON file(s) (`urollup:PriceTable/v1`); repeatable
      --require-priced             Exit with status 3 if any counted request or token lacks a matching list-price rate
      --view <VIEW>                Select report sections from a single ingest pass; repeatable and comma-delimited (`full` = summary,breakdowns,daily,agents) [possible values: summary, breakdowns, daily, agents, sessions, full]
      --full                       Shorthand for `--view full` (summary, breakdowns, recent daily, and per-agent sections)
      --last <N|all>               Limit embedded `daily` sections to the trailing N active dates, or `all` (default: 14 under `--full` when no time window is set)
      --top <N>                    Show only the top N rows per breakdown or sessions table (rolling remaining rows into an other row); JSON, JSONL and YAML output stay complete
  -h, --help                       Print help (see more with '--help')
? 0
```

Joint calendar and dimension grouping is not implemented yet, so the rollups refuse the
flag rather than print rows they did not group.

```console
$ urollup daily --group-by model
! error: unexpected argument '--group-by' found
!
! Usage: urollup daily [OPTIONS]
!
! For more information, try '--help'.
? 2
```

```console
$ urollup sessions --group-by project
! error: unexpected argument '--group-by' found
!
! Usage: urollup sessions [OPTIONS]
!
! For more information, try '--help'.
? 2
```

## Usage Errors Exit 2 on Stderr

```console
$ urollup --no-such-flag
! error: unexpected argument '--no-such-flag' found
!
! Usage: urollup [OPTIONS] <COMMAND>
!
! For more information, try '--help'.
? 2
```

A bare invocation is a usage error too: it prints help on stderr, not stdout.

```console
$ urollup
! Trustworthy token, cost and usage rollups from Claude Code, Codex and Antigravity session logs
!
! Usage: urollup [OPTIONS] <COMMAND>
!
! Commands:
!   report    Session report: totals, cost, cache, coverage, request sizes and separate breakdowns (default: --current, or --all with --source or --project)
!   daily     Calendar rollup by day (default: --all)
!   sessions  One row per session (default: --all)
!   skill     Print or install the urollup agent skill
!   help      Print this message or the help of the given subcommand(s)
!
! Options:
!       --color <COLOR>        Colorize human output: auto, always or never [default: auto] [possible values: auto, always, never]
!       --progress <PROGRESS>  Show interactive stderr progress: auto, always or never [default: auto] [possible values: auto, always, never]
!       --no-progress          Disable the interactive progress indicator (equivalent to --progress never)
!   -h, --help                 Print help (see more with '--help')
!   -V, --version              Print version
? 2
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
