---
type: is
id: is-01m97n1jw7j19gh7m131nyv0yx
title: "PR #45 A7: check file_type().is_symlink() for dangling Codex rollout_roots"
kind: bug
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:44.773Z
updated_at: 2026-12-07T07:19:14.287Z
closed_at: 2026-12-07T07:19:14.287Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A7 (Medium): only treat dangling symlinks (not stray regular files named sessions/archived_sessions) as dangling Codex roots.
