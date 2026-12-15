---
type: is
id: is-01m9vjakdw471v6z5x51hh580m
title: "PR #62 A8: Match Users case-insensitively on Windows drive paths in is_home_prefix"
kind: task
status: closed
priority: 3
version: 3
delegate: antigravity-5301c355@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vj8sc4fdz16sft263ahd2t
hold: null
hold_until: null
review: null
created_at: 2026-12-15T00:41:03.129Z
updated_at: 2026-12-15T01:28:16.772Z
started_at: 2026-12-15T00:43:24.374Z
closed_at: 2026-12-15T01:28:16.772Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Suggestion. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters.rs:40-46. Match Users with eq_ignore_ascii_case on Windows drive paths.
