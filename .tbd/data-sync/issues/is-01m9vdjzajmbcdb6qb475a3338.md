---
type: is
id: is-01m9vdjzajmbcdb6qb475a3338
title: Fix Antigravity repo worktree project attribution (worktrees/<project>/<branch>)
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-2ff888ce@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vdjxscsrwe1r4xfkn3ax8s
hold: null
hold_until: null
review: null
created_at: 2026-12-14T23:18:14.599Z
updated_at: 2026-12-28T05:40:58.219Z
started_at: 2026-12-14T23:18:23.946Z
closed_at: 2026-12-28T05:40:58.219Z
close_reason: "Merged in PR #62 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Distinguish Antigravity repo branch worktrees (.../antigravity/worktrees/<project>/<branch>) from isolated subagent worktrees (.../antigravity/worktrees/<parent-uuid>/subagent-*) in antigravity.rs and adapters.rs so repo worktrees and their subagents resolve to <project> instead of unknown.
