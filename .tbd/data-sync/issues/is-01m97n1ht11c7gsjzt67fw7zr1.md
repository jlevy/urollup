---
type: is
id: is-01m97n1ht11c7gsjzt67fw7zr1
title: "PR #45 A5: classify dangling Codex symlink dirs and degrade unreadable paths in CLI explicit source"
kind: bug
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:43.680Z
updated_at: 2026-12-07T07:19:12.574Z
closed_at: 2026-12-07T07:19:12.574Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A5 (Medium): recognize dangling sessions/archived_sessions symlinks in classify_explicit_source and do not abort on discovery.unreadable when probing non-standard explicit dirs.
