---
title: Usage Analysis and List-Price Estimates
description: Current whole-history commands, cache-token semantics, known limits and the planned reusable analysis workflow.
author: Joshua Levy with LLM assistance
---
# Usage Analysis and List-Price Estimates

urollup currently reports Claude Code, Codex and Gemini Antigravity token usage by day,
session and selected report dimensions.
The full workflow for jointly slicing calendar periods, providers, models, cache
behavior, tools, time and estimated API cost is planned.
The [workflow plan](project/specs/active/plan-2026-09-20-usage-analysis-workflow.md)
tracks implementation and acceptance.

## Current Commands

From a development checkout, build the current optimized binary and run a full
multi-agent report from a single ingest pass:

```bash
cargo build --locked --release -p urollup
target/release/urollup report --all --full --format text --top 20 --timezone America/Los_Angeles
target/release/urollup report --all --full --format yaml --timezone UTC
target/release/urollup report --all --group-by model --format json --timezone UTC
```

For standalone calendar or session rollups in any supported format (`table`, `text`,
`markdown` / `md`, `json`, `jsonl`, or `yaml`), choose the IANA timezone you want to use
consistently:

```bash
target/release/urollup daily --all --last 14 --format text --timezone America/Los_Angeles
target/release/urollup sessions --all --top 20 --format markdown --timezone America/Los_Angeles
```

Each `sessions` JSON row also exposes `first_date` and `last_date` (the earliest and
latest dates in the chosen timezone of its counted requests with timestamps),
`undated_requests`, `source_path` / `source_paths` (the log file paths establishing the
thread), and `parent_thread` / `parent_session` (the spawning parent when present).
Pass `--with-meta` on `sessions` to opt into a bounded post-selection peek that adds a
`meta` object (`title`, `first_prompt`, `cwd`); `--with-meta` is off by default so
prompt and directory text never leaks into routine inventories.
`daily` buckets requests by the same date rule.
Use `--since` and `--until` (inclusive local `YYYY-MM-DD` dates in the report timezone,
or half-open RFC 3339 timestamps) to restrict `report`, `daily` and `sessions` to a time
window, `--agent claude|codex|antigravity` to filter by agent, and `--project <PATTERN>`
/ `--exclude-project <PATTERN>` (repeatable or comma-delimited `*`/`?` globs; use
`unknown` for unattributed threads) to filter by project.
A row with no dated request omits `first_date` and `last_date`. A session with a
`last_date` before today and no undated requests had no counted owned usage today.
A request that two sessions both prove they own is ambiguous: it is counted on its
agent’s unowned row (`thread: null`) and dates neither session, so a whole-history row
can differ from a `--session` run, which reads only the selected session’s file family.

### Composable Inputs and Per-Selector Time Bounds

Use `--sessions-from <file|->` and `--sources-from <file|->` to drive `report`, `daily`
or `sessions` from saved lists or shell pipelines (ignoring blank lines and `#`
comments; `-` reads stdin and may be used at most once per invocation).
Lines in `--sessions-from` accept either a plain selector or tab-delimited per-selector
time bounds `<selector>\t<since>[\t<until>]` (empty bounds stay open, intersect with any
global `--since`/`--until`, propagate to descendants under `--scope descendants`, and
union when multiple selectors match the same thread):

```bash
# Slice one coordinator session from a handoff timestamp while keeping worker sessions whole.
cat <<'EOF' | urollup report --sessions-from - --format json --timezone UTC
# coordinator from T1 onward
019f0000-0000-7000-8000-000000000001	2026-12-20T14:00:00Z
# full worker sessions
019f0000-0000-7000-8000-000000000002
EOF
```

### Default Roots, Caching, and Multi-Host / Remote-VM Rollups

Default discovery includes the configured Claude roots, Codex’s active and archived
sessions, Antigravity’s app-data directories, and any OS-separated roots listed in
`UROLLUP_EXTRA_SOURCES`. Source overrides affect which history is included.
Use repeated `--source` or `--sources-from` options with `--no-default-sources` to
restrict input explicitly (ignoring both default roots and `UROLLUP_EXTRA_SOURCES`).
“All” means all sessions discovered from those roots, not every log anywhere on disk.
A local rebuildable SQLite metadata cache speeds up repeated filtered runs (`--no-cache`
disables it; `--rebuild-cache` clears and rebuilds it; `UROLLUP_CACHE_DIR` overrides its
directory).

