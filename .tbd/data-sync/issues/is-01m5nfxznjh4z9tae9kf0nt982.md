---
type: is
id: is-01m5nfxznjh4z9tae9kf0nt982
title: Keep the latest Codex turn context for counters after a context without turn_id
kind: bug
status: closed
priority: 3
version: 3
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
delegate: antigravity-1a51e3ed@spud10.local
labels:
  - correctness
  - alpha
  - milestone-0.1
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
hold: null
hold_until: null
review: null
created_at: 2026-10-23T23:00:58.673Z
updated_at: 2026-12-28T05:40:59.427Z
started_at: 2026-12-27T23:37:13.304Z
closed_at: 2026-12-28T05:40:59.427Z
close_reason: "Merged in PR #68 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Turn contexts are stored only by ID (codex_rollout.rs:1990) and current_turn = *turn_id (2003) resets to None, so every counter after a pre-0.100 turn_context without turn_id reports model and effort unknown; token totals are unaffected. docs/formats/codex.md says a counter takes the latest turn_context with a turn_id. Fix: keep the latest context for attribution even without an ID, and align the format doc.
