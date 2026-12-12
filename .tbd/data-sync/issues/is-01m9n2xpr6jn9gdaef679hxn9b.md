---
type: is
id: is-01m9n2xpr6jn9gdaef679hxn9b
title: Add unit test guarding against date gaps in multi-interval built-in pricing models
kind: task
status: open
priority: 3
version: 1
labels: []
dependencies: []
created_at: 2026-12-12T12:16:25.349Z
updated_at: 2026-12-12T12:16:25.349Z
---
Follow-up from PR #58 Review A (A3, Low): add a unit test over builtin_rows() grouping by (row.key, row.input_over) and asserting contiguous effective_until == Some(next.effective_from) across every adjacent pair and effective_until.is_none() on the final row of each base band.
