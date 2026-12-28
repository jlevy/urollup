# Changelog

This file describes each urollup release as users receive it.
Versions follow [Semantic Versioning](https://semver.org/); before 1.0, a minor release
may change the CLI or JSON contracts.
The release workflow publishes the section for a version as its GitHub release notes and
refuses a tag while that section still says Unreleased
([publishing runbook](docs/publishing.md)).

## 0.1.0 - Unreleased

Draft for the first public alpha.
The
[publishing plan](docs/project/specs/active/plan-2026-09-16-first-release-publishing.md)
finalizes this section before `v0.1.0` is tagged.

urollup 0.1.0 reports token, cache, and offline list-price cost usage from Claude Code,
Codex, and Gemini Antigravity session logs, reconciling copied, resumed, forked, and
overlapping history so that each request counts once.

### Commands

- `report`: totals, offline list-price estimates (`urollup-2026.12`, `--prices` /
  `--pricing-file` custom JSON overrides, `--require-priced`), cache-hit metrics,
  coverage, request sizes, separate breakdowns by agent, model, project, effort, and
  account, multi-view reports (`--full` / `--view`), and diagnostics, for the current
  session (`--current`), named sessions (`--session`, `--sessions-from` with optional
  per-selector time bounds, `--scope self|descendants`), project/agent filters
  (`--agent`, `--project`/`--exclude-project` `*`/`?` globs), or every discovered
  session (`--all`).
- `daily`: calendar rollups by day in an IANA timezone (`--since`, `--until`, `--last`).
- `sessions`: per-session inventory with `MODEL` and `CACHE` columns, structured
  `source_path`, `source_paths`, `parent_thread`, and `parent_session` fields, and
  strictly opt-in `--with-meta` (`title`, `first_prompt`, `cwd`).
- `skill`: prints or installs the embedded agent reporting skill (`--install`, `--user`,
  `--agent-base`).
- Orthogonal output formats (`--format table|text|markdown|md|json|jsonl|yaml`),
  terminal-aware color, proportional share bars (`--bar-size`), `--exact`, `--compact`,
  `--no-cost`, `--top`, and an interactive stderr progress indicator on terminals only.
- Explicit and composable inputs (`--source`, `--sources-from`, `--no-default-sources`,
  `UROLLUP_EXTRA_SOURCES`), a local rebuildable SQLite discovery metadata cache
  (`--no-cache`, `--rebuild-cache`, `UROLLUP_CACHE_DIR`), and a per-agent ingest budget
  (`--max-ram`, `--max-rows`, `UROLLUP_MAX_RAM`).

### Privacy

urollup reads local agent log files and prints its reports; 0.1.0 contains no network
client or server code.
Reports name projects and sessions from the logs, so review them before sharing.
Prompt previews, session titles, and working directories (`--with-meta`) are strictly
off by default.

### Platforms

| Platform | GitHub archive | PyPI wheel |
| --- | --- | --- |
| Linux x86_64 | Static musl binary | manylinux_2_17 |
| Linux arm64 | Static musl binary | manylinux_2_17 |
| macOS Apple silicon | macOS 11.0 or newer | macOS 11.0 or newer |
| macOS Intel | macOS 11.0 or newer | macOS 11.0 or newer |
| Windows x86_64 | Static C runtime | win_amd64 |

### Contract Versions

These versions are independent of the package version.

| Contract | Version in 0.1.0 |
| --- | --- |
| Report JSON (`schema_version`) | 2 |
| Analytical identity (`req-v1-`, `thr-v1-` IDs) | 1 |
| Price override schema | `urollup:PriceTable/v1` (JSON / YAML 1.2) |
| Query | Carried in each report’s `query` object under report schema 2 |
| Bundle | Not shipped in 0.1.0 |

### Known Limitations

- Codex and Claude Code totals stay provisional until the real-history comparison is
  rerun on the release candidate; the readiness record lists the open checks.
- Weekly or monthly commands, combined multi-dimension grouping, reusable snapshot
  exports/bundles, tool counts, usage durations, and status-line/block views remain
  planned.
- Multiple `report --group-by` dimensions produce separate breakdowns, not combined
  groupings.
- The local SQLite cache accelerates discovery and pre-decode pruning; full decoded
  snapshot caching remains planned.
- The ingest budget bounds retained observation rows, not whole-process memory.

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
