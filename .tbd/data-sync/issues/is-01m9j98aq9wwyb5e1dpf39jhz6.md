---
type: is
id: is-01m9j98aq9wwyb5e1dpf39jhz6
title: Order breakdowns analytically and suppress all-unknown default account table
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
created_at: 2026-12-11T10:09:21.638Z
updated_at: 2026-12-11T11:58:19.287Z
started_at: 2026-12-11T10:58:52.877Z
closed_at: 2026-12-11T11:58:19.287Z
close_reason: "Merged PR #57 (analytical breakdown order and smart account suppression)"
resolution: null
duplicate_of: null
---
Render report breakdowns in analytical order (agent, model, project, effort, account) in human/Markdown output, and omit ACCOUNT BREAKDOWN when --group-by is defaulted and every row is unknown.
