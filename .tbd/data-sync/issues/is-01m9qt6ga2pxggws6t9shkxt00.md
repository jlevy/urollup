---
type: is
id: is-01m9qt6ga2pxggws6t9shkxt00
title: Add fdu-style progress_line renderer, TerminalFacts, and --progress CLI flag
kind: task
status: closed
priority: 2
version: 3
labels: []
dependencies: []
parent_id: is-01m9qt6enp7911xnbey6vdv5z7
review: null
created_at: 2026-12-13T13:41:39.777Z
updated_at: 2026-12-14T16:15:19.697Z
closed_at: 2026-12-14T16:15:19.697Z
close_reason: "Merged PR #60 (head 55d63e6, merge commit 545ddbc) with Review A findings A1-A8 fixed and 16/16 CI green (run 49328185599)."
resolution: null
duplicate_of: null
---
Implement crates/urollup/src/progress_line.rs (ProgressMode, TerminalFacts, should_draw, render_frame with braille spinner, agent label, padded phase, aligned metrics, elapsed time, optional throughput rates after 5s, and graceful width shrinking) plus --progress <auto|always|never> keeping --no-progress compatible.

## Notes

Updated PR #60 (30870b8, 4f1ff5f) with consistent middle-dot bullets, fixed-width segments, Unix tty width probe, and Windows build fix; 16/16 CI green.
