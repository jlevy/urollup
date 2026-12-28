---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/fork-subagent-uuid-replay
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/fork-subagent-uuid-replay

The fixture case
[`claude-project/fork-subagent-uuid-replay`](../../../../crates/urollup-core/tests/fixtures/claude-project/fork-subagent-uuid-replay/)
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
Requests       3
Uncached input 14
Cache read     6,150
Cache write    4,050
Output         255
Reasoning      -
Total tokens   10.5K
Averages       3,490 tok/req  $0.02/day  $2.00/M tok

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (10.5K / 10.5K tokens, 100.0%)

CACHE
Requests  2 cache-read  3 cache-write  (3 known / 0 unknown cache)  Read share 60.2%

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 3,152  p90 4,054  p99 4,054  max 4,054

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         3  10.2K     255  10.5K  $0.02
------  --------  -----  ------  -----  -----
TOTAL          3  10.2K     255  10.5K  $0.02

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----------------  --------  -----  ------  -----  -----
claude-sonnet-4-5         3  10.2K     255  10.5K  $0.02
-----------------  --------  -----  ------  -----  -----
TOTAL                     3  10.2K     255  10.5K  $0.02

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  10.2K     255  10.5K  $0.02
-------  --------  -----  ------  -----  -----
TOTAL           3  10.2K     255  10.5K  $0.02

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         3  10.2K     255  10.5K  $0.02
-------  --------  -----  ------  -----  -----
TOTAL           3  10.2K     255  10.5K  $0.02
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
      "USD": "0.0208995"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10469,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 3,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 6150,
    "inclusive_input_tokens": 10214
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 14,
      "cache_read": 6150,
      "cache_write": 4050,
      "cache_write_5m": 4050,
      "cache_write_1h": 0,
      "output": 255,
      "total": 10469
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
          "uncached_input": 14,
          "cache_read": 6150,
          "cache_write": 4050,
          "cache_write_5m": 4050,
          "cache_write_1h": 0,
          "output": 255,
          "total": 10469
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0208995"
          },
          "priced_tokens": 10469,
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
          "uncached_input": 14,
          "cache_read": 6150,
          "cache_write": 4050,
          "cache_write_5m": 4050,
          "cache_write_1h": 0,
          "output": 255,
          "total": 10469
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0208995"
          },
          "priced_tokens": 10469,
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
          "uncached_input": 14,
          "cache_read": 6150,
          "cache_write": 4050,
          "cache_write_5m": 4050,
          "cache_write_1h": 0,
          "output": 255,
          "total": 10469
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0208995"
          },
          "priced_tokens": 10469,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 14,
          "cache_read": 6150,
          "cache_write": 4050,
          "cache_write_5m": 4050,
          "cache_write_1h": 0,
          "output": 255,
          "total": 10469
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0208995"
          },
          "priced_tokens": 10469,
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
          "uncached_input": 14,
          "cache_read": 6150,
          "cache_write": 4050,
          "cache_write_5m": 4050,
          "cache_write_1h": 0,
          "output": 255,
          "total": 10469
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0208995"
          },
          "priced_tokens": 10469,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 3152,
    "p90": 4054,
    "p99": 4054,
    "max": 4054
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
2026-09-01         3        14       6,150        4,050     255  10.5K  $0.02
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3        14       6,150        4,050     255  10.5K  $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (10.5K / 10.5K tokens, 100.0%)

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
      "USD": "0.0208995"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10469,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 14,
        "cache_read": 6150,
        "cache_write": 4050,
        "cache_write_5m": 4050,
        "cache_write_1h": 0,
        "output": 255,
        "total": 10469
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0208995"
        },
        "priced_tokens": 10469,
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
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   6,295  48.7%    $0.01
00000000…0001/a0000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         1   4,174  77.7%  $0.0061
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       3   10.5K  60.2%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (10.5K / 10.5K tokens, 100.0%)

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
      "USD": "0.0208995"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10469,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-712f3q4xpathegey6wnjavhsyr",
      "session": "00000000-0000-4000-8000-000500000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10,
        "cache_read": 3000,
        "cache_write": 3150,
        "cache_write_5m": 3150,
        "cache_write_1h": 0,
        "output": 135,
        "total": 6295
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0147675"
        },
        "priced_tokens": 6295,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3000,
        "inclusive_input_tokens": 6160
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7e473sr00xpgwdb4bq3swcwjn3",
      "session": "00000000-0000-4000-8000-000500000001/a0000000000050001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001/subagents/agent-a0000000000050001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001/subagents/agent-a0000000000050001.jsonl"
      ],
      "parent_thread": "thr-v1-712f3q4xpathegey6wnjavhsyr",
      "parent_session": "00000000-0000-4000-8000-000500000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 3150,
        "cache_write": 900,
        "cache_write_5m": 900,
        "cache_write_1h": 0,
        "output": 120,
        "total": 4174
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006132"
        },
        "priced_tokens": 4174,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3150,
        "inclusive_input_tokens": 4054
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
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   6,295  48.7%    $0.01
00000000…0001/a0000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         1   4,174  77.7%  $0.0061
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       3   10.5K  60.2%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (10.5K / 10.5K tokens, 100.0%)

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
      "USD": "0.0208995"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10469,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-712f3q4xpathegey6wnjavhsyr",
      "session": "00000000-0000-4000-8000-000500000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10,
        "cache_read": 3000,
        "cache_write": 3150,
        "cache_write_5m": 3150,
        "cache_write_1h": 0,
        "output": 135,
        "total": 6295
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0147675"
        },
        "priced_tokens": 6295,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3000,
        "inclusive_input_tokens": 6160
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-7e473sr00xpgwdb4bq3swcwjn3",
      "session": "00000000-0000-4000-8000-000500000001/a0000000000050001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001/subagents/agent-a0000000000050001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000500000001/subagents/agent-a0000000000050001.jsonl"
      ],
      "parent_thread": "thr-v1-712f3q4xpathegey6wnjavhsyr",
      "parent_session": "00000000-0000-4000-8000-000500000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 3150,
        "cache_write": 900,
        "cache_write_5m": 900,
        "cache_write_1h": 0,
        "output": 120,
        "total": 4174
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006132"
        },
        "priced_tokens": 4174,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 3150,
        "inclusive_input_tokens": 4054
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
