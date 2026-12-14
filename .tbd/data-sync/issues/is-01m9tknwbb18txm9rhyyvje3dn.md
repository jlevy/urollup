---
type: is
id: is-01m9tknwbb18txm9rhyyvje3dn
title: "PR #60 A4: Fix half-up rounding unit promotion in human_bytes and decode_rates"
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
created_at: 2026-12-14T15:45:26.889Z
updated_at: 2026-12-14T16:13:44.165Z
started_at: 2026-12-14T15:46:24.071Z
closed_at: 2026-12-14T16:13:44.165Z
close_reason: Fixed in 55d63e6a7d3079b1595db3620dd4115d5ab43b97; 16/16 CI checks passed (run 49328185599); dispositions posted at https://github.com/jlevy/urollup/pull/60#issuecomment-7705618055
resolution: null
duplicate_of: null
---
PR #60 Review A (https://github.com/jlevy/urollup/pull/60#pullrequestreview-6333941047) · Low · crates/urollup/src/progress_line.rs:280-303,363-367. Promote rounded 1024 KiB/MiB/GiB and 1024.0 MiB/s to 1.0 of next unit and add boundary unit tests.
