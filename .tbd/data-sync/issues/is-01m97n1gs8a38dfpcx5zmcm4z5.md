---
type: is
id: is-01m97n1gs8a38dfpcx5zmcm4z5
title: "PR #45 A3: check Claude raw token plausibility before advisor checked_add"
kind: bug
status: closed
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:42.630Z
updated_at: 2026-12-07T07:19:11.106Z
closed_at: 2026-12-07T07:19:11.106Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A3 (High): check raw record + advisor token counts against MAX_PLAUSIBLE_TOKENS before claude_usage checked_add so huge advisor counts degrade instead of aborting.
