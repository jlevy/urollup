---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/cache-write-input
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/cache-write-input

The fixture case
[`codex-rollout/cache-write-input`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/cache-write-input/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-20  (1 active day, 2 sessions)
Requests       5
Uncached input 1,000
Cache read     2,600
Cache write    1,000
Output         180
Reasoning      15
Total tokens   4,780
Averages       956 tok/req  $0.0078+/day  $2.05/M tok

COST (list-price estimate)
Estimate  $0.0078+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  4 partial  0 unpriced  (3,780 / 4,780 tokens, 79.1%)
Unpriced  missing-category-rate x4

CACHE
Requests  4 cache-read  4 cache-write  (5 known / 0 unknown cache)  Read share 56.5%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 1,000  p90 1,200  p99 1,200  max 1,200

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----  --------  -----  ------  -----  -------
codex         5  4,600     180  4,780  $0.0078+
-----  --------  -----  ------  -----  -------
TOTAL         5  4,600     180  4,780  $0.0078+

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------------  --------  -----  ------  -----  -------
gpt-5.2-codex         5  4,600     180  4,780  $0.0078+
-------------  --------  -----  ------  -----  -------
TOTAL                 5  4,600     180  4,780  $0.0078+

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         5  4,600     180  4,780  $0.0078+
-------  --------  -----  ------  -----  -------
TOTAL           5  4,600     180  4,780  $0.0078+

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
high           3  2,700     110  2,810  $0.0061+
medium         2  1,900      70  1,970  $0.0017+
------  --------  -----  ------  -----  -------
TOTAL          5  4,600     180  4,780  $0.0078+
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
  "first_date": "2026-09-20",
  "last_date": "2026-09-20",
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
      "USD": "0.0077525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 4,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 3780,
    "unpriced_tokens": 1000,
    "unpriced_reasons": {
      "missing-category-rate": 4
    }
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 4,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 2600,
    "inclusive_input_tokens": 4600
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 1000,
      "cache_read": 2600,
      "cache_write": 1000,
      "cache_write_unspecified": 1000,
      "output": 180,
      "reasoning": 15,
      "total": 4780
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1000,
          "cache_read": 2600,
          "cache_write": 1000,
          "cache_write_unspecified": 1000,
          "output": 180,
          "reasoning": 15,
          "total": 4780
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0077525"
          },
          "priced_tokens": 3780,
          "unpriced_tokens": 1000,
          "complete": false
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "codex",
        "requests": {
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1000,
          "cache_read": 2600,
          "cache_write": 1000,
          "cache_write_unspecified": 1000,
          "output": 180,
          "reasoning": 15,
          "total": 4780
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0077525"
          },
          "priced_tokens": 3780,
          "unpriced_tokens": 1000,
          "complete": false
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "high",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 700,
          "cache_read": 1500,
          "cache_write": 500,
          "cache_write_unspecified": 500,
          "output": 110,
          "reasoning": 10,
          "total": 2810
        },
        "cost": {
          "known_amounts": {
            "USD": "0.006055"
          },
          "priced_tokens": 2310,
          "unpriced_tokens": 500,
          "complete": false
        }
      },
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 300,
          "cache_read": 1100,
          "cache_write": 500,
          "cache_write_unspecified": 500,
          "output": 70,
          "reasoning": 5,
          "total": 1970
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0016975"
          },
          "priced_tokens": 1470,
          "unpriced_tokens": 500,
          "complete": false
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1000,
          "cache_read": 2600,
          "cache_write": 1000,
          "cache_write_unspecified": 1000,
          "output": 180,
          "reasoning": 15,
          "total": 4780
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0077525"
          },
          "priced_tokens": 3780,
          "unpriced_tokens": 1000,
          "complete": false
        }
      }
    ],
    "project": [
      {
        "group": "project",
        "value": "project",
        "requests": {
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1000,
          "cache_read": 2600,
          "cache_write": 1000,
          "cache_write_unspecified": 1000,
          "output": 180,
          "reasoning": 15,
          "total": 4780
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0077525"
          },
          "priced_tokens": 3780,
          "unpriced_tokens": 1000,
          "complete": false
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 1000,
    "p90": 1200,
    "p99": 1200,
    "max": 1200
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
2026-09-20         5     1,000       2,600        1,000     180  4,780  $0.0078+
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              5     1,000       2,600        1,000     180  4,780  $0.0078+

COST (list-price estimate)
Estimate  $0.0078+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  4 partial  0 unpriced  (3,780 / 4,780 tokens, 79.1%)
Unpriced  missing-category-rate x4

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
      "USD": "0.0077525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 4,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 3780,
    "unpriced_tokens": 1000,
    "unpriced_reasons": {
      "missing-category-rate": 4
    }
  },
  "rows": [
    {
      "date": "2026-09-20",
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1000,
        "cache_read": 2600,
        "cache_write": 1000,
        "cache_write_unspecified": 1000,
        "output": 180,
        "reasoning": 15,
        "total": 4780
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0077525"
        },
        "priced_tokens": 3780,
        "unpriced_tokens": 1000,
        "complete": false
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------   ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-20  2026-09-20         3   2,810  55.6%  $0.0061+
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-20  2026-09-20         2   1,970  57.9%  $0.0017+
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------   ------
TOTAL (2)                                                                    5   4,780  56.5%  $0.0078+

COST (list-price estimate)
Estimate  $0.0078+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  4 partial  0 unpriced  (3,780 / 4,780 tokens, 79.1%)
Unpriced  missing-category-rate x4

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
      "USD": "0.0077525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 4,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 3780,
    "unpriced_tokens": 1000,
    "unpriced_reasons": {
      "missing-category-rate": 4
    }
  },
  "rows": [
    {
      "thread": "thr-v1-0thtmsbves4yk6dtek6gsybcak",
      "session": "019f0000-0000-7000-8000-002000000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/20/rollout-2026-09-20T08-00-00-019f0000-0000-7000-8000-002000000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/20/rollout-2026-09-20T08-00-00-019f0000-0000-7000-8000-002000000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 700,
        "cache_read": 1500,
        "cache_write": 500,
        "cache_write_unspecified": 500,
        "output": 110,
        "reasoning": 10,
        "total": 2810
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006055"
        },
        "priced_tokens": 2310,
        "unpriced_tokens": 500,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1500,
        "inclusive_input_tokens": 2700
      },
      "first_date": "2026-09-20",
      "last_date": "2026-09-20",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-2mfxscg26pf6mw2qwfhc94z59w",
      "session": "019f0000-0000-7000-8000-002000000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/20/rollout-2026-09-20T08-30-00-019f0000-0000-7000-8000-002000000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/20/rollout-2026-09-20T08-30-00-019f0000-0000-7000-8000-002000000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 300,
        "cache_read": 1100,
        "cache_write": 500,
        "cache_write_unspecified": 500,
        "output": 70,
        "reasoning": 5,
        "total": 1970
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0016975"
        },
        "priced_tokens": 1470,
        "unpriced_tokens": 500,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1100,
        "inclusive_input_tokens": 1900
      },
      "first_date": "2026-09-20",
      "last_date": "2026-09-20",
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------   ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-20  2026-09-20         3   2,810  55.6%  $0.0061+
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-20  2026-09-20         2   1,970  57.9%  $0.0017+
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------   ------
TOTAL (2)                                                                    5   4,780  56.5%  $0.0078+

