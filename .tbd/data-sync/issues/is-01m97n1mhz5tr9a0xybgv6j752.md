---
type: is
id: is-01m97n1mhz5tr9a0xybgv6j752
title: "PR #45 A10: enforce TooSmall on RamBudget::Percent and 12 fractional digits in parse_decimal_bytes"
kind: task
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:46.494Z
updated_at: 2026-12-07T07:19:16.901Z
closed_at: 2026-12-07T07:19:16.901Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A10 (Suggestion): enforce rows_for_budget == 0 TooSmall on Percent and increase fractional precision to 12 digits.
