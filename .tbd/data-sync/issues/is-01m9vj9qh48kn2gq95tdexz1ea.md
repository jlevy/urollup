---
type: is
id: is-01m9vj9qh48kn2gq95tdexz1ea
title: "PR #62 A2: Claude admission cost model does not charge new thread_graph structures and keeps them live"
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
created_at: 2026-12-15T00:40:34.464Z
updated_at: 2026-12-15T01:28:16.655Z
started_at: 2026-12-15T00:43:09.927Z
closed_at: 2026-12-15T01:28:16.655Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Medium. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters/claude_project.rs:219-287, 2332-2412. Drop cwd_by_thread and parent_by_child before allocating ids/threads, charge them and inherited_projects (plus inherited project string retention for cwd-less subagents), and add a subagent-inheritance case to tests/memory_model.rs.
