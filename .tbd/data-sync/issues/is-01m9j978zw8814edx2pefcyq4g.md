---
type: is
id: is-01m9j978zw8814edx2pefcyq4g
title: Add executive period/session summary metadata to ReportDocument and AgentReportSection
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
created_at: 2026-12-11T10:08:47.090Z
updated_at: 2026-12-11T11:22:51.959Z
started_at: 2026-12-11T10:09:44.628Z
closed_at: 2026-12-11T11:22:51.959Z
close_reason: "Merged PR #56 (report period/session metadata)"
resolution: null
duplicate_of: null
---
Track first_date, last_date, active_days, and session_count on ReportDocument and AgentReportSection in a single aggregation pass using ResolvedTimeZone, keeping schema_version 2 additive and backward-compatible.
