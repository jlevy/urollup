---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/quota-limits
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/quota-limits

The fixture case
[`claude-project/quota-limits`](../../../../crates/urollup-core/tests/fixtures/claude-project/quota-limits/)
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
Period         2026-09-02  (1 active day, 1 session)
Requests       2
Uncached input 5
Cache read     8,100
Cache write    150
Output         95
Reasoning      -
Total tokens   8,350
Averages       4,175 tok/req  $0.0044/day  $0.53/M tok

COST (list-price estimate)
Estimate  $0.0044
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,350 / 8,350 tokens, 100.0%)

CACHE
Requests  2 cache-read  2 cache-write  (2 known / 0 unknown cache)  Read share 98.1%

COVERAGE
Status complete  Copies excluded 0  Limit observations 3
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 4,102  p90 4,153  p99 4,153  max 4,153

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         2  8,255      95  8,350  $0.0044
------  --------  -----  ------  -----  -------
TOTAL          2  8,255      95  8,350  $0.0044

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         2  8,255      95  8,350  $0.0044
-----------------  --------  -----  ------  -----  -------
TOTAL                     2  8,255      95  8,350  $0.0044

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         2  8,255      95  8,350  $0.0044
-------  --------  -----  ------  -----  -------
TOTAL           2  8,255      95  8,350  $0.0044

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         2  8,255      95  8,350  $0.0044
-------  --------  -----  ------  -----  -------
TOTAL           2  8,255      95  8,350  $0.0044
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
  "first_date": "2026-09-02",
  "last_date": "2026-09-02",
  "active_days": 1,
  "session_count": 1,
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 3,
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
      "USD": "0.0044325"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8350,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 2,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 8100,
    "inclusive_input_tokens": 8255
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 5,
      "cache_read": 8100,
      "cache_write": 150,
      "cache_write_5m": 150,
      "cache_write_1h": 0,
      "output": 95,
      "total": 8350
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
          "uncached_input": 5,
          "cache_read": 8100,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 95,
          "total": 8350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0044325"
          },
          "priced_tokens": 8350,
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
          "uncached_input": 5,
          "cache_read": 8100,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 95,
          "total": 8350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0044325"
          },
          "priced_tokens": 8350,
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
          "uncached_input": 5,
          "cache_read": 8100,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 95,
          "total": 8350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0044325"
          },
          "priced_tokens": 8350,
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
          "uncached_input": 5,
          "cache_read": 8100,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 95,
          "total": 8350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0044325"
          },
          "priced_tokens": 8350,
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
          "uncached_input": 5,
          "cache_read": 8100,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 95,
          "total": 8350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0044325"
          },
          "priced_tokens": 8350,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 4102,
    "p90": 4153,
    "p99": 4153,
    "max": 4153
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
2026-09-02         2         5       8,100          150      95  8,350  $0.0044
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              2         5       8,100          150      95  8,350  $0.0044

COST (list-price estimate)
Estimate  $0.0044
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,350 / 8,350 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 3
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
    "limit_observations": 3,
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
      "USD": "0.0044325"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-02",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 8100,
        "cache_write": 150,
        "cache_write_5m": 150,
        "cache_write_1h": 0,
        "output": 95,
        "total": 8350
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0044325"
        },
        "priced_tokens": 8350,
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
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-02  2026-09-02         2   8,350  98.1%  $0.0044
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   8,350  98.1%  $0.0044

COST (list-price estimate)
Estimate  $0.0044
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,350 / 8,350 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 3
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
    "limit_observations": 3,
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
      "USD": "0.0044325"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-48k81jcfrqf3mwdhwhz12md7c0",
      "session": "00000000-0000-4000-8000-001000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001000000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 8100,
        "cache_write": 150,
        "cache_write_5m": 150,
        "cache_write_1h": 0,
        "output": 95,
        "total": 8350
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0044325"
        },
        "priced_tokens": 8350,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8100,
        "inclusive_input_tokens": 8255
      },
      "first_date": "2026-09-02",
      "last_date": "2026-09-02",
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
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-02  2026-09-02         2   8,350  98.1%  $0.0044
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   8,350  98.1%  $0.0044

COST (list-price estimate)
Estimate  $0.0044
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (8,350 / 8,350 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 3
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
    "limit_observations": 3,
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
      "USD": "0.0044325"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 8350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-48k81jcfrqf3mwdhwhz12md7c0",
      "session": "00000000-0000-4000-8000-001000000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001000000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001000000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 8100,
        "cache_write": 150,
        "cache_write_5m": 150,
        "cache_write_1h": 0,
        "output": 95,
        "total": 8350
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0044325"
        },
        "priced_tokens": 8350,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8100,
        "inclusive_input_tokens": 8255
      },
      "first_date": "2026-09-02",
      "last_date": "2026-09-02",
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
