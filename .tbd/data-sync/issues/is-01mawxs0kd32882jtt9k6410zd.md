---
type: is
id: is-01mawxs0kd32882jtt9k6410zd
title: Add UROLLUP_EXTRA_SOURCES and document multi-host / remote-VM --source workflow
kind: feature
status: closed
priority: 2
version: 5
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-27T23:36:05.992Z
updated_at: 2026-12-28T05:41:00.436Z
started_at: 2026-12-28T00:18:18.819Z
closed_at: 2026-12-28T05:41:00.436Z
close_reason: "Merged in PR #71 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Layer 8 (Issue #66 §6): parse additive UROLLUP_EXTRA_SOURCES path list (skipped under --no-default-sources) and document rsync + --source + UROLLUP_EXTRA_SOURCES workflow in README, docs/usage-analysis.md, and SKILL.md.

## Notes

Implemented on PR #71 (feat/sessions-metadata-and-composable-inputs), CI 16/16 green.
