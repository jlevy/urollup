---
type: is
id: is-01m9j98ccehnkgy0wf6gygz9fv
title: Upgrade executive TOTALS header, deduplicate --full diagnostics, and add MODEL/CACHE columns to sessions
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
created_at: 2026-12-11T10:09:23.341Z
updated_at: 2026-12-11T10:58:54.031Z
started_at: 2026-12-11T10:58:54.030Z
---
Add Period (date span, active days, sessions) and Averages (tok/req, cost/active day, cost/M tok) to TOTALS, collapse zero Ambiguous/Unknown lines, deduplicate top-level vs per-agent DIAGNOSTICS in --full, and add MODEL and CACHE columns to non-compact sessions output.
