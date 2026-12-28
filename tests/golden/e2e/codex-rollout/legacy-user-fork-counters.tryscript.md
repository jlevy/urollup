---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/legacy-user-fork-counters
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/legacy-user-fork-counters

The fixture case
[`codex-rollout/legacy-user-fork-counters`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/legacy-user-fork-counters/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-06  (1 active day, 2 sessions)
Requests       3
Uncached input 3,500
Cache read     32.5K
Cache write    0
Output         1,350
Reasoning      420
Total tokens   37.4K
Averages       12.5K tok/req  $0.03/day  $0.82/M tok

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.4K / 37.4K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 90.3%

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 12.0K  p90 13.0K  p99 13.0K  max 13.0K

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  36.0K   1,350  37.4K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         3  36.0K   1,350  37.4K  $0.03

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         3  36.0K   1,350  37.4K  $0.03
-------------  --------  -----  ------  -----  -----
TOTAL                 3  36.0K   1,350  37.4K  $0.03

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  36.0K   1,350  37.4K  $0.03
-------  --------  -----  ------  -----  -----
TOTAL           3  36.0K   1,350  37.4K  $0.03

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         3  36.0K   1,350  37.4K  $0.03
------  --------  -----  ------  -----  -----
TOTAL          3  36.0K   1,350  37.4K  $0.03

DIAGNOSTICS
codex-copied-history-inferred x7: Codex copied-history boundary was inferred from legacy rollout records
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
  "first_date": "2026-09-06",
  "last_date": "2026-09-06",
  "active_days": 1,
  "session_count": 2,
  "coverage": {
    "copies_excluded": 3,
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
      "USD": "0.0307125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37350,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 32500,
    "inclusive_input_tokens": 36000
  },
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 7,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    }
  ],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 3500,
      "cache_read": 32500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 1350,
      "reasoning": 420,
      "total": 37350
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
          "uncached_input": 3500,
          "cache_read": 32500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1350,
          "reasoning": 420,
          "total": 37350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0307125"
          },
          "priced_tokens": 37350,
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
          "uncached_input": 3500,
          "cache_read": 32500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1350,
          "reasoning": 420,
          "total": 37350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0307125"
          },
          "priced_tokens": 37350,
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
          "uncached_input": 3500,
          "cache_read": 32500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1350,
          "reasoning": 420,
          "total": 37350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0307125"
          },
          "priced_tokens": 37350,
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
          "uncached_input": 3500,
          "cache_read": 32500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1350,
          "reasoning": 420,
          "total": 37350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0307125"
          },
          "priced_tokens": 37350,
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
          "uncached_input": 3500,
          "cache_read": 32500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1350,
          "reasoning": 420,
          "total": 37350
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0307125"
          },
          "priced_tokens": 37350,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 12000,
    "p90": 13000,
    "p99": 13000,
    "max": 13000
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
2026-09-06         3     3,500       32.5K            0   1,350  37.4K  $0.03
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3     3,500       32.5K            0   1,350  37.4K  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.4K / 37.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x7: Codex copied-history boundary was inferred from legacy rollout records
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
    "copies_excluded": 3,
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
      "USD": "0.0307125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-06",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3500,
        "cache_read": 32500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1350,
        "reasoning": 420,
        "total": 37350
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0307125"
        },
        "priced_tokens": 37350,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 7,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-06  2026-09-06         2   23.8K  87.0%  $0.02
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-06  2026-09-06         1   13.6K  96.2%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (2)                                                                    3   37.4K  90.3%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.4K / 37.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x7: Codex copied-history boundary was inferred from legacy rollout records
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
    "copies_excluded": 3,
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
      "USD": "0.0307125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0j42fgmszghqpbfsx55gmnb7de",
      "session": "019f0000-0000-7000-8000-000800000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/06/rollout-2026-09-06T07-00-00-019f0000-0000-7000-8000-000800000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/06/rollout-2026-09-06T07-00-00-019f0000-0000-7000-8000-000800000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 20000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 750,
        "reasoning": 220,
        "total": 23750
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01925"
        },
        "priced_tokens": 23750,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 20000,
        "inclusive_input_tokens": 23000
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-21nfv67arysdaq0z6vk47cgskm",
      "session": "019f0000-0000-7000-8000-000800000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/06/rollout-2026-09-06T07-20-00-019f0000-0000-7000-8000-000800000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/06/rollout-2026-09-06T07-20-00-019f0000-0000-7000-8000-000800000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 500,
        "cache_read": 12500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 13600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0114625"
        },
        "priced_tokens": 13600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 12500,
        "inclusive_input_tokens": 13000
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 7,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-06  2026-09-06         2   23.8K  87.0%  $0.02
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-06  2026-09-06         1   13.6K  96.2%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (2)                                                                    3   37.4K  90.3%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.4K / 37.4K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 3  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-copied-history-inferred x7: Codex copied-history boundary was inferred from legacy rollout records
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
    "copies_excluded": 3,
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
      "USD": "0.0307125"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37350,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-0j42fgmszghqpbfsx55gmnb7de",
      "session": "019f0000-0000-7000-8000-000800000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/06/rollout-2026-09-06T07-00-00-019f0000-0000-7000-8000-000800000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/06/rollout-2026-09-06T07-00-00-019f0000-0000-7000-8000-000800000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 20000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 750,
        "reasoning": 220,
        "total": 23750
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01925"
        },
        "priced_tokens": 23750,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 20000,
        "inclusive_input_tokens": 23000
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-21nfv67arysdaq0z6vk47cgskm",
      "session": "019f0000-0000-7000-8000-000800000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/06/rollout-2026-09-06T07-20-00-019f0000-0000-7000-8000-000800000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/06/rollout-2026-09-06T07-20-00-019f0000-0000-7000-8000-000800000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 500,
        "cache_read": 12500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 13600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0114625"
        },
        "priced_tokens": 13600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 12500,
        "inclusive_input_tokens": 13000
      },
      "first_date": "2026-09-06",
      "last_date": "2026-09-06",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-copied-history-inferred",
      "count": 7,
      "detail": "Codex copied-history boundary was inferred from legacy rollout records"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
