---
type: is
id: is-01mawxrzc7c99rvwfj432kp6m9
title: Add --sessions-from, --sources-from, and per-selector time bounds for composable pipelines
kind: feature
status: closed
priority: 1
version: 5
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-27T23:36:04.741Z
updated_at: 2026-12-28T05:41:00.430Z
started_at: 2026-12-28T00:18:18.297Z
closed_at: 2026-12-28T05:41:00.430Z
close_reason: "Merged in PR #71 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Layer 8 (Issue #66 §3): add --sessions-from <file|-> and --sources-from <file|-> (ignoring blanks/# comments, injectable stdin), plus optional tab-delimited per-selector time bounds (<selector>\t<since>\t<until>) via RequestFilter.per_thread.

## Notes

Implemented on PR #71 (feat/sessions-metadata-and-composable-inputs), CI 16/16 green.
