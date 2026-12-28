---
type: is
id: is-01m9n2xp35geg1qv5vy1zv0wp0
title: Assert long_context is None on OpenAiPriority::Exact in builtin pricing
kind: task
status: closed
priority: 3
version: 4
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-12T12:16:24.676Z
updated_at: 2026-12-28T05:40:59.134Z
started_at: 2026-12-27T23:36:56.762Z
closed_at: 2026-12-28T05:40:59.134Z
close_reason: "Merged in PR #67 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Follow-up from PR #58 Review A (A1, Low): assert spec.long_context.is_none() in the OpenAiPriority::Exact arm of push_openai in crates/urollup-core/src/accounting/pricing/builtin.rs so future catalog refreshes cannot silently drop >272K priority rows.
