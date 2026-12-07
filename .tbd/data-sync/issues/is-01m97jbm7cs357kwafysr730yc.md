---
type: is
id: is-01m97jbm7cs357kwafysr730yc
title: "PR #44 B4: handle --source . inside brain/ and skip ./.. in project_from_uri"
kind: task
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:16:48.107Z
updated_at: 2026-12-07T06:23:39.991Z
closed_at: 2026-12-07T06:23:39.991Z
close_reason: "Fixed in dd81f2ba92209157cf17f38f37555a860c2cdb90 on feat/antigravity-adapter (PR #44); verified with clippy, MSRV 1.89, antigravity unit tests, and memory_model (including SQLite conversation_summaries.db)."
resolution: null
duplicate_of: null
---
Review B (6216447230) finding B4 (Low): check canonicalized file_name() == brain in cli.rs and skip . and .. segments in project_from_uri.
