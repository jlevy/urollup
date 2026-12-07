---
type: is
id: is-01m97hf5mvdxswt19ef79j85wb
title: "PR #44 A8: sort Antigravity filter_discovery by (root, locator) and handle Windows/query workspace URIs"
kind: bug
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:01:15.674Z
updated_at: 2026-12-07T06:04:35.476Z
closed_at: 2026-12-07T06:04:35.476Z
close_reason: "Fixed in 4981144 on feat/antigravity-adapter (PR #44); verified with clippy, memory_model, golden, e2e-results, parity, and MSRV 1.89."
resolution: null
duplicate_of: null
---
Review A (6216145196) finding A8 (Low): sort Discovery::sources by (&root, &locator) and strip ?/# + split on / and \ in project_from_uri.
