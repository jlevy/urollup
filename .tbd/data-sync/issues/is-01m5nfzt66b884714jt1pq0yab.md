---
type: is
id: is-01m5nfzt66b884714jt1pq0yab
title: Add --agent selection
kind: task
status: closed
priority: 2
version: 3
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels:
  - cli
  - alpha
  - milestone-0.1
dependencies: []
parent_id: is-01m5nfwr7vgz75j01zt8p449kk
review: null
created_at: 2026-10-23T23:01:58.597Z
updated_at: 2026-12-07T09:39:21.504Z
closed_at: 2026-12-07T09:39:21.504Z
close_reason: "Implemented and approved in PR #48 (commit 2fa7715, Review C approved)"
resolution: null
duplicate_of: null
---
Split out of uro-feyo for the alpha: --agent claude|codex (repeatable, union) filters report, daily and sessions to one agent's sources and rows without --no-default-sources gymnastics. The rest of uro-feyo (--sessions-from, --latest, --project, --cwd, --whole-sessions) stays in milestone 0.5. Scope confirmed by the alpha selection decision bead.

## Notes

2026-11-14: the draft Cursor branch cursor-state-adapter already implements a repeatable, comma-delimited --agent flag inside its WIP Cursor commit e801c7c (69 commits behind main). Lift the CLI part and its goldens (2ecf386) rather than reimplementing; leave the Cursor reader behind.
