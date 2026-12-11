---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/archived-rename
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/archived-rename

The fixture case
[`codex-rollout/archived-rename`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/archived-rename/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Requests  5
Owned     5
Ambiguous 0
Unknown   0
Uncached input 8,000
Cache read     10,000
Cache write    0
Output         870
Reasoning      240
Total tokens   18,870

COST (list-price estimate)
Estimate  $0.0279
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  5 default-assumed  0 partial  0 unpriced  (18,870 priced / 0 unpriced tokens)

CACHE
Requests  4 cache-read  0 cache-write  (5 known / 0 unknown cache)  Read share 55.6%

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 5  p50 3,000  p90 6,000  p99 6,000  max 6,000

ACCOUNT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
unknown         5  18,000     870  18,870  $0.0279
-------  --------  ------  ------  ------  -------
TOTAL           5  18,000     870  18,870  $0.0279

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL     COST
-----  --------  ------  ------  ------  -------
codex         5  18,000     870  18,870  $0.0279
-----  --------  ------  ------  ------  -------
TOTAL         5  18,000     870  18,870  $0.0279

EFFORT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL     COST
------  --------  ------  ------  ------  -------
medium         5  18,000     870  18,870  $0.0279
------  --------  ------  ------  ------  -------
TOTAL          5  18,000     870  18,870  $0.0279

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------------  --------  ------  ------  ------  -------
gpt-5.2-codex         5  18,000     870  18,870  $0.0279
-------------  --------  ------  ------  ------  -------
TOTAL                 5  18,000     870  18,870  $0.0279

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL     COST
-------  --------  ------  ------  ------  -------
project         5  18,000     870  18,870  $0.0279
-------  --------  ------  ------  ------  -------
TOTAL           5  18,000     870  18,870  $0.0279

DIAGNOSTICS
codex-rollout-duplicate-location x2: the same Codex thread and rollout were found at multiple locations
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
  "first_date": "2026-09-09",
  "last_date": "2026-09-10",
  "active_days": 2,
  "session_count": 3,
  "coverage": {
    "copies_excluded": 1,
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
      "USD": "0.02793"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18870,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 5,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 10000,
    "inclusive_input_tokens": 18000
  },
  "diagnostics": [
    {
      "code": "codex-rollout-duplicate-location",
      "count": 2,
      "detail": "the same Codex thread and rollout were found at multiple locations"
    }
  ],
  "totals": {
    "requests": {
      "owned": 5,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 8000,
      "cache_read": 10000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 870,
      "reasoning": 240,
      "total": 18870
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
          "uncached_input": 8000,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 870,
          "reasoning": 240,
          "total": 18870
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02793"
          },
          "priced_tokens": 18870,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8000,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 870,
          "reasoning": 240,
          "total": 18870
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02793"
          },
          "priced_tokens": 18870,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8000,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 870,
          "reasoning": 240,
          "total": 18870
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02793"
          },
          "priced_tokens": 18870,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8000,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 870,
          "reasoning": 240,
          "total": 18870
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02793"
          },
          "priced_tokens": 18870,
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
          "owned": 5,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8000,
          "cache_read": 10000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 870,
          "reasoning": 240,
          "total": 18870
        },
        "cost": {
          "known_amounts": {
            "USD": "0.02793"
          },
          "priced_tokens": 18870,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 5,
    "p50": 3000,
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

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT   TOTAL     COST
----------  --------  --------  ----------  -----------  ------  ------  -------
2026-09-09         2     4,200       3,800            0     460   8,460  $0.0145
2026-09-10         3     3,800       6,200            0     410  10,410  $0.0135
----------  --------  --------  ----------  -----------  ------  ------  -------
TOTAL              5     8,000      10,000            0     870  18,870  $0.0279

COST (list-price estimate)
Estimate  $0.0279
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  5 default-assumed  0 partial  0 unpriced  (18,870 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-rollout-duplicate-location x2: the same Codex thread and rollout were found at multiple locations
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
    "copies_excluded": 1,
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
      "USD": "0.02793"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18870,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-09",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4200,
        "cache_read": 3800,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 460,
        "reasoning": 140,
        "total": 8460
      },
      "cost": {
        "known_amounts": {
          "USD": "0.014455"
        },
        "priced_tokens": 8460,
        "unpriced_tokens": 0,
        "complete": true
      }
    },
    {
      "date": "2026-09-10",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 3800,
        "cache_read": 6200,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 410,
        "reasoning": 100,
        "total": 10410
      },
      "cost": {
        "known_amounts": {
          "USD": "0.013475"
        },
        "priced_tokens": 10410,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "codex-rollout-duplicate-location",
      "count": 2,
      "detail": "the same Codex thread and rollout were found at multiple locations"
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

SESSION        AGENT  PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
019f0000…0002  codex  project  2026-09-10  2026-09-10         1   2,640  $0.0044
019f0000…0001  codex  project  2026-09-09  2026-09-10         3  14,640  $0.0196
019f0000…0003  codex  project  2026-09-10  2026-09-10         1   1,590  $0.0039
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (3)                                                     5  18,870  $0.0279

COST (list-price estimate)
Estimate  $0.0279
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  5 default-assumed  0 partial  0 unpriced  (18,870 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-rollout-duplicate-location x2: the same Codex thread and rollout were found at multiple locations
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
    "copies_excluded": 1,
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
      "USD": "0.02793"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18870,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-45s60qczzwygzpwds58pf5v07d",
      "session": "019f0000-0000-7000-8000-001100000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1300,
        "cache_read": 1200,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 140,
        "reasoning": 60,
        "total": 2640
      },
      "cost": {
        "known_amounts": {
          "USD": "0.004445"
        },
        "priced_tokens": 2640,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1200,
        "inclusive_input_tokens": 2500
      },
      "first_date": "2026-09-10",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6r95ar31vc6jwkadfjqfztzsxx",
      "session": "019f0000-0000-7000-8000-001100000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5200,
        "cache_read": 8800,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 640,
        "reasoning": 180,
        "total": 14640
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0196"
        },
        "priced_tokens": 14640,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8800,
        "inclusive_input_tokens": 14000
      },
      "first_date": "2026-09-09",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4fca36wgr9htq457v896dj2vs7",
      "session": "019f0000-0000-7000-8000-001100000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1500,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 90,
        "reasoning": 0,
        "total": 1590
      },
      "cost": {
        "known_amounts": {
          "USD": "0.003885"
        },
        "priced_tokens": 1590,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 1500
      },
      "first_date": "2026-09-10",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-rollout-duplicate-location",
      "count": 2,
      "detail": "the same Codex thread and rollout were found at multiple locations"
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

