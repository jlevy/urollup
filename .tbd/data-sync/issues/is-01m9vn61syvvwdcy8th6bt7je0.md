---
type: is
id: is-01m9vn61syvvwdcy8th6bt7je0
title: "PR #63 A4: Avoid temporary Vec<AnalyticalId> in SelectorLookup::resolve canonical branch"
kind: bug
status: closed
priority: 3
version: 3
delegate: antigravity-27fa37cb@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vn57cyatmecjf9wrjbpqd4
hold: null
hold_until: null
review: null
created_at: 2026-12-15T01:30:59.761Z
updated_at: 2026-12-15T02:12:34.436Z
started_at: 2026-12-15T01:31:16.965Z
closed_at: 2026-12-15T02:12:34.436Z
close_reason: "Fixed in commit a6b7c0ee8cc2ebed9f557df0cc620303352a7210 on PR #63; CI run 49440911252 passed (16/16); dispositions posted at https://github.com/jlevy/urollup/pull/63#issuecomment-7720826790"
resolution: null
duplicate_of: null
---
PR #63 Review A (https://github.com/jlevy/urollup/pull/63#pullrequestreview-6342138845), severity Low (Suggestion). Location: crates/urollup-core/src/selection.rs:453-463. Insert directly into candidates without allocating an intermediate Vec<AnalyticalId>.
