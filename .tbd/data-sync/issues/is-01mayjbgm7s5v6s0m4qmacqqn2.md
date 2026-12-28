---
type: is
id: is-01mayjbgm7s5v6s0m4qmacqqn2
title: "Post-0.1.0 cutover: crates.io OIDC trusted publishing and cargo-semver-checks"
kind: task
status: open
priority: 2
version: 1
spec_path: docs/project/specs/active/plan-2026-12-28-v0.1.0-release-readiness.md
labels: []
dependencies: []
parent_id: is-01mayja2cb04xe72m1csyn70ee
created_at: 2026-12-28T14:54:58.181Z
updated_at: 2026-12-28T14:54:58.181Z
---
Immediately after v0.1.0 publishes: maintainer revokes CARGO_REGISTRY_TOKEN and registers crates.io OIDC trusted publishers for urollup-core and urollup; update .github/workflows/release.yml to use pinned rust-lang/crates-io-auth-action (removing the static token path) and add pinned cargo-semver-checks for 0.1.1+.
