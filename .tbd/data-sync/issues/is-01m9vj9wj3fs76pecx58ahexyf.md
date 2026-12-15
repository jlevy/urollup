---
type: is
id: is-01m9vj9wj3fs76pecx58ahexyf
title: "PR #62 A3: path_is_descendant treats Windows drive roots as valid non-root ancestors"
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
created_at: 2026-12-15T00:40:39.746Z
updated_at: 2026-12-15T01:28:16.682Z
started_at: 2026-12-15T00:43:12.227Z
closed_at: 2026-12-15T01:28:16.682Z
close_reason: "Fixed in commit 2e6971930edfff81589ff8610c27b91973962a0b on PR #62; CI run 49435105072 passed (16/16 checks); disposition reply posted at https://github.com/jlevy/urollup/pull/62#issuecomment-7719951385."
resolution: null
duplicate_of: null
---
Severity: Medium. PR #62 Review A (https://github.com/jlevy/urollup/pull/62#pullrequestreview-6342171544). Location: crates/urollup-core/src/adapters.rs:90-106. Reject single-segment Windows drive roots (ancestor_segs.len() == 1 && is_windows_drive(ancestor_segs[0])).
