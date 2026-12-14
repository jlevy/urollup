---
type: is
id: is-01m9tknwtt8gz0xtcd8y7jjzv5
title: "PR #60 A5: Coalesce ERASE_LINE and frame into a single write_all call"
kind: bug
status: closed
priority: 2
version: 3
delegate: antigravity-b25c3c60@macbookpro
labels: []
dependencies: []
parent_id: is-01m9tkn9gya9apc5nm01megsr7
hold: null
hold_until: null
review: null
created_at: 2026-12-14T15:45:27.385Z
updated_at: 2026-12-14T16:13:44.172Z
started_at: 2026-12-14T15:46:24.376Z
closed_at: 2026-12-14T16:13:44.172Z
close_reason: Fixed in 55d63e6a7d3079b1595db3620dd4115d5ab43b97; 16/16 CI checks passed (run 49328185599); dispositions posted at https://github.com/jlevy/urollup/pull/60#issuecomment-7705618055
resolution: null
duplicate_of: null
---
PR #60 Review A (https://github.com/jlevy/urollup/pull/60#pullrequestreview-6333941047) · Low · crates/urollup/src/progress_ticker.rs:125-135. Write ERASE_LINE and frame into one contiguous reusable buffer on LineState and emit with a single write_all call.
