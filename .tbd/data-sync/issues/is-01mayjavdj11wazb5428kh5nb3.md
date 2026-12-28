---
type: is
id: is-01mayjavdj11wazb5428kh5nb3
title: Audit pyproject.toml metadata, update readiness record, and run CI release rehearsal on main
kind: task
status: open
priority: 1
version: 3
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
labels: []
dependencies:
  - type: blocks
    target: is-01mayjb5jspwjrxaxtt0n4w4tz
  - type: blocks
    target: is-01m2ksz7d707rz38cfe8gh2xbj
parent_id: is-01mayja2cb04xe72m1csyn70ee
created_at: 2026-12-28T14:54:36.465Z
updated_at: 2026-12-28T14:54:59.150Z
---
Audit crates/urollup/pyproject.toml (license-files and Documentation/Changelog URLs), update Stack #65 merged status in plan-2026-09-16-first-release-publishing.md, verify make release-rehearsal locally, merge Phase 1 PR, and run make release-dispatch on main across all 10 artifacts and both crates.
