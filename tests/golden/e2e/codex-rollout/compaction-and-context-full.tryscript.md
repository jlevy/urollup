---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/compaction-and-context-full
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/compaction-and-context-full

The fixture case
[`codex-rollout/compaction-and-context-full`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/compaction-and-context-full/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-03  (1 active day, 1 session)
Requests       3
Uncached input 49.0K
Cache read     141.0K
Cache write    0
Output         4,400
Reasoning      1,700
Total tokens   194.4K
Averages       64.8K tok/req  $0.17/day  $0.88/M tok

COST (list-price estimate)
Estimate  $0.17
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (194.4K / 194.4K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 74.2%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 40.0K  p90 120.0K  p99 120.0K  max 120.0K

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL   COST
-----  --------  ------  ------  ------  -----
codex         3  190.0K   4,400  194.4K  $0.17
-----  --------  ------  ------  ------  -----
TOTAL         3  190.0K   4,400  194.4K  $0.17

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------------  --------  ------  ------  ------  -----
gpt-5.2-codex         3  190.0K   4,400  194.4K  $0.17
-------------  --------  ------  ------  ------  -----
TOTAL                 3  190.0K   4,400  194.4K  $0.17

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------  --------  ------  ------  ------  -----
project         3  190.0K   4,400  194.4K  $0.17
-------  --------  ------  ------  ------  -----
TOTAL           3  190.0K   4,400  194.4K  $0.17

EFFORT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL   COST
------  --------  ------  ------  ------  -----
medium         3  190.0K   4,400  194.4K  $0.17
------  --------  ------  ------  ------  -----
TOTAL          3  190.0K   4,400  194.4K  $0.17

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
codex-estimate-compaction x1: Codex emitted an estimate with zero input and output tokens
codex-estimate-context-window-fill x1: Codex emitted an estimate with zero input and output tokens
? 0
```

## Report JSON

```console
$ urollup report --all --format json --timezone UTC
{
  "schema_version": 2,
  "query": {
    "command": "report",
    "selection": "all",
    "scope": "self",
    "timezone": "UTC"
  },
  "first_date": "2026-09-03",
  "last_date": "2026-09-03",
  "active_days": 1,
  "session_count": 1,
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": true,
    "unresolved": {
      "requests": 0,
      "tokens": {}
    },
    "possible": {
      "requests": 0,
      "tokens": {}
    }
  },
  "pricing": {
    "table": "urollup-2026.12",
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.172025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 194400,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 141000,
    "inclusive_input_tokens": 190000
  },
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    },
    {
      "code": "codex-estimate-compaction",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    },
    {
      "code": "codex-estimate-context-window-fill",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    }
  ],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 49000,
      "cache_read": 141000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 4400,
      "reasoning": 1700,
      "total": 194400
    },
    "unresolved": {
      "requests": 0,
      "tokens": {}
    },
    "possible": {
      "requests": 0,
      "tokens": {}
    }
  },
  "breakdowns": {
    "account": [
      {
        "group": "account",
        "value": "unknown",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 49000,
          "cache_read": 141000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 4400,
          "reasoning": 1700,
          "total": 194400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.172025"
          },
          "priced_tokens": 194400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "codex",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 49000,
          "cache_read": 141000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 4400,
          "reasoning": 1700,
          "total": 194400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.172025"
          },
          "priced_tokens": 194400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 49000,
          "cache_read": 141000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 4400,
          "reasoning": 1700,
          "total": 194400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.172025"
          },
          "priced_tokens": 194400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 49000,
          "cache_read": 141000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 4400,
          "reasoning": 1700,
          "total": 194400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.172025"
          },
          "priced_tokens": 194400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "project": [
      {
        "group": "project",
        "value": "project",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 49000,
          "cache_read": 141000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 4400,
          "reasoning": 1700,
          "total": 194400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.172025"
          },
          "priced_tokens": 194400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 40000,
    "p90": 120000,
    "p99": 120000,
    "max": 120000
  }
}
? 0
```

## Daily

```console
$ urollup daily --all --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT   TOTAL   COST
----------  --------  --------  ----------  -----------  ------  ------  -----
2026-09-03         3     49.0K      141.0K            0   4,400  194.4K  $0.17
----------  --------  --------  ----------  -----------  ------  ------  -----
TOTAL              3     49.0K      141.0K            0   4,400  194.4K  $0.17

