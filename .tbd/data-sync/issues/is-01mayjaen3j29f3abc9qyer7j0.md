---
type: is
id: is-01mayjaen3j29f3abc9qyer7j0
title: Add make release-preflight and make release-postcheck maintainer commands
kind: feature
status: in_progress
priority: 1
version: 5
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01mayjavdj11wazb5428kh5nb3
parent_id: is-01mayja2cb04xe72m1csyn70ee
hold: null
hold_until: null
created_at: 2026-12-28T14:54:23.394Z
updated_at: 2026-12-28T15:40:42.548Z
started_at: 2026-12-28T14:55:22.480Z
---
Add pure-Node preflight and postcheck subcommands to scripts/release.mjs, Makefile targets, unit tests, and docs/publishing.md entries. preflight checks clean main HEAD, dated CHANGELOG.md, registry 404s, .github/release-allowed-signers, release environment, and v* tag rulesets. postcheck checks GitHub Release + release-evidence.json, PyPI, crates.io, and docs.rs (exit 0 pass, 3 pending, 1 fail).

## Notes

PR #72 updated to 9b361e3 (Review A A1-A5 addressed + Maturin 1.16.0 manylinux tag order aligned); CI and 5-platform rehearsal run 52328317864 running.
