---
type: is
id: is-01m9tknxrqejqrnw16st8fb85v
title: "PR #60 A7: Avoid duplicate BTreeMap lookup in roots::record_file"
kind: bug
status: closed
priority: 3
version: 3
delegate: antigravity-b25c3c60@macbookpro
labels: []
dependencies: []
parent_id: is-01m9tkn9gya9apc5nm01megsr7
hold: null
hold_until: null
review: null
created_at: 2026-12-14T15:45:28.343Z
updated_at: 2026-12-14T16:13:44.187Z
started_at: 2026-12-14T15:46:24.995Z
closed_at: 2026-12-14T16:13:44.187Z
close_reason: Fixed in 55d63e6a7d3079b1595db3620dd4115d5ab43b97; 16/16 CI checks passed (run 49328185599); dispositions posted at https://github.com/jlevy/urollup/pull/60#issuecomment-7705618055
resolution: null
duplicate_of: null
---
PR #60 Review A (https://github.com/jlevy/urollup/pull/60#pullrequestreview-6333941047) · Suggestion · crates/urollup-core/src/sources/roots.rs:318-322. Use entry(locator).or_insert_with(...) to track is_new in a single BTreeMap lookup.
