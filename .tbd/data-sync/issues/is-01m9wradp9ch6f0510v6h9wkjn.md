---
type: is
id: is-01m9wradp9ch6f0510v6h9wkjn
title: "PR #64 B1: Scan bounded header window and bail on unknown in Codex pre-decode narrowing"
kind: bug
status: closed
priority: 1
version: 3
delegate: antigravity-17e529e1@spud10.local
labels: []
dependencies: []
parent_id: is-01m9wra0dd6y8k8cyd9sw0ekem
hold: null
hold_until: null
review: null
created_at: 2026-12-15T11:45:03.176Z
updated_at: 2026-12-15T12:24:34.994Z
started_at: 2026-12-15T11:48:48.428Z
closed_at: 2026-12-15T12:24:34.994Z
close_reason: Fixed in 47b28ec09f35366228797a0a3bba8f722a4268eb; verified locally and in CI run 49536003392.
resolution: null
duplicate_of: null
---
High. PR #64 Review B (https://github.com/jlevy/urollup/pull/64#pullrequestreview-6350223578). crates/urollup/src/cli.rs:1509-1612. Codex pre-decode narrowing reads only line 1 and drops parent rollouts when own session_meta appears after line 1 or line 1 is a foreign session_meta naming a grandparent.
