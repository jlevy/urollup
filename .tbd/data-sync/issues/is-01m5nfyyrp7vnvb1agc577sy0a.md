---
type: is
id: is-01m5nfyyrp7vnvb1agc577sy0a
title: Accept the sessions view's subagent selector in --session
kind: bug
status: closed
priority: 3
version: 5
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
delegate: antigravity-1a51e3ed@spud10.local
labels:
  - robustness
  - alpha
  - milestone-0.1
dependencies:
  - type: blocks
    target: is-01mawxry7pr8atsrags94fkh3z
  - type: blocks
    target: is-01mawxrzc7c99rvwfj432kp6m9
parent_id: is-01m5nfwqwjgaf1665db3fhvaan
hold: null
hold_until: null
review: null
created_at: 2026-10-23T23:01:30.517Z
updated_at: 2026-12-28T05:41:00.119Z
started_at: 2026-12-27T23:37:18.886Z
closed_at: 2026-12-28T05:41:00.119Z
close_reason: "Merged in PR #70 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
sessions --format json prints a subagent's session as <session>/<agent>, but --session <session>/<agent> fails with 'did not match any discovered session'; native_selectors (selection.rs:372-390) accepts only the bare agent ID, which becomes ambiguous once a copied subagent continues under another session. Fix: accept the printed form. Related: uro-4v0g.
