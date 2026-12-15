---
type: is
id: is-01m9wraeg7yr41cdzgsh0dtntf
title: "PR #64 B3: Preserve Claude corpus-wide uuid/message.id dedup and nested-copy diagnostics under --project"
kind: bug
status: closed
priority: 2
version: 3
delegate: antigravity-17e529e1@spud10.local
labels: []
dependencies: []
parent_id: is-01m9wra0dd6y8k8cyd9sw0ekem
hold: null
hold_until: null
review: null
created_at: 2026-12-15T11:45:04.006Z
updated_at: 2026-12-15T12:24:36.055Z
started_at: 2026-12-15T11:54:58.939Z
closed_at: 2026-12-15T12:24:36.055Z
close_reason: Fixed in 1eb53ca5483f59521692bc043af4eb315a87b06f; verified locally and in CI run 49536003392.
resolution: null
duplicate_of: null
---
Medium. PR #64 Review B (https://github.com/jlevy/urollup/pull/64#pullrequestreview-6350223578). crates/urollup/src/cli.rs:1384-1433 vs claude_project.rs. Dropping non-matching Claude files breaks corpus-wide uuid/message.id ownership deduplication and emits spurious claude-nested-copy-without-original diagnostics.
