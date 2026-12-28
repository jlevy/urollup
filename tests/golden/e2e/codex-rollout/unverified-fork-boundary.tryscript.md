---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/unverified-fork-boundary
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/unverified-fork-boundary

The fixture case
[`codex-rollout/unverified-fork-boundary`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/unverified-fork-boundary/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-18  (1 active day, 2 sessions)
Requests       2
Uncached input 5,000
Cache read     2,500
Cache write    0
Output         500
Reasoning      120
Total tokens   8,000
Averages       4,000 tok/req  $0.02/day  $2.02/M tok

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,000 / 8,000 tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 33.3%

COVERAGE
Status partial (unobserved-gap)  Copies excluded 4  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 2 gap(s), 2 thread(s), 3 excluded request(s), 10.2K excluded tokens

REQUEST SIZES (inclusive input tokens)
Count 2  p50 1,500  p90 6,000  p99 6,000  max 6,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         2  7,500     500  8,000  $0.02
-----  --------  -----  ------  -----  -----
TOTAL         2  7,500     500  8,000  $0.02

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         2  7,500     500  8,000  $0.02
-------------  --------  -----  ------  -----  -----
TOTAL                 2  7,500     500  8,000  $0.02

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         2  7,500     500  8,000  $0.02
-------  --------  -----  ------  -----  -----
TOTAL           2  7,500     500  8,000  $0.02

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         2  7,500     500  8,000  $0.02
------  --------  -----  ------  -----  -----
TOTAL          2  7,500     500  8,000  $0.02

DIAGNOSTICS
codex-history-boundary-unverified x3: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
  "first_date": "2026-09-18",
  "last_date": "2026-09-18",
  "active_days": 1,
  "session_count": 2,
  "coverage": {
    "copies_excluded": 4,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 2,
        "threads": 2,
        "excluded_requests": 3,
        "excluded_tokens": {
          "uncached_input": 6100,
          "cache_read": 3400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 650,
          "reasoning": 160,
          "total": 10150
        }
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
      "USD": "0.0161875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8000,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 2500,
    "inclusive_input_tokens": 7500
  },
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 3,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
    }
  ],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 5000,
      "cache_read": 2500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 500,
      "reasoning": 120,
      "total": 8000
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5000,
          "cache_read": 2500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 120,
          "total": 8000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0161875"
          },
          "priced_tokens": 8000,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5000,
          "cache_read": 2500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 120,
          "total": 8000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0161875"
          },
          "priced_tokens": 8000,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5000,
          "cache_read": 2500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 120,
          "total": 8000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0161875"
          },
          "priced_tokens": 8000,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5000,
          "cache_read": 2500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 120,
          "total": 8000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0161875"
          },
          "priced_tokens": 8000,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5000,
          "cache_read": 2500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 120,
          "total": 8000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0161875"
          },
          "priced_tokens": 8000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 1500,
    "p90": 6000,
    "p99": 6000,
    "max": 6000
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
2026-09-18         2     5,000       2,500            0     500  8,000  $0.02
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              2     5,000       2,500            0     500  8,000  $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,000 / 8,000 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 4  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 2 gap(s), 2 thread(s), 3 excluded request(s), 10.2K excluded tokens

DIAGNOSTICS
codex-history-boundary-unverified x3: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "copies_excluded": 4,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 2,
        "threads": 2,
        "excluded_requests": 3,
        "excluded_tokens": {
          "uncached_input": 6100,
          "cache_read": 3400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 650,
          "reasoning": 160,
          "total": 10150
        }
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
      "USD": "0.0161875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-18",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5000,
        "cache_read": 2500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 500,
        "reasoning": 120,
        "total": 8000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0161875"
        },
        "priced_tokens": 8000,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 3,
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
019f0000…0003  codex  project  -              -           -                  0       -      -        -  partial
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         1   6,400  33.3%    $0.01
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         1   1,600  33.3%  $0.0032  partial
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
TOTAL (3)                                                                    2   8,000  33.3%    $0.02  partial

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,000 / 8,000 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 4  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 2 gap(s), 2 thread(s), 3 excluded request(s), 10.2K excluded tokens

