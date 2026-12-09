---
title: Full Multi-View Reports and Multi-Format Output System
description: Single-ingest full executive usage reports across agents, breakdowns, daily trends and sessions, with YAML, JSONL, Markdown, visual text and fdu-inspired terminal color rendering.
author: Joshua Levy with LLM assistance
date: 2026-12-08
status: Active
---
# Feature: Full Multi-View Reports and Multi-Format Output System

**Date:** 2026-12-08 (last updated 2026-12-08)

**Author:** Joshua Levy with LLM assistance

**Status:** Active

## Overview

urollup can already reconcile Claude Code, Codex and Gemini Antigravity logs into
trustworthy totals, offline list-price estimates, cache metrics, breakdowns, daily
calendar rollups and session inventories.
Today, however, producing a complete multi-agent report with combined totals,
breakdowns, recent daily activity and per-agent summaries requires running multiple
separate commands (re-ingesting the full corpus each time) and only two output formats
(`table` and `json`) exist.

This feature adopts proven CLI presentation architecture from
[fdu](https://github.com/jlevy/fdu) (at `bd7de58de`) to separate **what the report
answers** (`--view`, `--full`, `--group-by`, `--last`, `--top`) from **how it is
rendered** (`--format table|text|markdown|json|jsonl|yaml`, `--bar-size`, `--compact`,
`--no-cost`, `--color`). Every view renders in every format from a **single ingest
pass**, with zero new runtime crates (including a dependency-free YAML 1.1/1.2 emitter
adapted from `fdu`).

## Goals

- **One-command full reports from a single ingest pass:** `urollup report --all --full`
  (or `--view full`) produces combined totals, cost, cache, coverage, request sizes,
  usage-sorted breakdowns, recent daily trends and per-agent sections (`codex`,
  `claude`, `antigravity`) without rereading logs.
- **Orthogonal multi-format output across all commands:** `report`, `daily` and
  `sessions` all support `--format table|text|markdown|json|jsonl|yaml` (with `md` as an
  alias for `markdown`).
- **Dependency-free, round-trip-safe YAML:** Emit strict YAML 1.1 and 1.2 without adding
  `serde_yaml` or any unmaintained dependency, quoting ambiguous scalars (dates,
  booleans, numbers, money strings, control chars) identically to `fdu`.
- **fdu-inspired visual and interactive terminal output:** Provide a `--format text`
  visual presentation with proportional share bars (`█`/`░`), share percentages,
  `--bar-size <N>`, `--compact` narrow mode, `--no-cost`, and a unified semantic ANSI
  color palette (padding cells strictly before styling so alignment never breaks) that
  activates automatically on interactive terminals and stays strictly plain when piped,
  under `NO_COLOR`, or in machine/Markdown formats.
- **Strict backwards compatibility:** Default `urollup report`, `daily` and `sessions`
  invocations (`--format table`, default views) keep their existing JSON schema and
  plain table contracts intact across all committed CLI goldens.

## Non-Goals

- Joint cross-product grouping (e.g., day × model × project cubes — tracked separately
  under `uro-qvp1` / `uro-6kwn`).
- Portable `export`/`merge` summaries or bundles (`uro-v858`), CSV export (`uro-9cvc`),
  or static HTML pivots (`uro-ah7a`).
- Watch/live-tail mode or caching across invocations.
- Adding third-party YAML, TUI or terminal-width dependencies to `Cargo.toml`.

## Background

When auditing whole-history local rollups across Claude Code, Codex and Antigravity (PR
#50 / `uro-y13y`), assembling a complete human-readable report required invoking
`urollup report` and `urollup daily` separately for the combined corpus and each agent.
Meanwhile, `fdu` (an analogous Rust CLI in the same maintainer ecosystem) demonstrates a
clean, tested output architecture:

1. **Views and formats are orthogonal axes** (`fdu-core/src/report_format.rs`): one
   query produces a structured document and every format serializes that same document.
2. **Dependency-free YAML emitter** (`fdu-core/src/emit/emit_yaml.rs`,
   `emit_scalar.rs`): avoids the unmaintained `serde_yaml` crate while guaranteeing
   strict YAML 1.1/1.2 scalar quoting and deterministic key order.
3. **Cohesive semantic terminal styling**
   (`docs/project/architecture/fdu-output-design.md`): bold cyan headings, bold bright
   cyan names, green proportional share bars (`█`/`░`), gray/dim rules and secondary
   values (`0`, `<1%`, `other`), bold totals, and strict padding-before-ANSI-styling so
   column alignment is invariant to color.

## Design

### Architecture Overview

The feature cleanly separates three layers:

1. **Structured & Document Formats (`crates/urollup/src/yaml.rs`, `render.rs`,
   `cli.rs`):**
   - Port `fdu`’s dependency-free `YamlSink` and `write_yaml_scalar` (`bd7de58de`,
     recorded in `PROVENANCE.md`) to emit strict YAML 1.1/1.2 directly from
     `serde_json::Value` so JSON and YAML share one authoritative schema and exact
     values with zero serialization drift (mapping keys emit in deterministic
     alphabetical order via `serde_json::Map`).
   - Add `--format jsonl` emitting one compact JSON object per line (`summary`,
     `breakdown`, `daily`, `agent_summary`, `agent_breakdown`, `agent_daily`,
     `agent_diagnostic`, `session`, `diagnostic` record kinds with `schema_version` on
     the header envelope) for streaming and `jq`/`grep` pipelines.
   - Add `--format markdown` (alias `md`) emitting clean GitHub-Flavored Markdown
     headings, summary bullets and pipe tables (always ANSI-free).
   - Machine formats (`json`, `jsonl`, `yaml`) and `markdown` are always plain and
     suppress interactive progress.

2. **Visual Presentation & Interactive Color System (`crates/urollup/src/render.rs`,
   `cli.rs`):**
   - Adopt `fdu`’s semantic palette via `clap::builder::styling::{AnsiColor, Style}`
     (already in `urollup`, zero new dependencies):
     - `STYLE_HEADING`: bold cyan (`ALL CAPS` section titles)
     - `STYLE_NAME`: bold bright cyan (primary identifiers: agents, models, projects,
       sessions, dates)
     - `STYLE_BAR`: green (`█` filled) + dimmed green (`░` empty); plain `█`/`░` when
       color is off
     - `STYLE_COMPLETE`: bold green (`complete` status)
     - `STYLE_PARTIAL`: bold yellow (`partial` status, diagnostic codes)
     - `STYLE_DETAIL`: bright black / gray (table rules, zero counts, `<1%` shares,
       `other (K more)` prefix, secondary labels)
     - `STYLE_TOTAL`: bold foreground (`TOTAL` footer row and primary headline values)
   - Pad every table cell using visible Unicode scalar width **before** applying ANSI
     escape sequences, keeping colored and plain outputs identical after ANSI stripping.
   - Add `--format text`: visual terminal report combining proportional share bars
     (default `--bar-size 10`) and share percentages (`SHARE`) on breakdown and daily
     rows, styled with the semantic palette on TTY and clean plain Unicode bars when
     piped.
   - Add presentation flags:
     - `--bar-size <N>` (capped at `MAX_BAR_SIZE = 4096`): sets share-bar width on human
       formats (`table` defaults to `0`, `text` defaults to `10`; `0` hides bars;
       machine and Markdown formats ignore it).
     - `--compact`: narrow terminal table layout keeping essential columns (`VALUE`,
       `TOTAL`, `COST` for breakdowns; `DATE`, `REQUESTS`, `TOTAL`, `COST` for daily;
       `SESSION`, `AGENT`, `PROJECT`, `TOKENS`, `COST` for sessions).
     - `--no-cost`: omits monetary amounts from rendered output while keeping pricing
       coverage counts intact (`cost` fields omitted or replaced with `-` in
       human/Markdown tables, `known_amounts` omitted in JSON/JSONL/YAML when
       `--no-cost` is requested).

3. **Single-Ingest Multi-View Full Reports (`crates/urollup-core/src/query.rs`,
   `query/aggregate.rs`, `crates/urollup/src/cli.rs`, `render.rs`):**
   - Add `ReportView` enum in `urollup-core::query`:
     - `Summary` (`summary`): totals, cost, cache, coverage, request sizes
     - `Breakdowns` (`breakdowns`): `--group-by` tables
     - `Daily` (`daily`): daily calendar rollup over the same ingested corpus
     - `Agents` (`agents`): per-agent sections (`AgentReportSection`) for every active
       agent, each containing its own totals, cost, cache, coverage, request sizes,
       `effort`/`model`/`project` breakdowns, recent daily rows, and agent-scoped
       diagnostics
     - `Sessions` (`sessions`): session inventory rows
     - `Full` (`full`): expands to `summary,breakdowns,daily,agents`
   - Extend `ReportDocument` with additive, skip-when-empty optional fields (`views`,
     `daily`, `agents`, `sessions`) so default `report` (`summary,breakdowns`) keeps
     exact JSON parity with existing goldens.
   - Add `report_with_options(...)` in `urollup-core::query` accepting requested views,
     timezone, and optional trailing day count (`last_days`).
   - Add CLI controls:
     - `report --view <VIEW>` (repeatable, comma-delimited) and `--full` (conflicts with
       `--view`, shorthand for `--view full`)
     - `--last <N|all>` on `report` and `daily`: keeps the trailing `N` calendar days in
       the report timezone (`full` defaults its embedded daily section to the last 14
       days when `--since`, `--until` and `--last` are omitted; `--last all` or explicit
       `--since`/`--until` shows every day in the window)
     - `--top <N>` on `sessions` as well as `report` (capping human/Markdown session
       rows with a conserved `other (K more)` row while keeping JSON/YAML/JSONL
       complete).

### Stacked PR Architecture

All new work stacks formally on top of PR #50 (`feat/real-world-rollup-cleanups`) via
`gh stack`:

1. **Layer 1 (PR #50, existing):** `feat/real-world-rollup-cleanups` — 2026 pricing,
   `<synthetic>`, format-drift ceilings, Antigravity effort/worktrees,
   `AGENT BREAKDOWN`, `--top`, currency formatting.
2. **Layer 2 (`feat/spec-and-structured-formats`):** This plan spec, `PROVENANCE.md`
   update, dependency-free `yaml` emitter (from `fdu`), and
   `--format yaml|jsonl|markdown` across `report`, `daily` and `sessions`.
3. **Layer 3 (`feat/visual-text-color-and-bars`):** `--format text`, `--bar-size <N>`,
   `--compact`, `--no-cost`, and `fdu`-inspired semantic terminal color styling
   (pad-before-style) with TTY/pipe/`NO_COLOR`/`FORCE_COLOR` tests.
4. **Layer 4 (`feat/multi-view-full-reports`):** Single-ingest multi-view query engine
   (`--view`, `--full`, `--last <N|all>`, `sessions --top <N>`), per-agent sections,
   full rendering across all 6 formats, CLI/process/golden tests and doc updates.

## Implementation Plan

### Phase 1: Plan Spec & Structured/Document Formats (Layer 2)

- [ ] Commit this spec and record `fdu` YAML emitter provenance in `PROVENANCE.md`.
- [ ] Add dependency-free `crates/urollup/src/yaml.rs` adapted from `fdu`
  (`emit_scalar.rs`
  + `emit_yaml.rs`) with full YAML 1.1/1.2 scalar conformance corpus tests.
- [ ] Add `OutputFormat::{Jsonl, Yaml, Markdown}` (with `md` alias) across `report`,
  `daily` and `sessions`, ensuring machine and Markdown formats never emit ANSI escapes.
- [ ] Add unit and CLI process tests covering JSON/YAML round-trip parity, JSONL line
  validity, and Markdown table formatting.

### Phase 2: Visual Text, Interactive Color & Presentation Flags (Layer 3)

- [ ] Implement `fdu`-inspired semantic ANSI styling in `crates/urollup/src/render.rs`
  with pad-before-style table rendering so colored output strips cleanly to plain
  output.
- [ ] Add `OutputFormat::Text` with proportional share bars (`█`/`░`) and share
  percentages, plus `--bar-size <N>`, `--compact` and `--no-cost` flags.
- [ ] Add unit and CLI process tests verifying TTY color auto-detection, `--color
  always|never|auto`, `NO_COLOR`, `FORCE_COLOR`, ANSI-strip alignment parity, bar width
  bounds, compact layout and `--no-cost`.

### Phase 3: Single-Ingest Full Multi-View Reports (Layer 4)

- [ ] Add `ReportView`, `ReportOptions`, `DailySection`, `AgentReportSection`,
  `SessionsSection` and `report_with_options` in `urollup-core::query`, plus `--last`
  calendar slicing in `daily` and `report`.
- [ ] Wire `report --view <VIEW>`, `report --full`, `report`/`daily --last <N|all>`, and
  `sessions --top <N>` in `crates/urollup/src/cli.rs`.
- [ ] Render all multi-view sections (`summary`, `breakdowns`, `daily`, `agents`,
  `sessions`, `full`) across all 6 formats (`table`, `text`, `markdown`, `json`,
  `jsonl`, `yaml`).
- [ ] Update `docs/usage-analysis.md`, `docs/urollup-design.md`, goldens, and run
  end-to-end verification on local multi-agent logs.

## Testing Strategy

- **Unit tests:** YAML 1.1/1.2 scalar quoting corpus (including dates, floats, booleans,
  control chars, unicode, nested maps/seqs); JSONL per-line JSON parsing; Markdown table
  escaping/conservation; ANSI-strip == plain byte-parity tests for `table` and `text`;
  share-bar math and edge cases (`0`, `<1%`, `100%`, `bar_size = 0`); multi-view
  conservation (per-agent sums == combined totals, `--last` day slicing).
- **CLI process tests (`crates/urollup/tests/cli_process.rs`):** End-to-end invocations
  for every format (`table`, `text`, `markdown`, `json`, `jsonl`, `yaml`),
  `--view full`, `--full`, `--last`, `--top`, `--compact`, `--bar-size`, `--no-cost`,
  and `--color` precedence across mixed Claude + Codex + Antigravity fixtures.
- **Golden & handoff gates:** `make golden e2e-results parity golden-lint
  docs-format-check clippy audit fmt-check toml-fmt-check dependency-guard`, MSRV
  `1.89.0`, and `cargo test --locked --release -p urollup-core --test memory_model`.

## Rollout Plan

Deliver as a 4-layer formal GitHub PR stack (`gh stack`) anchored on PR #50. Each layer
passes independent `tbd` review (`review-github-pr`) and full 16-job CI before merge;
merging waits for explicit maintainer confirmation under `github-merge: confirm-every`.

## Open Questions

- None blocking; `--format csv` and static `--format html` remain tracked in their
  existing post-alpha beads (`uro-9cvc`, `uro-ah7a`).

## References

- [fdu Output Design](https://github.com/jlevy/fdu/blob/bd7de58de9275919f740145a9d54926bd5f7a6e6/docs/project/architecture/fdu-output-design.md)
- [urollup Design Specification](../../../urollup-design.md)
- [Usage Analysis Guide](../../../usage-analysis.md)
- [Provenance](../../../../PROVENANCE.md)

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
