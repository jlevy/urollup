---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/guardian-native-boundary
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/guardian-native-boundary

The fixture case
[`codex-rollout/guardian-native-boundary`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/guardian-native-boundary/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-10-02  (1 active day, 3 sessions)
Requests       3
Uncached input 7,600
Cache read     10.4K
Cache write    0
Output         900
Reasoning      320
Total tokens   18.9K
Averages       6,300 tok/req  $0.02/day  $1.02/M tok

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (18.9K / 18.9K tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 57.8%

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 3,400  p90 12.0K  p99 12.0K  max 12.0K

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  18.0K     900  18.9K  $0.02
-----  --------  -----  ------  -----  -----
TOTAL         3  18.0K     900  18.9K  $0.02

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
gpt-5.2-codex             1  12.0K     700  12.7K    $0.02
codex-auto-review         2  6,000     200  6,200  $0.0010
-----------------  --------  -----  ------  -----  -------
TOTAL                     3  18.0K     900  18.9K    $0.02

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  18.0K     900  18.9K  $0.02
-------  --------  -----  ------  -----  -----
TOTAL           3  18.0K     900  18.9K  $0.02

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
medium         1  12.0K     700  12.7K    $0.02
low            2  6,000     200  6,200  $0.0010
------  --------  -----  ------  -----  -------
TOTAL          3  18.0K     900  18.9K    $0.02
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
  "first_date": "2026-10-02",
  "last_date": "2026-10-02",
  "active_days": 1,
  "session_count": 3,
  "coverage": {
    "copies_excluded": 3,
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
      "USD": "0.019208"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18900,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 10400,
    "inclusive_input_tokens": 18000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 7600,
      "cache_read": 10400,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 900,
      "reasoning": 320,
      "total": 18900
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
          "uncached_input": 7600,
          "cache_read": 10400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 900,
          "reasoning": 320,
          "total": 18900
        },
        "cost": {
          "known_amounts": {
            "USD": "0.019208"
          },
          "priced_tokens": 18900,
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
          "uncached_input": 7600,
          "cache_read": 10400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 900,
          "reasoning": 320,
          "total": 18900
        },
        "cost": {
          "known_amounts": {
            "USD": "0.019208"
          },
          "priced_tokens": 18900,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "low",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3600,
          "cache_read": 2400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 200,
          "reasoning": 70,
          "total": 6200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001008"
          },
          "priced_tokens": 6200,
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
          "uncached_input": 4000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 700,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0182"
          },
          "priced_tokens": 12700,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "codex-auto-review",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3600,
          "cache_read": 2400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 200,
          "reasoning": 70,
          "total": 6200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001008"
          },
          "priced_tokens": 6200,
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
          "uncached_input": 4000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 700,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0182"
          },
          "priced_tokens": 12700,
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
          "uncached_input": 7600,
          "cache_read": 10400,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 900,
          "reasoning": 320,
          "total": 18900
        },
        "cost": {
          "known_amounts": {
            "USD": "0.019208"
          },
          "priced_tokens": 18900,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 3400,
    "p90": 12000,
    "p99": 12000,
    "max": 12000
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
2026-10-02         3     7,600       10.4K            0     900  18.9K  $0.02
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3     7,600       10.4K            0     900  18.9K  $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (18.9K / 18.9K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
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
    "copies_excluded": 3,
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
      "USD": "0.019208"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18900,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-10-02",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7600,
        "cache_read": 10400,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 900,
        "reasoning": 320,
        "total": 18900
      },
      "cost": {
        "known_amounts": {
          "USD": "0.019208"
        },
        "priced_tokens": 18900,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": []
}
? 0
```

## Sessions

```console
$ urollup sessions --all --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0001  codex  project  gpt-5.2-codex      2026-10-02  2026-10-02         1   12.7K  66.7%    $0.02
019f0000…0002  codex  project  codex-auto-review  2026-10-02  2026-10-02         1   2,690   0.0%  $0.0006
019f0000…0003  codex  project  codex-auto-review  2026-10-02  2026-10-02         1   3,510  70.6%  $0.0004
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                        3   18.9K  57.8%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (18.9K / 18.9K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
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
    "copies_excluded": 3,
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
      "USD": "0.019208"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18900,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "session": "019f0000-0000-7000-8000-001900000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-00-00-019f0000-0000-7000-8000-001900000001.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-00-00-019f0000-0000-7000-8000-001900000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 700,
        "reasoning": 250,
        "total": 12700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0182"
        },
        "priced_tokens": 12700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 12000
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4w2s0cm2af091f5dj8tcqgtsp4",
      "session": "019f0000-0000-7000-8000-001900000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-00-30-019f0000-0000-7000-8000-001900000002.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-00-30-019f0000-0000-7000-8000-001900000002.jsonl"
      ],
      "parent_thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "parent_session": "019f0000-0000-7000-8000-001900000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2600,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 90,
        "reasoning": 30,
        "total": 2690
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000628"
        },
        "priced_tokens": 2690,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2600
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-35dmt9ykd81yegzepffgnh36y9",
      "session": "019f0000-0000-7000-8000-001900000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-01-00-019f0000-0000-7000-8000-001900000003.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-01-00-019f0000-0000-7000-8000-001900000003.jsonl"
      ],
      "parent_thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "parent_session": "019f0000-0000-7000-8000-001900000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 2400,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 110,
        "reasoning": 40,
        "total": 3510
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00038"
        },
        "priced_tokens": 3510,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2400,
        "inclusive_input_tokens": 3400
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": []
}
? 0
```

## Sessions (explicit source)

```console
$ urollup sessions --source . --no-default-sources --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0001  codex  project  gpt-5.2-codex      2026-10-02  2026-10-02         1   12.7K  66.7%    $0.02
019f0000…0002  codex  project  codex-auto-review  2026-10-02  2026-10-02         1   2,690   0.0%  $0.0006
019f0000…0003  codex  project  codex-auto-review  2026-10-02  2026-10-02         1   3,510  70.6%  $0.0004
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                        3   18.9K  57.8%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (18.9K / 18.9K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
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
    "copies_excluded": 3,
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
      "USD": "0.019208"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18900,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "session": "019f0000-0000-7000-8000-001900000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-00-00-019f0000-0000-7000-8000-001900000001.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-00-00-019f0000-0000-7000-8000-001900000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 700,
        "reasoning": 250,
        "total": 12700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0182"
        },
        "priced_tokens": 12700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 12000
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4w2s0cm2af091f5dj8tcqgtsp4",
      "session": "019f0000-0000-7000-8000-001900000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-00-30-019f0000-0000-7000-8000-001900000002.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-00-30-019f0000-0000-7000-8000-001900000002.jsonl"
      ],
      "parent_thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "parent_session": "019f0000-0000-7000-8000-001900000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2600,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 90,
        "reasoning": 30,
        "total": 2690
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000628"
        },
        "priced_tokens": 2690,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2600
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-35dmt9ykd81yegzepffgnh36y9",
      "session": "019f0000-0000-7000-8000-001900000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/10/02/rollout-2026-10-02T09-01-00-019f0000-0000-7000-8000-001900000003.jsonl",
      "source_paths": [
        "./sessions/2026/10/02/rollout-2026-10-02T09-01-00-019f0000-0000-7000-8000-001900000003.jsonl"
      ],
      "parent_thread": "thr-v1-2aevmt45kfw2jjhhf7sm4rmxzp",
      "parent_session": "019f0000-0000-7000-8000-001900000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 2400,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 110,
        "reasoning": 40,
        "total": 3510
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00038"
        },
        "priced_tokens": 3510,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2400,
        "inclusive_input_tokens": 3400
      },
      "first_date": "2026-10-02",
      "last_date": "2026-10-02",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": []
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
