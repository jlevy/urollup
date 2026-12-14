---
type: is
id: is-01m9r2cdxynrt18b0kn9m050v3
title: Hang trailing '+' suffix past right-aligned numeric table columns
kind: task
status: closed
priority: 2
version: 4
delegate: antigravity-2ff888ce@spud10.local
labels: []
dependencies: []
hold: null
hold_until: null
review: null
created_at: 2026-12-13T16:04:42.557Z
updated_at: 2026-12-14T16:10:33.244Z
started_at: 2026-12-13T16:04:43.146Z
closed_at: 2026-12-14T16:10:33.244Z
close_reason: "Merged PR #61 (2d36411, merge commit on main) with Review A findings A1-A4 fixed and 16/16 CI green."
resolution: null
duplicate_of: null
---
In terminal tables (crates/urollup/src/render.rs), place any trailing '+' lower-bound marker (such as partial costs like $1,234.56+) in a 1-column overhang slot after the right-aligned column width so all numeric values and decimal points remain vertically right-aligned across rows.

## Notes

Implemented in PR #61: https://github.com/jlevy/urollup/pull/61
