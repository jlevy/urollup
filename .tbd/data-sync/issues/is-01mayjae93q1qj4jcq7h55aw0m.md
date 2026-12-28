---
type: is
id: is-01mayjae93q1qj4jcq7h55aw0m
title: Harden publishGithub and evidence registry propagation retries in release-publish.mjs
kind: task
status: open
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
labels: []
dependencies:
  - type: blocks
    target: is-01mayjavdj11wazb5428kh5nb3
parent_id: is-01mayja2cb04xe72m1csyn70ee
created_at: 2026-12-28T14:54:23.009Z
updated_at: 2026-12-28T14:54:36.465Z
---
Wrap publishGithub and evidence registry verification in scripts/release-publish.mjs with waitForRegistries retry loop (retrying absent/partial/unavailable up to 5 min, failing immediately on conflict) to prevent PyPI CDN edge-node 404 flakes; add unit tests in scripts/release-publish.test.mjs.