SESSION        AGENT  PROJECT  FIRST       LAST        REQUESTS  TOKENS     COST  STATUS
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
019f0000…0002  codex  project  2026-09-10  2026-09-10         1   2,640  $0.0044
019f0000…0001  codex  project  2026-09-09  2026-09-10         3  14,640  $0.0196
019f0000…0003  codex  project  2026-09-10  2026-09-10         1   1,590  $0.0039
-------------  -----  -------  ----------  ----------  --------  ------  -------  ------
TOTAL (3)                                                     5  18,870  $0.0279

COST (list-price estimate)
Estimate  $0.0279
Table     urollup-2026.12 (reviewed 2026-12-07)
Coverage  0 priced  5 default-assumed  0 partial  0 unpriced  (18,870 priced / 0 unpriced tokens)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
codex-rollout-duplicate-location x2: the same Codex thread and rollout were found at multiple locations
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
    "copies_excluded": 1,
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
      "USD": "0.02793"
    },
    "priced_requests": 0,
    "default_assumed_requests": 5,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 18870,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-45s60qczzwygzpwds58pf5v07d",
      "session": "019f0000-0000-7000-8000-001100000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1300,
        "cache_read": 1200,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 140,
        "reasoning": 60,
        "total": 2640
      },
      "cost": {
        "known_amounts": {
          "USD": "0.004445"
        },
        "priced_tokens": 2640,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1200,
        "inclusive_input_tokens": 2500
      },
      "first_date": "2026-09-10",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-6r95ar31vc6jwkadfjqfztzsxx",
      "session": "019f0000-0000-7000-8000-001100000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5200,
        "cache_read": 8800,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 640,
        "reasoning": 180,
        "total": 14640
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0196"
        },
        "priced_tokens": 14640,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8800,
        "inclusive_input_tokens": 14000
      },
      "first_date": "2026-09-09",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-4fca36wgr9htq457v896dj2vs7",
      "session": "019f0000-0000-7000-8000-001100000003",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1500,
        "cache_read": 0,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 90,
        "reasoning": 0,
        "total": 1590
      },
      "cost": {
        "known_amounts": {
          "USD": "0.003885"
        },
        "priced_tokens": 1590,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 1500
      },
      "first_date": "2026-09-10",
      "last_date": "2026-09-10",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "codex-rollout-duplicate-location",
      "count": 2,
      "detail": "the same Codex thread and rollout were found at multiple locations"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
