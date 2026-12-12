---
type: is
id: is-01m9n2xpdhhn7vr0jnjgg103a9
title: Compact PriceTable static storage to increase BUILTIN_PRICE_TABLE memory_model headroom
kind: task
status: open
priority: 3
version: 1
labels: []
dependencies: []
created_at: 2026-12-12T12:16:25.005Z
updated_at: 2026-12-12T12:16:25.005Z
---
Follow-up from PR #58 Review A (A2, Low): memory_model passes at 1,933,072 / 2,097,152 bytes (92%) after the 174-model refresh. Compact PriceTable storage (e.g. Box<[PriceRow]> / shrink_to_fit, static currency str, Vec::with_capacity) so future refreshes have comfortable headroom.
