---
type: is
id: is-01m97dgdratac54dbn594gzmfz
title: "PR #40 A3: make one- and eight-worker threshold tests actually decode on eight threads"
kind: task
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-09-16-scalable-ingestion.md
labels: []
dependencies: []
parent_id: is-01m3gvh6vhs5keehwyxd6r88vs
review: null
created_at: 2026-12-07T04:52:02.441Z
updated_at: 2026-12-07T04:52:03.970Z
closed_at: 2026-12-07T04:52:03.970Z
close_reason: "Fixed in c1ba4ba and 351b207: threshold tests use a 4 KiB slot so 8 threads decode concurrently, assert Decoding::threads and T-1 refusal in Decode(Codex), and warm process interns before binary search."
resolution: null
duplicate_of: null
---
