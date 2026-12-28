---
type: is
id: is-01mawxrvvc2s5rx0wh683c77gm
title: Add --project and --exclude-project glob matching with sound pre-decode narrowing
kind: feature
status: closed
priority: 1
version: 6
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01mawxry7pr8atsrags94fkh3z
  - type: blocks
    target: is-01mawxrzc7c99rvwfj432kp6m9
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-27T23:36:01.131Z
updated_at: 2026-12-28T05:41:00.104Z
started_at: 2026-12-27T23:37:18.115Z
closed_at: 2026-12-28T05:41:00.104Z
close_reason: "Merged in PR #70 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Layer 7 (Issue #66 §1): zero-dep iterative */? glob matching for --project and new --exclude-project across report, daily, sessions, SelectionQuery, QueryMetadata, renderers, and component-preserving pre-decode narrowing.

## Notes

Implemented on PR #70 (feat/discovery-cache-and-filtering), CI 16/16 green.
