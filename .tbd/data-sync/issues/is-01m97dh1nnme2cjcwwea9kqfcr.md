---
type: is
id: is-01m97dh1nnme2cjcwwea9kqfcr
title: "PR #41 A6: avoid pre-sizing transcript_rows NativeThread vector to 1 + 2*records before its charge"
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
created_at: 2026-12-07T04:52:22.835Z
updated_at: 2026-12-28T05:40:59.473Z
started_at: 2026-12-27T23:37:15.470Z
closed_at: 2026-12-28T05:40:59.473Z
close_reason: "Merged in PR #68 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Deferred suggestion A6 from PR #41 Review A: transcript_rows allocates Vec<NativeThread> with capacity 1 + 2 * records before its charge (covered by the slot's 16 MiB line allowance up to ~699k records per transcript). Deduplicate with a small set or charge before allocating when wiring slice 7/8.
