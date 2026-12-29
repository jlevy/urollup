---
type: is
id: is-01mayjavdj11wazb5428kh5nb3
title: Audit pyproject.toml metadata, update readiness record, and run CI release rehearsal on main
kind: task
status: closed
priority: 1
version: 9
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01mayjb5jspwjrxaxtt0n4w4tz
  - type: blocks
    target: is-01m2ksz7d707rz38cfe8gh2xbj
parent_id: is-01mayja2cb04xe72m1csyn70ee
hold: null
hold_until: null
review: null
created_at: 2026-12-28T14:54:36.465Z
updated_at: 2026-12-29T03:34:24.910Z
started_at: 2026-12-28T14:55:22.504Z
closed_at: 2026-12-29T03:34:24.910Z
close_reason: "Merged PR #72 into main (Phase 0 release hardening, xflock workflow simplification, preflight/postcheck, alpha-accept, docs.rs & packaging fixes)."
resolution: null
duplicate_of: null
---
Audit crates/urollup/pyproject.toml (license-files and Documentation/Changelog URLs), update Stack #65 merged status in plan-2026-09-16-first-release-publishing.md, verify make release-rehearsal locally, merge Phase 1 PR, and run make release-dispatch on main across all 10 artifacts and both crates.

## Notes

PR #72 @ acebdda: simplified release workflow to xflock model (annotated tags without SSH signing, single immutable v* tag ruleset, 2 release-environment approval gates, attested release-evidence.json artifact); 16/16 CI checks passed, awaiting merge confirmation.
