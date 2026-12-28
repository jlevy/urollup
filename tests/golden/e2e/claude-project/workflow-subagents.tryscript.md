---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/workflow-subagents
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/workflow-subagents

The fixture case
[`claude-project/workflow-subagents`](../../../../crates/urollup-core/tests/fixtures/claude-project/workflow-subagents/)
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
Period         2026-09-01  (1 active day, 3 sessions)
Requests       5
Uncached input 21
Cache read     2,150
Cache write    4,370
Output         181
Reasoning      -
Total tokens   6,722
Averages       1,344 tok/req  $0.01/day  $2.03/M tok

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,722 / 6,722 tokens, 100.0%)

CACHE
Requests  2 cache-read  5 cache-write  (5 known / 0 unknown cache)  Read share 32.9%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 1,506  p90 2,209  p99 2,209  max 2,209

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         5  6,541     181  6,722  $0.01
------  --------  -----  ------  -----  -----
TOTAL          5  6,541     181  6,722  $0.01

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         4  4,332     117  4,449    $0.01
claude-haiku-4-5          1  2,209      64  2,273  $0.0031
-----------------  --------  -----  ------  -----  -------
TOTAL                     5  6,541     181  6,722    $0.01

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         5  6,541     181  6,722  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           5  6,541     181  6,722  $0.01

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         5  6,541     181  6,722  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           5  6,541     181  6,722  $0.01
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
  "first_date": "2026-09-01",
  "last_date": "2026-09-01",
  "active_days": 1,
  "session_count": 3,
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
      "USD": "0.0136525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6722,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 5,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 2150,
    "inclusive_input_tokens": 6541
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 21,
      "cache_read": 2150,
      "cache_write": 4370,
      "cache_write_5m": 4370,
      "cache_write_1h": 0,
      "output": 181,
      "total": 6722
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
          "uncached_input": 21,
          "cache_read": 2150,
          "cache_write": 4370,
          "cache_write_5m": 4370,
          "cache_write_1h": 0,
          "output": 181,
          "total": 6722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0136525"
          },
          "priced_tokens": 6722,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 21,
          "cache_read": 2150,
          "cache_write": 4370,
          "cache_write_5m": 4370,
          "cache_write_1h": 0,
          "output": 181,
          "total": 6722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0136525"
          },
          "priced_tokens": 6722,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 21,
          "cache_read": 2150,
          "cache_write": 4370,
          "cache_write_5m": 4370,
          "cache_write_1h": 0,
          "output": 181,
          "total": 6722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0136525"
          },
          "priced_tokens": 6722,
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
          "uncached_input": 9,
          "cache_read": 0,
          "cache_write": 2200,
          "cache_write_5m": 2200,
          "cache_write_1h": 0,
          "output": 64,
          "total": 2273
        },
        "cost": {
          "known_amounts": {
            "USD": "0.003079"
          },
          "priced_tokens": 2273,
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
          "uncached_input": 12,
          "cache_read": 2150,
          "cache_write": 2170,
          "cache_write_5m": 2170,
          "cache_write_1h": 0,
          "output": 117,
          "total": 4449
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0105735"
          },
          "priced_tokens": 4449,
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
          "uncached_input": 21,
          "cache_read": 2150,
          "cache_write": 4370,
          "cache_write_5m": 4370,
          "cache_write_1h": 0,
          "output": 181,
          "total": 6722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0136525"
          },
          "priced_tokens": 6722,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 1506,
    "p90": 2209,
    "p99": 2209,
    "max": 2209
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
2026-09-01         5        21       2,150        4,370     181  6,722  $0.01
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              5        21       2,150        4,370     181  6,722  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,722 / 6,722 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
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
      "USD": "0.0136525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 21,
        "cache_read": 2150,
        "cache_write": 4370,
        "cache_write_5m": 4370,
        "cache_write_1h": 0,
        "output": 181,
        "total": 6722
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0136525"
        },
        "priced_tokens": 6722,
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
00000000…0001/a0000000…0002  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         1   2,273   0.0%  $0.0031
00000000…0001/a0000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   3,094  49.2%  $0.0070
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   1,355  50.6%  $0.0036
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                                       5   6,722  32.9%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,722 / 6,722 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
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
      "USD": "0.0136525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-67y32e2f5r91t17t5p4yy13897",
      "session": "00000000-0000-4000-8000-001100000001/a0000000000110002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/workflows/wf_synthetic_1101/agent-a0000000000110002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/workflows/wf_synthetic_1101/agent-a0000000000110002.jsonl"
      ],
      "parent_thread": "thr-v1-1rc9p7g58kc9gj4qwggfc6cntk",
      "parent_session": "00000000-0000-4000-8000-001100000001/a0000000000110001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 9,
        "cache_read": 0,
        "cache_write": 2200,
        "cache_write_5m": 2200,
        "cache_write_1h": 0,
        "output": 64,
        "total": 2273
      },
      "cost": {
        "known_amounts": {
          "USD": "0.003079"
        },
        "priced_tokens": 2273,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2209
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1rc9p7g58kc9gj4qwggfc6cntk",
      "session": "00000000-0000-4000-8000-001100000001/a0000000000110001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/agent-a0000000000110001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/agent-a0000000000110001.jsonl"
      ],
      "parent_thread": "thr-v1-7vstdg2csvw6av4gh4hw1922aa",
      "parent_session": "00000000-0000-4000-8000-001100000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7,
        "cache_read": 1500,
        "cache_write": 1540,
        "cache_write_5m": 1540,
        "cache_write_1h": 0,
        "output": 47,
        "total": 3094
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006951"
        },
        "priced_tokens": 3094,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1500,
        "inclusive_input_tokens": 3047
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7vstdg2csvw6av4gh4hw1922aa",
      "session": "00000000-0000-4000-8000-001100000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 650,
        "cache_write": 630,
        "cache_write_5m": 630,
        "cache_write_1h": 0,
        "output": 70,
        "total": 1355
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0036225"
        },
        "priced_tokens": 1355,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 650,
        "inclusive_input_tokens": 1285
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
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
00000000…0001/a0000000…0002  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         1   2,273   0.0%  $0.0031
00000000…0001/a0000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   3,094  49.2%  $0.0070
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   1,355  50.6%  $0.0036
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                                       5   6,722  32.9%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,722 / 6,722 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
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
      "USD": "0.0136525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-67y32e2f5r91t17t5p4yy13897",
      "session": "00000000-0000-4000-8000-001100000001/a0000000000110002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/workflows/wf_synthetic_1101/agent-a0000000000110002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/workflows/wf_synthetic_1101/agent-a0000000000110002.jsonl"
      ],
      "parent_thread": "thr-v1-1rc9p7g58kc9gj4qwggfc6cntk",
      "parent_session": "00000000-0000-4000-8000-001100000001/a0000000000110001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 9,
        "cache_read": 0,
        "cache_write": 2200,
        "cache_write_5m": 2200,
        "cache_write_1h": 0,
        "output": 64,
        "total": 2273
      },
      "cost": {
        "known_amounts": {
          "USD": "0.003079"
        },
        "priced_tokens": 2273,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2209
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1rc9p7g58kc9gj4qwggfc6cntk",
      "session": "00000000-0000-4000-8000-001100000001/a0000000000110001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/agent-a0000000000110001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/agent-a0000000000110001.jsonl"
      ],
      "parent_thread": "thr-v1-7vstdg2csvw6av4gh4hw1922aa",
      "parent_session": "00000000-0000-4000-8000-001100000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7,
        "cache_read": 1500,
        "cache_write": 1540,
        "cache_write_5m": 1540,
        "cache_write_1h": 0,
        "output": 47,
        "total": 3094
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006951"
        },
        "priced_tokens": 3094,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1500,
        "inclusive_input_tokens": 3047
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7vstdg2csvw6av4gh4hw1922aa",
      "session": "00000000-0000-4000-8000-001100000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001100000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 650,
        "cache_write": 630,
        "cache_write_5m": 630,
        "cache_write_1h": 0,
        "output": 70,
        "total": 1355
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0036225"
        },
        "priced_tokens": 1355,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 650,
        "inclusive_input_tokens": 1285
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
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
