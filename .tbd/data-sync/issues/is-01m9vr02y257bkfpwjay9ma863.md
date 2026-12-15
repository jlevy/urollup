---
type: is
id: is-01m9vr02y257bkfpwjay9ma863
title: "PR #64 A1: Fix Claude pre-decode narrowing soundness gaps (non-project cwd, cross-dir subagents, exhausted window)"
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-1bd52d96@spud10.local
labels: []
dependencies: []
parent_id: is-01m9vr00q65w2yghxmcx6138pm
hold: null
hold_until: null
review: null
created_at: 2026-12-15T02:20:10.049Z
updated_at: 2026-12-15T11:25:02.173Z
started_at: 2026-12-15T10:03:59.582Z
closed_at: 2026-12-15T11:25:02.173Z
close_reason: "Fixed in cf828a88ac61b55f768d6156d0cb75f1427398d3 on PR #64; CI 16/16 passing (run 49523651018); disposition reply posted at https://github.com/jlevy/urollup/pull/64#issuecomment-7733225408"
resolution: null
duplicate_of: null
---
Severity: High. PR #64. Review: https://github.com/jlevy/urollup/pull/64#pullrequestreview-6342240163. Locations: crates/urollup/src/cli.rs:1338-1438.
