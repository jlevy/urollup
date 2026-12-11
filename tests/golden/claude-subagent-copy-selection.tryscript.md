---
sandbox: ../../crates/urollup-core/tests/fixtures/claude-project/resumed-subagent-copy
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# Exact Selection over a Copied Subagent

The `claude-project/resumed-subagent-copy` case: session `…001800000002` resumes
`…001800000001` and holds a byte-identical copy of its subagent `a0000000000180001`,
whose lines still name the first session.
Exact selection reads each subagent transcript’s first named session, so selecting
either session reads the copy, and each selection’s rows match the whole-history
`sessions` rows of the same threads.

## The Original Session

The first session and its subagent, whose responses the original transcript and the copy
record once.

```console
$ urollup sessions --session 00000000-0000-4000-8000-001800000001 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         2   1,880  44.1%  $0.0017
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   3,312  81.2%  $0.0047
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       4   5,192  67.8%  $0.0063

COST (list-price estimate)
Estimate  $0.0063
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  4 priced (4 default-assumed)  0 partial  0 unpriced  (5,192 / 5,192 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

## The Resumed Session

The resumed session and its own subagent; the copied subagent belongs to the first
session, so it is not in this subtree.

```console
$ urollup sessions --session 00000000-0000-4000-8000-001800000002 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0002/a0000000…0002  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         1     642   0.0%  $0.0009
00000000…0002                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   4,160  90.9%  $0.0038
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       3   4,802  79.1%  $0.0048

COST (list-price estimate)
Estimate  $0.0048
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (4,802 / 4,802 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

## The Copy’s Path

The copy holds only the first session’s subagent records, so its path names that
subagent.

```console
$ urollup sessions --session projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180001.jsonl --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION                      AGENT   PROJECT  MODEL             FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  ----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5  2026-09-06  2026-09-06         2   1,880  44.1%  $0.0017
---------------------------  ------  -------  ----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                                      2   1,880  44.1%  $0.0017

COST (list-price estimate)
Estimate  $0.0017
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (1,880 / 1,880 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
