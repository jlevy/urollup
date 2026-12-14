---
type: is
id: is-01m9tkffm00wb9hqcwnk4j1p4v
title: "PR #61 A2: has_numeric_trailing_plus matches non-numeric strings ending in K/M/B/T/% without a digit"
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
created_at: 2026-12-14T15:41:57.247Z
updated_at: 2026-12-14T16:09:10.099Z
started_at: 2026-12-14T15:42:30.841Z
closed_at: 2026-12-14T16:09:10.099Z
close_reason: "Fixed in PR #61 commit 2d36411f6ea3c01c93fade5985f6b2039052afc6; CI run 49326019882 passed (16/16); disposition reply posted at https://github.com/jlevy/urollup/pull/61#issuecomment-7705446662"
resolution: null
duplicate_of: null
---
PR #61 Review A (https://github.com/jlevy/urollup/pull/61#pullrequestreview-6333880419) — Severity: Medium. Location: crates/urollup/src/render.rs:136-148. Require a trailing ASCII digit after stripping at most one optional unit suffix (K, M, B, T, %).
