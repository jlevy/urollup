---
type: is
id: is-01m9n2xpr6jn9gdaef679hxn9b
title: Add unit test guarding against date gaps in multi-interval built-in pricing models
kind: task
status: closed
priority: 3
version: 4
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-12T12:16:25.349Z
updated_at: 2026-12-28T05:40:59.141Z
started_at: 2026-12-27T23:36:57.148Z
closed_at: 2026-12-28T05:40:59.141Z
close_reason: "Merged in PR #67 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Follow-up from PR #58 Review A (A3, Low): add a unit test over builtin_rows() grouping by (row.key, row.input_over) and asserting contiguous effective_until == Some(next.effective_from) across every adjacent pair and effective_until.is_none() on the final row of each base band.
