---
type: is
id: is-01m97jbjysmhtphj0xfv95gdsg
title: "PR #44 B2: emit empty URI authority (file:////) for UNC and // SQLite paths"
kind: bug
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:16:46.808Z
updated_at: 2026-12-07T06:23:39.041Z
closed_at: 2026-12-07T06:23:39.041Z
close_reason: "Fixed in dd81f2ba92209157cf17f38f37555a860c2cdb90 on feat/antigravity-adapter (PR #44); verified with clippy, MSRV 1.89, antigravity unit tests, and memory_model (including SQLite conversation_summaries.db)."
resolution: null
duplicate_of: null
---
Review B (6216447230) finding B2 (Medium): bundled SQLite without SQLITE_ALLOW_URI_AUTHORITY rejects file://server/share/...; emit ////server/share/... (file:////server/share/...?immutable=1).
