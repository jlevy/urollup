---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/legacy-subagent-prefix
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/legacy-subagent-prefix

The fixture case
[`codex-rollout/legacy-subagent-prefix`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/legacy-subagent-prefix/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 4 sessions)
Requests       8
Uncached input 12.0K
Cache read     28.5K
Cache write    0
Output         2,500
Reasoning      820
Total tokens   43.0K
Averages       5,375 tok/req  $0.06/day  $1.42/M tok

COST (list-price estimate)
Estimate  $0.06
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  8 priced (8 default-assumed)  0 partial  0 unpriced  (43.0K / 43.0K tokens, 100.0%)

CACHE
Requests  8 cache-read  0 cache-write  (8 known / 0 unknown cache)  Read share 70.4%

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 8  p50 3,500  p90 9,000  p99 9,000  max 9,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         8  40.5K   2,500  43.0K  $0.06
-----  --------  -----  ------  -----  -----
TOTAL         8  40.5K   2,500  43.0K  $0.06

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         8  40.5K   2,500  43.0K  $0.06
-------------  --------  -----  ------  -----  -----
TOTAL                 8  40.5K   2,500  43.0K  $0.06

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         8  40.5K   2,500  43.0K  $0.06
-------  --------  -----  ------  -----  -----
TOTAL           8  40.5K   2,500  43.0K  $0.06

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         8  40.5K   2,500  43.0K  $0.06
------  --------  -----  ------  -----  -----
TOTAL          8  40.5K   2,500  43.0K  $0.06

DIAGNOSTICS
codex-copied-history-inferred x17: Codex copied-history boundary was inferred from legacy rollout records
thread-orphan x2: Codex thread names a parent whose rollout was not discovered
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
  "first_date": "2026-09-05",
  "last_date": "2026-09-05",
  "active_days": 1,
  "session_count": 4,
  "coverage": {
    "copies_excluded": 5,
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
      "USD": "0.0609875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 8,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 43000,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 8,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 8,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 28500,
    "inclusive_input_tokens": 40500
  },
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 17,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    },
    {
      "code": "thread-orphan",
      "count": 2,
      "detail": "Codex thread names a parent whose rollout was not discovered"
    }
  ],
  "totals": {
    "requests": {
      "owned": 8,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 12000,
      "cache_read": 28500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 2500,
      "reasoning": 820,
      "total": 43000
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
          "owned": 8,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 28500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 820,
          "total": 43000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0609875"
          },
          "priced_tokens": 43000,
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
          "owned": 8,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 28500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 820,
          "total": 43000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0609875"
          },
          "priced_tokens": 43000,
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
          "owned": 8,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 28500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 820,
          "total": 43000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0609875"
          },
          "priced_tokens": 43000,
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
          "owned": 8,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 28500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 820,
          "total": 43000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0609875"
          },
          "priced_tokens": 43000,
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
          "owned": 8,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 28500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2500,
          "reasoning": 820,
          "total": 43000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0609875"
          },
          "priced_tokens": 43000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 8,
    "p50": 3500,
    "p90": 9000,
    "p99": 9000,
    "max": 9000
  }
}
? 0
```

## Daily

```console
$ urollup daily --all --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT  TOTAL   COST
----------  --------  --------  ----------  -----------  ------  -----  -----
2026-09-05         8     12.0K       28.5K            0   2,500  43.0K  $0.06
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              8     12.0K       28.5K            0   2,500  43.0K  $0.06

