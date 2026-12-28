---
type: is
id: is-01mawxry7pr8atsrags94fkh3z
title: Expose source_path, source_paths, parent_thread, parent_session, and opt-in --with-meta in sessions output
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
created_at: 2026-12-27T23:36:03.572Z
updated_at: 2026-12-28T05:41:00.420Z
started_at: 2026-12-28T00:18:17.644Z
closed_at: 2026-12-28T05:41:00.420Z
close_reason: "Merged in PR #71 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Layer 8 (Issue #66 §2): expose source_path, source_paths, parent_thread, parent_session on SessionRow, plus strictly opt-in --with-meta (title, first_prompt, cwd) via bounded post-selection peek.

## Notes

Implemented on PR #71 (feat/sessions-metadata-and-composable-inputs), CI 16/16 green.
