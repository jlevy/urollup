---
type: is
id: is-01mawxrwz6jmskfze9ve7dfkwv
title: Add local SQLite discovery metadata cache and sound component-level --since pre-pruning
kind: feature
status: in_progress
priority: 1
version: 3
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
created_at: 2026-12-27T23:36:02.276Z
updated_at: 2026-12-28T02:41:04.344Z
started_at: 2026-12-27T23:37:18.529Z
---
Layer 7 (Issue #66 §1): capture (mtime, len, dev, ino) during walk, add local rebuildable SQLite metadata cache in urollup-core/src/cache.rs using bundled rusqlite (UROLLUP_CACHE_DIR, --no-cache, --rebuild-cache), and perform sound component-level --since and project pre-pruning with cached==uncached equivalence tests.

## Notes

Implemented on PR #70 (feat/discovery-cache-and-filtering), CI 16/16 green.
