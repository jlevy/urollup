---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/guardian-migrated-boundary
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/guardian-migrated-boundary

The fixture case
[`codex-rollout/guardian-migrated-boundary`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/guardian-migrated-boundary/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-19  (1 active day, 3 sessions)
Requests       5
Uncached input 10.2K
Cache read     10.0K
Cache write    0
Output         990
Reasoning      340
Total tokens   21.2K
Averages       4,238 tok/req  $0.02+/day  $0.93/M tok

COST (list-price estimate)
Estimate  $0.02+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  1 unpriced  (17.0K / 21.2K tokens, 80.4%)
Unpriced  missing-model x1

CACHE
Requests  4 cache-read  0 cache-write  (5 known / 0 unknown cache)  Read share 49.5%

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 1 gap(s), 1 thread(s), 1 excluded request(s)

REQUEST SIZES (inclusive input tokens)
Count 5  p50 3,000  p90 9,000  p99 9,000  max 9,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         5  20.2K     990  21.2K  $0.02+
-----  --------  -----  ------  -----  -----
TOTAL         5  20.2K     990  21.2K  $0.02+

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
gpt-5.2-codex             1  9,000     600  9,600    $0.01
codex-auto-review         3  7,200     240  7,440  $0.0012
unknown                   1  4,000     150  4,150        -
-----------------  --------  -----  ------  -----  -------
TOTAL                     5  20.2K     990  21.2K    $0.02+

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         5  20.2K     990  21.2K  $0.02+
-------  --------  -----  ------  -----  -----
TOTAL           5  20.2K     990  21.2K  $0.02+

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
medium          1  9,000     600  9,600    $0.01
low             3  7,200     240  7,440  $0.0012
unknown         1  4,000     150  4,150        -
-------  --------  -----  ------  -----  -------
TOTAL           5  20.2K     990  21.2K    $0.02+

DIAGNOSTICS
codex-history-boundary-unverified x1: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
  "first_date": "2026-09-19",
  "last_date": "2026-09-19",
  "active_days": 1,
  "session_count": 3,
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 1,
        "threads": 1,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.015888"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 17040,
    "unpriced_tokens": 4150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 10000,
    "inclusive_input_tokens": 20200
  },
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 1,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
    }
  ],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 10200,
      "cache_read": 10000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 990,
      "reasoning": 340,
      "total": 21190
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
          "uncached_input": 10200,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 990,
          "reasoning": 340,
          "total": 21190
        },
        "cost": {
          "known_amounts": {
            "USD": "0.015888"
          },
          "priced_tokens": 17040,
          "unpriced_tokens": 4150,
          "complete": false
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
          "uncached_input": 10200,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 990,
          "reasoning": 340,
          "total": 21190
        },
        "cost": {
          "known_amounts": {
            "USD": "0.015888"
          },
          "priced_tokens": 17040,
          "unpriced_tokens": 4150,
          "complete": false
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "low",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4200,
          "cache_read": 3000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 240,
          "reasoning": 90,
          "total": 7440
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001188"
          },
          "priced_tokens": 7440,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 600,
          "reasoning": 200,
          "total": 9600
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0147"
          },
          "priced_tokens": 9600,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "unknown",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 150,
          "reasoning": 50,
          "total": 4150
        },
        "cost": {
          "known_amounts": {},
          "priced_tokens": 0,
          "unpriced_tokens": 4150,
          "complete": false
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "codex-auto-review",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4200,
          "cache_read": 3000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 240,
          "reasoning": 90,
          "total": 7440
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001188"
          },
          "priced_tokens": 7440,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 600,
          "reasoning": 200,
          "total": 9600
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0147"
          },
          "priced_tokens": 9600,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "unknown",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 150,
          "reasoning": 50,
          "total": 4150
        },
        "cost": {
          "known_amounts": {},
          "priced_tokens": 0,
          "unpriced_tokens": 4150,
          "complete": false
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
          "uncached_input": 10200,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 990,
          "reasoning": 340,
          "total": 21190
        },
        "cost": {
          "known_amounts": {
            "USD": "0.015888"
          },
          "priced_tokens": 17040,
          "unpriced_tokens": 4150,
          "complete": false
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 3000,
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
2026-09-19         5     10.2K       10.0K            0     990  21.2K  $0.02+
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              5     10.2K       10.0K            0     990  21.2K  $0.02+

COST (list-price estimate)
Estimate  $0.02+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  1 unpriced  (17.0K / 21.2K tokens, 80.4%)
Unpriced  missing-model x1

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 1 gap(s), 1 thread(s), 1 excluded request(s)

DIAGNOSTICS
codex-history-boundary-unverified x1: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 1,
        "threads": 1,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.015888"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 17040,
    "unpriced_tokens": 4150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "date": "2026-09-19",
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10200,
        "cache_read": 10000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 990,
        "reasoning": 340,
        "total": 21190
      },
      "cost": {
        "known_amounts": {
          "USD": "0.015888"
        },
        "priced_tokens": 17040,
        "unpriced_tokens": 4150,
        "complete": false
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 1,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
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

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------   -------
019f0000…0001  codex  project  gpt-5.2-codex      2026-09-19  2026-09-19         1   9,600  66.7%    $0.01
019f0000…0002  codex  project  codex-auto-review  2026-09-19  2026-09-19         2   5,580  37.0%  $0.0009
019f0000…0003  codex  project  codex-auto-review  2026-09-19  2026-09-19         2   6,010  34.5%  $0.0003+  partial
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------   -------
TOTAL (3)                                                                        5   21.2K  49.5%    $0.02+  partial

COST (list-price estimate)
Estimate  $0.02+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  1 unpriced  (17.0K / 21.2K tokens, 80.4%)
Unpriced  missing-model x1

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 1 gap(s), 1 thread(s), 1 excluded request(s)

DIAGNOSTICS
codex-history-boundary-unverified x1: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 1,
        "threads": 1,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.015888"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 17040,
    "unpriced_tokens": 4150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "session": "019f0000-0000-7000-8000-001800000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-00-00-019f0000-0000-7000-8000-001800000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-00-00-019f0000-0000-7000-8000-001800000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 9600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0147"
        },
        "priced_tokens": 9600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6000,
        "inclusive_input_tokens": 9000
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6677t9nz0gvmcckg2155pb16rb",
      "session": "019f0000-0000-7000-8000-001800000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-00-30-019f0000-0000-7000-8000-001800000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-00-30-019f0000-0000-7000-8000-001800000002.jsonl"
      ],
      "parent_thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "parent_session": "019f0000-0000-7000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3400,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 180,
        "reasoning": 70,
        "total": 5580
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000936"
        },
        "priced_tokens": 5580,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5400
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7pewbzqqw85gcpmgzy1ng3gvf9",
      "session": "019f0000-0000-7000-8000-001800000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-01-00-019f0000-0000-7000-8000-001800000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-01-00-019f0000-0000-7000-8000-001800000003.jsonl"
      ],
      "parent_thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "parent_session": "019f0000-0000-7000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3800,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 210,
        "reasoning": 70,
        "total": 6010
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000252"
        },
        "priced_tokens": 1860,
        "unpriced_tokens": 4150,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5800
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": true
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 1,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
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

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------   -------
019f0000…0001  codex  project  gpt-5.2-codex      2026-09-19  2026-09-19         1   9,600  66.7%    $0.01
019f0000…0002  codex  project  codex-auto-review  2026-09-19  2026-09-19         2   5,580  37.0%  $0.0009
019f0000…0003  codex  project  codex-auto-review  2026-09-19  2026-09-19         2   6,010  34.5%  $0.0003+  partial
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------   -------
TOTAL (3)                                                                        5   21.2K  49.5%    $0.02+  partial