COST (list-price estimate)
Estimate  $0.17
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (194.4K / 194.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
codex-estimate-compaction x1: Codex emitted an estimate with zero input and output tokens
codex-estimate-context-window-fill x1: Codex emitted an estimate with zero input and output tokens
? 0
```

## Daily JSON

```console
$ urollup daily --all --format json --timezone UTC
{
  "schema_version": 2,
  "query": {
    "command": "daily",
    "selection": "all",
    "scope": "self",
    "timezone": "UTC"
  },
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": true,
    "unresolved": {
      "requests": 0,
      "tokens": {}
    },
    "possible": {
      "requests": 0,
      "tokens": {}
    }
  },
  "pricing": {
    "table": "urollup-2026.12",
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.172025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 194400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-03",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 49000,
        "cache_read": 141000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 4400,
        "reasoning": 1700,
        "total": 194400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.172025"
        },
        "priced_tokens": 194400,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    },
    {
      "code": "codex-estimate-compaction",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    },
    {
      "code": "codex-estimate-context-window-fill",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    }
  ]
}
? 0
```

## Sessions

```console
$ urollup sessions --all --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-03  2026-09-03         3  194.4K  74.2%  $0.17
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3  194.4K  74.2%  $0.17

COST (list-price estimate)
Estimate  $0.17
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (194.4K / 194.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
codex-estimate-compaction x1: Codex emitted an estimate with zero input and output tokens
codex-estimate-context-window-fill x1: Codex emitted an estimate with zero input and output tokens
? 0
```

## Sessions JSON

```console
$ urollup sessions --all --format json --timezone UTC
{
  "schema_version": 2,
  "query": {
    "command": "sessions",
    "selection": "all",
    "scope": "self",
    "timezone": "UTC"
  },
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": true,
    "unresolved": {
      "requests": 0,
      "tokens": {}
    },
    "possible": {
      "requests": 0,
      "tokens": {}
    }
  },
  "pricing": {
    "table": "urollup-2026.12",
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.172025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 194400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-3gb8qga70xwagrm0mdc8t6dya2",
      "session": "019f0000-0000-7000-8000-000400000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/03/rollout-2026-09-03T12-00-00-019f0000-0000-7000-8000-000400000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/03/rollout-2026-09-03T12-00-00-019f0000-0000-7000-8000-000400000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 49000,
        "cache_read": 141000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 4400,
        "reasoning": 1700,
        "total": 194400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.172025"
        },
        "priced_tokens": 194400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 141000,
        "inclusive_input_tokens": 190000
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    },
    {
      "code": "codex-estimate-compaction",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    },
    {
      "code": "codex-estimate-context-window-fill",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    }
  ]
}
? 0
```

## Sessions (explicit source)

```console
$ urollup sessions --source . --no-default-sources --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-03  2026-09-03         3  194.4K  74.2%  $0.17
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3  194.4K  74.2%  $0.17

COST (list-price estimate)
Estimate  $0.17
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (194.4K / 194.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
codex-estimate-compaction x1: Codex emitted an estimate with zero input and output tokens
codex-estimate-context-window-fill x1: Codex emitted an estimate with zero input and output tokens
? 0
```

## Sessions JSON (explicit source)

```console
$ urollup sessions --source . --no-default-sources --format json --timezone UTC
{
  "schema_version": 2,
  "query": {
    "command": "sessions",
    "selection": "all",
    "scope": "self",
    "timezone": "UTC"
  },
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": true,
    "unresolved": {
      "requests": 0,
      "tokens": {}
    },
    "possible": {
      "requests": 0,
      "tokens": {}
    }
  },
  "pricing": {
    "table": "urollup-2026.12",
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.172025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 194400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-3gb8qga70xwagrm0mdc8t6dya2",
      "session": "019f0000-0000-7000-8000-000400000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/03/rollout-2026-09-03T12-00-00-019f0000-0000-7000-8000-000400000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/03/rollout-2026-09-03T12-00-00-019f0000-0000-7000-8000-000400000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 49000,
        "cache_read": 141000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 4400,
        "reasoning": 1700,
        "total": 194400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.172025"
        },
        "priced_tokens": 194400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 141000,
        "inclusive_input_tokens": 190000
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    },
    {
      "code": "codex-estimate-compaction",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    },
    {
      "code": "codex-estimate-context-window-fill",
      "count": 1,
      "detail": "Codex emitted an estimate with zero input and output tokens"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
