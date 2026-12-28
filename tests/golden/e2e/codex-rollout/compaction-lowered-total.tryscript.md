---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/compaction-lowered-total
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/compaction-lowered-total

The fixture case
[`codex-rollout/compaction-lowered-total`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/compaction-lowered-total/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-13  (1 active day, 1 session)
Requests       5
Uncached input 46.0K
Cache read     213.0K
Cache write    0
Output         6,000
Reasoning      2,300
Total tokens   265.0K
Averages       53.0K tok/req  $0.20/day  $0.76/M tok

COST (list-price estimate)
Estimate  $0.20
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (265.0K / 265.0K tokens, 100.0%)

CACHE
Requests  5 cache-read  0 cache-write  (5 known / 0 unknown cache)  Read share 82.2%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 40.0K  p90 120.0K  p99 120.0K  max 120.0K

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL   COST
-----  --------  ------  ------  ------  -----
codex         5  259.0K   6,000  265.0K  $0.20
-----  --------  ------  ------  ------  -----
TOTAL         5  259.0K   6,000  265.0K  $0.20

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------------  --------  ------  ------  ------  -----
gpt-5.2-codex         5  259.0K   6,000  265.0K  $0.20
-------------  --------  ------  ------  ------  -----
TOTAL                 5  259.0K   6,000  265.0K  $0.20

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------  --------  ------  ------  ------  -----
project         5  259.0K   6,000  265.0K  $0.20
-------  --------  ------  ------  ------  -----
TOTAL           5  259.0K   6,000  265.0K  $0.20

EFFORT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL   COST
------  --------  ------  ------  ------  -----
high           3  169.0K   3,500  172.5K  $0.13
medium         2   90.0K   2,500   92.5K  $0.07
------  --------  ------  ------  ------  -----
TOTAL          5  259.0K   6,000  265.0K  $0.20

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
  "first_date": "2026-09-13",
  "last_date": "2026-09-13",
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
      "USD": "0.201775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 265000,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 5,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 213000,
    "inclusive_input_tokens": 259000
  },
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    }
  ],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 46000,
      "cache_read": 213000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 6000,
      "reasoning": 2300,
      "total": 265000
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46000,
          "cache_read": 213000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 6000,
          "reasoning": 2300,
          "total": 265000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.201775"
          },
          "priced_tokens": 265000,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46000,
          "cache_read": 213000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 6000,
          "reasoning": 2300,
          "total": 265000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.201775"
          },
          "priced_tokens": 265000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "high",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 31000,
          "cache_read": 138000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3500,
          "reasoning": 1300,
          "total": 172500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.1274"
          },
          "priced_tokens": 172500,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 15000,
          "cache_read": 75000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 1000,
          "total": 92500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.074375"
          },
          "priced_tokens": 92500,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46000,
          "cache_read": 213000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 6000,
          "reasoning": 2300,
          "total": 265000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.201775"
          },
          "priced_tokens": 265000,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46000,
          "cache_read": 213000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 6000,
          "reasoning": 2300,
          "total": 265000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.201775"
          },
          "priced_tokens": 265000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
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
2026-09-13         5     46.0K      213.0K            0   6,000  265.0K  $0.20
----------  --------  --------  ----------  -----------  ------  ------  -----
TOTAL              5     46.0K      213.0K            0   6,000  265.0K  $0.20

COST (list-price estimate)
Estimate  $0.20
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (265.0K / 265.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.201775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 265000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-13",
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 46000,
        "cache_read": 213000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 6000,
        "reasoning": 2300,
        "total": 265000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.201775"
        },
        "priced_tokens": 265000,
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-13  2026-09-13         5  265.0K  82.2%  $0.20
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    5  265.0K  82.2%  $0.20

COST (list-price estimate)
Estimate  $0.20
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (265.0K / 265.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.201775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 265000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-1v07wwy6vy0e39tjw13hkhb8gc",
      "session": "019f0000-0000-7000-8000-001500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/13/rollout-2026-09-13T09-00-00-019f0000-0000-7000-8000-001500000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/13/rollout-2026-09-13T09-00-00-019f0000-0000-7000-8000-001500000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 46000,
        "cache_read": 213000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 6000,
        "reasoning": 2300,
        "total": 265000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.201775"
        },
        "priced_tokens": 265000,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 213000,
        "inclusive_input_tokens": 259000
      },
      "first_date": "2026-09-13",
      "last_date": "2026-09-13",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-13  2026-09-13         5  265.0K  82.2%  $0.20
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    5  265.0K  82.2%  $0.20

COST (list-price estimate)
Estimate  $0.20
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (265.0K / 265.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.201775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 265000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-1v07wwy6vy0e39tjw13hkhb8gc",
      "session": "019f0000-0000-7000-8000-001500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/13/rollout-2026-09-13T09-00-00-019f0000-0000-7000-8000-001500000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/13/rollout-2026-09-13T09-00-00-019f0000-0000-7000-8000-001500000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 46000,
        "cache_read": 213000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 6000,
        "reasoning": 2300,
        "total": 265000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.201775"
        },
        "priced_tokens": 265000,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 213000,
        "inclusive_input_tokens": 259000
      },
      "first_date": "2026-09-13",
      "last_date": "2026-09-13",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
