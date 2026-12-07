---
type: is
id: is-01m4hp26p4y86xcegwy4qx391n
title: Session selection drops request-scoped diagnostics
kind: bug
status: closed
priority: 2
version: 5
spec_path: docs/project/specs/active/plan-2026-09-13-urollup-cli-and-web.md
labels: []
dependencies:
  - type: blocks
    target: is-01m5nfwqwjgaf1665db3fhvaan
parent_id: is-01m2ke36qgfvdvnhw7c7v5esm6
review: null
created_at: 2026-10-10T01:15:28.766Z
updated_at: 2026-12-07T07:35:22.963Z
closed_at: 2026-12-07T07:35:22.963Z
close_reason: "Landed and verified in Stack #39 (PR #43/#44/#45)"
resolution: null
duplicate_of: null
---
Found in PR #25 review B (B1): under any --session, query::aggregate::diagnostic_summaries keeps only diagnostics whose subject is a selected thread, but several codes take a request ID as their subject: conflicting-owners, conflicting-models, revision-disagreement / claude-block-usage-conflict, copy-without-original / claude-nested-copy-without-original and unresolved-candidate. report, daily and sessions therefore drop them under any --session, even when every top-level session is selected (fixtures ambiguous-owner in both dialects, block-record-selection, progress-nested-subagent). Totals are unaffected. Fix needs a rule mapping a request-scoped diagnostic to a selection (for example: keep it when any selected session owns or claims the request), overlapping uro-s71z; update all three commands' goldens.
