---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/auto-review-model
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/auto-review-model

The fixture case
[`codex-rollout/auto-review-model`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/auto-review-model/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-11  (1 active day, 2 sessions)
Requests       2
Uncached input 4,200
Cache read     6,000
Cache write    0
Output         560
Reasoning      220
Total tokens   10.8K
Averages       5,380 tok/req  $0.02/day  $2.19/M tok

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.8K / 10.8K tokens, 100.0%)

CACHE
Requests  1 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 58.8%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 2,200  p90 8,000  p99 8,000  max 8,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         2  10.2K     560  10.8K  $0.02
-----  --------  -----  ------  -----  -----
TOTAL         2  10.2K     560  10.8K  $0.02

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
gpt-5.2-codex             1  8,000     500  8,500    $0.02
codex-auto-review         1  2,200      60  2,260  $0.0005
-----------------  --------  -----  ------  -----  -------
TOTAL                     2  10.2K     560  10.8K    $0.02

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         2  10.2K     560  10.8K  $0.02
-------  --------  -----  ------  -----  -----
TOTAL           2  10.2K     560  10.8K  $0.02

EFFORT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----  --------  -----  ------  -----  -------
high          1  8,000     500  8,500    $0.02
low           1  2,200      60  2,260  $0.0005
-----  --------  -----  ------  -----  -------
TOTAL         2  10.2K     560  10.8K    $0.02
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
  "first_date": "2026-09-11",
  "last_date": "2026-09-11",
  "active_days": 1,
  "session_count": 2,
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
      "USD": "0.023612"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10760,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 1,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 6000,
    "inclusive_input_tokens": 10200
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 4200,
      "cache_read": 6000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 560,
      "reasoning": 220,
      "total": 10760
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
          "uncached_input": 4200,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 560,
          "reasoning": 220,
          "total": 10760
        },
        "cost": {
          "known_amounts": {
            "USD": "0.023612"
          },
          "priced_tokens": 10760,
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
          "uncached_input": 4200,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 560,
          "reasoning": 220,
          "total": 10760
        },
        "cost": {
          "known_amounts": {
            "USD": "0.023612"
          },
          "priced_tokens": 10760,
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
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 2000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 200,
          "total": 8500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0231"
          },
          "priced_tokens": 8500,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "low",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 2200,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 60,
          "reasoning": 20,
          "total": 2260
        },
        "cost": {
          "known_amounts": {
            "USD": "0.000512"
          },
          "priced_tokens": 2260,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "codex-auto-review",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 2200,
          "cache_read": 0,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 60,
          "reasoning": 20,
          "total": 2260
        },
        "cost": {
          "known_amounts": {
            "USD": "0.000512"
          },
          "priced_tokens": 2260,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 2000,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 500,
          "reasoning": 200,
          "total": 8500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0231"
          },
          "priced_tokens": 8500,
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
          "uncached_input": 4200,
          "cache_read": 6000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 560,
          "reasoning": 220,
          "total": 10760
        },
        "cost": {
          "known_amounts": {
            "USD": "0.023612"
          },
          "priced_tokens": 10760,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 2200,
    "p90": 8000,
    "p99": 8000,
    "max": 8000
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
2026-09-11         2     4,200       6,000            0     560  10.8K  $0.02
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              2     4,200       6,000            0     560  10.8K  $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.8K / 10.8K tokens, 100.0%)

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
      "USD": "0.023612"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10760,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-11",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4200,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 560,
        "reasoning": 220,
        "total": 10760
      },
      "cost": {
        "known_amounts": {
          "USD": "0.023612"
        },
        "priced_tokens": 10760,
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

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0001  codex  project  gpt-5.2-codex      2026-09-11  2026-09-11         1   8,500  75.0%    $0.02
019f0000…0002  codex  project  codex-auto-review  2026-09-11  2026-09-11         1   2,260   0.0%  $0.0005
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                        2   10.8K  58.8%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.8K / 10.8K tokens, 100.0%)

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
      "USD": "0.023612"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10760,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7b011gqs6atykhhpg55am3tbrt",
      "session": "019f0000-0000-7000-8000-001300000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T13-00-00-019f0000-0000-7000-8000-001300000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T13-00-00-019f0000-0000-7000-8000-001300000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2000,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 500,
        "reasoning": 200,
        "total": 8500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0231"
        },
        "priced_tokens": 8500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6000,
        "inclusive_input_tokens": 8000
      },
      "first_date": "2026-09-11",
      "last_date": "2026-09-11",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4rp0v4rxbna4q2qfkhe7yqxj8r",
      "session": "019f0000-0000-7000-8000-001300000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T13-00-25-019f0000-0000-7000-8000-001300000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T13-00-25-019f0000-0000-7000-8000-001300000002.jsonl"
      ],
      "parent_thread": "thr-v1-7b011gqs6atykhhpg55am3tbrt",
      "parent_session": "019f0000-0000-7000-8000-001300000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2200,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 60,
        "reasoning": 20,
        "total": 2260
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000512"
        },
        "priced_tokens": 2260,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2200
      },
      "first_date": "2026-09-11",
      "last_date": "2026-09-11",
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

SESSION        AGENT  PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
019f0000…0001  codex  project  gpt-5.2-codex      2026-09-11  2026-09-11         1   8,500  75.0%    $0.02
019f0000…0002  codex  project  codex-auto-review  2026-09-11  2026-09-11         1   2,260   0.0%  $0.0005
-------------  -----  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                        2   10.8K  58.8%    $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (10.8K / 10.8K tokens, 100.0%)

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
      "USD": "0.023612"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 10760,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-7b011gqs6atykhhpg55am3tbrt",
      "session": "019f0000-0000-7000-8000-001300000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T13-00-00-019f0000-0000-7000-8000-001300000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T13-00-00-019f0000-0000-7000-8000-001300000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2000,
        "cache_read": 6000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 500,
        "reasoning": 200,
        "total": 8500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0231"
        },
        "priced_tokens": 8500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 6000,
        "inclusive_input_tokens": 8000
      },
      "first_date": "2026-09-11",
      "last_date": "2026-09-11",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4rp0v4rxbna4q2qfkhe7yqxj8r",
      "session": "019f0000-0000-7000-8000-001300000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "codex-auto-review",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T13-00-25-019f0000-0000-7000-8000-001300000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T13-00-25-019f0000-0000-7000-8000-001300000002.jsonl"
      ],
      "parent_thread": "thr-v1-7b011gqs6atykhhpg55am3tbrt",
      "parent_session": "019f0000-0000-7000-8000-001300000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2200,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 60,
        "reasoning": 20,
        "total": 2260
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000512"
        },
        "priced_tokens": 2260,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 2200
      },
      "first_date": "2026-09-11",
      "last_date": "2026-09-11",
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
