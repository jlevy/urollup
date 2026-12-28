---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/ambiguous-owner
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/ambiguous-owner

The fixture case
[`codex-rollout/ambiguous-owner`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/ambiguous-owner/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 2 sessions)
Requests       3 (2 owned, 1 ambiguous, 0 unknown)
Uncached input 6,000
Cache read     19.0K
Cache write    0
Output         1,300
Reasoning      300
Total tokens   26.3K
Averages       8,767 tok/req  $0.03/day  $1.22/M tok

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (26.3K / 26.3K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 76.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 8,000  p90 12.0K  p99 12.0K  max 12.0K

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  25.0K   1,300  26.3K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         3  25.0K   1,300  26.3K  $0.03

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         3  25.0K   1,300  26.3K  $0.03
-------------  --------  -----  ------  -----  -----
TOTAL                 3  25.0K   1,300  26.3K  $0.03

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  25.0K   1,300  26.3K  $0.03
-------  --------  -----  ------  -----  -----
TOTAL           3  25.0K   1,300  26.3K  $0.03

EFFORT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
high          3  25.0K   1,300  26.3K  $0.03
-----  --------  -----  ------  -----  -----
TOTAL         3  25.0K   1,300  26.3K  $0.03

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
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
  "first_date": "2026-09-05",
  "last_date": "2026-09-05",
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
      "USD": "0.032025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 26300,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 19000,
    "inclusive_input_tokens": 25000
  },
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0"
    }
  ],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 1,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 6000,
      "cache_read": 19000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 1300,
      "reasoning": 300,
      "total": 26300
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
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 19000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1300,
          "reasoning": 300,
          "total": 26300
        },
        "cost": {
          "known_amounts": {
            "USD": "0.032025"
          },
          "priced_tokens": 26300,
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
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 19000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1300,
          "reasoning": 300,
          "total": 26300
        },
        "cost": {
          "known_amounts": {
            "USD": "0.032025"
          },
          "priced_tokens": 26300,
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
          "owned": 2,
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 19000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1300,
          "reasoning": 300,
          "total": 26300
        },
        "cost": {
          "known_amounts": {
            "USD": "0.032025"
          },
          "priced_tokens": 26300,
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
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 19000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1300,
          "reasoning": 300,
          "total": 26300
        },
        "cost": {
          "known_amounts": {
            "USD": "0.032025"
          },
          "priced_tokens": 26300,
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
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 6000,
          "cache_read": 19000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 1300,
          "reasoning": 300,
          "total": 26300
        },
        "cost": {
          "known_amounts": {
            "USD": "0.032025"
          },
          "priced_tokens": 26300,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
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
2026-09-05         3     6,000       19.0K            0   1,300  26.3K  $0.03
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3     6,000       19.0K            0   1,300  26.3K  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (26.3K / 26.3K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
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
      "USD": "0.032025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 26300,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-05",
      "requests": {
        "owned": 2,
        "ambiguous": 1,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 6000,
        "cache_read": 19000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1300,
        "reasoning": 300,
        "total": 26300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.032025"
        },
        "priced_tokens": 26300,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
unowned        codex  -        gpt-5.2-codex  2026-09-05  2026-09-05         1   12.6K  75.0%    $0.02
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         1   8,400  75.0%    $0.01
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         1   5,300  80.0%  $0.0067
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                    3   26.3K  76.0%    $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (26.3K / 26.3K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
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
      "USD": "0.032025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 26300,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": null,
      "session": null,
      "agent": "codex",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 0,
        "ambiguous": 1,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 9000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 12600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.015225"
        },
        "priced_tokens": 12600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 9000,
        "inclusive_input_tokens": 12000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-262jyyetjxsmg2wc05d3txhh68",
      "session": "019f0000-0000-7000-8000-001700000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl"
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
        "output": 400,
        "reasoning": 100,
        "total": 8400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01015"
        },
        "priced_tokens": 8400,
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
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4bs081r5c7z8t920qtmrps06f0",
      "session": "019f0000-0000-7000-8000-001700000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 4000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 300,
        "reasoning": 0,
        "total": 5300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00665"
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
        "cache_read_tokens": 4000,
        "inclusive_input_tokens": 5000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0"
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
unowned        codex  -        gpt-5.2-codex  2026-09-05  2026-09-05         1   12.6K  75.0%    $0.02
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         1   8,400  75.0%    $0.01
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         1   5,300  80.0%  $0.0067
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                    3   26.3K  76.0%    $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (26.3K / 26.3K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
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
      "USD": "0.032025"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 26300,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": null,
      "session": null,
      "agent": "codex",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 0,
        "ambiguous": 1,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3000,
        "cache_read": 9000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 600,
        "reasoning": 200,
        "total": 12600
      },
      "cost": {
        "known_amounts": {
          "USD": "0.015225"
        },
        "priced_tokens": 12600,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 9000,
        "inclusive_input_tokens": 12000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-262jyyetjxsmg2wc05d3txhh68",
      "session": "019f0000-0000-7000-8000-001700000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl"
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
        "output": 400,
        "reasoning": 100,
        "total": 8400
      },
      "cost": {
        "known_amounts": {
          "USD": "0.01015"
        },
        "priced_tokens": 8400,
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
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4bs081r5c7z8t920qtmrps06f0",
      "session": "019f0000-0000-7000-8000-001700000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 4000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 300,
        "reasoning": 0,
        "total": 5300
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00665"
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
        "cache_read_tokens": 4000,
        "inclusive_input_tokens": 5000
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
