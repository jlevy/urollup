---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/nested-null-tool-input
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/nested-null-tool-input

The fixture case
[`claude-project/nested-null-tool-input`](../../../../crates/urollup-core/tests/fixtures/claude-project/nested-null-tool-input/)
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
Period         2026-09-01  (1 active day, 1 session)
Requests       2
Uncached input 8
Cache read     10.1K
Cache write    10
Output         220
Reasoning      -
Total tokens   10.3K
Averages       5,169 tok/req  $0.0064/day  $0.62/M tok

COST (list-price estimate)
Estimate  $0.0064
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.3K / 10.3K tokens, 100.0%)

CACHE
Requests  2 cache-read  1 cache-write  (2 known / 0 unknown cache)  Read share 99.8%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 5,006  p90 5,112  p99 5,112  max 5,112

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         2  10.1K     220  10.3K  $0.0064
------  --------  -----  ------  -----  -------
TOTAL          2  10.1K     220  10.3K  $0.0064

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         2  10.1K     220  10.3K  $0.0064
-----------------  --------  -----  ------  -----  -------
TOTAL                     2  10.1K     220  10.3K  $0.0064

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         2  10.1K     220  10.3K  $0.0064
-------  --------  -----  ------  -----  -------
TOTAL           2  10.1K     220  10.3K  $0.0064

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         2  10.1K     220  10.3K  $0.0064
-------  --------  -----  ------  -----  -------
TOTAL           2  10.1K     220  10.3K  $0.0064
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
  "session_count": 1,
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
      "USD": "0.0063915"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10338,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 1,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 10100,
    "inclusive_input_tokens": 10118
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 8,
      "cache_read": 10100,
      "cache_write": 10,
      "cache_write_5m": 10,
      "cache_write_1h": 0,
      "output": 220,
      "total": 10338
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
          "uncached_input": 8,
          "cache_read": 10100,
          "cache_write": 10,
          "cache_write_5m": 10,
          "cache_write_1h": 0,
          "output": 220,
          "total": 10338
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0063915"
          },
          "priced_tokens": 10338,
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
          "uncached_input": 8,
          "cache_read": 10100,
          "cache_write": 10,
          "cache_write_5m": 10,
          "cache_write_1h": 0,
          "output": 220,
          "total": 10338
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0063915"
          },
          "priced_tokens": 10338,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8,
          "cache_read": 10100,
          "cache_write": 10,
          "cache_write_5m": 10,
          "cache_write_1h": 0,
          "output": 220,
          "total": 10338
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0063915"
          },
          "priced_tokens": 10338,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8,
          "cache_read": 10100,
          "cache_write": 10,
          "cache_write_5m": 10,
          "cache_write_1h": 0,
          "output": 220,
          "total": 10338
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0063915"
          },
          "priced_tokens": 10338,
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
          "uncached_input": 8,
          "cache_read": 10100,
          "cache_write": 10,
          "cache_write_5m": 10,
          "cache_write_1h": 0,
          "output": 220,
          "total": 10338
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0063915"
          },
          "priced_tokens": 10338,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 5006,
    "p90": 5112,
    "p99": 5112,
    "max": 5112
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
2026-09-01         2         8       10.1K           10     220  10.3K  $0.0064
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              2         8       10.1K           10     220  10.3K  $0.0064

COST (list-price estimate)
Estimate  $0.0064
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.3K / 10.3K tokens, 100.0%)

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
      "USD": "0.0063915"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10338,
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
        "uncached_input": 8,
        "cache_read": 10100,
        "cache_write": 10,
        "cache_write_5m": 10,
        "cache_write_1h": 0,
        "output": 220,
        "total": 10338
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0063915"
        },
        "priced_tokens": 10338,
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   10.3K  99.8%  $0.0064
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   10.3K  99.8%  $0.0064

COST (list-price estimate)
Estimate  $0.0064
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.3K / 10.3K tokens, 100.0%)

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
      "USD": "0.0063915"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10338,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-6maedv4wfedwka5meh5db3a4qg",
      "session": "00000000-0000-4000-8000-000700000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000700000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000700000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8,
        "cache_read": 10100,
        "cache_write": 10,
        "cache_write_5m": 10,
        "cache_write_1h": 0,
        "output": 220,
        "total": 10338
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0063915"
        },
        "priced_tokens": 10338,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 10100,
        "inclusive_input_tokens": 10118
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   10.3K  99.8%  $0.0064
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   10.3K  99.8%  $0.0064

COST (list-price estimate)
Estimate  $0.0064
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.3K / 10.3K tokens, 100.0%)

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
      "USD": "0.0063915"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10338,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-6maedv4wfedwka5meh5db3a4qg",
      "session": "00000000-0000-4000-8000-000700000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000700000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000700000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8,
        "cache_read": 10100,
        "cache_write": 10,
        "cache_write_5m": 10,
        "cache_write_1h": 0,
        "output": 220,
        "total": 10338
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0063915"
        },
        "priced_tokens": 10338,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 10100,
        "inclusive_input_tokens": 10118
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
