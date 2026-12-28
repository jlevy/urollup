# Gemini Antigravity Transcript Contract

## Support and Evidence

Runtime dialect: `antigravity`. The
[adapter](../../crates/urollup-core/src/adapters/antigravity.rs) reads persistent
per-conversation JSONL transcripts under `<app-data-dir>/brain/` and optionally enriches
threads from a read-only `<app-data-dir>/conversation_summaries.db` SQLite store.

Antigravity’s local transcript format is not a versioned public schema.
Observed shapes come from Antigravity 2026-12 local application data; synthetic fixtures
and adapter unit tests pin the supported record shapes and fallback behavior.

## Discovery and Framing

Default discovery checks:

1. `UROLLUP_ANTIGRAVITY_DIRS` (colon/semicolon-separated explicit root list; missing
   roots are errors),
2. `ANTIGRAVITY_APP_DATA_DIR` (native Antigravity environment variable; missing root is
   an error),
3. `~/.gemini/antigravity` (default root; missing root is allowed).

Within an app-data root, transcripts live at
`brain/<conversation-id>/.system_generated/logs/transcript.jsonl` with an optional
`transcript_full.jsonl` twin and chunked copies under `chunks/`.

- `transcript.jsonl` is preferred over `transcript_full.jsonl` whenever both exist for a
  conversation; `transcript_full.jsonl` is read only when `transcript.jsonl` is absent.
- Files under `chunks/` and unrelated `.jsonl` files outside `.system_generated/logs/`
  are ignored so duplicate chunks never double count.
- Direct `--source <file>` inputs are accepted as single transcripts.
- Current-session detection (`--current`) reads `ANTIGRAVITY_CONVERSATION_ID`.

Transcript framing, compression twins (`.jsonl.zst`, `.jsonl.gz`) and snapshot cutoffs
follow the [shared reader contract](README.md#shared-reader-contract).

## Record Mapping

| Record/field | Interpretation |
| --- | --- |
| `type: "PLANNER_RESPONSE"` with any token counter | Usage-bearing model request |
| `type: "CHECKPOINT"` with any token counter | Usage-bearing compaction model request (records without a `model` field remain `unknown` / `missing-model`; see [Accounting Rules](#accounting-rules)) |
| `type: "USER_INPUT"`, `"SYSTEM_MESSAGE"`, `"GENERIC"`, `"ERROR_MESSAGE"` | Non-usage conversation events (skipped) |
| `step_index` | Native per-conversation request key (`antigravity:<conversation-id>:<step_index>`) |
| `created_at` | RFC 3339 UTC timestamp |
| `model` | Served model name (`ModelBasis::Served`) when non-empty; `-low`/`-medium`/`-high`/`-xhigh` suffix also populates `effort` |
| `input_tokens` | Uncached input tokens (exclusive of `cache_read_tokens`) |
| `cache_read_tokens` | Cache-read input tokens |
| `output_tokens` | Output tokens |

Unknown fields (`content`, `thinking`, `tool_calls`, `error`, `media`,
`truncated_fields`) are skipped during JSON parsing without retaining their payloads.

### Optional SQLite Enrichment (`conversation_summaries.db`)

When `<app-data-dir>/conversation_summaries.db` exists directly inside a declared
app-data root alongside `brain/` (symlinks escaping the declared root and parent
directories outside `--source` are ignored), the adapter opens it strictly read-only
with SQLite defensive mode (`SQLITE_DBCONFIG_DEFENSIVE`, `PRAGMA query_only = ON`,
`PRAGMA trusted_schema = OFF`, and an `immutable=1` URI fallback for read-only
directories), confirms `conversation_summaries` is a base table, and reads
`conversation_id`, `parent_conversation_id`, `workspace_uris` and `agent_name` for
discovered conversations only:

- `workspace_uris` (JSON list of `file://` URIs) populates `Thread::project` from the
  workspace directory basename.
  Repository branch worktrees under `.../antigravity/worktrees/<project>/<branch>`
  resolve directly to `<project>`, while isolated subagent worktrees keyed by a
  canonical conversation UUID under
  `.../antigravity/worktrees/<parent-uuid>[/<worktree>]` do not use the raw UUID or
  ephemeral worktree name; instead they inherit the parent conversation’s project from
  `conversation_summaries.db`.
- `agent_name` populates `Thread::purpose`.
- `parent_conversation_id` creates proven `RelationshipKind::Spawn` edges from parent to
  child conversation when both are discovered, or emits `thread-orphan` when the parent
  is absent.

## Accounting Rules

- `input_tokens` is **uncached input**, exclusive of `cache_read_tokens` (observed logs
  regularly have `cache_read_tokens > input_tokens`).
- Cache-write and reasoning-output tokens are not reported separately by Antigravity
  transcripts and remain unknown (`None`), never fabricated as zero.
- Every usage-bearing `PLANNER_RESPONSE` and `CHECKPOINT` record within a conversation
  has a distinct `step_index` and maps to one original request owned by that
  conversation’s thread.
- `CHECKPOINT` compaction records carry token counters (`input_tokens`,
  `cache_read_tokens`, `output_tokens`) without a recorded `model` field, and
  `conversation_summaries.db` does not store per-step model identity.
  Compaction steps commonly run on a different model than enclosing `PLANNER_RESPONSE`
  turns, and a conversation can switch models mid-thread.
  Assigning the enclosing planner model as `ModelBasis::Served` would fabricate evidence
  and misstate list-price estimates, so `CHECKPOINT` turns without a recorded `model`
  intentionally remain `model: None` (reported as `unknown` in model breakdowns and
  counted under `missing-model` in pricing coverage).
- When `step_index` is absent, identity falls back to `conversation_id:offset:<byte>`.

## Failure and Coverage Behavior

- Missing `conversation_summaries.db` is normal and leaves transcript accounting
  unaffected (projects, purposes and spawn edges remain unknown).
- A corrupt or unreadable `conversation_summaries.db` degrades gracefully: transcript
  usage is still counted, and the adapter emits `source-incomplete` plus an
  `UnreadableSource` coverage gap.
- Malformed JSONL lines emit `malformed-line`; unterminated trailing records emit
  `pending-tail`; truncated or damaged files follow the shared `snapshot_losses`
  contract (`source-incomplete` + `UnreadableSource` gap).

## Regression Coverage

- Unit tests in
  [`antigravity.rs`](../../crates/urollup-core/src/adapters/antigravity.rs) cover
  `transcript.jsonl` preference over `transcript_full.jsonl` and `chunks/`,
  `PLANNER_RESPONSE` + `CHECKPOINT` counting, `conversation_summaries.db` project and
  spawn-relationship enrichment, 1-worker vs 8-worker determinism, and graceful
  degradation on corrupt SQLite metadata.
- Synthetic fixture:
  [`antigravity/planner-and-checkpoint`](../../crates/urollup-core/tests/fixtures/antigravity/planner-and-checkpoint/)
  and E2E golden
  [`tests/golden/e2e/antigravity/planner-and-checkpoint.tryscript.md`](../../tests/golden/e2e/antigravity/planner-and-checkpoint.tryscript.md).

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
