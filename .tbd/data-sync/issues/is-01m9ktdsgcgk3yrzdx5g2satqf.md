---
type: is
id: is-01m9ktdsgcgk3yrzdx5g2satqf
title: Refresh OpenAI, Anthropic, and Gemini built-in model catalog and pricing (2026-12-12)
kind: feature
status: closed
priority: 2
version: 3
spec_path: docs/project/specs/active/plan-2026-10-23-alpha-stabilization.md
delegate: antigravity-2ff888ce@device-157687.home
labels: []
dependencies: []
hold: null
hold_until: null
review: null
created_at: 2026-12-12T00:28:40.841Z
updated_at: 2026-12-12T12:55:34.314Z
started_at: 2026-12-12T00:29:58.041Z
closed_at: 2026-12-12T12:55:34.314Z
close_reason: "Refreshed OpenAI, Anthropic, and Gemini built-in model catalog and pricing (174 models, reviewed 2026-12-12) in PR #58"
resolution: null
duplicate_of: null
---
Audit and refresh crates/urollup-core/src/accounting/pricing/builtin.rs against official first-party OpenAI, Anthropic, and Google Gemini pricing docs as of 2026-12-12: fix Anthropic cache-read/fast-mode/US-residency multipliers and add Opus 4.7, Mythos 5.x, and Claude 3.0 models; fix OpenAI non-2x priority multipliers, missing >272K bands, o3 historical cut, and add GPT-6/5.6/5.5/5.4/5/o-series/4.1/4o models and batch tier; add Gemini 4 Carbon/Argon, Gemini 3.8/3.7/3.6/3.5/3.1 Flash, 3.1 Pro customtools, historical 2.0/2.5 snapshots, and effective_until promotional-to-standard transitions.
