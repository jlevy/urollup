---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/info-null
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/info-null

The fixture case
[`codex-rollout/info-null`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/info-null/)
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
Requests       1
Uncached input 4,000
Cache read     1,000
Cache write    0
Output         400
Reasoning      100
Total tokens   5,400
Averages       5,400 tok/req  $0.01/day  $2.37/M tok

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  0 unpriced  (5,400 / 5,400 tokens, 100.0%)

CACHE
Requests  1 cache-read  0 cache-write  (1 known / 0 unknown cache)  Read share 20.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 4
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 1  p50 5,000  p90 5,000  p99 5,000  max 5,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         1  5,000     400  5,400  $0.01
-----  --------  -----  ------  -----  -----
TOTAL         1  5,000     400  5,400  $0.01

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         1  5,000     400  5,400  $0.01
-------------  --------  -----  ------  -----  -----
TOTAL                 1  5,000     400  5,400  $0.01

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         1  5,000     400  5,400  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           1  5,000     400  5,400  $0.01

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         1  5,000     400  5,400  $0.01
------  --------  -----  ------  -----  -----
TOTAL          1  5,000     400  5,400  $0.01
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
      "USD": "0.012775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 5400,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 1,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 1,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 1000,
    "inclusive_input_tokens": 5000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 1,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 4000,
      "cache_read": 1000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 400,
      "reasoning": 100,
      "total": 5400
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
          "uncached_input": 4000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 400,
          "reasoning": 100,
          "total": 5400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.012775"
          },
          "priced_tokens": 5400,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 400,
          "reasoning": 100,
          "total": 5400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.012775"
          },
          "priced_tokens": 5400,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 400,
          "reasoning": 100,
          "total": 5400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.012775"
          },
          "priced_tokens": 5400,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 4000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 400,
          "reasoning": 100,
          "total": 5400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.012775"
          },
          "priced_tokens": 5400,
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
          "uncached_input": 4000,
          "cache_read": 1000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 400,
          "reasoning": 100,
          "total": 5400
        },
        "cost": {
          "known_amounts": {
            "USD": "0.012775"
          },
          "priced_tokens": 5400,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 1,
    "p50": 5000,
    "p90": 5000,
    "p99": 5000,
    "max": 5000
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
2026-09-02         1     4,000       1,000            0     400  5,400  $0.01
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              1     4,000       1,000            0     400  5,400  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  0 unpriced  (5,400 / 5,400 tokens, 100.0%)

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
      "USD": "0.012775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 5400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-02",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 1000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 400,
        "reasoning": 100,
        "total": 5400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.012775"
        },
        "priced_tokens": 5400,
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-02  2026-09-02         1   5,400  20.0%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    1   5,400  20.0%  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  0 unpriced  (5,400 / 5,400 tokens, 100.0%)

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
      "USD": "0.012775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 5400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-52ecpy78vm2b9cs8w39j6beb7s",
      "session": "019f0000-0000-7000-8000-000200000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/02/rollout-2026-09-02T11-00-00-019f0000-0000-7000-8000-000200000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/02/rollout-2026-09-02T11-00-00-019f0000-0000-7000-8000-000200000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 1000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 400,
        "reasoning": 100,
        "total": 5400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.012775"
        },
        "priced_tokens": 5400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1000,
        "inclusive_input_tokens": 5000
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-02  2026-09-02         1   5,400  20.0%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    1   5,400  20.0%  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  0 unpriced  (5,400 / 5,400 tokens, 100.0%)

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
      "USD": "0.012775"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 5400,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-52ecpy78vm2b9cs8w39j6beb7s",
      "session": "019f0000-0000-7000-8000-000200000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/02/rollout-2026-09-02T11-00-00-019f0000-0000-7000-8000-000200000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/02/rollout-2026-09-02T11-00-00-019f0000-0000-7000-8000-000200000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4000,
        "cache_read": 1000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 400,
        "reasoning": 100,
        "total": 5400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.012775"
        },
        "priced_tokens": 5400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1000,
        "inclusive_input_tokens": 5000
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