COST (list-price estimate)
Estimate  $0.02+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  1 unpriced  (17.0K / 21.2K tokens, 80.4%)
Unpriced  missing-model x1

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 1 gap(s), 1 thread(s), 1 excluded request(s)

DIAGNOSTICS
codex-history-boundary-unverified x1: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 1,
        "threads": 1,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.015888"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 17040,
    "unpriced_tokens": 4150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "session": "019f0000-0000-7000-8000-001800000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-00-00-019f0000-0000-7000-8000-001800000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-00-00-019f0000-0000-7000-8000-001800000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 9600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0147"
        },
        "priced_tokens": 9600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6000,
        "inclusive_input_tokens": 9000
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6677t9nz0gvmcckg2155pb16rb",
      "session": "019f0000-0000-7000-8000-001800000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-00-30-019f0000-0000-7000-8000-001800000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-00-30-019f0000-0000-7000-8000-001800000002.jsonl"
      ],
      "parent_thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "parent_session": "019f0000-0000-7000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3400,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 180,
        "reasoning": 70,
        "total": 5580
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000936"
        },
        "priced_tokens": 5580,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5400
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7pewbzqqw85gcpmgzy1ng3gvf9",
      "session": "019f0000-0000-7000-8000-001800000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/19/rollout-2026-09-19T10-01-00-019f0000-0000-7000-8000-001800000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/19/rollout-2026-09-19T10-01-00-019f0000-0000-7000-8000-001800000003.jsonl"
      ],
      "parent_thread": "thr-v1-28kcjsrhm8jqxx1g09tvfcr2nh",
      "parent_session": "019f0000-0000-7000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3800,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 210,
        "reasoning": 70,
        "total": 6010
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000252"
        },
        "priced_tokens": 1860,
        "unpriced_tokens": 4150,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5800
      },
      "first_date": "2026-09-19",
      "last_date": "2026-09-19",
      "undated_requests": 0,
      "partial": true
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 1,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
