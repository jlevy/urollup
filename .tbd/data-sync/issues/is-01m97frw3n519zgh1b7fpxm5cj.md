---
type: is
id: is-01m97frw3n519zgh1b7fpxm5cj
title: "PR #40 C1: track per-worker earliest Err separately from done Vec in try_read_in_parallel"
kind: task
status: closed
priority: 3
version: 3
spec_path: docs/project/specs/active/plan-2026-09-16-scalable-ingestion.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01m3gvh6vhs5keehwyxd6r88vs
hold: null
hold_until: null
review: null
created_at: 2026-12-07T05:31:36.435Z
updated_at: 2026-12-28T05:40:59.492Z
started_at: 2026-12-27T23:37:16.453Z
closed_at: 2026-12-28T05:40:59.492Z
close_reason: "Merged in PR #68 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Deferred Low finding C1 from PR #40 Review C: on multi-worker runs with ascending weights, returning (Vec<(usize, U)>, Option<(usize, E)>) per worker avoids pushing uncharged Err entries into done when earlier indices fail with Stopped. Tracked for slice 7/8 (uro-6pi8).
