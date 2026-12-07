---
type: is
id: is-01m97hf34jpzan0aygtdarfqw2
title: "PR #44 A6: retain Thread::evidence on usage-free Antigravity transcripts"
kind: bug
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:01:13.104Z
updated_at: 2026-12-07T06:04:33.843Z
closed_at: 2026-12-07T06:04:33.843Z
close_reason: "Fixed in 4981144 on feat/antigravity-adapter (PR #44); verified with clippy, memory_model, golden, e2e-results, parity, and MSRV 1.89."
resolution: null
duplicate_of: null
---
Review A (6216145196) finding A6 (Medium): push EvidenceRef(slot, 0, 0) for usage-free transcripts so --session <path> resolves.
