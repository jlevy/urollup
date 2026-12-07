---
type: is
id: is-01m97f5df51kybsw5vs9z8x6t0
title: "PR #41 B2: use SMALL_SLOT in combined two-agent admission test so 8 workers decode on 8 threads"
kind: task
status: closed
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-09-16-scalable-ingestion.md
labels: []
dependencies: []
parent_id: is-01m3gvh6vhs5keehwyxd6r88vs
review: null
created_at: 2026-12-07T05:20:58.852Z
updated_at: 2026-12-07T05:21:01.733Z
closed_at: 2026-12-07T05:21:01.733Z
close_reason: "Fixed in c2ebeb1: switched agents_that_fit_alone_refuse_together_during_the_claude_ingest to SMALL_SLOT with decode_threads assertion; confirmed by tests/admission.rs."
resolution: null
duplicate_of: null
---
