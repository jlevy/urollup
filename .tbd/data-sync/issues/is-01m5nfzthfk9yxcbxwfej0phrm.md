---
type: is
id: is-01m5nfzthfk9yxcbxwfej0phrm
title: Narrow --current discovery to the selected session
kind: task
status: closed
priority: 2
version: 3
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
delegate: antigravity-1a51e3ed@spud10.local
labels:
  - performance
  - alpha
  - milestone-0.1
dependencies: []
parent_id: is-01m5nfwr7vgz75j01zt8p449kk
hold: null
hold_until: null
review: null
created_at: 2026-10-23T23:01:58.958Z
updated_at: 2026-12-28T05:41:00.146Z
started_at: 2026-12-27T23:37:21.302Z
closed_at: 2026-12-28T05:41:00.146Z
close_reason: "Merged in PR #70 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
report --current spends 2-5 seconds in discovery on the maintainer's corpus (about 19,000 log files) before narrowing to one session family, against the 1-second small-report target. Locate the current session's files from the agent's own layout (Claude Code project directory and session ID, Codex rollout name) before walking every root, falling back to the full walk only when needed; record timing in UROLLUP_STATS.
