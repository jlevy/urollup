---
type: is
id: is-01m9vja6sa8pd7jjw8yyq7t03w
title: "PR #62 A5: Duplicated Antigravity worktree scanning leaks truncated UUID owners and ephemeral subagent leaf names"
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
created_at: 2026-12-15T00:40:50.201Z
updated_at: 2026-12-15T01:28:16.728Z
started_at: 2026-12-15T00:43:16.999Z
closed_at: 2026-12-15T01:28:16.728Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Medium. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters.rs:119,135-142, crates/urollup-core/src/adapters/antigravity.rs:1266-1295. Extract single pub(crate) classify_antigravity_worktree_segments helper scanning from 0, returning None from project_name_from_cwd for SubagentWorktree, and reuse normalized segments in workspace_from_uri.
