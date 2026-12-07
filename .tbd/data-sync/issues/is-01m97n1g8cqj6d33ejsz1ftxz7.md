---
type: is
id: is-01m97n1g8cqj6d33ejsz1ftxz7
title: "PR #45 A2: prevent multi-agent threadless gap and unowned_excluded leakage under --session"
kind: bug
status: closed
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:42.090Z
updated_at: 2026-12-07T07:19:10.524Z
closed_at: 2026-12-07T07:19:10.524Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A2 (High): skip untouched sources in aggregate_totals under !all and use SessionIndex / agent matching so release_discovery() never drops threadless gaps or diagnostics for empty selected threads.
