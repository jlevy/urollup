---
type: is
id: is-01m9vn5y143zcpemqr0y49m4ck
title: "PR #63 A3: Add unit tests for canonical-path fallback, Claude disambiguation, error parity, cross-agent current, and thr- fallback"
kind: bug
status: closed
priority: 2
version: 3
delegate: antigravity-27fa37cb@macbookpro
labels: []
dependencies: []
parent_id: is-01m9vn57cyatmecjf9wrjbpqd4
hold: null
hold_until: null
review: null
created_at: 2026-12-15T01:30:55.882Z
updated_at: 2026-12-15T02:12:34.396Z
started_at: 2026-12-15T01:31:15.649Z
closed_at: 2026-12-15T02:12:34.396Z
close_reason: "Fixed in commit a6b7c0ee8cc2ebed9f557df0cc620303352a7210 on PR #63; CI run 49440911252 passed (16/16); dispositions posted at https://github.com/jlevy/urollup/pull/63#issuecomment-7720826790"
resolution: null
duplicate_of: null
---
PR #63 Review A (https://github.com/jlevy/urollup/pull/63#pullrequestreview-6342138845), severity Medium. Location: crates/urollup-core/src/selection.rs:989-1041, crates/urollup/src/cli.rs:3777-3827. Add parity tests covering canonical_map fallback (non-canonical .. and symlink), Claude by_path_only disambiguation via SelectorLookup, UnknownSelector/AmbiguousSelector via SelectorLookup, cross-agent --current filtering in CatalogIndex, and mixed-batch unmatched thr- fallback returning Ok(false).
