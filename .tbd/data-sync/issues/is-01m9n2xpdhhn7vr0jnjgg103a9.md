---
type: is
id: is-01m9n2xpdhhn7vr0jnjgg103a9
title: Compact PriceTable static storage to increase BUILTIN_PRICE_TABLE memory_model headroom
kind: task
status: closed
priority: 3
version: 5
spec_path: docs/project/specs/active/plan-2026-12-27-v0.1-revision-and-bug-fixes.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01mawxrsn71cbef17tgngh7xas
parent_id: is-01mawxr3fkbk3vsk048cm50bv3
hold: null
hold_until: null
review: null
created_at: 2026-12-12T12:16:25.005Z
updated_at: 2026-12-28T05:40:59.127Z
started_at: 2026-12-27T23:36:56.360Z
closed_at: 2026-12-28T05:40:59.127Z
close_reason: "Merged in PR #67 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Follow-up from PR #58 Review A (A2, Low): memory_model passes at 1,933,072 / 2,097,152 bytes (92%) after the 174-model refresh. Compact PriceTable storage (e.g. Box<[PriceRow]> / shrink_to_fit, static currency str, Vec::with_capacity) so future refreshes have comfortable headroom.
