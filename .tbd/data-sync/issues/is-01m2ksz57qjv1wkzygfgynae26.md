---
type: is
id: is-01m2ksz57qjv1wkzygfgynae26
title: Write README, CHANGELOG and the release publishing runbook
kind: task
status: in_progress
priority: 2
version: 11
spec_path: docs/project/specs/active/plan-2026-09-16-first-release-publishing.md
labels:
  - release
  - docs
dependencies:
  - type: blocks
    target: is-01m5nfwrjysbgvzjy9b6y1axxd
  - type: blocks
    target: is-01mayjb5jspwjrxaxtt0n4w4tz
  - type: blocks
    target: is-01m2ksz7d707rz38cfe8gh2xbj
parent_id: is-01m2ksyxh3c3qvgg8qhp5fgbsx
created_at: 2026-09-16T00:30:48.518Z
updated_at: 2026-12-29T05:13:35.282Z
---
Release documentation for the first public alpha.\n\nAcceptance:\n- README states what urollup is and is not, install instructions for each supported channel, the 0.1.0 command surface, known limitations and the privacy posture.\n- CHANGELOG.md records 0.1.0 and, separately, its report, bundle, query and identity contract versions.\n- The publishing runbook covers the protected release environment, credential-free rehearsal, rerun rules, PyPI pending publishing, the narrowly scoped first crates.io token, trusted-publishing-only migration and partial-channel recovery.\n- Release notes describe the aggregate first-release feature set and known limitations, not bugs introduced and fixed before publication.\n- Docs follow the repository common documentation guidelines and pass the flowmark gate in make check.

## Notes

PR #73 (feat/v0.1.0-release-docs @ 8ad6214): finalized CHANGELOG.md (dated 2026-12-28), README.md (live install + uvx skill one-liner), crates/urollup/src/skills/SKILL.md (removed once-published qualifiers), readiness records, and frozen --until default in scripts/alpha-accept.mjs. Awaiting CI and merge confirmation.
