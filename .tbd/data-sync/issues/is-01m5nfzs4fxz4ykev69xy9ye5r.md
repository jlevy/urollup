---
type: is
id: is-01m5nfzs4fxz4ykev69xy9ye5r
title: Make the sessions view identify sessions
kind: task
status: closed
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels:
  - cli
  - alpha
  - milestone-0.1
dependencies: []
parent_id: is-01m5nfwr7vgz75j01zt8p449kk
review: null
created_at: 2026-10-23T23:01:57.518Z
updated_at: 2026-12-07T09:39:19.652Z
closed_at: 2026-12-07T09:39:19.652Z
close_reason: "Implemented and approved in PR #48 (commit 2fa7715, Review C approved)"
resolution: null
duplicate_of: null
---
The sessions table shows only hashed thr- IDs sorted by hash, with no native session ID or date, so a person cannot map a row to a Claude Code or Codex session; JSON already has session and last_date. Show the native session ID (abbreviated), agent, project, first and last date, requests, tokens and the cost estimate; sort by last activity, newest last; mark partial rows. Keep thr- IDs in JSON.
