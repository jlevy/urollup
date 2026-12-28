# urollup-core

The accounting core of [urollup](https://github.com/jlevy/urollup): session log
discovery, local SQLite discovery metadata caching, ingestion, reconciliation, offline
list-price estimation (`urollup-2026.12` plus `urollup:PriceTable/v1` JSON overrides),
selection, and report/daily/sessions query contracts for Claude Code, Codex, and Gemini
Antigravity usage.

See the
[design specification](https://github.com/jlevy/urollup/blob/main/docs/urollup-design.md)
for the accounting model and invariants.

The core has no CLI, HTTP or async-runtime dependencies; the `urollup` executable
depends on it as an ordinary dependency.

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
