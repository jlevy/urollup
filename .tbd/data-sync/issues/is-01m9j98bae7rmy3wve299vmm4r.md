---
type: is
id: is-01m9j98bae7rmy3wve299vmm4r
title: Add human-scaled token formatting (--exact override), uniform currency decimals, and clear pricing coverage phrasing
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
created_at: 2026-12-11T10:09:22.184Z
updated_at: 2026-12-11T10:58:53.279Z
started_at: 2026-12-11T10:58:53.279Z
---
Format token counts >= 10,000 in compact SI units (K/M/B/T) in human/Markdown output with --exact for raw comma integers (JSON/JSONL/YAML stay exact); standardize currency >= 0.01 to 2 decimals (4 only for sub-cent); clarify pricing coverage as total priced with default-assumed parenthetical and token percentage.
