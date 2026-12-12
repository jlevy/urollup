---
type: is
id: is-01m9n3zk62td697bb9vbcdma6v
title: Scan agent hook JSON manifests for uninventoried downloaders in supply-chain gate
kind: task
status: open
priority: 3
version: 1
labels: []
dependencies: []
created_at: 2026-12-12T12:34:55.809Z
updated_at: 2026-12-12T12:34:55.809Z
---
Follow-up from PR #59 Security Review B (B3, Low): extend scripts/check-supply-chain.mjs to inspect agent hook JSON manifests (.agents/hooks.json, .claude/settings.json, .codex/hooks.json) for direct command/commandWindows invocations of curl/wget/npx/uvx as defense-in-depth.
