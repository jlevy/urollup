---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/progress-nested-subagent
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/progress-nested-subagent

The fixture case
[`claude-project/progress-nested-subagent`](../../../../crates/urollup-core/tests/fixtures/claude-project/progress-nested-subagent/)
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
Period         2026-09-01  (1 active day, 2 sessions)
Requests       5
Uncached input 31
Cache read     4,920
Cache write    1,710
Output         235
Reasoning      -
Total tokens   6,896
Averages       1,379 tok/req  $0.0082/day  $1.18/M tok

COST (list-price estimate)
Estimate  $0.0082
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,896 / 6,896 tokens, 100.0%)

CACHE
Requests  4 cache-read  5 cache-write  (5 known / 0 unknown cache)  Read share 73.9%

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 1,510  p90 1,712  p99 1,712  max 1,712

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         5  6,661     235  6,896  $0.0082
------  --------  -----  ------  -----  -------
TOTAL          5  6,661     235  6,896  $0.0082

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         3  4,846     170  5,016  $0.0065
claude-haiku-4-5          2  1,815      65  1,880  $0.0017
-----------------  --------  -----  ------  -----  -------
TOTAL                     5  6,661     235  6,896  $0.0082

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         5  6,661     235  6,896  $0.0082
-------  --------  -----  ------  -----  -------
TOTAL           5  6,661     235  6,896  $0.0082

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         5  6,661     235  6,896  $0.0082
-------  --------  -----  ------  -----  -------
TOTAL           5  6,661     235  6,896  $0.0082

DIAGNOSTICS
claude-nested-copy-without-original x1: request observed only as copies; its usage is not counted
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
  "session_count": 2,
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
      "USD": "0.0081665"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6896,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 5,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 4920,
    "inclusive_input_tokens": 6661
  },
  "diagnostics": [
    {
      "code": "claude-nested-copy-without-original",
      "count": 1,
      "detail": "request observed only as copies; its usage is not counted"
    }
  ],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 31,
      "cache_read": 4920,
      "cache_write": 1710,
      "cache_write_5m": 1710,
      "cache_write_1h": 0,
      "output": 235,
      "total": 6896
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
          "uncached_input": 31,
          "cache_read": 4920,
          "cache_write": 1710,
          "cache_write_5m": 1710,
          "cache_write_1h": 0,
          "output": 235,
          "total": 6896
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0081665"
          },
          "priced_tokens": 6896,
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
          "uncached_input": 31,
          "cache_read": 4920,
          "cache_write": 1710,
          "cache_write_5m": 1710,
          "cache_write_1h": 0,
          "output": 235,
          "total": 6896
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0081665"
          },
          "priced_tokens": 6896,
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
          "uncached_input": 31,
          "cache_read": 4920,
          "cache_write": 1710,
          "cache_write_5m": 1710,
          "cache_write_1h": 0,
          "output": 235,
          "total": 6896
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0081665"
          },
          "priced_tokens": 6896,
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
        }
      },
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 16,
          "cache_read": 4120,
          "cache_write": 710,
          "cache_write_5m": 710,
          "cache_write_1h": 0,
          "output": 170,
          "total": 5016
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0064965"
          },
          "priced_tokens": 5016,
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
          "uncached_input": 31,
          "cache_read": 4920,
          "cache_write": 1710,
          "cache_write_5m": 1710,
          "cache_write_1h": 0,
          "output": 235,
          "total": 6896
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0081665"
          },
          "priced_tokens": 6896,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 1510,
    "p90": 1712,
    "p99": 1712,
    "max": 1712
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
2026-09-01         5        31       4,920        1,710     235  6,896  $0.0082
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              5        31       4,920        1,710     235  6,896  $0.0082

COST (list-price estimate)
Estimate  $0.0082
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,896 / 6,896 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-nested-copy-without-original x1: request observed only as copies; its usage is not counted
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
      "USD": "0.0081665"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6896,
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
        "uncached_input": 31,
        "cache_read": 4920,
        "cache_write": 1710,
        "cache_write_5m": 1710,
        "cache_write_1h": 0,
        "output": 235,
        "total": 6896
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0081665"
        },
        "priced_tokens": 6896,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "claude-nested-copy-without-original",
      "count": 1,
      "detail": "request observed only as copies; its usage is not counted"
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         2   1,880  44.1%  $0.0017
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   5,016  85.0%  $0.0065
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       5   6,896  73.9%  $0.0082

COST (list-price estimate)
Estimate  $0.0082
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,896 / 6,896 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-nested-copy-without-original x1: request observed only as copies; its usage is not counted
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
      "USD": "0.0081665"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6896,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7emcgxspd74ebbze9ahx536sjx",
      "session": "00000000-0000-4000-8000-000300000001/a0000000000030001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001/subagents/agent-a0000000000030001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001/subagents/agent-a0000000000030001.jsonl"
      ],
      "parent_thread": "thr-v1-73p5bgk3r2n007f4h1ex51wek7",
      "parent_session": "00000000-0000-4000-8000-000300000001",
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
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-73p5bgk3r2n007f4h1ex51wek7",
      "session": "00000000-0000-4000-8000-000300000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 16,
        "cache_read": 4120,
        "cache_write": 710,
        "cache_write_5m": 710,
        "cache_write_1h": 0,
        "output": 170,
        "total": 5016
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0064965"
        },
        "priced_tokens": 5016,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 3,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 4120,
        "inclusive_input_tokens": 4846
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-nested-copy-without-original",
      "count": 1,
      "detail": "request observed only as copies; its usage is not counted"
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001/a0000000…0001  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         2   1,880  44.1%  $0.0017
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   5,016  85.0%  $0.0065
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       5   6,896  73.9%  $0.0082

COST (list-price estimate)
Estimate  $0.0082
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (6,896 / 6,896 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-nested-copy-without-original x1: request observed only as copies; its usage is not counted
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
      "USD": "0.0081665"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 6896,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7emcgxspd74ebbze9ahx536sjx",
      "session": "00000000-0000-4000-8000-000300000001/a0000000000030001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001/subagents/agent-a0000000000030001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001/subagents/agent-a0000000000030001.jsonl"
      ],
      "parent_thread": "thr-v1-73p5bgk3r2n007f4h1ex51wek7",
      "parent_session": "00000000-0000-4000-8000-000300000001",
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
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-73p5bgk3r2n007f4h1ex51wek7",
      "session": "00000000-0000-4000-8000-000300000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000300000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 16,
        "cache_read": 4120,
        "cache_write": 710,
        "cache_write_5m": 710,
        "cache_write_1h": 0,
        "output": 170,
        "total": 5016
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0064965"
        },
        "priced_tokens": 5016,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 3,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 4120,
        "inclusive_input_tokens": 4846
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-nested-copy-without-original",
      "count": 1,
      "detail": "request observed only as copies; its usage is not counted"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
