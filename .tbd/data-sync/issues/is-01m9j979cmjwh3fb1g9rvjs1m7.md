---
type: is
id: is-01m9j979cmjwh3fb1g9rvjs1m7
title: Enrich SessionRow with primary_model and per-session CacheSummary
kind: feature
status: in_progress
priority: 2
version: 2
spec_path: docs/project/specs/active/plan-2026-12-08-full-reports-and-output-formats.md
delegate: antigravity-2ff888ce@spud10.local
labels: []
dependencies: []
parent_id: is-01m9j96vr2bp1gpkwd8vxc5963
hold: null
hold_until: null
created_at: 2026-12-11T10:08:47.507Z
updated_at: 2026-12-11T10:09:44.961Z
started_at: 2026-12-11T10:09:44.960Z
---
Extract CacheAccumulator in urollup-core/src/query/aggregate.rs and attach cache (CacheSummary) and primary_model (highest-token model) to SessionRow in build_session_rows().