COST (list-price estimate)
Estimate  $0.06
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  8 priced (8 default-assumed)  0 partial  0 unpriced  (43.0K / 43.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x17: Codex copied-history boundary was inferred from legacy rollout records
thread-orphan x2: Codex thread names a parent whose rollout was not discovered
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
    "copies_excluded": 5,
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
      "USD": "0.0609875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 8,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 43000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-05",
      "requests": {
        "owned": 8,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12000,
        "cache_read": 28500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 2500,
        "reasoning": 820,
        "total": 43000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0609875"
        },
        "priced_tokens": 43000,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 17,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    },
    {
      "code": "thread-orphan",
      "count": 2,
      "detail": "Codex thread names a parent whose rollout was not discovered"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   15.1K  89.7%    $0.01
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   16.5K  43.3%    $0.04
019f0000…0003  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   6,750  84.6%  $0.0062
019f0000…0004  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   4,700  77.8%  $0.0052
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (4)                                                                    8   43.0K  70.4%    $0.06

COST (list-price estimate)
Estimate  $0.06
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  8 priced (8 default-assumed)  0 partial  0 unpriced  (43.0K / 43.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x17: Codex copied-history boundary was inferred from legacy rollout records
thread-orphan x2: Codex thread names a parent whose rollout was not discovered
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
    "copies_excluded": 5,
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
      "USD": "0.0609875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 8,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 43000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0k2vgw8f5a6ad575m7j27e8vnf",
      "session": "019f0000-0000-7000-8000-000600000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T08-01-30-019f0000-0000-7000-8000-000600000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T08-01-30-019f0000-0000-7000-8000-000600000002.jsonl"
      ],
      "parent_thread": "thr-v1-7q3rw8a20ffnp0hn5738jdpmnm",
      "parent_session": "019f0000-0000-7000-8000-000600000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1500,
        "cache_read": 13000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 550,
        "reasoning": 200,
        "total": 15050
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0126"
        },
        "priced_tokens": 15050,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 13000,
        "inclusive_input_tokens": 14500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7q3rw8a20ffnp0hn5738jdpmnm",
      "session": "019f0000-0000-7000-8000-000600000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T08-00-00-019f0000-0000-7000-8000-000600000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T08-00-00-019f0000-0000-7000-8000-000600000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8500,
        "cache_read": 6500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1500,
        "reasoning": 500,
        "total": 16500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0370125"
        },
        "priced_tokens": 16500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6500,
        "inclusive_input_tokens": 15000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0demasgtqpc81av8pqp9qk44g2",
      "session": "019f0000-0000-7000-8000-000600000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T09-00-00-019f0000-0000-7000-8000-000600000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T09-00-00-019f0000-0000-7000-8000-000600000003.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 5500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 250,
        "reasoning": 50,
        "total": 6750
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0062125"
        },
        "priced_tokens": 6750,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5500,
        "inclusive_input_tokens": 6500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-52wfqca3118hs6n8v43yabkqmp",
      "session": "019f0000-0000-7000-8000-000600000004",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T10-00-00-019f0000-0000-7000-8000-000600000004.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T10-00-00-019f0000-0000-7000-8000-000600000004.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 3500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 200,
        "reasoning": 70,
        "total": 4700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0051625"
        },
        "priced_tokens": 4700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3500,
        "inclusive_input_tokens": 4500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 17,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    },
    {
      "code": "thread-orphan",
      "count": 2,
      "detail": "Codex thread names a parent whose rollout was not discovered"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   15.1K  89.7%    $0.01
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   16.5K  43.3%    $0.04
019f0000…0003  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   6,750  84.6%  $0.0062
019f0000…0004  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   4,700  77.8%  $0.0052
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (4)                                                                    8   43.0K  70.4%    $0.06

COST (list-price estimate)
Estimate  $0.06
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  8 priced (8 default-assumed)  0 partial  0 unpriced  (43.0K / 43.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x17: Codex copied-history boundary was inferred from legacy rollout records
thread-orphan x2: Codex thread names a parent whose rollout was not discovered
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
    "copies_excluded": 5,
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
      "USD": "0.0609875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 8,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 43000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0k2vgw8f5a6ad575m7j27e8vnf",
      "session": "019f0000-0000-7000-8000-000600000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T08-01-30-019f0000-0000-7000-8000-000600000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T08-01-30-019f0000-0000-7000-8000-000600000002.jsonl"
      ],
      "parent_thread": "thr-v1-7q3rw8a20ffnp0hn5738jdpmnm",
      "parent_session": "019f0000-0000-7000-8000-000600000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1500,
        "cache_read": 13000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 550,
        "reasoning": 200,
        "total": 15050
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0126"
        },
        "priced_tokens": 15050,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 13000,
        "inclusive_input_tokens": 14500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7q3rw8a20ffnp0hn5738jdpmnm",
      "session": "019f0000-0000-7000-8000-000600000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T08-00-00-019f0000-0000-7000-8000-000600000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T08-00-00-019f0000-0000-7000-8000-000600000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8500,
        "cache_read": 6500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1500,
        "reasoning": 500,
        "total": 16500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0370125"
        },
        "priced_tokens": 16500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6500,
        "inclusive_input_tokens": 15000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0demasgtqpc81av8pqp9qk44g2",
      "session": "019f0000-0000-7000-8000-000600000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T09-00-00-019f0000-0000-7000-8000-000600000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T09-00-00-019f0000-0000-7000-8000-000600000003.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 5500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 250,
        "reasoning": 50,
        "total": 6750
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0062125"
        },
        "priced_tokens": 6750,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5500,
        "inclusive_input_tokens": 6500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-52wfqca3118hs6n8v43yabkqmp",
      "session": "019f0000-0000-7000-8000-000600000004",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T10-00-00-019f0000-0000-7000-8000-000600000004.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T10-00-00-019f0000-0000-7000-8000-000600000004.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 3500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 200,
        "reasoning": 70,
        "total": 4700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0051625"
        },
        "priced_tokens": 4700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3500,
        "inclusive_input_tokens": 4500
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 17,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    },
    {
      "code": "thread-orphan",
      "count": 2,
      "detail": "Codex thread names a parent whose rollout was not discovered"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
