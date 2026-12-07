---
type: is
id: is-01m9772x2kjh23ycfkey8fhecz
title: Upgrade dependencies, toolchains, and tbd to latest eligible versions
kind: chore
status: open
priority: 1
version: 4
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
labels: []
dependencies: []
parent_id: is-01m5nfw7st3tha6eybrx2nk9z6
child_order_hints:
  - is-01m97fbv82gf32xqk3mg6dtb3v
  - is-01m97fbxz84sr9gv9fbshgah1n
  - is-01m97fc0c3s2x0azzkmkd6407a
created_at: 2026-12-07T02:59:47.920Z
updated_at: 2026-12-07T05:24:34.812Z
---
Upgrade first-party jlevy packages (get-tbd 0.13.0 + tbd setup --auto, tryscript 0.4.0, softschema 0.11.0), eligible third-party Cargo/npm/PyPI deps (14-day cool-off <= 2026-11-22), and pinned toolchains/bootstrap tools (Rust 1.100.0, Node 24.22.3, uv 0.13.9, cargo-deny 0.22.0, gh 2.105.0, Actions/containers). Also fix uro-6add jiff note in SUPPLY-CHAIN-SECURITY.md.
