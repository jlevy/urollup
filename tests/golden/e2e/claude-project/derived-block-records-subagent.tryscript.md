---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/derived-block-records-subagent
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/derived-block-records-subagent

The fixture case
[`claude-project/derived-block-records-subagent`](../../../../crates/urollup-core/tests/fixtures/claude-project/derived-block-records-subagent/)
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
Requests       2
Uncached input 4
Cache read     936.9K
Cache write    13.5K
Output         4,401
Reasoning      1,371
Total tokens   954.8K
Averages       477.4K tok/req  $0.66/day  $0.69/M tok

COST (list-price estimate)
Estimate  $0.66
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (954.8K / 954.8K tokens, 100.0%)

CACHE
Requests  2 cache-read  2 cache-write  (2 known / 0 unknown cache)  Read share 98.6%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 49.7K  p90 900.8K  p99 900.8K  max 900.8K

AGENT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL   COST
------  --------  ------  ------  ------  -----
claude         2  950.4K   4,401  954.8K  $0.66
------  --------  ------  ------  ------  -----
TOTAL          2  950.4K   4,401  954.8K  $0.66

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------------  --------  ------  ------  ------  -----
claude-opus-5         2  950.4K   4,401  954.8K  $0.66
-------------  --------  ------  ------  ------  -----
TOTAL                 2  950.4K   4,401  954.8K  $0.66

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------  --------  ------  ------  ------  -----
project         2  950.4K   4,401  954.8K  $0.66
-------  --------  ------  ------  ------  -----
TOTAL           2  950.4K   4,401  954.8K  $0.66

