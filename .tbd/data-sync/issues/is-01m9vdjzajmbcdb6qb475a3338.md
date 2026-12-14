---
type: is
id: is-01m9vdjzajmbcdb6qb475a3338
title: Fix Antigravity repo worktree project attribution (worktrees/<project>/<branch>)
kind: bug
status: in_progress
priority: 1
version: 2
delegate: antigravity-2ff888ce@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vdjxscsrwe1r4xfkn3ax8s
hold: null
hold_until: null
created_at: 2026-12-14T23:18:14.599Z
updated_at: 2026-12-14T23:18:23.950Z
started_at: 2026-12-14T23:18:23.946Z
---
Distinguish Antigravity repo branch worktrees (.../antigravity/worktrees/<project>/<branch>) from isolated subagent worktrees (.../antigravity/worktrees/<parent-uuid>/subagent-*) in antigravity.rs and adapters.rs so repo worktrees and their subagents resolve to <project> instead of unknown.
