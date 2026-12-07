# planner-and-checkpoint

Tests the Antigravity transcript contract (`docs/formats/antigravity.md`): compact
`transcript.jsonl` is preferred over `transcript_full.jsonl`, `chunks/` copies are
ignored, `PLANNER_RESPONSE` and `CHECKPOINT` usage records are both counted, and
`input_tokens` is uncached input (exclusive of `cache_read_tokens`).

- **Layout:** one conversation under `brain/<uuid>/.system_generated/logs/` containing
  `transcript.jsonl`, an identical `transcript_full.jsonl` twin, and a `chunks/` copy.
  Step 1 is a `PLANNER_RESPONSE` with model `gemini-4-neon-high`; step 2 is a
  `CHECKPOINT` compaction call with no model field.
- **Reconciled:** 2 requests (1,700 uncached input, 17,200 cache read, 750 output), with
  step 1 attributed to `gemini-4-neon-high` and step 2 attributed to `unknown`.
- **Naive sums:** reading every JSONL file under `brain/` triples every total (6
  requests); filtering only `PLANNER_RESPONSE` drops the `CHECKPOINT` compaction call.
