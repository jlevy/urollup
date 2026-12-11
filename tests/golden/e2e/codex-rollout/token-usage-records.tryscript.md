---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/token-usage-records
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/token-usage-records

The fixture case
[`codex-rollout/token-usage-records`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/token-usage-records/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Requests  4
Owned     4
Ambiguous 0
Unknown   0
Uncached input 11,000
Cache read     59,000
Cache write    0
Output         3,200
Reasoning      950
Total tokens   73,200

COST (list-price estimate)
Estimate  $0.1488
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  4 default-assumed  0 partial  0 unpriced  (73,200 priced / 0 unpriced tokens)

CACHE
Requests  4 cache-read  0 cache-write  (4 known / 0 unknown cache)  Read share 84.3%

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 4  p50 14,000  p90 26,000  p99 26,000  max 26,000

ACCOUNT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
unknown         4  70,000   3,200  73,200  $0.1488
-------  --------  ------  ------  ------  -------
TOTAL           4  70,000   3,200  73,200  $0.1488

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL     COST
-----  --------  ------  ------  ------  -------
codex         4  70,000   3,200  73,200  $0.1488
-----  --------  ------  ------  ------  -------
TOTAL         4  70,000   3,200  73,200  $0.1488

EFFORT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL     COST
-----  --------  ------  ------  ------  -------
high          4  70,000   3,200  73,200  $0.1488
-----  --------  ------  ------  ------  -------
TOTAL         4  70,000   3,200  73,200  $0.1488

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------------  --------  ------  ------  ------  -------
gpt-5.2-codex         4  70,000   3,200  73,200  $0.1488
-------------  --------  ------  ------  ------  -------
TOTAL                 4  70,000   3,200  73,200  $0.1488

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
project         4  70,000   3,200  73,200  $0.1488
-------  --------  ------  ------  ------  -------
TOTAL           4  70,000   3,200  73,200  $0.1488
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
  "first_date": "2026-09-04",
  "last_date": "2026-09-04",
  "active_days": 1,
  "session_count": 2,
  "coverage": {
    "copies_excluded": 5,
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
      "USD": "0.14875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 73200,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 4,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 59000,
    "inclusive_input_tokens": 70000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 4,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 11000,
      "cache_read": 59000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 3200,
      "reasoning": 950,
      "total": 73200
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
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 59000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3200,
          "reasoning": 950,
          "total": 73200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14875"
          },
          "priced_tokens": 73200,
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
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 59000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3200,
          "reasoning": 950,
          "total": 73200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14875"
          },
          "priced_tokens": 73200,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "high",
        "requests": {
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 59000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3200,
          "reasoning": 950,
          "total": 73200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14875"
          },
          "priced_tokens": 73200,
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
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 59000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3200,
          "reasoning": 950,
          "total": 73200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14875"
          },
          "priced_tokens": 73200,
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
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 59000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3200,
          "reasoning": 950,
          "total": 73200
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14875"
          },
          "priced_tokens": 73200,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 4,
    "p50": 14000,
    "p90": 26000,
    "p99": 26000,
    "max": 26000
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
2026-09-04         4    11,000      59,000            0   3,200  73,200  $0.1488
----------  --------  --------  ----------  -----------  ------  ------  -------
TOTAL              4    11,000      59,000            0   3,200  73,200  $0.1488

COST (list-price estimate)
Estimate  $0.1488
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  4 default-assumed  0 partial  0 unpriced  (73,200 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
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
    "copies_excluded": 5,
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
      "USD": "0.14875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 73200,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-04",
      "requests": {
        "owned": 4,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 11000,
        "cache_read": 59000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 3200,
        "reasoning": 950,
        "total": 73200
      },
      "cost": {
        "known_amounts": {
          "USD": "0.14875"
        },
        "priced_tokens": 73200,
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

SESSION        AGENT  PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
019f0000…0002  codex  project  2026-09-04  2026-09-04         1  26,800  $0.0410
019f0000…0001  codex  project  2026-09-04  2026-09-04         3  46,400  $0.1078
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                     4  73,200  $0.1488

COST (list-price estimate)
Estimate  $0.1488
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  4 default-assumed  0 partial  0 unpriced  (73,200 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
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
    "copies_excluded": 5,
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
      "USD": "0.14875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 73200,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-54qrcx86p7v7y23pp4bzf8c9wv",
      "session": "019f0000-0000-7000-8000-000500000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 23000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 800,
        "reasoning": 250,
        "total": 26800
      },
      "cost": {
        "known_amounts": {
          "USD": "0.04095"
        },
        "priced_tokens": 26800,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 23000,
        "inclusive_input_tokens": 26000
      },
      "first_date": "2026-09-04",
      "last_date": "2026-09-04",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0q6nd6zx5rsevepqef4zvtfzq4",
      "session": "019f0000-0000-7000-8000-000500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8000,
        "cache_read": 36000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 2400,
        "reasoning": 700,
        "total": 46400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.1078"
        },
        "priced_tokens": 46400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36000,
        "inclusive_input_tokens": 44000
      },
      "first_date": "2026-09-04",
      "last_date": "2026-09-04",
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

SESSION        AGENT  PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
019f0000…0002  codex  project  2026-09-04  2026-09-04         1  26,800  $0.0410
019f0000…0001  codex  project  2026-09-04  2026-09-04         3  46,400  $0.1078
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                     4  73,200  $0.1488

COST (list-price estimate)
Estimate  $0.1488
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  4 default-assumed  0 partial  0 unpriced  (73,200 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 5  Limit observations 0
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
    "copies_excluded": 5,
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
      "USD": "0.14875"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 73200,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-54qrcx86p7v7y23pp4bzf8c9wv",
      "session": "019f0000-0000-7000-8000-000500000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 23000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 800,
        "reasoning": 250,
        "total": 26800
      },
      "cost": {
        "known_amounts": {
          "USD": "0.04095"
        },
        "priced_tokens": 26800,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 23000,
        "inclusive_input_tokens": 26000
      },
      "first_date": "2026-09-04",
      "last_date": "2026-09-04",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0q6nd6zx5rsevepqef4zvtfzq4",
      "session": "019f0000-0000-7000-8000-000500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8000,
        "cache_read": 36000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 2400,
        "reasoning": 700,
        "total": 46400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.1078"
        },
        "priced_tokens": 46400,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36000,
        "inclusive_input_tokens": 44000
      },
      "first_date": "2026-09-04",
      "last_date": "2026-09-04",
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
