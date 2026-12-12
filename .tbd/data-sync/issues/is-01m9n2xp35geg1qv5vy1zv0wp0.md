---
type: is
id: is-01m9n2xp35geg1qv5vy1zv0wp0
title: Assert long_context is None on OpenAiPriority::Exact in builtin pricing
kind: task
status: open
priority: 3
version: 1
labels: []
dependencies: []
created_at: 2026-12-12T12:16:24.676Z
updated_at: 2026-12-12T12:16:24.676Z
---
Follow-up from PR #58 Review A (A1, Low): assert spec.long_context.is_none() in the OpenAiPriority::Exact arm of push_openai in crates/urollup-core/src/accounting/pricing/builtin.rs so future catalog refreshes cannot silently drop >272K priority rows.
