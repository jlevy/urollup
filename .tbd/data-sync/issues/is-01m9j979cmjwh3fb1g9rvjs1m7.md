---
type: is
id: is-01m9j979cmjwh3fb1g9rvjs1m7
title: Enrich SessionRow with primary_model and per-session CacheSummary
kind: feature
status: closed
priority: 2
version: 3
spec_path: docs/project/specs/active/plan-2026-12-08-full-reports-and-output-formats.md
delegate: antigravity-2ff888ce@spud10.local
labels: []
dependencies: []
parent_id: is-01m9j96vr2bp1gpkwd8vxc5963
hold: null
hold_until: null
review: null
created_at: 2026-12-11T10:08:47.507Z
updated_at: 2026-12-11T11:22:52.643Z
started_at: 2026-12-11T10:09:44.960Z
closed_at: 2026-12-11T11:22:52.643Z
close_reason: "Merged PR #56 (SessionRow primary_model and CacheSummary)"
resolution: null
duplicate_of: null
---
Extract CacheAccumulator in urollup-core/src/query/aggregate.rs and attach cache (CacheSummary) and primary_model (highest-token model) to SessionRow in build_session_rows().
