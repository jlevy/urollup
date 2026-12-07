---
type: is
id: is-01m97hezeb5g9fmsxmq38m74d1
title: "PR #44 A3: harden Antigravity SQLite summary reader, symlink containment, and Windows/UNC URIs"
kind: bug
status: closed
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:01:09.318Z
updated_at: 2026-12-07T06:04:30.791Z
closed_at: 2026-12-07T06:04:30.791Z
close_reason: "Fixed in 4981144 on feat/antigravity-adapter (PR #44); verified with clippy, memory_model, golden, e2e-results, parity, and MSRV 1.89."
resolution: null
duplicate_of: null
---
Review A (6216145196) finding A3 (High): enable SQLITE_DBCONFIG_DEFENSIVE + trusted_schema=OFF, check base table, bound rows/fields to discovered conversations, remove root.parent() escape, enforce symlink containment + canonical dedup, fix Windows verbatim/UNC SQLite URI encoding.
