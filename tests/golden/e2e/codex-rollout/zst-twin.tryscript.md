---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/zst-twin
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/zst-twin

The fixture case
[`codex-rollout/zst-twin`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/zst-twin/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-08 .. 2026-09-15  (2 active days, 1 session)
Requests       3
Uncached input 4,500
Cache read     19.5K
Cache write    0
Output         1,070
Reasoning      310
Total tokens   25.1K
Averages       8,357 tok/req  $0.01/day  $1.05/M tok

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (25.1K / 25.1K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 81.3%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 8,000  p90 9,000  p99 9,000  max 9,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  24.0K   1,070  25.1K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         3  24.0K   1,070  25.1K  $0.03

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         3  24.0K   1,070  25.1K  $0.03
-------------  --------  -----  ------  -----  -----
TOTAL                 3  24.0K   1,070  25.1K  $0.03

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  24.0K   1,070  25.1K  $0.03
-------  --------  -----  ------  -----  -----
TOTAL           3  24.0K   1,070  25.1K  $0.03

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         3  24.0K   1,070  25.1K  $0.03
------  --------  -----  ------  -----  -----
TOTAL          3  24.0K   1,070  25.1K  $0.03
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
  "first_date": "2026-09-08",
  "last_date": "2026-09-15",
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
      "USD": "0.0262675"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25070,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 19500,
    "inclusive_input_tokens": 24000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 4500,
      "cache_read": 19500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 1070,
      "reasoning": 310,
      "total": 25070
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
          "uncached_input": 4500,
          "cache_read": 19500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1070,
          "reasoning": 310,
          "total": 25070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0262675"
          },
          "priced_tokens": 25070,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4500,
          "cache_read": 19500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1070,
          "reasoning": 310,
          "total": 25070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0262675"
          },
          "priced_tokens": 25070,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4500,
          "cache_read": 19500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1070,
          "reasoning": 310,
          "total": 25070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0262675"
          },
          "priced_tokens": 25070,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4500,
          "cache_read": 19500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1070,
          "reasoning": 310,
          "total": 25070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0262675"
          },
          "priced_tokens": 25070,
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
          "uncached_input": 4500,
          "cache_read": 19500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1070,
          "reasoning": 310,
          "total": 25070
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0262675"
          },
          "priced_tokens": 25070,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 8000,
    "p90": 9000,
    "p99": 9000,
    "max": 9000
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
2026-09-08         2     3,500       11.5K            0     770  15.8K    $0.02
2026-09-15         1     1,000       8,000            0     300  9,300  $0.0074
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              3     4,500       19.5K            0   1,070  25.1K    $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (25.1K / 25.1K tokens, 100.0%)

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
      "USD": "0.0262675"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25070,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-08",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3500,
        "cache_read": 11500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 770,
        "reasoning": 260,
        "total": 15770
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0189175"
        },
        "priced_tokens": 15770,
        "unpriced_tokens": 0,
        "complete": true
      }
    },
    {
      "date": "2026-09-15",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 300,
        "reasoning": 50,
        "total": 9300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00735"
        },
        "priced_tokens": 9300,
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-08  2026-09-15         3   25.1K  81.3%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   25.1K  81.3%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (25.1K / 25.1K tokens, 100.0%)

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
      "USD": "0.0262675"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25070,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2vkw36et5c63jwxsgmbb6jmrp5",
      "session": "019f0000-0000-7000-8000-001000000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl",
        "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl.zst"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4500,
        "cache_read": 19500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1070,
        "reasoning": 310,
        "total": 25070
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0262675"
        },
        "priced_tokens": 25070,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 19500,
        "inclusive_input_tokens": 24000
      },
      "first_date": "2026-09-08",
      "last_date": "2026-09-15",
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-08  2026-09-15         3   25.1K  81.3%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   25.1K  81.3%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (25.1K / 25.1K tokens, 100.0%)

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
      "USD": "0.0262675"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 25070,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-2vkw36et5c63jwxsgmbb6jmrp5",
      "session": "019f0000-0000-7000-8000-001000000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl",
        "./sessions/2026/09/08/rollout-2026-09-08T06-00-00-019f0000-0000-7000-8000-001000000001.jsonl.zst"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4500,
        "cache_read": 19500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1070,
        "reasoning": 310,
        "total": 25070
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0262675"
        },
        "priced_tokens": 25070,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 19500,
        "inclusive_input_tokens": 24000
      },
      "first_date": "2026-09-08",
      "last_date": "2026-09-15",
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