To include logs from remote VMs or dev boxes without giving `urollup` network access,
mirror their log roots locally with `rsync` and point `--source` or
`UROLLUP_EXTRA_SOURCES` at the synced directories:

```bash
mkdir -p ~/urollup-remotes/vm1/{claude,codex,antigravity}
rsync -az vm1:~/.claude/projects/ ~/urollup-remotes/vm1/claude/projects/
rsync -az vm1:~/.codex/sessions/ ~/urollup-remotes/vm1/codex/sessions/
rsync -az vm1:~/.codex/archived_sessions/ ~/urollup-remotes/vm1/codex/archived_sessions/
rsync -az vm1:~/.gemini/antigravity/ ~/urollup-remotes/vm1/antigravity/

export UROLLUP_EXTRA_SOURCES="$HOME/urollup-remotes/vm1/claude:$HOME/urollup-remotes/vm1/codex:$HOME/urollup-remotes/vm1/antigravity"
urollup report --all --full --format text --top 20
```

Claude Code deletes project transcripts older than `cleanupPeriodDays` (30 days by
default) when it starts, whether or not they are compressed
([transcript storage](https://code.claude.com/docs/en/sessions#where-transcripts-are-stored)).
A whole-history Claude report therefore covers about the last month.
To keep more, raise `cleanupPeriodDays` in `~/.claude/settings.json`, or copy
transcripts to an archive directory and pass it with `--source`; urollup reads `.jsonl`,
`.jsonl.zst` and `.jsonl.gz` files there.
If the archive also holds transcripts still under `~/.claude/projects`, add
`--no-default-sources` and name each root explicitly so no transcript is read from two
roots. Codex keeps archived sessions under `archived_sessions`, which default discovery
reads.

Codex totals stay provisional until the open accounting fixes land and the real-history
comparison is rerun.
The
[release readiness record](project/specs/active/plan-2026-09-16-first-release-publishing.md#open-correctness-fixes)
lists each open fix.

Each command rereads the logs when invoked separately, so use `report --full` (or
`report --view summary,breakdowns,daily,agents,sessions`) to compute combined totals,
breakdowns, recent daily activity, per-agent sections and optional session rows from a
single ingest pass. `report --group-by agent,project,model` produces separate agent,
project and model breakdowns, not joint cross-product rows.
Breakdown tables sort by total tokens descending; pass `--top <N>` on `report` or
`sessions` to cap human/Markdown tables and roll remaining rows into a conserved `other`
row (JSON, JSONL and YAML output stay complete).
Pass `--last <N|all>` on `report` or `daily` to limit daily tables to the trailing `N`
active dates in the report timezone (`--full` defaults embedded daily sections to 14
active days when `--since`, `--until` and `--last` are omitted).
Only `report` takes `--group-by`, `--view` and `--full`; `daily` and `sessions` reject
them as usage errors (exit 2) until joint grouping is implemented.

Every command supports `--format table|text|markdown|json|jsonl|yaml` (`md` aliases
`markdown`), `--bar-size <N>` (proportional share bars, default `10` for `text` and `0`
for `table`), `--exact` (exact comma-separated token integers instead of scaled
`K`/`M`/`B`/`T` units), `--compact` (narrow terminal columns), `--no-cost` (omits
monetary amounts while keeping pricing coverage counts), and `--color
auto|always|never` (machine and Markdown formats stay plain and suppress progress).

`sessions` prints one row per session, plus one `unowned` row per agent for requests no
single session owns, such as a response two sessions both record.
An unowned row is not a session: in JSON its `thread` and `session` are `null` and it
has no `project`, and the table prints `unowned` and a `-` project.
Count sessions from rows with a non-null `thread`. Exact `--session` selection does not
yet see another session’s claim on a shared response, so it counts that response as
owned rather than as possible usage (`uro-s71z`).

JSON is useful for inspection and scripts, but a report is a view, not a reusable
request dataset or merge input.
Do not join independent daily and model totals to invent a day × model breakdown.
Report JSON can contain session identifiers, project names, custom model names and
diagnostic detail; keep it local unless you have reviewed it for the intended recipient.

## Capability Matrix

| Need | Current implementation | Planned completion |
| --- | --- | --- |
| Token totals and model breakdown | Available in `report` | Joint dimensions and metric coverage |
| Daily totals | Available in the selected timezone | Group by day together with agent/provider/model |
| Weeks and months | No native command yet; daily token sums can be rebucketed externally | Native calendar queries and explicit week start |
| Claude, Codex and Antigravity | `report --group-by agent` prints an `AGENT BREAKDOWN`; session rows identify agent; `--agent` filters discovery and reports | First-class agent grouping across joint dimensions |
| Provider and account | Provider grouping absent; `report --group-by account` is accepted, but every row is `unknown` because no adapter records an account | Recorded or explicitly mapped provider basis; unknown account retained |
| Cache-read and cache-write tokens | Available; `report` also exposes cache-read/write request counts and known/unknown cache coverage (`cache`) | Per-dimension cache breakdowns |
| Tool calls and usage durations | Not exposed by current reports | Native evidence, tool counts and separate time measures |
| API list-price estimate | Available offline in `report`, `daily` and `sessions` with exact decimal money, pricing coverage, staleness, `--require-priced` and custom `--prices` (`--pricing-file`) JSON overrides | Counterfactual price dates and config-directory auto-loading |
| Requery without original logs | Not implemented | Existing summary/bundle and export design |

## Cache Tokens and Cache Hits

JSON output uses these token fields and omits a field that no counted request reported:

| Field | Meaning |
| --- | --- |
| `uncached_input` | Input outside the cache-read/write categories |
| `cache_read` | Input tokens reported as served from cache |
| `cache_write_5m` | Cache writes with recorded five-minute lifetime |
| `cache_write_1h` | Cache writes with recorded one-hour lifetime |
| `cache_write_unspecified` | Cache writes whose lifetime is not established |
| `cache_write` | Sum of the three write categories; do not add it again to those categories |
| `output` | Generated output, including reasoning when reported as a subset |
| `reasoning` | The reasoning subset; do not add it again to output |
| `provider_only` | Provider-specific additive tokens; the Claude and Codex adapters report none |
| `total` | Sum of the disjoint categories: uncached input, cache reads, the three write lifetimes, output and `provider_only`; `cache_write` and `reasoning` are already inside it |

Tables show at most one cache-write total: `report` breakdowns fold input categories
into an `INPUT` column, `daily` breaks out `UNCACHED`, `CACHE READ`, `CACHE WRITE` and
`OUTPUT`, and `sessions` shows `SESSION`, `AGENT`, `PROJECT`, `MODEL`, `FIRST`, `LAST`,
`REQUESTS`, `TOKENS`, `CACHE`, `COST` and `STATUS`; the write lifetimes appear only in
structured formats (`json`, `jsonl`, `yaml`).

Claude input counters exclude cache reads and writes.
Codex input counters are read as including cache reads and cache writes, an inference
the [incident record](formats/accounting-incidents.md#codex-cache-write-double-counting)
explains; a record whose input is below the two is excluded as a coverage gap.
The adapter subtracts each of those splits that a record reports to derive uncached
input; a record without either split keeps its whole input as uncached input, which the
[workflow plan](project/specs/active/plan-2026-09-20-usage-analysis-workflow.md#cache-accounting-and-list-price-estimates)
plans to keep as an unknown allocation instead.
The ledger normalizes these meanings before summing.
Reconciliation handles repeated usage observations rather than summing every raw log
line.

The five-minute and one-hour categories are cache-write lifetimes, not observed internal
cache levels. Unreported lifetimes remain unspecified.
If a flat write count conflicts with a lifetime breakdown, the adapter keeps the flat
amount as unspecified and records a diagnostic; it does not invent a matching split.

A cache read is token usage within a model request.
It is not a separate read API call.
A request can read existing cache and write new cache in the same response.
Generated output is another token category, not a cache write.

Two useful rates answer different questions:

- **Token cache-read share:** cache-read tokens divided by inclusive input tokens for a
  population with known input components.
- **Request cache-hit share:** requests with positive cache reads divided by requests
  with observed cache-read status.
  Requests whose status is unknown need a separate count.

`report` exposes both rates’ underlying populations in its `cache` block
(`requests_with_cache_read`, `requests_with_cache_write`, `requests_with_known_cache`,
`requests_with_unknown_cache`, `cache_read_tokens`, `inclusive_input_tokens`). An absent
field is not zero; `coverage.complete` describes the implemented request-accounting
policy, while `pricing` reports priced, default-assumed, partial, and unpriced request
and token populations separately.

## List-Price Valuation

A list-price estimate answers what the recorded usage would cost under a stated API rate
table.
It stays separate from personal-plan payments, configured subscription allocations
and any recorded provider charge.

For each priced request, multiply each disjoint category by its applicable rate per
million tokens, sum those amounts, and divide by one million:

```text
uncached input × input rate
+ cache reads × cache-read rate
+ five-minute writes × five-minute-write rate
+ one-hour writes × one-hour-write rate
+ output × output rate
```

Unspecified write lifetimes and any provider-specific category require their own
supported rate or a labeled assumption.
Reasoning is included in output once.
A cache-hit percentage is descriptive; it is not another priced item.

Correct matching also needs exact model attribution, provider/billing channel, request
date, recorded service tier or speed and any applicable per-request context band.
Current adapters do not yet retain every one of those dimensions.
All-time model totals are insufficient when rates or tiers change or individual requests
cross a pricing threshold.
Multi-model requests also need their usage components priced separately; a model
breakdown’s request counts are not necessarily additive across models.

The built-in offline price table (`urollup-2026.12`) matches historical effective dates
for each request, records the table version, review date, currency and staleness, and
reports priced, default-assumed, partial and unpriced coverage separately.
Pass repeatable `--prices <PATH>` (alias `--pricing-file`) with a
`urollup:PriceTable/v1` JSON override document to price newly released or custom models
or adjust rates for specific dates; override rows take precedence over bundled rows for
the intervals they cover, overlapping overrides fail closed, and each applied file’s
version and SHA-256 fingerprint are recorded in `pricing.overrides`. Unknown usage has
unknown cost; it is never silently valued at zero.
For example, Gemini Antigravity `CHECKPOINT` compaction records report token counts
without a recorded `model` field (and `conversation_summaries.db` stores no per-step
model identity); because compaction often runs on a different model than enclosing
`PLANNER_RESPONSE` turns, urollup keeps those turns as `model: unknown`
(`missing-model`) rather than fabricating a served model from surrounding turns.
Counterfactual price-table dates remain planned follow-up work; see
[the pricing design](urollup-design.md#45-price-table).

## Planned Reusable Workflow

G5 requires a documented first-party path to:

1. Discover and reconcile selected sources once at a recorded snapshot boundary.
2. Save the planned summary/bundle formats with the dimensions and metric coverage
   needed for supported queries.
3. Query day/week/month × agent/provider/model against that same artifact without
   reading live default roots, including cache, tool, time and pricing measures as their
   implementations become available.
4. Write organized reports and a validation record with explicit failures and gaps.

A summary with coarse time buckets cannot answer every exact local-time boundary.
Queries use request-level bundle evidence when needed or explicitly state the precision
limit. Session span, API duration sums, busy interval unions and tool call-to-result
intervals remain distinct; they must not be collapsed into one “wallclock” total.

The [full-history QA playbook](../tests/qa/full-history-rollup.qa.md) owns current
manual checks. Its maintained-runner follow-up must avoid per-session rescans, as the
`make e2e-local` aggregate now does, keep private payloads local and separate
exploratory live runs from reproducible acceptance.
Runtime, RSS, physical footprint and usage durations are different metrics.

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
