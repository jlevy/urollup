---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/brief-double-counting
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/brief-double-counting

The fixture case
[`claude-project/brief-double-counting`](../../../../crates/urollup-core/tests/fixtures/claude-project/brief-double-counting/)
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
Requests  1
Owned     1
Ambiguous 0
Unknown   0
Uncached input 3
Cache read     40,000
Cache write    0
Output         600
Reasoning      -
Total tokens   40,603

COST (list-price estimate)
Estimate  $0.0210
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  1 default-assumed  0 partial  0 unpriced  (40,603 priced / 0 unpriced tokens)

CACHE
Requests  1 cache-read  0 cache-write  (1 known / 0 unknown cache)  Read share 100.0%

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 1  p50 40,003  p90 40,003  p99 40,003  max 40,003

ACCOUNT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
unknown         1  40,003     600  40,603  $0.0210
-------  --------  ------  ------  ------  -------
TOTAL           1  40,003     600  40,603  $0.0210

AGENT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL     COST
------  --------  ------  ------  ------  -------
claude         1  40,003     600  40,603  $0.0210
------  --------  ------  ------  ------  -------
TOTAL          1  40,003     600  40,603  $0.0210

EFFORT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
unknown         1  40,003     600  40,603  $0.0210
-------  --------  ------  ------  ------  -------
TOTAL           1  40,003     600  40,603  $0.0210

MODEL BREAKDOWN
VALUE              REQUESTS   INPUT  OUTPUT   TOTAL     COST
-----------------  --------  ------  ------  ------  -------
claude-sonnet-4-5         1  40,003     600  40,603  $0.0210
-----------------  --------  ------  ------  ------  -------
TOTAL                     1  40,003     600  40,603  $0.0210

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
project         1  40,003     600  40,603  $0.0210
-------  --------  ------  ------  ------  -------
TOTAL           1  40,003     600  40,603  $0.0210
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
    "reviewed": "2026-12-07",
    "stale": false,
    "known_amounts": {
      "USD": "0.021009"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 40603,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 1,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 1,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 40000,
    "inclusive_input_tokens": 40003
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 1,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 3,
      "cache_read": 40000,
      "cache_write": 0,
      "cache_write_5m": 0,
      "cache_write_1h": 0,
      "output": 600,
      "total": 40603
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3,
          "cache_read": 40000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 600,
          "total": 40603
        },
        "cost": {
          "known_amounts": {
            "USD": "0.021009"
          },
          "priced_tokens": 40603,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3,
          "cache_read": 40000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 600,
          "total": 40603
        },
        "cost": {
          "known_amounts": {
            "USD": "0.021009"
          },
          "priced_tokens": 40603,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3,
          "cache_read": 40000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 600,
          "total": 40603
        },
        "cost": {
          "known_amounts": {
            "USD": "0.021009"
          },
          "priced_tokens": 40603,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3,
          "cache_read": 40000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 600,
          "total": 40603
        },
        "cost": {
          "known_amounts": {
            "USD": "0.021009"
          },
          "priced_tokens": 40603,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 3,
          "cache_read": 40000,
          "cache_write": 0,
          "cache_write_5m": 0,
          "cache_write_1h": 0,
          "output": 600,
          "total": 40603
        },
        "cost": {
          "known_amounts": {
            "USD": "0.021009"
          },
          "priced_tokens": 40603,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 1,
    "p50": 40003,
    "p90": 40003,
    "p99": 40003,
    "max": 40003
  }
}
? 0
```

## Daily

```console
$ urollup daily --all --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT   TOTAL     COST
----------  --------  --------  ----------  -----------  ------  ------  -------
2026-09-01         1         3      40,000            0     600  40,603  $0.0210
----------  --------  --------  ----------  -----------  ------  ------  -------
TOTAL              1         3      40,000            0     600  40,603  $0.0210

COST (list-price estimate)
Estimate  $0.0210
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  1 default-assumed  0 partial  0 unpriced  (40,603 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-07",
    "stale": false,
    "known_amounts": {
      "USD": "0.021009"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 40603,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3,
        "cache_read": 40000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 600,
        "total": 40603
      },
      "cost": {
        "known_amounts": {
          "USD": "0.021009"
        },
        "priced_tokens": 40603,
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

SESSION        AGENT   PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  ------  -------  ----------  ----------  --------  ------  -------  ------
00000000…0002  claude  project  -           -                  0       -        -
00000000…0001  claude  project  2026-09-01  2026-09-01         1  40,603  $0.0210
-------------  ------  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                      1  40,603  $0.0210

COST (list-price estimate)
Estimate  $0.0210
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  1 default-assumed  0 partial  0 unpriced  (40,603 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-07",
    "stale": false,
    "known_amounts": {
      "USD": "0.021009"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 40603,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-3thcne9z8tsbvaysf67z308sxy",
      "session": "00000000-0000-4000-8000-000100000002",
      "agent": "claude",
      "project": "project",
      "requests": {
        "owned": 0,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {},
      "cost": {
        "known_amounts": {},
        "priced_tokens": 0,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 0,
        "requests_with_unknown_cache": 0
      },
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-651kv0qwp91s22cgbfhfyj1818",
      "session": "00000000-0000-4000-8000-000100000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3,
        "cache_read": 40000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 600,
        "total": 40603
      },
      "cost": {
        "known_amounts": {
          "USD": "0.021009"
        },
        "priced_tokens": 40603,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 40000,
        "inclusive_input_tokens": 40003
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

SESSION        AGENT   PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  ------  -------  ----------  ----------  --------  ------  -------  ------
00000000…0002  claude  project  -           -                  0       -        -
00000000…0001  claude  project  2026-09-01  2026-09-01         1  40,603  $0.0210
-------------  ------  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                      1  40,603  $0.0210

COST (list-price estimate)
Estimate  $0.0210
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  1 default-assumed  0 partial  0 unpriced  (40,603 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-07",
    "stale": false,
    "known_amounts": {
      "USD": "0.021009"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 40603,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-3thcne9z8tsbvaysf67z308sxy",
      "session": "00000000-0000-4000-8000-000100000002",
      "agent": "claude",
      "project": "project",
      "requests": {
        "owned": 0,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {},
      "cost": {
        "known_amounts": {},
        "priced_tokens": 0,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 0,
        "requests_with_unknown_cache": 0
      },
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-651kv0qwp91s22cgbfhfyj1818",
      "session": "00000000-0000-4000-8000-000100000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3,
        "cache_read": 40000,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 600,
        "total": 40603
      },
      "cost": {
        "known_amounts": {
          "USD": "0.021009"
        },
        "priced_tokens": 40603,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 40000,
        "inclusive_input_tokens": 40003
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
