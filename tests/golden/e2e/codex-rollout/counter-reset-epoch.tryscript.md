---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/counter-reset-epoch
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/counter-reset-epoch

The fixture case
[`codex-rollout/counter-reset-epoch`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/counter-reset-epoch/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-03  (1 active day, 1 session)
Requests       4
Uncached input 6,000
Cache read     5,500
Cache write    0
Output         1,200
Reasoning      250
Total tokens   12.7K
Averages       3,175 tok/req  $0.03/day  $2.23/M tok

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  0 unpriced  (12.7K / 12.7K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (4 known / 0 unknown cache)  Read share 47.8%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 4  p50 2,500  p90 4,000  p99 4,000  max 4,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         4  11.5K   1,200  12.7K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         4  11.5K   1,200  12.7K  $0.03

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         4  11.5K   1,200  12.7K  $0.03
-------------  --------  -----  ------  -----  -----
TOTAL                 4  11.5K   1,200  12.7K  $0.03

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         4  11.5K   1,200  12.7K  $0.03
-------  --------  -----  ------  -----  -----
TOTAL           4  11.5K   1,200  12.7K  $0.03

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         4  11.5K   1,200  12.7K  $0.03
------  --------  -----  ------  -----  -----
TOTAL          4  11.5K   1,200  12.7K  $0.03

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
  "first_date": "2026-09-03",
  "last_date": "2026-09-03",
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
      "USD": "0.0282625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 12700,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 4,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 5500,
    "inclusive_input_tokens": 11500
  },
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    }
  ],
  "totals": {
    "requests": {
      "owned": 4,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 6000,
      "cache_read": 5500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 1200,
      "reasoning": 250,
      "total": 12700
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
          "uncached_input": 6000,
          "cache_read": 5500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1200,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0282625"
          },
          "priced_tokens": 12700,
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
          "uncached_input": 6000,
          "cache_read": 5500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1200,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0282625"
          },
          "priced_tokens": 12700,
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
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 5500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1200,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0282625"
          },
          "priced_tokens": 12700,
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
          "uncached_input": 6000,
          "cache_read": 5500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1200,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0282625"
          },
          "priced_tokens": 12700,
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
          "uncached_input": 6000,
          "cache_read": 5500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1200,
          "reasoning": 250,
          "total": 12700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0282625"
          },
          "priced_tokens": 12700,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 4,
    "p50": 2500,
    "p90": 4000,
    "p99": 4000,
    "max": 4000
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
2026-09-03         4     6,000       5,500            0   1,200  12.7K  $0.03
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              4     6,000       5,500            0   1,200  12.7K  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  0 unpriced  (12.7K / 12.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.0282625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 12700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-03",
      "requests": {
        "owned": 4,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6000,
        "cache_read": 5500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1200,
        "reasoning": 250,
        "total": 12700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0282625"
        },
        "priced_tokens": 12700,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-03  2026-09-03         4   12.7K  47.8%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    4   12.7K  47.8%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  0 unpriced  (12.7K / 12.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.0282625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 12700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4txa2tqmept8jhkgy1sg155cwj",
      "session": "019f0000-0000-7000-8000-000300000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/03/rollout-2026-09-03T08-00-00-019f0000-0000-7000-8000-000300000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/03/rollout-2026-09-03T08-00-00-019f0000-0000-7000-8000-000300000001.jsonl"
      ],
      "requests": {
        "owned": 4,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6000,
        "cache_read": 5500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1200,
        "reasoning": 250,
        "total": 12700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0282625"
        },
        "priced_tokens": 12700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 4,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5500,
        "inclusive_input_tokens": 11500
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-03  2026-09-03         4   12.7K  47.8%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    4   12.7K  47.8%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  4 priced (4 default-assumed)  0 partial  0 unpriced  (12.7K / 12.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-counter-epoch-reset x1: Codex cumulative usage decreased and opened a new counter epoch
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
      "USD": "0.0282625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 4,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 12700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4txa2tqmept8jhkgy1sg155cwj",
      "session": "019f0000-0000-7000-8000-000300000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/03/rollout-2026-09-03T08-00-00-019f0000-0000-7000-8000-000300000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/03/rollout-2026-09-03T08-00-00-019f0000-0000-7000-8000-000300000001.jsonl"
      ],
      "requests": {
        "owned": 4,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6000,
        "cache_read": 5500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1200,
        "reasoning": 250,
        "total": 12700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0282625"
        },
        "priced_tokens": 12700,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 4,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5500,
        "inclusive_input_tokens": 11500
      },
      "first_date": "2026-09-03",
      "last_date": "2026-09-03",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-counter-epoch-reset",
      "count": 1,
      "detail": "Codex cumulative usage decreased and opened a new counter epoch"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
