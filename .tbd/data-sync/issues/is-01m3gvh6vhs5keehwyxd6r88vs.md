---
type: is
id: is-01m3gvh6vhs5keehwyxd6r88vs
title: Enforce a conservative process-wide memory admission budget
kind: task
status: open
priority: 1
version: 30
spec_path: docs/project/specs/active/plan-2026-09-16-scalable-ingestion.md
labels:
  - milestone-0.1
  - memory
dependencies:
  - type: blocks
    target: is-01m2pkgv1mh7268dh4sxbptdmg
  - type: blocks
    target: is-01m3jzhnnk1xk472z6y6gfj5be
parent_id: is-01m2pkgv1mh7268dh4sxbptdmg
child_order_hints:
  - is-01m4p720gxeqghmsm4dyz3zj03
  - is-01m97dgaee3t341wajrmgrz01g
  - is-01m97dgbzg62fm2fynbyh8s6mk
  - is-01m97dgdratac54dbn594gzmfz
  - is-01m97dgffq58pwsfs5h2ak8eem
  - is-01m97dggyvxd95yhb4qsmadmss
  - is-01m97dgjgk6d27hjwn218970yg
  - is-01m97dgm78b0r80384jzt973j9
  - is-01m97dgnshynx8hhgg672hk08f
  - is-01m97dgqhrzx61pedn3ds43wat
  - is-01m97dgstq7hpaxt982kynnrpq
  - is-01m97dgw29fsmcn818pde8b2cg
  - is-01m97dgy10rbceze3ta0e069xv
  - is-01m97dgzxtfxhqzqd8bf7ysjgc
  - is-01m97dh1nnme2cjcwwea9kqfcr
  - is-01m97erg7r01knben0svb6n7tj
  - is-01m97erh9xmp8w42s5cfy497z5
  - is-01m97erjcd8dgyweemvg2qkgy2
  - is-01m97erke9pvn9tw2cqc1114rh
  - is-01m97f59vtqdb2fmpargzwf4pd
  - is-01m97f5df51kybsw5vs9z8x6t0
  - is-01m97f5gwr6dxpc4bewgesdqk2
  - is-01m97frw3n519zgh1b7fpxm5cj
created_at: 2026-09-27T07:16:07.152Z
updated_at: 2026-12-07T05:31:36.435Z
---
Required for 0.1 under the approved scalability policy. Replace per-agent row-shell estimates with one invocation-wide conservative reservation model covering both retained ledgers, observations and pending rows, request/reconciliation construction, variable payloads, intern tables, discovery metadata and worker buffers, with explicit headroom for allocator/measurement overhead. Preserve max-rows as a separate observation ceiling and define migration of max-ram semantics honestly. Respect container/process allowances where discoverable; document fallback and overrides. Refuse before allocating beyond the budget with an actionable diagnostic and no partial successful report. Test combined-agent, high-cardinality, dense-record and low-budget cases; preserve exact output and worker determinism. Measured footprint must stay within the validated envelope. A sampled watchdog is a validation backstop, not the runtime budget.

## Notes

2026-10-11: stack #30 fully merged. #27 design (77569e0), #28 slices 1-2 budget source and ledger (57cdc3d), #29 slice 3 cost model and model-bound harness (df8c5ac). Remaining: slices 4-8 (readers and workers, Codex wiring, Claude wiring, CLI semantics flip, calibration), then uro-z1h1 and uro-erqo. PR #19 (pricing context) must update kappa pins after #29.

2026-10-11 (PR #34 review C, C4): PR #34 replaces the Claude merge's tool_owners with tool_records: each spawning tool use has a 40 B map entry plus a Vec<(usize, usize)> of one 16 B pair per reporting record (minimum capacity 4), about 400 B per sidecar tool use under the model's costing rule (was about 100 B), per subagent rather than per record; tool_uses entries shrink from 28 to 24 B. PR #29's model charges neither map yet (model.rs: "Nothing in ingestion charges these yet"). Slice 6 (Claude wiring) must name tool_records beside tool-use digests and the merge and owner state.

2026-10-13: slice 4 (#37 readers, #38 workers) merged to main at beaede2 via stack #39. Slices 5 (#40, Codex decode-to-commit charges) and 6 (#41, Claude charges incl. quotaLimits counting visitor) rebased onto beaede2; make check and CI 16/16 green on both; fixture differential against main shows byte-identical output. Round-1 combined reviews in progress. Slice 7 (CLI checkpoints, coordinating caches uro-2hzh, stats lines, --max-ram whole-process flip, removal of the row conversion) started as a stacked layer above #41. Slice 8 (calibration) follows.


2026-10-23 alpha readiness review: (1) the macOS line-buffer shrink-and-regrow growth (uro-kpup) undermines the model's assumption that releasing the large-record permit frees its buffers; (2) the CLI still passes MemoryAdmission::unlimited().with_row_ceiling, so --max-ram help overpromises until slice 7 (uro-r55i). Whether slices 7-8, uro-z1h1 and uro-erqo stay alpha gates is decision uro-jzje. Mapped into alpha Phase 1 (uro-q2jo) through uro-zrr0.
