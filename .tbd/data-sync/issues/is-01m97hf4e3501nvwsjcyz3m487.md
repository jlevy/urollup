---
type: is
id: is-01m97hf4e3501nvwsjcyz3m487
title: "PR #44 A7: fast-path explicit Antigravity brain/ and conversation directories in CLI classification"
kind: bug
status: closed
priority: 3
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:01:14.433Z
updated_at: 2026-12-07T06:04:34.670Z
closed_at: 2026-12-07T06:04:34.670Z
close_reason: "Fixed in 4981144 on feat/antigravity-adapter (PR #44); verified with clippy, memory_model, golden, e2e-results, parity, and MSRV 1.89."
resolution: null
duplicate_of: null
---
Review A (6216145196) finding A7 (Low): classify explicit brain/ and .system_generated/logs dirs without unpruned walk over scratch/.
