---
type: is
id: is-01m97n1kzf5zd850cbmftkapgg
title: "PR #45 A9: use saturating excluded-token sums on gaps and set occurrences on Antigravity malformed-line"
kind: bug
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:45.900Z
updated_at: 2026-12-07T07:19:15.904Z
closed_at: 2026-12-07T07:19:15.904Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A9 (Low): keep gap excluded_tokens saturating and pass .with_occurrences(malformed_count) on Antigravity MalformedLine.
