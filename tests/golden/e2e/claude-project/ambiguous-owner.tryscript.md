---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/ambiguous-owner
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/ambiguous-owner

The fixture case
[`claude-project/ambiguous-owner`](../../../../crates/urollup-core/tests/fixtures/claude-project/ambiguous-owner/)
read through `CLAUDE_CONFIG_DIR` from a sandbox copy, with every other discovery root
empty and HOME hermetic.
`make e2e-results` checks its reconciled results against `expected.json`; this session
records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 2 sessions)
Requests       3 (2 owned, 1 ambiguous, 0 unknown)
Uncached input 65
Cache read     3,500
Cache write    300
Output         170
Reasoning      -
Total tokens   4,035
Averages       1,345 tok/req  $0.0049/day  $1.22/M tok

COST (list-price estimate)
Estimate  $0.0049
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (4,035 / 4,035 tokens, 100.0%)

CACHE
Requests  3 cache-read  2 cache-write  (3 known / 0 unknown cache)  Read share 90.6%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 1,120  p90 2,230  p99 2,230  max 2,230

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         3  3,865     170  4,035  $0.0049
------  --------  -----  ------  -----  -------
TOTAL          3  3,865     170  4,035  $0.0049

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         3  3,865     170  4,035  $0.0049
-----------------  --------  -----  ------  -----  -------
TOTAL                     3  3,865     170  4,035  $0.0049

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         3  3,865     170  4,035  $0.0049
-------  --------  -----  ------  -----  -------
TOTAL           3  3,865     170  4,035  $0.0049

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         3  3,865     170  4,035  $0.0049
-------  --------  -----  ------  -----  -------
TOTAL           3  3,865     170  4,035  $0.0049

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e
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
      "USD": "0.00492"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 4035,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 2,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 3500,
    "inclusive_input_tokens": 3865
  },
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e"
    }
  ],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 1,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 65,
      "cache_read": 3500,
      "cache_write": 300,
      "cache_write_5m": 300,
      "cache_write_1h": 0,
      "output": 170,
      "total": 4035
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
          "uncached_input": 65,
          "cache_read": 3500,
          "cache_write": 300,
          "cache_write_5m": 300,
          "cache_write_1h": 0,
          "output": 170,
          "total": 4035
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00492"
          },
          "priced_tokens": 4035,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "claude",
        "requests": {
          "owned": 2,
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 65,
          "cache_read": 3500,
          "cache_write": 300,
          "cache_write_5m": 300,
          "cache_write_1h": 0,
          "output": 170,
          "total": 4035
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00492"
          },
          "priced_tokens": 4035,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "effort": [
      {
        "group": "effort",
        "value": "unknown",
        "requests": {
          "owned": 2,
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 65,
          "cache_read": 3500,
          "cache_write": 300,
          "cache_write_5m": 300,
          "cache_write_1h": 0,
          "output": 170,
          "total": 4035
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00492"
          },
          "priced_tokens": 4035,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 2,
          "ambiguous": 1,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 65,
          "cache_read": 3500,
          "cache_write": 300,
          "cache_write_5m": 300,
          "cache_write_1h": 0,
          "output": 170,
          "total": 4035
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00492"
          },
          "priced_tokens": 4035,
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
          "uncached_input": 65,
          "cache_read": 3500,
          "cache_write": 300,
          "cache_write_5m": 300,
          "cache_write_1h": 0,
          "output": 170,
          "total": 4035
        },
        "cost": {
          "known_amounts": {
            "USD": "0.00492"
          },
          "priced_tokens": 4035,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 1120,
    "p90": 2230,
    "p99": 2230,
    "max": 2230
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
2026-09-05         3        65       3,500          300     170  4,035  $0.0049
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              3        65       3,500          300     170  4,035  $0.0049

COST (list-price estimate)
Estimate  $0.0049
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (4,035 / 4,035 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e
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
      "USD": "0.00492"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 4035,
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
        "uncached_input": 65,
        "cache_read": 3500,
        "cache_write": 300,
        "cache_write_5m": 300,
        "cache_write_1h": 0,
        "output": 170,
        "total": 4035
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00492"
        },
        "priced_tokens": 4035,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "conflicting-owners",
      "count": 2,
      "detail": "proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
unowned        claude  -        claude-sonnet-4-5  2026-09-05  2026-09-05         1   2,310  89.7%  $0.0026
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1   1,170  89.3%  $0.0015
00000000…0002  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1     555  97.1%  $0.0008
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         3   4,035  90.6%  $0.0049

COST (list-price estimate)
Estimate  $0.0049
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (4,035 / 4,035 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e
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
      "USD": "0.00492"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 4035,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": null,
      "session": null,
      "agent": "claude",
      "primary_model": "claude-sonnet-4-5",
      "requests": {
        "owned": 0,
        "ambiguous": 1,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 30,
        "cache_read": 2000,
        "cache_write": 200,
        "cache_write_5m": 200,
        "cache_write_1h": 0,
        "output": 80,
        "total": 2310
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00264"
        },
        "priced_tokens": 2310,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 2230
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-552thqtbre5b2fbhx3xrwcvz1e",
      "session": "00000000-0000-4000-8000-001700000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 20,
        "cache_read": 1000,
        "cache_write": 100,
        "cache_write_5m": 100,
        "cache_write_1h": 0,
        "output": 50,
        "total": 1170
      },
      "cost": {
        "known_amounts": {
          "USD": "0.001485"
        },
        "priced_tokens": 1170,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1000,
        "inclusive_input_tokens": 1120
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1ctftnp1tgm3qwb85vbdshjahb",
      "session": "00000000-0000-4000-8000-001700000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15,
        "cache_read": 500,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 40,
        "total": 555
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000795"
        },
        "priced_tokens": 555,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 500,
        "inclusive_input_tokens": 515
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
      "detail": "proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e"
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
unowned        claude  -        claude-sonnet-4-5  2026-09-05  2026-09-05         1   2,310  89.7%  $0.0026
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1   1,170  89.3%  $0.0015
00000000…0002  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1     555  97.1%  $0.0008
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         3   4,035  90.6%  $0.0049

COST (list-price estimate)
Estimate  $0.0049
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (4,035 / 4,035 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x2: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e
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
      "USD": "0.00492"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 4035,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": null,
      "session": null,
      "agent": "claude",
      "primary_model": "claude-sonnet-4-5",
      "requests": {
        "owned": 0,
        "ambiguous": 1,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 30,
        "cache_read": 2000,
        "cache_write": 200,
        "cache_write_5m": 200,
        "cache_write_1h": 0,
        "output": 80,
        "total": 2310
      },
      "cost": {
        "known_amounts": {
          "USD": "0.00264"
        },
        "priced_tokens": 2310,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 2000,
        "inclusive_input_tokens": 2230
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-552thqtbre5b2fbhx3xrwcvz1e",
      "session": "00000000-0000-4000-8000-001700000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 20,
        "cache_read": 1000,
        "cache_write": 100,
        "cache_write_5m": 100,
        "cache_write_1h": 0,
        "output": 50,
        "total": 1170
      },
      "cost": {
        "known_amounts": {
          "USD": "0.001485"
        },
        "priced_tokens": 1170,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 1000,
        "inclusive_input_tokens": 1120
      },
      "first_date": "2026-09-05",
      "last_date": "2026-09-05",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1ctftnp1tgm3qwb85vbdshjahb",
      "session": "00000000-0000-4000-8000-001700000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15,
        "cache_read": 500,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 40,
        "total": 555
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000795"
        },
        "priced_tokens": 555,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 500,
        "inclusive_input_tokens": 515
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
      "detail": "proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
