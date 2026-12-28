---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/resumed-subagent-copy
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/resumed-subagent-copy

The fixture case
[`claude-project/resumed-subagent-copy`](../../../../crates/urollup-core/tests/fixtures/claude-project/resumed-subagent-copy/)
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
Period         2026-09-06  (1 active day, 4 sessions)
Requests       7
Uncached input 46
Cache read     7,100
Cache write    2,550
Output         298
Reasoning      -
Total tokens   9,994
Averages       1,428 tok/req  $0.01/day  $1.11/M tok

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (9,994 / 9,994 tokens, 100.0%)

CACHE
Requests  5 cache-read  7 cache-write  (7 known / 0 unknown cache)  Read share 73.2%

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 7  p50 1,510  p90 2,064  p99 2,064  max 2,064

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         7  9,696     298  9,994  $0.01
------  --------  -----  ------  -----  -----
TOTAL          7  9,696     298  9,994  $0.01

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         4  7,272     200  7,472  $0.0085
claude-haiku-4-5          3  2,424      98  2,522  $0.0026
-----------------  --------  -----  ------  -----  -------
TOTAL                     7  9,696     298  9,994    $0.01

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         7  9,696     298  9,994  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           7  9,696     298  9,994  $0.01

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         7  9,696     298  9,994  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           7  9,696     298  9,994  $0.01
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
  "first_date": "2026-09-06",
  "last_date": "2026-09-06",
  "active_days": 1,
  "session_count": 4,
  "coverage": {
    "copies_excluded": 2,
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
      "USD": "0.0111125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 9994,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 5,
    "requests_with_cache_write": 7,
    "requests_with_known_cache": 7,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 7100,
    "inclusive_input_tokens": 9696
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 7,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 46,
      "cache_read": 7100,
      "cache_write": 2550,
      "cache_write_5m": 2550,
      "cache_write_1h": 0,
      "output": 298,
      "total": 9994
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46,
          "cache_read": 7100,
          "cache_write": 2550,
          "cache_write_5m": 2550,
          "cache_write_1h": 0,
          "output": 298,
          "total": 9994
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0111125"
          },
          "priced_tokens": 9994,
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46,
          "cache_read": 7100,
          "cache_write": 2550,
          "cache_write_5m": 2550,
          "cache_write_1h": 0,
          "output": 298,
          "total": 9994
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0111125"
          },
          "priced_tokens": 9994,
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46,
          "cache_read": 7100,
          "cache_write": 2550,
          "cache_write_5m": 2550,
          "cache_write_1h": 0,
          "output": 298,
          "total": 9994
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0111125"
          },
          "priced_tokens": 9994,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 24,
          "cache_read": 800,
          "cache_write": 1600,
          "cache_write_5m": 1600,
          "cache_write_1h": 0,
          "output": 98,
          "total": 2522
        },
        "cost": {
          "known_amounts": {
            "USD": "0.002594"
          },
          "priced_tokens": 2522,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 22,
          "cache_read": 6300,
          "cache_write": 950,
          "cache_write_5m": 950,
          "cache_write_1h": 0,
          "output": 200,
          "total": 7472
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0085185"
          },
          "priced_tokens": 7472,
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 46,
          "cache_read": 7100,
          "cache_write": 2550,
          "cache_write_5m": 2550,
          "cache_write_1h": 0,
          "output": 298,
          "total": 9994
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0111125"
          },
          "priced_tokens": 9994,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 7,
    "p50": 1510,
    "p90": 2064,
    "p99": 2064,
    "max": 2064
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
2026-09-06         7        46       7,100        2,550     298  9,994  $0.01
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              7        46       7,100        2,550     298  9,994  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (9,994 / 9,994 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.0111125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 9994,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-06",
      "requests": {
        "owned": 7,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 46,
        "cache_read": 7100,
        "cache_write": 2550,
        "cache_write_5m": 2550,
        "cache_write_1h": 0,
        "output": 298,
        "total": 9994
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0111125"
        },
        "priced_tokens": 9994,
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         2   1,880  44.1%  $0.0017
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   3,312  81.2%  $0.0047
00000000…0002/a0000000…0002  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         1     642   0.0%  $0.0009
00000000…0002                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   4,160  90.9%  $0.0038
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (4)                                                                                       7   9,994  73.2%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (9,994 / 9,994 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.0111125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 9994,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-6qzh9abkv691cp7yw3pqhnsqat",
      "session": "00000000-0000-4000-8000-001800000001/a0000000000180001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001/subagents/agent-a0000000000180001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001/subagents/agent-a0000000000180001.jsonl",
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180001.jsonl"
      ],
      "parent_thread": "thr-v1-5j1sbk2y2typqdg54bfwx47x4z",
      "parent_session": "00000000-0000-4000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15,
        "cache_read": 800,
        "cache_write": 1000,
        "cache_write_5m": 1000,
        "cache_write_1h": 0,
        "output": 65,
        "total": 1880
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00167"
        },
        "priced_tokens": 1880,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 800,
        "inclusive_input_tokens": 1815
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-5j1sbk2y2typqdg54bfwx47x4z",
      "session": "00000000-0000-4000-8000-001800000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12,
        "cache_read": 2600,
        "cache_write": 590,
        "cache_write_5m": 590,
        "cache_write_1h": 0,
        "output": 110,
        "total": 3312
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0046785"
        },
        "priced_tokens": 3312,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2600,
        "inclusive_input_tokens": 3202
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-14m8m1hawwrznm6yx254p3ccja",
      "session": "00000000-0000-4000-8000-001800000002/a0000000000180002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180002.jsonl"
      ],
      "parent_thread": "thr-v1-70p6m29demj516fc2ztwdg1cvv",
      "parent_session": "00000000-0000-4000-8000-001800000002",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 9,
        "cache_read": 0,
        "cache_write": 600,
        "cache_write_5m": 600,
        "cache_write_1h": 0,
        "output": 33,
        "total": 642
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000924"
        },
        "priced_tokens": 642,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 609
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-70p6m29demj516fc2ztwdg1cvv",
      "session": "00000000-0000-4000-8000-001800000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10,
        "cache_read": 3700,
        "cache_write": 360,
        "cache_write_5m": 360,
        "cache_write_1h": 0,
        "output": 90,
        "total": 4160
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00384"
        },
        "priced_tokens": 4160,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3700,
        "inclusive_input_tokens": 4070
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         2   1,880  44.1%  $0.0017
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   3,312  81.2%  $0.0047
00000000…0002/a0000000…0002  claude  project  claude-haiku-4-5   2026-09-06  2026-09-06         1     642   0.0%  $0.0009
00000000…0002                claude  project  claude-sonnet-4-5  2026-09-06  2026-09-06         2   4,160  90.9%  $0.0038
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (4)                                                                                       7   9,994  73.2%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (9,994 / 9,994 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.0111125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 9994,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-6qzh9abkv691cp7yw3pqhnsqat",
      "session": "00000000-0000-4000-8000-001800000001/a0000000000180001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001/subagents/agent-a0000000000180001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001/subagents/agent-a0000000000180001.jsonl",
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180001.jsonl"
      ],
      "parent_thread": "thr-v1-5j1sbk2y2typqdg54bfwx47x4z",
      "parent_session": "00000000-0000-4000-8000-001800000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15,
        "cache_read": 800,
        "cache_write": 1000,
        "cache_write_5m": 1000,
        "cache_write_1h": 0,
        "output": 65,
        "total": 1880
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00167"
        },
        "priced_tokens": 1880,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 800,
        "inclusive_input_tokens": 1815
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-5j1sbk2y2typqdg54bfwx47x4z",
      "session": "00000000-0000-4000-8000-001800000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12,
        "cache_read": 2600,
        "cache_write": 590,
        "cache_write_5m": 590,
        "cache_write_1h": 0,
        "output": 110,
        "total": 3312
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0046785"
        },
        "priced_tokens": 3312,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2600,
        "inclusive_input_tokens": 3202
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-14m8m1hawwrznm6yx254p3ccja",
      "session": "00000000-0000-4000-8000-001800000002/a0000000000180002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002/subagents/agent-a0000000000180002.jsonl"
      ],
      "parent_thread": "thr-v1-70p6m29demj516fc2ztwdg1cvv",
      "parent_session": "00000000-0000-4000-8000-001800000002",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 9,
        "cache_read": 0,
        "cache_write": 600,
        "cache_write_5m": 600,
        "cache_write_1h": 0,
        "output": 33,
        "total": 642
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000924"
        },
        "priced_tokens": 642,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 609
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-70p6m29demj516fc2ztwdg1cvv",
      "session": "00000000-0000-4000-8000-001800000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001800000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10,
        "cache_read": 3700,
        "cache_write": 360,
        "cache_write_5m": 360,
        "cache_write_1h": 0,
        "output": 90,
        "total": 4160
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00384"
        },
        "priced_tokens": 4160,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3700,
        "inclusive_input_tokens": 4070
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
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
