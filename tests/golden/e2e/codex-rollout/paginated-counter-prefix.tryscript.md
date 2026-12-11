---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/paginated-counter-prefix
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/paginated-counter-prefix

The fixture case
[`codex-rollout/paginated-counter-prefix`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/paginated-counter-prefix/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Requests  2
Owned     2
Ambiguous 0
Unknown   0
Uncached input 8,000
Cache read     6,000
Cache write    0
Output         800
Reasoning      250
Total tokens   14,800

COST (list-price estimate)
Estimate  $0.0263
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  2 default-assumed  0 partial  0 unpriced  (14,800 priced / 0 unpriced tokens)

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 42.9%

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 5,000  p90 9,000  p99 9,000  max 9,000

ACCOUNT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
unknown         2  14,000     800  14,800  $0.0263
-------  --------  ------  ------  ------  -------
TOTAL           2  14,000     800  14,800  $0.0263

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL     COST
-----  --------  ------  ------  ------  -------
codex         2  14,000     800  14,800  $0.0263
-----  --------  ------  ------  ------  -------
TOTAL         2  14,000     800  14,800  $0.0263

EFFORT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL     COST
------  --------  ------  ------  ------  -------
medium         2  14,000     800  14,800  $0.0263
------  --------  ------  ------  ------  -------
TOTAL          2  14,000     800  14,800  $0.0263

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------------  --------  ------  ------  ------  -------
gpt-5.2-codex         2  14,000     800  14,800  $0.0263
-------------  --------  ------  ------  ------  -------
TOTAL                 2  14,000     800  14,800  $0.0263

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
project         2  14,000     800  14,800  $0.0263
-------  --------  ------  ------  ------  -------
TOTAL           2  14,000     800  14,800  $0.0263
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
  "first_date": "2026-09-17",
  "last_date": "2026-09-17",
  "active_days": 1,
  "session_count": 2,
  "coverage": {
    "copies_excluded": 2,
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
      "USD": "0.02625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 14800,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 6000,
    "inclusive_input_tokens": 14000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 8000,
      "cache_read": 6000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 800,
      "reasoning": 250,
      "total": 14800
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
          "uncached_input": 8000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 800,
          "reasoning": 250,
          "total": 14800
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02625"
          },
          "priced_tokens": 14800,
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
          "uncached_input": 8000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 800,
          "reasoning": 250,
          "total": 14800
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02625"
          },
          "priced_tokens": 14800,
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
          "uncached_input": 8000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 800,
          "reasoning": 250,
          "total": 14800
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02625"
          },
          "priced_tokens": 14800,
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
          "uncached_input": 8000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 800,
          "reasoning": 250,
          "total": 14800
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02625"
          },
          "priced_tokens": 14800,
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
          "uncached_input": 8000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 800,
          "reasoning": 250,
          "total": 14800
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02625"
          },
          "priced_tokens": 14800,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 5000,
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

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT   TOTAL     COST
----------  --------  --------  ----------  -----------  ------  ------  -------
2026-09-17         2     8,000       6,000            0     800  14,800  $0.0263
----------  --------  --------  ----------  -----------  ------  ------  -------
TOTAL              2     8,000       6,000            0     800  14,800  $0.0263

COST (list-price estimate)
Estimate  $0.0263
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  2 default-assumed  0 partial  0 unpriced  (14,800 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.02625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 14800,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-17",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 8000,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 800,
        "reasoning": 250,
        "total": 14800
      },
      "cost": {
        "known_amounts": {
          "USD": "0.02625"
        },
        "priced_tokens": 14800,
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
019f0000…0001  codex  project  2026-09-17  2026-09-17         1   9,500  $0.0165
019f0000…0002  codex  project  2026-09-17  2026-09-17         1   5,300  $0.0098
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                     2  14,800  $0.0263

COST (list-price estimate)
Estimate  $0.0263
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  2 default-assumed  0 partial  0 unpriced  (14,800 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.02625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 14800,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-1v07wwy6vy0e39tjw13hkhb8gc",
      "session": "019f0000-0000-7000-8000-001500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5000,
        "cache_read": 4000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 500,
        "reasoning": 150,
        "total": 9500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01645"
        },
        "priced_tokens": 9500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 4000,
        "inclusive_input_tokens": 9000
      },
      "first_date": "2026-09-17",
      "last_date": "2026-09-17",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0b8hfcgxjex39g20k8c2m94prz",
      "session": "019f0000-0000-7000-8000-001500000002",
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
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 300,
        "reasoning": 100,
        "total": 5300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0098"
        },
        "priced_tokens": 5300,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5000
      },
      "first_date": "2026-09-17",
      "last_date": "2026-09-17",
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
019f0000…0001  codex  project  2026-09-17  2026-09-17         1   9,500  $0.0165
019f0000…0002  codex  project  2026-09-17  2026-09-17         1   5,300  $0.0098
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (2)                                                     2  14,800  $0.0263

COST (list-price estimate)
Estimate  $0.0263
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  2 default-assumed  0 partial  0 unpriced  (14,800 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 2  Limit observations 0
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
    "copies_excluded": 2,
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
      "USD": "0.02625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 14800,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-1v07wwy6vy0e39tjw13hkhb8gc",
      "session": "019f0000-0000-7000-8000-001500000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5000,
        "cache_read": 4000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 500,
        "reasoning": 150,
        "total": 9500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01645"
        },
        "priced_tokens": 9500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 4000,
        "inclusive_input_tokens": 9000
      },
      "first_date": "2026-09-17",
      "last_date": "2026-09-17",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-0b8hfcgxjex39g20k8c2m94prz",
      "session": "019f0000-0000-7000-8000-001500000002",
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
        "cache_read": 2000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 300,
        "reasoning": 100,
        "total": 5300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0098"
        },
        "priced_tokens": 5300,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 5000
      },
      "first_date": "2026-09-17",
      "last_date": "2026-09-17",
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
