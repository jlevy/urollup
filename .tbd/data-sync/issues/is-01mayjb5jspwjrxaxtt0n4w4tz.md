---
type: is
id: is-01mayjb5jspwjrxaxtt0n4w4tz
title: Maintainer one-time release infrastructure setup and v0.1.0 tag publication
kind: task
status: open
priority: 1
version: 2
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
labels: []
dependencies:
  - type: blocks
    target: is-01mayjbgm7s5v6s0m4qmacqqn2
parent_id: is-01mayja2cb04xe72m1csyn70ee
created_at: 2026-12-28T14:54:46.868Z
updated_at: 2026-12-28T14:54:58.181Z
---
Maintainer-only launch steps per docs/publishing.md: create GitHub release environment, release-tags-immutable (+ optional release-tags-create) rulesets, SSH release signing key + .github/release-allowed-signers, PyPI pending trusted publisher, short-lived CARGO_REGISTRY_TOKEN; run make release-preflight and final make release-dispatch; sign, verify (make release-verify-tag TAG=v0.1.0), push v0.1.0, approve release deployments, and verify make release-postcheck exits 0.
