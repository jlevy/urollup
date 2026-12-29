---
type: is
id: is-01mayjae93q1qj4jcq7h55aw0m
title: Harden publishGithub and evidence registry propagation retries in release-publish.mjs
kind: task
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
created_at: 2026-12-28T14:54:23.009Z
updated_at: 2026-12-29T03:34:24.864Z
started_at: 2026-12-28T14:55:22.447Z
closed_at: 2026-12-29T03:34:24.864Z
close_reason: "Merged PR #72 into main (Phase 0 release hardening, xflock workflow simplification, preflight/postcheck, alpha-accept, docs.rs & packaging fixes)."
resolution: null
duplicate_of: null
---
Wrap publishGithub and evidence registry verification in scripts/release-publish.mjs with waitForRegistries retry loop (retrying absent/partial/unavailable up to 5 min, failing immediately on conflict) to prevent PyPI CDN edge-node 404 flakes; add unit tests in scripts/release-publish.test.mjs.

## Notes

PR #72 updated to 9b361e3 (Review A A1-A5 addressed + Maturin 1.16.0 manylinux tag order aligned); CI and 5-platform rehearsal run 52328317864 running.
