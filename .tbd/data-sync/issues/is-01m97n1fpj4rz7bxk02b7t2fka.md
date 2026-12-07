---
type: is
id: is-01m97n1fpj4rz7bxk02b7t2fka
title: "PR #45 A1: fix ResolvedTimeZone::resolve(None) TZ=UTC on Windows and non-UTF8/padded TZ"
kind: bug
status: closed
priority: 0
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
review: null
created_at: 2026-12-07T07:03:41.520Z
updated_at: 2026-12-07T07:19:09.829Z
closed_at: 2026-12-07T07:19:09.829Z
close_reason: "Fixed in a359404c1e9034c793dbdea14e41f582b9ea2433 on feat/alpha-phase1a-coverage-robustness (PR #45); verified with clippy, MSRV 1.89, unit/bin/adapters/admission/memory_model tests, golden, and e2e-results."
resolution: null
duplicate_of: null
---
Review A (6216957304) A1 (Blocker): handle UTC/Etc/UTC/Etc/GMT in TZ env var on Windows, validate non-UTF8 and padded/whitespace TZ cleanly.
