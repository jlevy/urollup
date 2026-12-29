---
type: is
id: is-01m2ksd74mkre0zjh8rka36a4p
title: "Acceptance G2: roll up all recent local sessions across projects and agents"
kind: task
status: closed
priority: 1
version: 3
spec_path: docs/project/specs/active/plan-2026-09-13-urollup-cli-and-web.md
labels:
  - milestone-0.5
  - acceptance
dependencies:
  - type: blocks
    target: is-01m5nfwrjysbgvzjy9b6y1axxd
parent_id: is-01m2ke5h6e0v5vq32nfbmy6rs2
review: null
created_at: 2026-09-16T00:21:00.688Z
updated_at: 2026-12-29T05:13:34.967Z
closed_at: 2026-12-29T05:13:34.967Z
close_reason: "Consented local alpha acceptance passed on main (dcf4cd4): make e2e-local passed, make parity-local (pinned ccusage) passed, frozen-window warm-cache vs --no-cache matched exactly across report/daily/sessions, and UROLLUP_JOBS=1 matched default parallel workers. Privacy-redacted summary retained locally under ignored target/alpha-accept; no private data committed."
resolution: null
duplicate_of: null
---
Run daily --all and sessions --all over every recent local session across projects: Claude Code and Codex from milestone 0.1, captured streams from 0.5, Pi and Gemini CLI when their adapters land. Verify grouping by project, account, model and effort across agents, that archived and compressed rollouts are included, and that unsupported dialects appear as explicit coverage gaps. Record aggregates only.
