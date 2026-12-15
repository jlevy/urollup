---
type: is
id: is-01m9vja1p9xajyetwveq0r6y65
title: "PR #62 A4: Antigravity repo branch worktrees named subagent-* misclassified as subagent worktrees"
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
created_at: 2026-12-15T00:40:44.995Z
updated_at: 2026-12-15T01:28:16.695Z
started_at: 2026-12-15T00:43:14.651Z
closed_at: 2026-12-15T01:28:16.695Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Medium. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters.rs:82-85, crates/urollup-core/src/adapters/antigravity.rs:1284-1292. Classify worktrees/<owner>/<leaf> as subagent worktree only when owner looks like a UUID (option 1) and update docs/formats/antigravity.md.
