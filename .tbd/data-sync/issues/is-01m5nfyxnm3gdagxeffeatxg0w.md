---
type: is
id: is-01m5nfyxnm3gdagxeffeatxg0w
title: Accept an explicit --source that holds only usage-free legacy logs
kind: bug
status: closed
priority: 3
version: 3
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
delegate: antigravity-1a51e3ed@spud10.local
labels:
  - robustness
  - alpha
  - milestone-0.1
dependencies: []
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
hold: null
hold_until: null
review: null
created_at: 2026-10-23T23:01:29.395Z
updated_at: 2026-12-28T05:41:00.133Z
started_at: 2026-12-27T23:37:19.814Z
closed_at: 2026-12-28T05:41:00.133Z
close_reason: "Merged in PR #70 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Naming a directory with --source whose files are all pre-usage Codex rollouts (2025 JSON and early JSONL, or tiny wrapper sessions with only messages) aborts with 'contains no readable Claude Code or Codex JSONL records', although default discovery skips the same files silently. Fix: report such a source with a diagnostic and continue; keep the error for a source with no files at all.
