---
type: is
id: is-01m9wrae3dmj8ggvf55x93yzmp
title: "PR #64 B2: Remove unsound Claude pre-decode project dropping (nested progress cwd, multi-session subagents, .meta.json)"
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-17e529e1@spud10.local
labels: []
dependencies: []
parent_id: is-01m9wra0dd6y8k8cyd9sw0ekem
hold: null
hold_until: null
review: null
created_at: 2026-12-15T11:45:03.596Z
updated_at: 2026-12-15T12:24:36.040Z
started_at: 2026-12-15T11:54:58.366Z
closed_at: 2026-12-15T12:24:36.040Z
close_reason: Fixed in 1eb53ca5483f59521692bc043af4eb315a87b06f; verified locally and in CI run 49536003392.
resolution: null
duplicate_of: null
---
High. PR #64 Review B (https://github.com/jlevy/urollup/pull/64#pullrequestreview-6350223578). crates/urollup/src/cli.rs:1384-1507. Claude peeking misses nested progress data.message.cwd, exits early on copied-then-continued multi-session subagents, and ignores .meta.json cross-session toolUseId spawn links.
