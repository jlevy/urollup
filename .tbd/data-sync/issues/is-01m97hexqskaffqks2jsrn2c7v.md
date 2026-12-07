---
type: is
id: is-01m97hexqskaffqks2jsrn2c7v
title: "PR #44 A1: surface Antigravity admission refusals as CapacityExceeded instead of VisitorStopped"
kind: bug
status: closed
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:01:07.569Z
updated_at: 2026-12-07T06:04:29.131Z
closed_at: 2026-12-07T06:04:29.131Z
close_reason: "Fixed in 4981144 on feat/antigravity-adapter (PR #44); verified with clippy, memory_model, golden, e2e-results, parity, and MSRV 1.89."
resolution: null
duplicate_of: null
---
Review A (6216145196) finding A1 (High): check admission.refusal() before propagating AdapterError::Read in decode_source and after try_read_in_parallel.
