---
type: is
id: is-01m9tkff7maex2cx27x0ekkfg0
title: "PR #61 A1: Width-pass / render-pass invariant mismatch for header cells"
kind: bug
status: closed
priority: 2
version: 3
delegate: antigravity-66c39f8a@macbookpro
labels: []
dependencies: []
parent_id: is-01m9tkf5sed6ysgqjs166zhzt9
hold: null
hold_until: null
review: null
created_at: 2026-12-14T15:41:56.850Z
updated_at: 2026-12-14T16:09:10.087Z
started_at: 2026-12-14T15:42:30.496Z
closed_at: 2026-12-14T16:09:10.087Z
close_reason: "Fixed in PR #61 commit 2d36411f6ea3c01c93fade5985f6b2039052afc6; CI run 49326019882 passed (16/16); disposition reply posted at https://github.com/jlevy/urollup/pull/61#issuecomment-7705446662"
resolution: null
duplicate_of: null
---
PR #61 Review A (https://github.com/jlevy/urollup/pull/61#pullrequestreview-6333880419) — Severity: Medium. Location: crates/urollup/src/render.rs:317-329, 164-166. Table::write_to measures headers using full width without setting plus_overhang while rendering headers through write_table_row -> Cell::write_padded, which calls has_numeric_trailing_plus.
