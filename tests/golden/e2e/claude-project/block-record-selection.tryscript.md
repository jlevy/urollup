---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/block-record-selection
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/block-record-selection

The fixture case
[`claude-project/block-record-selection`](../../../../crates/urollup-core/tests/fixtures/claude-project/block-record-selection/)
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
Requests       3
Uncached input 7
Cache read     93.3K
Cache write    1,210
Output         470
Reasoning      -
Total tokens   95.0K
Averages       31.7K tok/req  $0.04/day  $0.42/M tok

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (95.0K / 95.0K tokens, 100.0%)

CACHE
Requests  3 cache-read  2 cache-write  (3 known / 0 unknown cache)  Read share 98.7%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 31.2K  p90 32.1K  p99 32.1K  max 32.1K

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         3  94.5K     470  95.0K  $0.04
------  --------  -----  ------  -----  -----
TOTAL          3  94.5K     470  95.0K  $0.04

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----------------  --------  -----  ------  -----  -----
claude-sonnet-4-5         3  94.5K     470  95.0K  $0.04
-----------------  --------  -----  ------  -----  -----
TOTAL                     3  94.5K     470  95.0K  $0.04

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  94.5K     470  95.0K  $0.04
-------  --------  -----  ------  -----  -----
TOTAL           3  94.5K     470  95.0K  $0.04

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         3  94.5K     470  95.0K  $0.04
-------  --------  -----  ------  -----  -----
TOTAL           3  94.5K     470  95.0K  $0.04

DIAGNOSTICS
claude-block-usage-conflict x4: claude-largest-output: input or cache fields differ across Claude block records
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
      "USD": "0.0395985"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 94987,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 2,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 93300,
    "inclusive_input_tokens": 94517
  },
  "diagnostics": [
    {
      "code": "claude-block-usage-conflict",
      "count": 4,
      "detail": "claude-largest-output: input or cache fields differ across Claude block records"
    }
  ],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 7,
      "cache_read": 93300,
      "cache_write": 1210,
      "cache_write_5m": 1210,
      "cache_write_1h": 0,
      "output": 470,
      "total": 94987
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
          "uncached_input": 7,
          "cache_read": 93300,
          "cache_write": 1210,
          "cache_write_5m": 1210,
          "cache_write_1h": 0,
          "output": 470,
          "total": 94987
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0395985"
          },
          "priced_tokens": 94987,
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
          "uncached_input": 7,
          "cache_read": 93300,
          "cache_write": 1210,
          "cache_write_5m": 1210,
          "cache_write_1h": 0,
          "output": 470,
          "total": 94987
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0395985"
          },
          "priced_tokens": 94987,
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
          "uncached_input": 7,
          "cache_read": 93300,
          "cache_write": 1210,
          "cache_write_5m": 1210,
          "cache_write_1h": 0,
          "output": 470,
          "total": 94987
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0395985"
          },
          "priced_tokens": 94987,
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
          "uncached_input": 7,
          "cache_read": 93300,
          "cache_write": 1210,
          "cache_write_5m": 1210,
          "cache_write_1h": 0,
          "output": 470,
          "total": 94987
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0395985"
          },
          "priced_tokens": 94987,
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
          "uncached_input": 7,
          "cache_read": 93300,
          "cache_write": 1210,
          "cache_write_5m": 1210,
          "cache_write_1h": 0,
          "output": 470,
          "total": 94987
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0395985"
          },
          "priced_tokens": 94987,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 31212,
    "p90": 32101,
    "p99": 32101,
    "max": 32101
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
2026-09-01         3         7       93.3K        1,210     470  95.0K  $0.04
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3         7       93.3K        1,210     470  95.0K  $0.04

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (95.0K / 95.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-block-usage-conflict x4: claude-largest-output: input or cache fields differ across Claude block records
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
      "USD": "0.0395985"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 94987,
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
        "uncached_input": 7,
        "cache_read": 93300,
        "cache_write": 1210,
        "cache_write_5m": 1210,
        "cache_write_1h": 0,
        "output": 470,
        "total": 94987
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0395985"
        },
        "priced_tokens": 94987,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "claude-block-usage-conflict",
      "count": 4,
      "detail": "claude-largest-output: input or cache fields differ across Claude block records"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   95.0K  98.7%  $0.04
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                         3   95.0K  98.7%  $0.04

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (95.0K / 95.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-block-usage-conflict x4: claude-largest-output: input or cache fields differ across Claude block records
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
      "USD": "0.0395985"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 94987,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0576b28q452kd5px45f9pmm8f0",
      "session": "00000000-0000-4000-8000-000200000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000200000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7,
        "cache_read": 93300,
        "cache_write": 1210,
        "cache_write_5m": 1210,
        "cache_write_1h": 0,
        "output": 470,
        "total": 94987
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0395985"
        },
        "priced_tokens": 94987,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 93300,
        "inclusive_input_tokens": 94517
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-block-usage-conflict",
      "count": 4,
      "detail": "claude-largest-output: input or cache fields differ across Claude block records"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   95.0K  98.7%  $0.04
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                         3   95.0K  98.7%  $0.04

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (95.0K / 95.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-block-usage-conflict x4: claude-largest-output: input or cache fields differ across Claude block records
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
      "USD": "0.0395985"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 94987,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0576b28q452kd5px45f9pmm8f0",
      "session": "00000000-0000-4000-8000-000200000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000200000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7,
        "cache_read": 93300,
        "cache_write": 1210,
        "cache_write_5m": 1210,
        "cache_write_1h": 0,
        "output": 470,
        "total": 94987
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0395985"
        },
        "priced_tokens": 94987,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 93300,
        "inclusive_input_tokens": 94517
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-block-usage-conflict",
      "count": 4,
      "detail": "claude-largest-output: input or cache fields differ across Claude block records"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
