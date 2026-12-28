---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/cache-creation-breakdown
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/cache-creation-breakdown

The fixture case
[`claude-project/cache-creation-breakdown`](../../../../crates/urollup-core/tests/fixtures/claude-project/cache-creation-breakdown/)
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
Uncached input 6
Cache read     14.0K
Cache write    9,700
Output         115
Reasoning      -
Total tokens   23.8K
Averages       7,940 tok/req  $0.05/day  $2.15/M tok

COST (list-price estimate)
Estimate  $0.05
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (23.8K / 23.8K tokens, 100.0%)

CACHE
Requests  2 cache-read  3 cache-write  (3 known / 0 unknown cache)  Read share 59.1%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 9,001  p90 9,703  p99 9,703  max 9,703

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         3  23.7K     115  23.8K  $0.05
------  --------  -----  ------  -----  -----
TOTAL          3  23.7K     115  23.8K  $0.05

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----------------  --------  -----  ------  -----  -----
claude-sonnet-4-5         3  23.7K     115  23.8K  $0.05
-----------------  --------  -----  ------  -----  -----
TOTAL                     3  23.7K     115  23.8K  $0.05

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  23.7K     115  23.8K  $0.05
-------  --------  -----  ------  -----  -----
TOTAL           3  23.7K     115  23.8K  $0.05

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         3  23.7K     115  23.8K  $0.05
-------  --------  -----  ------  -----  -----
TOTAL           3  23.7K     115  23.8K  $0.05

DIAGNOSTICS
claude-cache-creation-breakdown-mismatch x1: Claude cache creation total 5000 differs from its lifetime breakdown 5500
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
      "USD": "0.051318"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 23821,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 3,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 14000,
    "inclusive_input_tokens": 23706
  },
  "diagnostics": [
    {
      "code": "claude-cache-creation-breakdown-mismatch",
      "count": 1,
      "detail": "Claude cache creation total 5000 differs from its lifetime breakdown 5500"
    }
  ],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 6,
      "cache_read": 14000,
      "cache_write": 9700,
      "cache_write_5m": 0,
      "cache_write_1h": 4000,
      "cache_write_unspecified": 5700,
      "output": 115,
      "total": 23821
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
          "uncached_input": 6,
          "cache_read": 14000,
          "cache_write": 9700,
          "cache_write_5m": 0,
          "cache_write_1h": 4000,
          "cache_write_unspecified": 5700,
          "output": 115,
          "total": 23821
        },
        "cost": {
          "known_amounts": {
            "USD": "0.051318"
          },
          "priced_tokens": 23821,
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
          "uncached_input": 6,
          "cache_read": 14000,
          "cache_write": 9700,
          "cache_write_5m": 0,
          "cache_write_1h": 4000,
          "cache_write_unspecified": 5700,
          "output": 115,
          "total": 23821
        },
        "cost": {
          "known_amounts": {
            "USD": "0.051318"
          },
          "priced_tokens": 23821,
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
          "uncached_input": 6,
          "cache_read": 14000,
          "cache_write": 9700,
          "cache_write_5m": 0,
          "cache_write_1h": 4000,
          "cache_write_unspecified": 5700,
          "output": 115,
          "total": 23821
        },
        "cost": {
          "known_amounts": {
            "USD": "0.051318"
          },
          "priced_tokens": 23821,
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
          "uncached_input": 6,
          "cache_read": 14000,
          "cache_write": 9700,
          "cache_write_5m": 0,
          "cache_write_1h": 4000,
          "cache_write_unspecified": 5700,
          "output": 115,
          "total": 23821
        },
        "cost": {
          "known_amounts": {
            "USD": "0.051318"
          },
          "priced_tokens": 23821,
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
          "uncached_input": 6,
          "cache_read": 14000,
          "cache_write": 9700,
          "cache_write_5m": 0,
          "cache_write_1h": 4000,
          "cache_write_unspecified": 5700,
          "output": 115,
          "total": 23821
        },
        "cost": {
          "known_amounts": {
            "USD": "0.051318"
          },
          "priced_tokens": 23821,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 9001,
    "p90": 9703,
    "p99": 9703,
    "max": 9703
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
2026-09-01         3         6       14.0K        9,700     115  23.8K  $0.05
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3         6       14.0K        9,700     115  23.8K  $0.05

COST (list-price estimate)
Estimate  $0.05
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (23.8K / 23.8K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-cache-creation-breakdown-mismatch x1: Claude cache creation total 5000 differs from its lifetime breakdown 5500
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
      "USD": "0.051318"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 23821,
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
        "uncached_input": 6,
        "cache_read": 14000,
        "cache_write": 9700,
        "cache_write_5m": 0,
        "cache_write_1h": 4000,
        "cache_write_unspecified": 5700,
        "output": 115,
        "total": 23821
      },
      "cost": {
        "known_amounts": {
          "USD": "0.051318"
        },
        "priced_tokens": 23821,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "claude-cache-creation-breakdown-mismatch",
      "count": 1,
      "detail": "Claude cache creation total 5000 differs from its lifetime breakdown 5500"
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
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   23.8K  59.1%  $0.05
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                         3   23.8K  59.1%  $0.05

COST (list-price estimate)
Estimate  $0.05
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (23.8K / 23.8K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-cache-creation-breakdown-mismatch x1: Claude cache creation total 5000 differs from its lifetime breakdown 5500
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
      "USD": "0.051318"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 23821,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-5a0r839nnebytqctcqj8tp2f72",
      "session": "00000000-0000-4000-8000-001200000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001200000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6,
        "cache_read": 14000,
        "cache_write": 9700,
        "cache_write_5m": 0,
        "cache_write_1h": 4000,
        "cache_write_unspecified": 5700,
        "output": 115,
        "total": 23821
      },
      "cost": {
        "known_amounts": {
          "USD": "0.051318"
        },
        "priced_tokens": 23821,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 3,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 14000,
        "inclusive_input_tokens": 23706
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-cache-creation-breakdown-mismatch",
      "count": 1,
      "detail": "Claude cache creation total 5000 differs from its lifetime breakdown 5500"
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
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   23.8K  59.1%  $0.05
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                         3   23.8K  59.1%  $0.05

COST (list-price estimate)
Estimate  $0.05
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (23.8K / 23.8K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
claude-cache-creation-breakdown-mismatch x1: Claude cache creation total 5000 differs from its lifetime breakdown 5500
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
      "USD": "0.051318"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 23821,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-5a0r839nnebytqctcqj8tp2f72",
      "session": "00000000-0000-4000-8000-001200000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001200000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6,
        "cache_read": 14000,
        "cache_write": 9700,
        "cache_write_5m": 0,
        "cache_write_1h": 4000,
        "cache_write_unspecified": 5700,
        "output": 115,
        "total": 23821
      },
      "cost": {
        "known_amounts": {
          "USD": "0.051318"
        },
        "priced_tokens": 23821,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 3,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 14000,
        "inclusive_input_tokens": 23706
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "claude-cache-creation-breakdown-mismatch",
      "count": 1,
      "detail": "Claude cache creation total 5000 differs from its lifetime breakdown 5500"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
