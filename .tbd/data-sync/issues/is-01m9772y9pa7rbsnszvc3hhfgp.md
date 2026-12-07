---
type: is
id: is-01m9772y9pa7rbsnszvc3hhfgp
title: Add Gemini Antigravity adapter and format contract
kind: feature
status: closed
priority: 1
version: 14
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfw7st3tha6eybrx2nk9z6
child_order_hints:
  - is-01m97hexqskaffqks2jsrn2c7v
  - is-01m97heyf697ya5j495s9wzj0w
  - is-01m97hezeb5g9fmsxmq38m74d1
  - is-01m97hf0sdbrcrykjtetbwk7br
  - is-01m97hf1v07y8fjek4mqzqrt9g
  - is-01m97hf34jpzan0aygtdarfqw2
  - is-01m97hf4e3501nvwsjcyz3m487
  - is-01m97hf5mvdxswt19ef79j85wb
  - is-01m97jbj8c83qmf4yytx48fvs4
  - is-01m97jbjysmhtphj0xfv95gdsg
  - is-01m97jbktj9176d3dn567zw8np
  - is-01m97jbm7cs357kwafysr730yc
review: null
created_at: 2026-12-07T02:59:49.168Z
updated_at: 2026-12-07T17:30:08.349Z
closed_at: 2026-12-07T17:30:08.349Z
close_reason: "Merged into main at 97c2024 via PR #44 (Stack #39)"
resolution: null
duplicate_of: null
---
Add full Gemini Antigravity dialect adapter: ingest ~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl (PLANNER_RESPONSE and CHECKPOINT token usage, model, timestamps, tool calls) plus read-only SQLite enrichment from conversation_summaries.db for workspace_uris project mapping and parent_conversation_id subagent hierarchy (graceful JSONL-only fallback). Include docs/formats/antigravity.md contract, synthetic fixtures, expected.json, CLI goldens, and admission accounting.
