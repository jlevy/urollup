# Codex Rollout Contract

## Support and Evidence

Runtime dialect: `codex-rollout`. The
[adapter](../../crates/urollup-core/src/adapters/codex_rollout.rs) and
[typed decoder](../../crates/urollup-core/src/adapters/codex_rollout/line.rs) read
persistent rollouts.
`codex exec --json` is a different stream and is not an implemented input adapter.
Its cumulative usage must not be interpreted as per-turn usage.

The
[source review](../project/research/research-2026-09-14-agent-tool-source-reviews.md)
pins Codex producer evidence to `6b9826e3aa83b1a5947db50f4332cb9c65f1b340`
(`rust-v0.154.0`), including earlier format transitions, and the
[paginated-subagent research](../project/research/research-2026-10-10-codex-paginated-subagent-boundary.md)
covers the later legacy-to-paginated rollout migration.
Direct `token_usage_record` evidence begins with `rust-v0.153.0`; older formats use
cumulative events. Schema compatibility is verified through Codex CLI `0.180.0`; newer
rollout versions emit a non-fatal `format-drift` diagnostic.
These are evidence points, not a tested compatibility claim for every intervening or
later release.

## Discovery and Framing

Codex homes expand to `sessions/` and `archived_sessions/`. Explicit rollout roots and
files are also supported through source selection.
JSONL and compressed twins follow the
[shared reader contract](README.md#shared-reader-contract).

File names supply a discovery identity; `session_meta` supplies native thread metadata.
Archived files are not a separate account.
A new rollout file does not by itself imply new usage.
Preserve timestamps as evidence, but never use a copied record’s new write time to
assign its usage to a child.

## Record Mapping

Paths below `payload` are relative to that object unless stated otherwise.

| Record | Fields relied on | Interpretation |
| --- | --- | --- |
| `session_meta` | `id`, `cli_version`, `source` (including `source.subagent.thread_spawn.parent_thread_id`), `thread_source`, `cwd`, `parent_thread_id`, `forked_from_id`, `history_mode`, `history_base` (whether declared), `subagent_history_start_ordinal`, `model_provider` | Thread, project, provider and ancestry evidence; the ordinal is where the child’s own history starts, and it places only lines that name no thread; `history_mode`, `history_base`, `thread_source` and a subagent `source` tell a migrated user fork from a rollout that copied nothing |
| `turn_context` | `turn_id`, `model`, `effort` | Requested model and effort, not proof of the served model; turn identity for copied-prefix inference |
| `token_usage_record` | `thread_id`, `response_id`, `turn_id`, `root_turn_id`, `usage` | One response, keyed by `response_id` and owned by its `thread_id` wherever it sits, before a declared boundary included; `turn_id`, else `root_turn_id`, selects the turn context |
| `compacted` | `latest_token_usage_record` | Copy evidence, except when it names the rollout’s own thread and no usage record in the file reports its response: a bounded migration left it as the only record of that response, so it counts as the original, and any other original merges with it by response key |
| `event_msg` / `token_count` | `info.total_token_usage`, `info.last_token_usage`, `rate_limits` | Cumulative counter accounting where the counter rules apply, twins of adjacent usage records, and separate provider-limit observations |
| `event_msg` / `thread_settings_applied` | `thread_id`; `thread_settings.service_tier`, `thread_settings.model_provider_id` | The thread whose unnamed lines follow; that thread’s complete settings snapshot, whose selected tier and provider pricing keeps |
| Top-level record | `ordinal`, `timestamp` | Position relative to a declared boundary and native time evidence |

A usage record takes its model, effort and pricing context from the `turn_context` of
its own `turn_id`, and from its `root_turn_id` only when it has no `turn_id`: a
multi-agent subagent’s records name the parent’s turn as their root.
A counter takes the context of the latest `turn_context` before it, whether or not it
carries a `turn_id`. Delayed direct records therefore keep their turn’s context.

The pricing context of a turn is the provider and selected tier its thread had when the
`turn_context` was written:

- **Snapshots:** each settings update writes the thread’s complete settings snapshot
  ([`thread_settings.rs:89-96`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/thread_settings.rs#L89-L96)),
  whose `service_tier` is omitted when no tier is selected
  ([`protocol.rs:2194-2198`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/protocol/src/protocol.rs#L2194-L2198)).
  Clearing the tier within a session writes `"default"`
  ([`step_settings.rs:277-286`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/step_settings.rs#L277-L286)),
  and a resume without a tier writes a snapshot without the key
  ([`persisted_resume_settings.rs:14-46`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/app-server/src/request_processors/persisted_resume_settings.rs#L14-L46)).
  So a snapshot without `service_tier`, or with a null one, clears the tier, and an
  event without a snapshot object changes nothing.
  ccusage instead keeps the previous tier when the key is absent
  ([source review](../project/research/research-2026-09-14-agent-tool-source-reviews.md#ccusage-codex-parsing)).
- **Provider:** `session_meta.model_provider` is written once, when the rollout is
  created
  ([`recorder.rs:874-890`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/rollout/src/recorder.rs#L874-L890)),
  and a later snapshot’s `model_provider_id` replaces it, as after a resume with a
  provider override.
- **Placement:** a snapshot that names a thread sets that thread’s tier and provider
  wherever it sits. One that names no thread sets the rollout’s own: anywhere in a
  rollout without a declared boundary, at or after a declared boundary, or inside an
  open turn-inferred start of a migrated fork or child.
  Before a boundary in an inferring rollout with no start open, a thread-less snapshot
  is stashed and applied only if the next turn opens an inferred start (and restored on
  contradiction), never on a line without an ordinal or under an invalid boundary.
- **Basis:** the tier is the thread’s selected tier, kept with the basis
  `TierBasis::ThreadSetting`, not the tier a request was sent with.
  Codex filters the selected tier by its FastMode feature and model support
  ([`step_settings.rs:47-49`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/step_settings.rs#L47-L49),
  [`mod.rs:984-996`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/mod.rs#L984-L996)),
  applies a per-turn override only to the turn’s copy after persisting the snapshot
  ([`turn_context.rs:871-874`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/turn_context.rs#L871-L874)),
  sends a thread-spawn subagent’s steps with its root’s current tier
  ([`mod.rs:3533-3549`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/mod.rs#L3533-L3549)),
  and leaves future thread settings unchanged on a turn-scoped update
  ([`step_activation.rs:338-343`](https://github.com/openai/codex/blob/6b9826e3aa83b1a5947db50f4332cb9c65f1b340/codex-rs/core/src/session/step_activation.rs#L338-L343)).
  List-price valuation matches against that recorded tier while labeling
  `TierBasis::ThreadSetting` requests as default-assumed (`service_tier`).

Tier comes from recorded events, never the user’s configuration, and an unknown tier
string is kept as recorded, never mapped to standard.
Distinguishing a malformed pricing field from an absent one, and context for usage with
no turn, remain open under `uro-381f`.

## Accounting Rules

A usage record, settings event or `compacted` record that names a thread belongs to, or
assigns the unnamed lines after it to, that thread wherever it sits.
Before an explicit boundary `B`, a line that names no thread (a `token_count`, or a
record without `thread_id`) and that no earlier line assigns is inherited copy evidence,
even when the file contains only the child’s own session header.
A natively created child’s prefix never names the child, while Codex’s
legacy-to-paginated migration puts `B` one past the last line it rewrote, so a migrated
child’s own settings events and records precede `B` and assign its lines to it.
In a counter-only or mixed-usage child that holds no other thread’s `session_meta`, the
turns its complete parent root recorded decide the unassigned lines before `B`: a line
in a turn the parent recorded is the parent’s copy, and the first turn the parent never
recorded starts the child’s own lines.
A later parent turn, a parent counter total, a parent rollback window (a parent counter
step whose advancing delta strictly exceeds its `last_token_usage`, covering `(prev, cur
- last]`) or a line naming another thread before `B` voids that inferred start; a line
naming the child ends the window without voiding it, except in a 0.152+ child where an
inferred start opened before its first fork-time `thread_settings_applied(CHILD)` is
voided as unverifiable while real own turns after that event still count (`uro-eh0d`).
A settings event without a thread ID inside an open inferred start leaves the lines
after it the child’s. Guardian reviews follow the same rules: a migrated review owns its
records before a boundary past its last line, and a native review’s inherited prefix
stays copied. The migration gives a legacy user fork no boundary and drops its copied
header, so a counter-only or mixed paginated rollout with a parent link and no other
thread’s `session_meta` is judged as if its boundary lay past its last line, unless it
declares a `history_base`, has a subagent `thread_source` or `source`, or has a seeded
first counter, whose total is neither its own last usage nor a total its parent root
reported; its parent’s turns and totals then decide its lines from the first
(`uro-p9ua`, fixed in PR #33).
For a counter-only or mixed native paginated fork with no boundary whose first
usage-bearing own counter does not start from zero (`total != last`), `total - last` is
verified against the complete parent root’s cumulative totals (retained from both
counter-only and usage-record roots): a verified seed establishes `inherited_total` so
only `last` counts, while an absent or unmatched parent excludes the unverified seeded
step as a coverage gap (`uro-p12c`). Leading silent estimates and zero-delta silent
counters defer this check without initializing the running counter.
Similarly, after a bounded-migrated child’s self-naming `compacted` original, a running
total exceeding the child’s own records discounts `total - accounted` when it matches a
cumulative total of the complete parent root instead of filing a dropped-response gap
(`uro-zq65`).
Before Codex wrote a top-level `parent_thread_id`, a spawned subagent named its parent
only in `source.subagent.thread_spawn.parent_thread_id`; urollup reads that nested ID as
`parent_thread_id`, wiring `Spawn` relationships, orphan diagnostics and lineage
exclusion (`uro-3b12`). A known parent can own a copy; otherwise ownership stays
  unknown. Direct usage whose native owner differs from the file thread is a copy.
  [Design §3.4](../urollup-design.md#34-dialect-reconciliation-rules) states the
  precedence, including what makes a parent a complete root.

Legacy counters require the inherited total at the fork, not the parent’s latest total
when the report runs.
Seed the child’s counter with that baseline and count subsequent deltas.
In a child with an explicit boundary, including a boundary of 0, or after copied
counters, the first own counter step that reports usage must match its
`last_token_usage`: as its delta from the inherited total (a seeded child) or as its
whole total (an unseeded child; when the child had an inherited total, this opens a new
epoch with `codex-counter-epoch-reset`, and otherwise it is an advance from zero).
A first step that matches neither is excluded, including the first step of an
explicit-boundary child with no copied counter whose total differs from its
`last_token_usage`; later steps count from its total.
A step that only repeats the inherited total reports no usage, so the step after it is
the one checked, and so does a first step whose total falls below the inherited total
with zero `last_token_usage`, the next step then being checked from the lowered total.

Repeated totals add nothing.
A decrease in any cumulative component opens a new epoch with a diagnostic, and the
decreasing record counts its own `last_token_usage`, not the new total, because Codex
lowers its running total at compaction instead of restarting it from zero.
A decrease whose `last_token_usage` has zero input and output adds no request.
[Design §3.4](../urollup-design.md#34-dialect-reconciliation-rules) states how this rule
meets the first-step check.

Any rollout—root, fork or subagent—can hold counter-only turns beside its usage records
when releases before and after 0.153 wrote it (`uro-r8si`). Every `token_count` whose
total changes and whose `last_token_usage` reports input or output goes through the
counter rules, unless it is the twin of an adjacent same-thread usage record: the record
just before it, or failing that the one just after it, with equal counts (missing counts
read as 0), not taken by an earlier counter, and with no `turn_context`, `session_meta`,
thread-naming `thread_settings_applied`, `compacted` record or declared history boundary
between them. A twin adds no request but still moves the running total; no-new-usage
counters inherit the nearest usage event within the same thread segment.
In a rollout with usage records, a `token_count` inside a copied prefix is a copy keyed
to the copied thread’s last response when an earlier line of the file gave that
response’s ID (a usage record, or the record a Guardian checkpoint’s `compacted` line
keeps), and otherwise an unkeyed copy.
Legacy inference without an ordinal boundary uses foreign headers, settings and
all-thread turn identities (turns collected from every rollout of every discovered
thread, so nested legacy chains end copied prefixes only at turns the direct parent
never recorded); see
[design §3.4](../urollup-design.md#34-dialect-reconciliation-rules).
An unnamed `thread_settings_applied` event inside a copied prefix stays foreign when
subsequent turns still belong to the copied parent, rather than ending the prefix early.
When a legacy foreign prefix has no explicit ending boundary and later turns lack a
verifiable `turn_id` or parent evidence, steps past the copied baseline are excluded
with `codex-history-boundary-unverified` rather than silently dropped as copies.
Repeated revisions of the same Codex response with differing usage keep the latest
revision and emit `revision-disagreement`.

| Native usage field | Normalized meaning |
| --- | --- |
| `input_tokens` | Inclusive input, containing ordinary input, cache reads and cache writes |
| `cached_input_tokens` | Cache-read input |
| `cache_write_input_tokens` | Cache-write input with unspecified lifetime |
| `output_tokens` | Output, including reasoning |
| `reasoning_output_tokens` | Subset of output; never added again |
| `total_tokens` | Native total used by counter identity/estimate handling, not an extra additive category |

Ordinary input is `input_tokens - cached_input_tokens - cache_write_input_tokens`, with
a missing category read as 0. That cache writes sit inside `input_tokens` is an
inference: Codex reads both cache counts from the Responses API’s `input_tokens_details`
and states only that the cached count is a subset of input; the
[incident record](accounting-incidents.md#codex-cache-write-double-counting) gives the
evidence. The subtraction is checked: a usage object whose `input_tokens` is below the
two cache categories is inconsistent, never a silent zero (see below).
Do not apply Claude’s five-minute cache-write assumption to Codex automatically.

## Failure and Coverage Behavior

Unnamed usage that a declared boundary cannot place is excluded, never counted as the
child’s: an invalid `subagent_history_start_ordinal` places none of the rollout’s
unnamed usage, and a cumulative total or a record without `thread_id` that has no
`ordinal` is not placed.
A record that names its thread needs no placing.
A `token_count` that carries no usage needs no ordinal: one that reports only rate
limits, or one whose total repeats the running total.
The same exclusion covers an unverifiable first counter step, unnamed usage in a
migrated region that nothing decides (in a turn the parent’s turns cannot place, because
it has no ID or the parent is not a complete discovered root, or before a boundary no
line reaches), every step of a voided inferred start, and a running total beyond the
child’s own records after a `compacted` record that is the only record of its response.
Each rollout with excluded usage gets one `codex-history-boundary-unverified`
diagnostic, whose occurrences count the excluded steps, and a coverage gap for its
thread, so that thread and the whole history report partial coverage; the run continues
and every other session still reports.

A usage object whose `input_tokens` is below its cache reads plus writes is excluded the
same way where the rollout would count it: an original record or `compacted` record, or
the total or last usage of an own step the counter rules read.
The excluded record or step adds no usage, and the rollout gets one
`codex-inclusive-input-underflow` diagnostic and a coverage gap for its thread.
The diagnostic’s detail names the rollout’s path, the physical line of the first
excluded record or step, counting blank and malformed lines, and that line’s counts.
Its occurrences count the records and steps whose usage is excluded; a rate-limit
refresh that repeats an excluded step, or the counter of an excluded `compacted`
original, adds none.
A copy with such usage, including a copied counter step before a boundary, keeps only
its evidence and gives the child no gap; a step the boundary cannot place is excluded
once, as unverified.

An inconsistent cumulative step ends its counter epoch: the next own step is checked as
a first step against the last total the rollout could read, and a step that cannot be
checked is excluded with it, so usage before the inconsistent step never counts again.
The same holds after an unreadable copied total, or an unreadable total of a root
rollout’s twin, whose usage is its record’s. In a rollout with no parent, boundary or
other thread’s header, a step after an inconsistent one that lowers the total counts its
own `last_token_usage`, as the counter rules’ reset does.
A total that cannot be read never shows that a migration dropped nothing, so the
dropped-response check excludes it as unverified.

A copy without its original is excluded from counted totals; the Codex adapter emits no
diagnostic for it, and it does not change completeness.
Whether it should is the open decision `uro-xpd0`. Unknown ownership is not silently
assigned to the current file.
A rollout that cannot be read completely makes coverage partial through
`source-incomplete` ([shared reader contract](README.md#shared-reader-contract)).

Zero input and output with a positive native total is a compaction estimate
(`codex-estimate-compaction`) or a context-window fill
(`codex-estimate-context-window-fill`): a diagnostic, not a request.
A rollout whose copied history was inferred from legacy records without an ordinal
boundary gets a `codex-copied-history-inferred` diagnostic.
Rate-limit percentages are not token usage, invoices or list-price estimates.

## Regression Coverage and Open Work

- [Paginated forks](../../crates/urollup-core/tests/paginated_forks.rs): direct/counter
  copies, parent presence, unknown parent, resets, malformed boundaries, missing
  ordinals/baselines, first-step checks around lowered totals, migrated children and
  turn inference, and worker/source-order parity.
- [Mixed usage](../../crates/urollup-core/tests/codex_mixed_usage.rs): counter-only
  turns beside usage records, twins and root-rollout classification.
- [Fixture corpus](../../crates/urollup-core/tests/fixtures/README.md): legacy repeated
  counters, archives, zstd compression, identity cases, `token-usage-records`,
  `mixed-counter-direct`, `paginated-counter-prefix`, `unverified-fork-boundary`,
  `guardian-migrated-boundary`, `guardian-native-boundary`, `migrated-user-fork`,
  `compaction-lowered-total`, `ambiguous-owner` and `cache-write-input`, with expected
  accounting and per-request model and effort.
- [Process tests](../../crates/urollup/tests/cli_process.rs): gzip and zstd logs report
  exactly like plain logs, and damaged compressed rollouts and unverifiable fork
  boundaries do not stop a report.
- [Inconsistent usage](../../crates/urollup-core/tests/codex_inconsistent_usage.rs):
  records, counter steps, refreshes, twins, compacted originals, copied and unplaced
  steps below their cache categories, across worker counts and discovery orders; the
  [paginated fork tests](../../crates/urollup-core/tests/paginated_forks.rs) cover an
  unreadable total at the dropped-response check, and a
  [process test](../../crates/urollup/tests/cli_process.rs) reports a Claude session
  beside an inconsistent record.
- [Pricing context](../../crates/urollup-core/tests/pricing_context.rs): recorded
  provider and tier per turn, complete snapshots and provider updates, which settings
  events set a child’s tier, conflicts that leave totals unchanged, and cache categories
  through cumulative counters.
- [Counter unit tests](../../crates/urollup-core/src/ledger/counters.rs): epoch changes,
  repeated totals and checked deltas.
- [ccusage parity ledger](../../tests/parity/ledger.toml): every fixture difference from
  pinned ccusage, with its cause and retirement condition.

Merge status and remaining release work live in the
[release readiness record](../project/specs/active/plan-2026-09-16-first-release-publishing.md#open-correctness-fixes).
Offline list-price estimation (`urollup-2026.12`) and `--prices` overrides are
documented in the [usage analysis guide](../usage-analysis.md).
Real-history comparator residuals remain to be explained by `uro-d36a` and `uro-ky6c`;
the synthetic matrix is not full-history acceptance.

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
