---
type: is
id: is-01m9j98bxqydgfrj6818hx9j3t
title: Upgrade share bars to 8-step Unicode fractional blocks and peak-scaled daily histograms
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
created_at: 2026-12-11T10:09:22.870Z
updated_at: 2026-12-11T11:58:20.133Z
started_at: 2026-12-11T10:58:53.670Z
closed_at: 2026-12-11T11:58:20.133Z
close_reason: "Merged PR #57 (8-step fractional bars and peak-scaled daily histograms)"
resolution: null
duplicate_of: null
---
Replace coarse whole-block share bars with 8-level fractional Unicode blocks (▏▎▍▌▋▊▉█) guaranteeing visible fill for any nonzero share, and scale DAILY bars relative to the peak day in the window while keeping SHARE as percent of window total.