COST (list-price estimate)
Estimate  $0.0078+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  4 partial  0 unpriced  (3,780 / 4,780 tokens, 79.1%)
Unpriced  missing-category-rate x4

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
      "USD": "0.0077525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 4,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 3780,
    "unpriced_tokens": 1000,
    "unpriced_reasons": {
      "missing-category-rate": 4
    }
  },
  "rows": [
    {
      "thread": "thr-v1-0thtmsbves4yk6dtek6gsybcak",
      "session": "019f0000-0000-7000-8000-002000000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/20/rollout-2026-09-20T08-00-00-019f0000-0000-7000-8000-002000000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/20/rollout-2026-09-20T08-00-00-019f0000-0000-7000-8000-002000000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 700,
        "cache_read": 1500,
        "cache_write": 500,
        "cache_write_unspecified": 500,
        "output": 110,
        "reasoning": 10,
        "total": 2810
      },
      "cost": {
        "known_amounts": {
          "USD": "0.006055"
        },
        "priced_tokens": 2310,
        "unpriced_tokens": 500,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1500,
        "inclusive_input_tokens": 2700
      },
      "first_date": "2026-09-20",
      "last_date": "2026-09-20",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-2mfxscg26pf6mw2qwfhc94z59w",
      "session": "019f0000-0000-7000-8000-002000000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/20/rollout-2026-09-20T08-30-00-019f0000-0000-7000-8000-002000000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/20/rollout-2026-09-20T08-30-00-019f0000-0000-7000-8000-002000000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 300,
        "cache_read": 1100,
        "cache_write": 500,
        "cache_write_unspecified": 500,
        "output": 70,
        "reasoning": 5,
        "total": 1970
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0016975"
        },
        "priced_tokens": 1470,
        "unpriced_tokens": 500,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1100,
        "inclusive_input_tokens": 1900
      },
      "first_date": "2026-09-20",
      "last_date": "2026-09-20",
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
