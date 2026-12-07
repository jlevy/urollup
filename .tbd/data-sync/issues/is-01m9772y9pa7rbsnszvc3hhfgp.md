---
type: is
id: is-01m9772y9pa7rbsnszvc3hhfgp
title: Add Gemini Antigravity adapter and format contract
kind: feature
status: open
priority: 1
version: 1
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfw7st3tha6eybrx2nk9z6
created_at: 2026-12-07T02:59:49.168Z
updated_at: 2026-12-07T02:59:49.168Z
---
Add full Gemini Antigravity dialect adapter: ingest ~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl (PLANNER_RESPONSE and CHECKPOINT token usage, model, timestamps, tool calls) plus read-only SQLite enrichment from conversation_summaries.db for workspace_uris project mapping and parent_conversation_id subagent hierarchy (graceful JSONL-only fallback). Include docs/formats/antigravity.md contract, synthetic fixtures, expected.json, CLI goldens, and admission accounting.
