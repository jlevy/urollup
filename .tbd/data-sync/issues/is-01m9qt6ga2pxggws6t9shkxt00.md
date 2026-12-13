---
type: is
id: is-01m9qt6ga2pxggws6t9shkxt00
title: Add fdu-style progress_line renderer, TerminalFacts, and --progress CLI flag
kind: task
status: open
priority: 2
version: 1
labels: []
dependencies: []
parent_id: is-01m9qt6enp7911xnbey6vdv5z7
created_at: 2026-12-13T13:41:39.777Z
updated_at: 2026-12-13T13:41:39.777Z
---
Implement crates/urollup/src/progress_line.rs (ProgressMode, TerminalFacts, should_draw, render_frame with braille spinner, agent label, padded phase, aligned metrics, elapsed time, optional throughput rates after 5s, and graceful width shrinking) plus --progress <auto|always|never> keeping --no-progress compatible.
