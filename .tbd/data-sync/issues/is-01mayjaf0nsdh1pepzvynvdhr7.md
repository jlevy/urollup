---
type: is
id: is-01mayjaf0nsdh1pepzvynvdhr7
title: Add make alpha-accept privacy-safe local acceptance runner
kind: feature
status: closed
priority: 1
version: 6
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01mayjavdj11wazb5428kh5nb3
parent_id: is-01mayja2cb04xe72m1csyn70ee
hold: null
hold_until: null
review: null
created_at: 2026-12-28T14:54:23.764Z
updated_at: 2026-12-29T03:34:24.900Z
started_at: 2026-12-28T14:55:22.490Z
closed_at: 2026-12-29T03:34:24.900Z
close_reason: "Merged PR #72 into main (Phase 0 release hardening, xflock workflow simplification, preflight/postcheck, alpha-accept, docs.rs & packaging fixes)."
resolution: null
duplicate_of: null
---
Add scripts/alpha-accept.mjs (and unit tests) wired to make alpha-accept requiring explicit local-log consent, verifying warm-cache vs --no-cache equivalence, --jobs 1 vs parallel determinism, and running make e2e-local / make parity-local, writing a privacy-redacted summary outside tracked paths.

## Notes

PR #72 updated to 9b361e3 (Review A A1-A5 addressed + Maturin 1.16.0 manylinux tag order aligned); CI and 5-platform rehearsal run 52328317864 running.
