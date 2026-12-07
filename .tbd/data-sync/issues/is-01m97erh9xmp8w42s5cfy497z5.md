---
type: is
id: is-01m97erh9xmp8w42s5cfy497z5
title: "PR #40 B2: avoid uncharged None slots and ordered results allocation on early failure in try_read_in_parallel"
kind: task
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-09-16-scalable-ingestion.md
labels: []
dependencies: []
parent_id: is-01m3gvh6vhs5keehwyxd6r88vs
review: null
created_at: 2026-12-07T05:13:56.795Z
updated_at: 2026-12-07T05:13:57.726Z
closed_at: 2026-12-07T05:13:57.726Z
close_reason: "Fixed in 7a3e6fe: dedicated single-worker short-circuit loop and multi-worker skip-None + earliest-error return before results allocation in sources/parallel.rs; confirmed by parallel unit tests."
resolution: null
duplicate_of: null
---
