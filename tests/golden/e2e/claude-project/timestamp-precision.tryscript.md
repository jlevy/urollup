---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/timestamp-precision
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/timestamp-precision

The fixture case
[`claude-project/timestamp-precision`](../../../../crates/urollup-core/tests/fixtures/claude-project/timestamp-precision/)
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
Period         2026-09-01 .. 2026-09-02  (2 active days, 1 session)
Requests       5
Uncached input 5
Cache read     10.0K
Cache write    0
Output         65
Reasoning      -
Total tokens   10.1K
Averages       2,014 tok/req  $0.0020/day  $0.40/M tok

COST (list-price estimate)
Estimate  $0.0040
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (10.1K / 10.1K tokens, 100.0%)

CACHE
Requests  5 cache-read  0 cache-write  (5 known / 0 unknown cache)  Read share 100.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 2,001  p90 2,001  p99 2,001  max 2,001

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         5  10.0K      65  10.1K  $0.0040
------  --------  -----  ------  -----  -------
TOTAL          5  10.0K      65  10.1K  $0.0040

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         5  10.0K      65  10.1K  $0.0040
-----------------  --------  -----  ------  -----  -------
TOTAL                     5  10.0K      65  10.1K  $0.0040

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         5  10.0K      65  10.1K  $0.0040
-------  --------  -----  ------  -----  -------
TOTAL           5  10.0K      65  10.1K  $0.0040

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         5  10.0K      65  10.1K  $0.0040
-------  --------  -----  ------  -----  -------
TOTAL           5  10.0K      65  10.1K  $0.0040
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
  "last_date": "2026-09-02",
  "active_days": 2,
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
      "USD": "0.00399"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10070,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 5,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 10000,
    "inclusive_input_tokens": 10005
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 5,
      "cache_read": 10000,
      "cache_write": 0,
      "cache_write_5m": 0,
      "cache_write_1h": 0,
      "output": 65,
      "total": 10070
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
          "uncached_input": 5,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 65,
          "total": 10070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00399"
          },
          "priced_tokens": 10070,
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
          "uncached_input": 5,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 65,
          "total": 10070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00399"
          },
          "priced_tokens": 10070,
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
          "uncached_input": 5,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 65,
          "total": 10070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00399"
          },
          "priced_tokens": 10070,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 65,
          "total": 10070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00399"
          },
          "priced_tokens": 10070,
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
          "uncached_input": 5,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 65,
          "total": 10070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00399"
          },
          "priced_tokens": 10070,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 2001,
    "p90": 2001,
    "p99": 2001,
    "max": 2001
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
2026-09-01         3         3       6,000            0      36  6,039  $0.0023
2026-09-02         2         2       4,000            0      29  4,031  $0.0016
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              5         5       10.0K            0      65  10.1K  $0.0040

COST (list-price estimate)
Estimate  $0.0040
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (10.1K / 10.1K tokens, 100.0%)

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
      "USD": "0.00399"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10070,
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
        "uncached_input": 3,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 36,
        "total": 6039
      },
      "cost": {
        "known_amounts": {
          "USD": "0.002349"
        },
        "priced_tokens": 6039,
        "unpriced_tokens": 0,
        "complete": true
      }
    },
    {
      "date": "2026-09-02",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2,
        "cache_read": 4000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 29,
        "total": 4031
      },
      "cost": {
        "known_amounts": {
          "USD": "0.001641"
        },
        "priced_tokens": 4031,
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS   CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  ------  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-02         5   10.1K  100.0%  $0.0040
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  ------  -------  ------
TOTAL (1)                                                                         5   10.1K  100.0%  $0.0040

COST (list-price estimate)
Estimate  $0.0040
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (10.1K / 10.1K tokens, 100.0%)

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
      "USD": "0.00399"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10070,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2qfjyyfg473tmjm3n578jcvsbn",
      "session": "00000000-0000-4000-8000-000800000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000800000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000800000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 10000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 65,
        "total": 10070
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00399"
        },
        "priced_tokens": 10070,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 10000,
        "inclusive_input_tokens": 10005
      },
      "first_date": "2026-09-01",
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS   CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  ------  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-02         5   10.1K  100.0%  $0.0040
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  ------  -------  ------
TOTAL (1)                                                                         5   10.1K  100.0%  $0.0040

COST (list-price estimate)
Estimate  $0.0040
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  5 priced (5 default-assumed)  0 partial  0 unpriced  (10.1K / 10.1K tokens, 100.0%)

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
      "USD": "0.00399"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10070,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2qfjyyfg473tmjm3n578jcvsbn",
      "session": "00000000-0000-4000-8000-000800000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000800000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000800000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 10000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 65,
        "total": 10070
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00399"
        },
        "priced_tokens": 10070,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 10000,
        "inclusive_input_tokens": 10005
      },
      "first_date": "2026-09-01",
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
