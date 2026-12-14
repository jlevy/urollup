---
type: is
id: is-01m9tknvzwzthhbx0p7vfjzayp
title: "PR #60 A3: Query stderr own terminal fd in probe_terminal_width instead of /dev/tty"
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-b25c3c60@macbookpro
labels: []
dependencies: []
parent_id: is-01m9tkn9gya9apc5nm01megsr7
hold: null
hold_until: null
review: null
created_at: 2026-12-14T15:45:26.523Z
updated_at: 2026-12-14T16:13:44.155Z
started_at: 2026-12-14T15:46:23.772Z
closed_at: 2026-12-14T16:13:44.155Z
close_reason: Fixed in 55d63e6a7d3079b1595db3620dd4115d5ab43b97; 16/16 CI checks passed (run 49328185599); dispositions posted at https://github.com/jlevy/urollup/pull/60#issuecomment-7705618055
resolution: null
duplicate_of: null
---
PR #60 Review A (https://github.com/jlevy/urollup/pull/60#pullrequestreview-6333941047) · Medium · crates/urollup/src/progress_ticker.rs:85-106. Clone stderr fd via safe std::os::fd::AsFd and pass Stdio::from(owned_fd) to stty size instead of opening /dev/tty.
