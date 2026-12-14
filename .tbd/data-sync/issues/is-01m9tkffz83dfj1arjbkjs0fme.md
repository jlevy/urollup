---
type: is
id: is-01m9tkffz83dfj1arjbkjs0fme
title: "PR #61 A3: Missing unit-test coverage for has_numeric_trailing_plus and overhang edge cases"
kind: bug
status: closed
priority: 3
version: 3
delegate: antigravity-66c39f8a@macbookpro
labels: []
dependencies: []
parent_id: is-01m9tkf5sed6ysgqjs166zhzt9
hold: null
hold_until: null
review: null
created_at: 2026-12-14T15:41:57.608Z
updated_at: 2026-12-14T16:09:10.105Z
started_at: 2026-12-14T15:42:31.163Z
closed_at: 2026-12-14T16:09:10.105Z
close_reason: "Fixed in PR #61 commit 2d36411f6ea3c01c93fade5985f6b2039052afc6; CI run 49326019882 passed (16/16); disposition reply posted at https://github.com/jlevy/urollup/pull/61#issuecomment-7705446662"
resolution: null
duplicate_of: null
---
PR #61 Review A (https://github.com/jlevy/urollup/pull/61#pullrequestreview-6333880419) — Severity: Low. Location: crates/urollup/src/render.rs:3876-3961. Add unit-test coverage for left-aligned '+', non-numeric right-aligned '+', header wider than numeric body with '+', empty cell in plus_overhang middle column, scaled token/percentage '+', and multi-currency partial costs.
