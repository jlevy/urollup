---
type: is
id: is-01m9wraewp1pstgfbc85qjas9y
title: "PR #64 B4: Fix SessionIndex::select scope vs --project filter ordering"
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
created_at: 2026-12-15T11:45:04.405Z
updated_at: 2026-12-15T12:24:37.124Z
started_at: 2026-12-15T11:58:08.136Z
closed_at: 2026-12-15T12:24:37.124Z
close_reason: Fixed in 09e4cce1f0d73916d5ac6544fff291b24707b022; verified locally and in CI run 49536003392.
resolution: null
duplicate_of: null
---
Medium. PR #64 Review B (https://github.com/jlevy/urollup/pull/64#pullrequestreview-6350223578). crates/urollup-core/src/selection.rs:273-311. Intersecting query.projects before expanding with_descendants drops cross-project child threads under --session P --scope descendants --project child_proj and makes --project P --scope descendants a no-op.
