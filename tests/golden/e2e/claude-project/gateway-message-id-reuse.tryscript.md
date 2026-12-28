---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/gateway-message-id-reuse
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/gateway-message-id-reuse

The fixture case
[`claude-project/gateway-message-id-reuse`](../../../../crates/urollup-core/tests/fixtures/claude-project/gateway-message-id-reuse/)
read through `CLAUDE_CONFIG_DIR` from a sandbox copy, with every other discovery root
empty and HOME hermetic.
`make e2e-results` checks its reconciled results against `expected.json`; this session
records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-03  (1 active day, 3 sessions)
Requests       3
Uncached input 47
Cache read     0
Cache write    0
Output         145
Reasoning      -
Total tokens   192
Averages       64 tok/req  $0.0014/day  $7.06/M tok

COST (list-price estimate)
Estimate  $0.0014
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (192 / 192 tokens, 100.0%)

CACHE
Requests  0 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 0.0%

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 12  p90 30  p99 30  max 30

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         3     47     145    192  $0.0014
------  --------  -----  ------  -----  -------
TOTAL          3     47     145    192  $0.0014

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-haiku-4-5          1     30      90    120  $0.0005
claude-sonnet-4-5         2     17      55     72  $0.0009
-----------------  --------  -----  ------  -----  -------
TOTAL                     3     47     145    192  $0.0014

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         3     47     145    192  $0.0014
-------  --------  -----  ------  -----  -------
TOTAL           3     47     145    192  $0.0014

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         3     47     145    192  $0.0014
-------  --------  -----  ------  -----  -------
TOTAL           3     47     145    192  $0.0014

DIAGNOSTICS
identity-key-conflict x2: Claude message ID msg_gw_000001 is reused by conflicting responses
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
  "session_count": 3,
  "coverage": {
    "copies_excluded": 1,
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
      "USD": "0.001356"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 192,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 0,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 0,
    "inclusive_input_tokens": 47
  },
  "diagnostics": [
    {
      "code": "identity-key-conflict",
      "count": 2,
      "detail": "Claude message ID msg_gw_000001 is reused by conflicting responses"
    }
  ],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 47,
      "cache_read": 0,
      "cache_write": 0,
      "cache_write_5m": 0,
      "cache_write_1h": 0,
      "output": 145,
      "total": 192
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
          "uncached_input": 47,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 145,
          "total": 192
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001356"
          },
          "priced_tokens": 192,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "claude",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 47,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 145,
          "total": 192
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001356"
          },
          "priced_tokens": 192,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "unknown",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 47,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 145,
          "total": 192
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001356"
          },
          "priced_tokens": 192,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "claude-haiku-4-5",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 30,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 90,
          "total": 120
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00048"
          },
          "priced_tokens": 120,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 17,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 55,
          "total": 72
        },
        "cost": {
          "known_amounts": {
            "USD": "0.000876"
          },
          "priced_tokens": 72,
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
          "uncached_input": 47,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 145,
          "total": 192
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001356"
          },
          "priced_tokens": 192,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 12,
    "p90": 30,
    "p99": 30,
    "max": 30
  }
}
? 0
```

## Daily

```console
$ urollup daily --all --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT  TOTAL     COST
----------  --------  --------  ----------  -----------  ------  -----  -------
2026-09-03         3        47           0            0     145    192  $0.0014
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              3        47           0            0     145    192  $0.0014

COST (list-price estimate)
Estimate  $0.0014
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (192 / 192 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
identity-key-conflict x2: Claude message ID msg_gw_000001 is reused by conflicting responses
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
    "copies_excluded": 1,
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
      "USD": "0.001356"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 192,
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
        "uncached_input": 47,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 145,
        "total": 192
      },
      "cost": {
        "known_amounts": {
          "USD": "0.001356"
        },
        "priced_tokens": 192,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "identity-key-conflict",
      "count": 2,
      "detail": "Claude message ID msg_gw_000001 is reused by conflicting responses"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-03  2026-09-03         1      52   0.0%  $0.0006
00000000…0002  claude  project  claude-haiku-4-5   2026-09-03  2026-09-03         1     120   0.0%  $0.0005
00000000…0003  claude  project  claude-sonnet-4-5  2026-09-03  2026-09-03         1      20   0.0%  $0.0002
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         3     192   0.0%  $0.0014

COST (list-price estimate)
Estimate  $0.0014
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (192 / 192 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
identity-key-conflict x2: Claude message ID msg_gw_000001 is reused by conflicting responses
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
    "copies_excluded": 1,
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
      "USD": "0.001356"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 192,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-556ady3m2k0hvd6wen5ccm43vf",
      "session": "00000000-0000-4000-8000-001300000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 40,
        "total": 52
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000636"
        },
        "priced_tokens": 52,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 12
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4zveh62q6vepjzgy5hnth0xy26",
      "session": "00000000-0000-4000-8000-001300000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 30,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 90,
        "total": 120
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00048"
        },
        "priced_tokens": 120,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 30
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1rj51e38bxy9exhyr97n8vhnqf",
      "session": "00000000-0000-4000-8000-001300000003",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000003.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000003.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 15,
        "total": 20
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00024"
        },
        "priced_tokens": 20,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 5
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "identity-key-conflict",
      "count": 2,
      "detail": "Claude message ID msg_gw_000001 is reused by conflicting responses"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-03  2026-09-03         1      52   0.0%  $0.0006
00000000…0002  claude  project  claude-haiku-4-5   2026-09-03  2026-09-03         1     120   0.0%  $0.0005
00000000…0003  claude  project  claude-sonnet-4-5  2026-09-03  2026-09-03         1      20   0.0%  $0.0002
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         3     192   0.0%  $0.0014

COST (list-price estimate)
Estimate  $0.0014
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (192 / 192 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
identity-key-conflict x2: Claude message ID msg_gw_000001 is reused by conflicting responses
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
    "copies_excluded": 1,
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
      "USD": "0.001356"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 192,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-556ady3m2k0hvd6wen5ccm43vf",
      "session": "00000000-0000-4000-8000-001300000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 40,
        "total": 52
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000636"
        },
        "priced_tokens": 52,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 12
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4zveh62q6vepjzgy5hnth0xy26",
      "session": "00000000-0000-4000-8000-001300000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 30,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 90,
        "total": 120
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00048"
        },
        "priced_tokens": 120,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 30
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1rj51e38bxy9exhyr97n8vhnqf",
      "session": "00000000-0000-4000-8000-001300000003",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001300000003.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001300000003.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 15,
        "total": 20
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00024"
        },
        "priced_tokens": 20,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 5
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "identity-key-conflict",
      "count": 2,
      "detail": "Claude message ID msg_gw_000001 is reused by conflicting responses"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
