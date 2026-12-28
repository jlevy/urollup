---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/brief-repeated-snapshot
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/brief-repeated-snapshot

The fixture case
[`codex-rollout/brief-repeated-snapshot`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/brief-repeated-snapshot/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-02  (1 active day, 1 session)
Requests       2
Uncached input 12.0K
Cache read     8,000
Cache write    0
Output         5,000
Reasoning      1,500
Total tokens   25.0K
Averages       12.5K tok/req  $0.09/day  $3.70/M tok

COST (list-price estimate)
Estimate  $0.09
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (25.0K / 25.0K tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 40.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 4
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 8,000  p90 12.0K  p99 12.0K  max 12.0K

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         2  20.0K   5,000  25.0K  $0.09
-----  --------  -----  ------  -----  -----
TOTAL         2  20.0K   5,000  25.0K  $0.09

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         2  20.0K   5,000  25.0K  $0.09
-------------  --------  -----  ------  -----  -----
TOTAL                 2  20.0K   5,000  25.0K  $0.09

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         2  20.0K   5,000  25.0K  $0.09
-------  --------  -----  ------  -----  -----
TOTAL           2  20.0K   5,000  25.0K  $0.09

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         2  20.0K   5,000  25.0K  $0.09
------  --------  -----  ------  -----  -----
TOTAL          2  20.0K   5,000  25.0K  $0.09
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
    "limit_observations": 4,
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
      "USD": "0.0924"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25000,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 8000,
    "inclusive_input_tokens": 20000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 12000,
      "cache_read": 8000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 5000,
      "reasoning": 1500,
      "total": 25000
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
          "uncached_input": 12000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5000,
          "reasoning": 1500,
          "total": 25000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0924"
          },
          "priced_tokens": 25000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "codex",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5000,
          "reasoning": 1500,
          "total": 25000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0924"
          },
          "priced_tokens": 25000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5000,
          "reasoning": 1500,
          "total": 25000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0924"
          },
          "priced_tokens": 25000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 12000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5000,
          "reasoning": 1500,
          "total": 25000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0924"
          },
          "priced_tokens": 25000,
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
          "uncached_input": 12000,
          "cache_read": 8000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5000,
          "reasoning": 1500,
          "total": 25000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0924"
          },
          "priced_tokens": 25000,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 8000,
    "p90": 12000,
    "p99": 12000,
    "max": 12000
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
2026-09-02         2     12.0K       8,000            0   5,000  25.0K  $0.09
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              2     12.0K       8,000            0   5,000  25.0K  $0.09

COST (list-price estimate)
Estimate  $0.09
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (25.0K / 25.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 4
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
    "limit_observations": 4,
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
      "USD": "0.0924"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25000,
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
        "uncached_input": 12000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 5000,
        "reasoning": 1500,
        "total": 25000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0924"
        },
        "priced_tokens": 25000,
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-02  2026-09-02         2   25.0K  40.0%  $0.09
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    2   25.0K  40.0%  $0.09

COST (list-price estimate)
Estimate  $0.09
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (25.0K / 25.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 4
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
    "limit_observations": 4,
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
      "USD": "0.0924"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7zrcw4qg6ds2yawtfa2ajb4v09",
      "session": "019f0000-0000-7000-8000-000100000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/02/rollout-2026-09-02T10-00-00-019f0000-0000-7000-8000-000100000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/02/rollout-2026-09-02T10-00-00-019f0000-0000-7000-8000-000100000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 5000,
        "reasoning": 1500,
        "total": 25000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0924"
        },
        "priced_tokens": 25000,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 20000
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-02  2026-09-02         2   25.0K  40.0%  $0.09
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    2   25.0K  40.0%  $0.09

COST (list-price estimate)
Estimate  $0.09
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (25.0K / 25.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 4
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
    "limit_observations": 4,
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
      "USD": "0.0924"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25000,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7zrcw4qg6ds2yawtfa2ajb4v09",
      "session": "019f0000-0000-7000-8000-000100000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/02/rollout-2026-09-02T10-00-00-019f0000-0000-7000-8000-000100000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/02/rollout-2026-09-02T10-00-00-019f0000-0000-7000-8000-000100000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 12000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 5000,
        "reasoning": 1500,
        "total": 25000
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0924"
        },
        "priced_tokens": 25000,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 20000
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
