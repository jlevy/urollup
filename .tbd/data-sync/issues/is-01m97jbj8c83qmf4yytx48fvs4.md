---
type: is
id: is-01m97jbj8c83qmf4yytx48fvs4
title: "PR #44 B1: charge Antigravity summary metadata via try_charge so budget refusals return CapacityError"
kind: bug
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m9772y9pa7rbsnszvc3hhfgp
review: null
created_at: 2026-12-07T06:16:46.063Z
updated_at: 2026-12-07T06:23:38.505Z
closed_at: 2026-12-07T06:23:38.505Z
close_reason: "Fixed in dd81f2ba92209157cf17f38f37555a860c2cdb90 on feat/antigravity-adapter (PR #44); verified with clippy, MSRV 1.89, antigravity unit tests, and memory_model (including SQLite conversation_summaries.db)."
resolution: null
duplicate_of: null
---
Review B (6216447230) finding B1 (Medium): use admission.try_charge incrementally per retained summary row instead of decoding.charge so summary-metadata refusals return AdapterError::Capacity instead of SourceReadError::Stopped.
