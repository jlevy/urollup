---
type: is
id: is-01m97n1ke5c71fs50ccnr00n7d
title: "PR #45 A8: emit source-incomplete when Claude .meta.json sidecar is a non-regular file or symlink"
kind: bug
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:45.348Z
updated_at: 2026-12-07T07:19:15.198Z
closed_at: 2026-12-07T07:19:15.198Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A8 (Low): distinguish NotFound from non-regular/symlink sidecar in read_subagent_meta_with_limit so symlink/FIFO sidecars emit source-incomplete.
