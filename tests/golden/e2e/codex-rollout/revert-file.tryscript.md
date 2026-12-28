---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/revert-file
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/revert-file

The fixture case
[`codex-rollout/revert-file`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/revert-file/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-07  (1 active day, 1 session)
Requests       3
Uncached input 7,700
Cache read     7,300
Cache write    0
Output         950
Reasoning      340
Total tokens   16.0K
Averages       5,317 tok/req  $0.03/day  $1.76/M tok

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (16.0K / 16.0K tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 48.7%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 5,000  p90 6,000  p99 6,000  max 6,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  15.0K     950  16.0K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         3  15.0K     950  16.0K  $0.03

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         3  15.0K     950  16.0K  $0.03
-------------  --------  -----  ------  -----  -----
TOTAL                 3  15.0K     950  16.0K  $0.03

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  15.0K     950  16.0K  $0.03
-------  --------  -----  ------  -----  -----
TOTAL           3  15.0K     950  16.0K  $0.03

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         3  15.0K     950  16.0K  $0.03
------  --------  -----  ------  -----  -----
TOTAL          3  15.0K     950  16.0K  $0.03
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
  "first_date": "2026-09-07",
  "last_date": "2026-09-07",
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
      "USD": "0.0280525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15950,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 7300,
    "inclusive_input_tokens": 15000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 7700,
      "cache_read": 7300,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 950,
      "reasoning": 340,
      "total": 15950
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
          "uncached_input": 7700,
          "cache_read": 7300,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 950,
          "reasoning": 340,
          "total": 15950
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0280525"
          },
          "priced_tokens": 15950,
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
          "uncached_input": 7700,
          "cache_read": 7300,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 950,
          "reasoning": 340,
          "total": 15950
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0280525"
          },
          "priced_tokens": 15950,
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
          "uncached_input": 7700,
          "cache_read": 7300,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 950,
          "reasoning": 340,
          "total": 15950
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0280525"
          },
          "priced_tokens": 15950,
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
          "uncached_input": 7700,
          "cache_read": 7300,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 950,
          "reasoning": 340,
          "total": 15950
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0280525"
          },
          "priced_tokens": 15950,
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
          "uncached_input": 7700,
          "cache_read": 7300,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 950,
          "reasoning": 340,
          "total": 15950
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0280525"
          },
          "priced_tokens": 15950,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 5000,
    "p90": 6000,
    "p99": 6000,
    "max": 6000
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
2026-09-07         3     7,700       7,300            0     950  16.0K  $0.03
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3     7,700       7,300            0     950  16.0K  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (16.0K / 16.0K tokens, 100.0%)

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
      "USD": "0.0280525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15950,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-07",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7700,
        "cache_read": 7300,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 950,
        "reasoning": 340,
        "total": 15950
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0280525"
        },
        "priced_tokens": 15950,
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-07  2026-09-07         3   16.0K  48.7%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   16.0K  48.7%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (16.0K / 16.0K tokens, 100.0%)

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
      "USD": "0.0280525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15950,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4fcwaawz9nzs37kyyhszq7t0ww",
      "session": "019f0000-0000-7000-8000-000900000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/07/rollout-2026-09-07T12-00-00-019f0000-0000-7000-8000-000900000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/07/rollout-2026-09-07T12-00-00-019f0000-0000-7000-8000-000900000001.jsonl",
        "./sessions/2026/09/07/rollout-2026-09-07T12-10-00-019f0000-0000-7000-8000-000900000001_019f0000-0000-7000-8000-000900000002.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7700,
        "cache_read": 7300,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 950,
        "reasoning": 340,
        "total": 15950
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0280525"
        },
        "priced_tokens": 15950,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 7300,
        "inclusive_input_tokens": 15000
      },
      "first_date": "2026-09-07",
      "last_date": "2026-09-07",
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-07  2026-09-07         3   16.0K  48.7%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   16.0K  48.7%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (16.0K / 16.0K tokens, 100.0%)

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
      "USD": "0.0280525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15950,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4fcwaawz9nzs37kyyhszq7t0ww",
      "session": "019f0000-0000-7000-8000-000900000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/07/rollout-2026-09-07T12-00-00-019f0000-0000-7000-8000-000900000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/07/rollout-2026-09-07T12-00-00-019f0000-0000-7000-8000-000900000001.jsonl",
        "./sessions/2026/09/07/rollout-2026-09-07T12-10-00-019f0000-0000-7000-8000-000900000001_019f0000-0000-7000-8000-000900000002.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 7700,
        "cache_read": 7300,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 950,
        "reasoning": 340,
        "total": 15950
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0280525"
        },
        "priced_tokens": 15950,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 7300,
        "inclusive_input_tokens": 15000
      },
      "first_date": "2026-09-07",
      "last_date": "2026-09-07",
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