EFFORT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL   COST
-----  --------  ------  ------  ------  -----
xhigh         2  950.4K   4,401  954.8K  $0.66
-----  --------  ------  ------  ------  -----
TOTAL         2  950.4K   4,401  954.8K  $0.66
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
      "USD": "0.66320875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 954847,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 2,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 936920,
    "inclusive_input_tokens": 950446
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 4,
      "cache_read": 936920,
      "cache_write": 13522,
      "cache_write_5m": 13471,
      "cache_write_1h": 51,
      "output": 4401,
      "reasoning": 1371,
      "total": 954847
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
          "uncached_input": 4,
          "cache_read": 936920,
          "cache_write": 13522,
          "cache_write_5m": 13471,
          "cache_write_1h": 51,
          "output": 4401,
          "reasoning": 1371,
          "total": 954847
        },
        "cost": {
          "known_amounts": {
            "USD": "0.66320875"
          },
          "priced_tokens": 954847,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4,
          "cache_read": 936920,
          "cache_write": 13522,
          "cache_write_5m": 13471,
          "cache_write_1h": 51,
          "output": 4401,
          "reasoning": 1371,
          "total": 954847
        },
        "cost": {
          "known_amounts": {
            "USD": "0.66320875"
          },
          "priced_tokens": 954847,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "xhigh",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4,
          "cache_read": 936920,
          "cache_write": 13522,
          "cache_write_5m": 13471,
          "cache_write_1h": 51,
          "output": 4401,
          "reasoning": 1371,
          "total": 954847
        },
        "cost": {
          "known_amounts": {
            "USD": "0.66320875"
          },
          "priced_tokens": 954847,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "claude-opus-5",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4,
          "cache_read": 936920,
          "cache_write": 13522,
          "cache_write_5m": 13471,
          "cache_write_1h": 51,
          "output": 4401,
          "reasoning": 1371,
          "total": 954847
        },
        "cost": {
          "known_amounts": {
            "USD": "0.66320875"
          },
          "priced_tokens": 954847,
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
          "uncached_input": 4,
          "cache_read": 936920,
          "cache_write": 13522,
          "cache_write_5m": 13471,
          "cache_write_1h": 51,
          "output": 4401,
          "reasoning": 1371,
          "total": 954847
        },
        "cost": {
          "known_amounts": {
            "USD": "0.66320875"
          },
          "priced_tokens": 954847,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 49672,
    "p90": 900774,
    "p99": 900774,
    "max": 900774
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
2026-09-01         2         4      936.9K        13.5K   4,401  954.8K  $0.66
----------  --------  --------  ----------  -----------  ------  ------  -----
TOTAL              2         4      936.9K        13.5K   4,401  954.8K  $0.66

COST (list-price estimate)
Estimate  $0.66
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (954.8K / 954.8K tokens, 100.0%)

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
      "USD": "0.66320875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 954847,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 936920,
        "cache_write": 13522,
        "cache_write_5m": 13471,
        "cache_write_1h": 51,
        "output": 4401,
        "reasoning": 1371,
        "total": 954847
      },
      "cost": {
        "known_amounts": {
          "USD": "0.66320875"
        },
        "priced_tokens": 954847,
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

SESSION                      AGENT   PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS   CACHE   COST  STATUS
---------------------------  ------  -------  -------------  ----------  ----------  --------  ------  ------  -----  ------
00000000…0001                claude  project  claude-opus-5  2026-09-01  2026-09-01         1  905.0K  100.0%  $0.56
00000000…0001/a0000000…0001  claude  project  claude-opus-5  2026-09-01  2026-09-01         1   49.9K   72.9%  $0.11
---------------------------  ------  -------  -------------  ----------  ----------  --------  ------  ------  -----  ------
TOTAL (2)                                                                                   2  954.8K   98.6%  $0.66

COST (list-price estimate)
Estimate  $0.66
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (954.8K / 954.8K tokens, 100.0%)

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
      "USD": "0.66320875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 954847,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0e4s65x8t7fxxeertq8bxabfm0",
      "session": "00000000-0000-4000-8000-000000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-opus-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2,
        "cache_read": 900721,
        "cache_write": 51,
        "cache_write_5m": 0,
        "cache_write_1h": 51,
        "output": 4218,
        "reasoning": 1353,
        "total": 904992
      },
      "cost": {
        "known_amounts": {
          "USD": "0.5563305"
        },
        "priced_tokens": 904992,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 900721,
        "inclusive_input_tokens": 900774
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6h6b9j6v2ytqbj5kyswsdhrkzd",
      "session": "00000000-0000-4000-8000-000000000001/a0000000000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-opus-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001/subagents/agent-a0000000000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001/subagents/agent-a0000000000000001.jsonl"
      ],
      "parent_thread": "thr-v1-0e4s65x8t7fxxeertq8bxabfm0",
      "parent_session": "00000000-0000-4000-8000-000000000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2,
        "cache_read": 36199,
        "cache_write": 13471,
        "cache_write_5m": 13471,
        "cache_write_1h": 0,
        "output": 183,
        "reasoning": 18,
        "total": 49855
      },
      "cost": {
        "known_amounts": {
          "USD": "0.10687825"
        },
        "priced_tokens": 49855,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36199,
        "inclusive_input_tokens": 49672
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

SESSION                      AGENT   PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS   CACHE   COST  STATUS
---------------------------  ------  -------  -------------  ----------  ----------  --------  ------  ------  -----  ------
00000000…0001                claude  project  claude-opus-5  2026-09-01  2026-09-01         1  905.0K  100.0%  $0.56
00000000…0001/a0000000…0001  claude  project  claude-opus-5  2026-09-01  2026-09-01         1   49.9K   72.9%  $0.11
---------------------------  ------  -------  -------------  ----------  ----------  --------  ------  ------  -----  ------
TOTAL (2)                                                                                   2  954.8K   98.6%  $0.66

COST (list-price estimate)
Estimate  $0.66
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (954.8K / 954.8K tokens, 100.0%)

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
      "USD": "0.66320875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 954847,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0e4s65x8t7fxxeertq8bxabfm0",
      "session": "00000000-0000-4000-8000-000000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-opus-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2,
        "cache_read": 900721,
        "cache_write": 51,
        "cache_write_5m": 0,
        "cache_write_1h": 51,
        "output": 4218,
        "reasoning": 1353,
        "total": 904992
      },
      "cost": {
        "known_amounts": {
          "USD": "0.5563305"
        },
        "priced_tokens": 904992,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 900721,
        "inclusive_input_tokens": 900774
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6h6b9j6v2ytqbj5kyswsdhrkzd",
      "session": "00000000-0000-4000-8000-000000000001/a0000000000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-opus-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001/subagents/agent-a0000000000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000000000001/subagents/agent-a0000000000000001.jsonl"
      ],
      "parent_thread": "thr-v1-0e4s65x8t7fxxeertq8bxabfm0",
      "parent_session": "00000000-0000-4000-8000-000000000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2,
        "cache_read": 36199,
        "cache_write": 13471,
        "cache_write_5m": 13471,
        "cache_write_1h": 0,
        "output": 183,
        "reasoning": 18,
        "total": 49855
      },
      "cost": {
        "known_amounts": {
          "USD": "0.10687825"
        },
        "priced_tokens": 49855,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36199,
        "inclusive_input_tokens": 49672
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
