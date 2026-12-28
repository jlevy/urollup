---
type: is
id: is-01m9n3zk62td697bb9vbcdma6v
title: Scan agent hook JSON manifests for uninventoried downloaders in supply-chain gate
kind: task
status: closed
priority: 3
version: 4
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-12T12:34:55.809Z
updated_at: 2026-12-28T05:40:59.109Z
started_at: 2026-12-27T23:36:54.862Z
closed_at: 2026-12-28T05:40:59.109Z
close_reason: "Merged in PR #67 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Follow-up from PR #59 Security Review B (B3, Low): extend scripts/check-supply-chain.mjs to inspect agent hook JSON manifests (.agents/hooks.json, .claude/settings.json, .codex/hooks.json) for direct command/commandWindows invocations of curl/wget/npx/uvx as defense-in-depth.
