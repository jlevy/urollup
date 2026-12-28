---
type: is
id: is-01m4fsf30nh05hp8x1w0qd3ktf
title: The e2e naive-sum context line double counts total_tokens
kind: bug
status: closed
priority: 3
version: 5
spec_path: docs/project/specs/active/plan-2026-09-13-urollup-cli-and-web.md
delegate: antigravity-1a51e3ed@spud10.local
labels: []
dependencies:
  - type: blocks
    target: is-01m5nfwqwjgaf1665db3fhvaan
parent_id: is-01m2ke36qgfvdvnhw7c7v5esm6
hold: null
hold_until: null
review: null
created_at: 2026-10-09T07:36:27.924Z
updated_at: 2026-12-28T05:40:59.115Z
started_at: 2026-12-27T23:36:55.172Z
closed_at: 2026-12-28T05:40:59.115Z
close_reason: "Merged in PR #67 (Stack #65, main fa45f42)"
resolution: null
duplicate_of: null
---
scripts/check-e2e-results.mjs tokenTotal adds every token key except reasoning, but corpus naive rules state total_tokens alongside the categories, so the 'for context' overcount line prints doubled figures (token-usage-records, counter-reset-epoch, compaction-lowered-total) and can pick the wrong worst rule. Display only; never an assertion. Skip total_tokens (or use it alone when present) and add a test with a corpus-shaped naive rule.

## Notes

2026-10-09: PR #16 follow-up review C (C6, Low; https://github.com/jlevy/urollup/pull/16#pullrequestreview-5468251421) found the same doubling for the new cases: make e2e-results prints 48,600 for paginated-counter-prefix (expected.json and README say 24,300), 49,100 for unverified-fork-boundary (24,550) and 48,600 for paginated-subagent, so the printed ratios 3.3x and 6.1x should be 1.6x and 3.1x. Deferred here from PR #16; display only, no check reads it.
