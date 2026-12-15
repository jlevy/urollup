---
type: is
id: is-01m9vj9jk1ta9f45er20rktvz7
title: "PR #62 A1: Multi-hop Claude subagent inheritance returns un-inherited parent subdir when grandchild lacks cwd"
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-5301c355@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vj8sc4fdz16sft263ahd2t
hold: null
hold_until: null
review: null
created_at: 2026-12-15T00:40:29.533Z
updated_at: 2026-12-15T01:28:16.507Z
started_at: 2026-12-15T00:43:07.537Z
closed_at: 2026-12-15T01:28:16.507Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Medium. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters/claude_project.rs:2373-2412. Track active (effective_project, effective_cwd) walking upward instead of breaking early when own_project is None.
