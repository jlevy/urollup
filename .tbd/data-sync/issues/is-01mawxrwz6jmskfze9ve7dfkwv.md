---
type: is
id: is-01mawxrwz6jmskfze9ve7dfkwv
title: Add local SQLite discovery metadata cache and sound component-level --since pre-pruning
kind: feature
status: open
priority: 1
version: 1
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
labels: []
dependencies: []
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
created_at: 2026-12-27T23:36:02.276Z
updated_at: 2026-12-27T23:36:02.276Z
---
Layer 7 (Issue #66 §1): capture (mtime, len, dev, ino) during walk, add local rebuildable SQLite metadata cache in urollup-core/src/cache.rs using bundled rusqlite (UROLLUP_CACHE_DIR, --no-cache, --rebuild-cache), and perform sound component-level --since and project pre-pruning with cached==uncached equivalence tests.
