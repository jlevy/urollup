---
type: is
id: is-01m9tkntxq1rdr9qp5wqvq5trr
title: "PR #60 A1: Strengthen three CLI progress tests"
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
created_at: 2026-12-14T15:45:25.430Z
updated_at: 2026-12-14T16:13:44.118Z
started_at: 2026-12-14T15:46:23.177Z
closed_at: 2026-12-14T16:13:44.118Z
close_reason: Fixed in 55d63e6a7d3079b1595db3620dd4115d5ab43b97; 16/16 CI checks passed (run 49328185599); dispositions posted at https://github.com/jlevy/urollup/pull/60#issuecomment-7705618055
resolution: null
duplicate_of: null
---
PR #60 Review A (https://github.com/jlevy/urollup/pull/60#pullrequestreview-6333941047) · Medium · crates/urollup/src/cli.rs:517-522,2338-2500. Make machine_output_is_plain_and_suppresses_progress, interactive_table_progress_is_stderr_only_and_cleans_up, and progress_cleans_up_before_runtime_diagnostics deterministically assert drawn frames, cleanup before diagnostics, and non-trivial stderr suppression.
