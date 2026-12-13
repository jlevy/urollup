---
type: is
id: is-01m9qt6gvdp2dfdmfvyc0998xv
title: Add background progress_ticker thread and wire into CLI execution
kind: task
status: open
priority: 2
version: 1
labels: []
dependencies: []
parent_id: is-01m9qt6enp7911xnbey6vdv5z7
created_at: 2026-12-13T13:41:40.332Z
updated_at: 2026-12-13T13:41:40.332Z
---
Implement crates/urollup/src/progress_ticker.rs (Ticker, Line, ProgressIo, Timing with 500ms first-frame delay and 100ms redraw tick, guaranteed erase before output/diagnostics/drop) and integrate into crates/urollup/src/cli.rs.
