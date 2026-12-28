---
type: is
id: is-01m4kj8rvykmrj81xmf58pfkpe
title: Read the nested thread_spawn parent link of old-format Codex subagents
kind: task
status: closed
priority: 3
version: 5
spec_path: docs/project/specs/active/plan-2026-09-16-first-release-publishing.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01m5nfwqwjgaf1665db3fhvaan
  - type: blocks
    target: is-01m4hsgeeskftt5efm505njecp
parent_id: is-01m2ke36qgfvdvnhw7c7v5esm6
hold: null
hold_until: null
review: null
created_at: 2026-10-10T18:47:38.620Z
updated_at: 2026-12-28T05:40:59.789Z
started_at: 2026-12-28T00:14:51.222Z
closed_at: 2026-12-28T05:40:59.789Z
close_reason: "Merged in PR #69 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Found in PR #32 review C (C1). Codex subagents written before roughly 0.150 name their parent only in session_meta.source.subagent.thread_spawn.parent_thread_id, without the top-level parent_thread_id urollup reads (line.rs). PR #32 treats such threads as having lineage so they are never roots or parent evidence; this bead makes urollup read the nested link as the parent relationship (relationships, orphan detection, roots, copy owners), so their children can be decided instead of reported as gaps. A local real-history check found no such parent in the maintainer's archive.
