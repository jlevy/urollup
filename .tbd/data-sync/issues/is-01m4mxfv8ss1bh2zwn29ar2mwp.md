---
type: is
id: is-01m4mxfv8ss1bh2zwn29ar2mwp
title: Native counter-only Codex forks count their parent's seeded total again
kind: bug
status: closed
priority: 2
version: 5
spec_path: docs/project/specs/active/plan-2026-09-16-first-release-publishing.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01m5nfwqwjgaf1665db3fhvaan
  - type: blocks
    target: is-01m4kj8q7ecjrbfpdaecw6ymyd
parent_id: is-01m2ke36qgfvdvnhw7c7v5esm6
hold: null
hold_until: null
review: null
created_at: 2026-10-11T07:22:59.210Z
updated_at: 2026-12-28T05:40:59.813Z
started_at: 2026-12-28T00:14:53.244Z
closed_at: 2026-12-28T05:40:59.813Z
close_reason: "Merged in PR #69 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
Found while fixing uro-p9ua (PR #33), pre-existing on main. A native paginated Codex fork written by 0.150-0.152 declares history_base, copies no parent lines, and has Codex seed its running total from the parent; when the fork is counter-only, its first counter step's total includes the parent's usage, and urollup counts that seeded total as the fork's own (synthetic: 180 where 20 is correct), coverage complete. PR #33 pins main's behavior in a_counter_only_native_fork_still_counts_its_seeded_total. Fix direction: check a counter-only fork's first total against the parent's reported totals and treat the seed as inherited (first-step check), reporting a gap when the parent is absent. Needs a real-history count of native counter-only forks with history_base from 0.150-0.152.
