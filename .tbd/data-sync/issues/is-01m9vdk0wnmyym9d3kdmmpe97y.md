---
type: is
id: is-01m9vdk0wnmyym9d3kdmmpe97y
title: Inherit parent project for Claude subagents running in subdirectories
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
created_at: 2026-12-14T23:18:16.203Z
updated_at: 2026-12-28T05:40:58.228Z
started_at: 2026-12-14T23:18:25.126Z
closed_at: 2026-12-28T05:40:58.228Z
close_reason: "Merged in PR #62 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
In claude_project.rs thread_graph, inherit the parent thread's project when a spawned Claude subagent runs in a subdirectory of its parent's cwd (or lacks a cwd/project of its own), without increasing ParsedRecord memory footprint.