DIAGNOSTICS
codex-history-boundary-unverified x3: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "copies_excluded": 4,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 2,
        "threads": 2,
        "excluded_requests": 3,
        "excluded_tokens": {
          "uncached_input": 6100,
          "cache_read": 3400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 650,
          "reasoning": 160,
          "total": 10150
        }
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
      "USD": "0.0161875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4v2gk2vh2xghps98t1xx79s9hr",
      "session": "019f0000-0000-7000-8000-001600000003",
      "agent": "codex",
      "project": "project",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-03-00-019f0000-0000-7000-8000-001600000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-03-00-019f0000-0000-7000-8000-001600000003.jsonl"
      ],
      "parent_thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "parent_session": "019f0000-0000-7000-8000-001600000001",
      "requests": {
        "owned": 0,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {},
      "cost": {
        "known_amounts": {},
        "priced_tokens": 0,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 0,
        "requests_with_unknown_cache": 0
      },
      "undated_requests": 0,
      "partial": true
    },
    {
      "thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "session": "019f0000-0000-7000-8000-001600000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-00-00-019f0000-0000-7000-8000-001600000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-00-00-019f0000-0000-7000-8000-001600000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 400,
        "reasoning": 100,
        "total": 6400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01295"
        },
        "priced_tokens": 6400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 6000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-3nnt8ce52v76mwgg06hxyx2ckk",
      "session": "019f0000-0000-7000-8000-001600000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-02-00-019f0000-0000-7000-8000-001600000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-02-00-019f0000-0000-7000-8000-001600000002.jsonl"
      ],
      "parent_thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "parent_session": "019f0000-0000-7000-8000-001600000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 100,
        "reasoning": 20,
        "total": 1600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0032375"
        },
        "priced_tokens": 1600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 500,
        "inclusive_input_tokens": 1500
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": true
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 3,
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
019f0000…0003  codex  project  -              -           -                  0       -      -        -  partial
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         1   6,400  33.3%    $0.01
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         1   1,600  33.3%  $0.0032  partial
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
TOTAL (3)                                                                    2   8,000  33.3%    $0.02  partial

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,000 / 8,000 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 4  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap unverified-history-boundary: 2 gap(s), 2 thread(s), 3 excluded request(s), 10.2K excluded tokens

DIAGNOSTICS
codex-history-boundary-unverified x3: Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals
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
    "copies_excluded": 4,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "unverified-history-boundary",
        "count": 2,
        "threads": 2,
        "excluded_requests": 3,
        "excluded_tokens": {
          "uncached_input": 6100,
          "cache_read": 3400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 650,
          "reasoning": 160,
          "total": 10150
        }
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
      "USD": "0.0161875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4v2gk2vh2xghps98t1xx79s9hr",
      "session": "019f0000-0000-7000-8000-001600000003",
      "agent": "codex",
      "project": "project",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-03-00-019f0000-0000-7000-8000-001600000003.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-03-00-019f0000-0000-7000-8000-001600000003.jsonl"
      ],
      "parent_thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "parent_session": "019f0000-0000-7000-8000-001600000001",
      "requests": {
        "owned": 0,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {},
      "cost": {
        "known_amounts": {},
        "priced_tokens": 0,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 0,
        "requests_with_unknown_cache": 0
      },
      "undated_requests": 0,
      "partial": true
    },
    {
      "thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "session": "019f0000-0000-7000-8000-001600000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-00-00-019f0000-0000-7000-8000-001600000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-00-00-019f0000-0000-7000-8000-001600000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 400,
        "reasoning": 100,
        "total": 6400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01295"
        },
        "priced_tokens": 6400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 6000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-3nnt8ce52v76mwgg06hxyx2ckk",
      "session": "019f0000-0000-7000-8000-001600000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T11-02-00-019f0000-0000-7000-8000-001600000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T11-02-00-019f0000-0000-7000-8000-001600000002.jsonl"
      ],
      "parent_thread": "thr-v1-5v7d5swdnhm3953anp902kf4fc",
      "parent_session": "019f0000-0000-7000-8000-001600000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 100,
        "reasoning": 20,
        "total": 1600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0032375"
        },
        "priced_tokens": 1600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 500,
        "inclusive_input_tokens": 1500
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": true
    }
  ],
  "diagnostics": [
    {
      "code": "codex-history-boundary-unverified",
      "count": 3,
      "detail": "Codex fork-boundary evidence could not prove which usage is this thread's own, so that usage is excluded as a coverage gap; check partial rows in `urollup sessions` and inspect the rollout's fork boundary metadata (when present), turn IDs against its parent's, and token_count totals"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
