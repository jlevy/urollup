---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/inline-sidechains
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/inline-sidechains

The fixture case
[`claude-project/inline-sidechains`](../../../../crates/urollup-core/tests/fixtures/claude-project/inline-sidechains/)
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
Period         2026-09-01  (1 active day, 3 sessions)
Requests       6
Uncached input 13
Cache read     1,350
Cache write    850
Output         140
Reasoning      -
Total tokens   2,353
Averages       392 tok/req  $0.0030/day  $1.29/M tok

COST (list-price estimate)
Estimate  $0.0030
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (2,353 / 2,353 tokens, 100.0%)

CACHE
Requests  4 cache-read  4 cache-write  (6 known / 0 unknown cache)  Read share 61.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 6  p50 303  p90 551  p99 551  max 551

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
claude         6  2,213     140  2,353  $0.0030
------  --------  -----  ------  -----  -------
TOTAL          6  2,213     140  2,353  $0.0030

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-haiku-4-5          3  1,108      85  1,193  $0.0013
claude-sonnet-4-5         3  1,105      55  1,160  $0.0017
-----------------  --------  -----  ------  -----  -------
TOTAL                     6  2,213     140  2,353  $0.0030

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         6  2,213     140  2,353  $0.0030
-------  --------  -----  ------  -----  -------
TOTAL           6  2,213     140  2,353  $0.0030

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         6  2,213     140  2,353  $0.0030
-------  --------  -----  ------  -----  -------
TOTAL           6  2,213     140  2,353  $0.0030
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
  "first_date": "2026-09-01",
  "last_date": "2026-09-01",
  "active_days": 1,
  "session_count": 3,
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
      "USD": "0.0030355"
    },
    "priced_requests": 0,
    "default_assumed_requests": 6,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 2353,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 4,
    "requests_with_cache_write": 4,
    "requests_with_known_cache": 6,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 1350,
    "inclusive_input_tokens": 2213
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 6,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 13,
      "cache_read": 1350,
      "cache_write": 850,
      "cache_write_5m": 850,
      "cache_write_1h": 0,
      "output": 140,
      "total": 2353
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
          "owned": 6,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 13,
          "cache_read": 1350,
          "cache_write": 850,
          "cache_write_5m": 850,
          "cache_write_1h": 0,
          "output": 140,
          "total": 2353
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0030355"
          },
          "priced_tokens": 2353,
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
          "owned": 6,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 13,
          "cache_read": 1350,
          "cache_write": 850,
          "cache_write_5m": 850,
          "cache_write_1h": 0,
          "output": 140,
          "total": 2353
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0030355"
          },
          "priced_tokens": 2353,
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
          "owned": 6,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 13,
          "cache_read": 1350,
          "cache_write": 850,
          "cache_write_5m": 850,
          "cache_write_1h": 0,
          "output": 140,
          "total": 2353
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0030355"
          },
          "priced_tokens": 2353,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "claude-haiku-4-5",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 8,
          "cache_read": 400,
          "cache_write": 700,
          "cache_write_5m": 700,
          "cache_write_1h": 0,
          "output": 85,
          "total": 1193
        },
        "cost": {
          "known_amounts": {
            "USD": "0.001348"
          },
          "priced_tokens": 1193,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "claude-sonnet-4-5",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 5,
          "cache_read": 950,
          "cache_write": 150,
          "cache_write_5m": 150,
          "cache_write_1h": 0,
          "output": 55,
          "total": 1160
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0016875"
          },
          "priced_tokens": 1160,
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
          "owned": 6,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 13,
          "cache_read": 1350,
          "cache_write": 850,
          "cache_write_5m": 850,
          "cache_write_1h": 0,
          "output": 140,
          "total": 2353
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0030355"
          },
          "priced_tokens": 2353,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 6,
    "p50": 303,
    "p90": 551,
    "p99": 551,
    "max": 551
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
2026-09-01         6        13       1,350          850     140  2,353  $0.0030
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              6        13       1,350          850     140  2,353  $0.0030

COST (list-price estimate)
Estimate  $0.0030
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (2,353 / 2,353 tokens, 100.0%)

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
      "USD": "0.0030355"
    },
    "priced_requests": 0,
    "default_assumed_requests": 6,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 2353,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 6,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 13,
        "cache_read": 1350,
        "cache_write": 850,
        "cache_write_5m": 850,
        "cache_write_1h": 0,
        "output": 140,
        "total": 2353
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0030355"
        },
        "priced_tokens": 2353,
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
thr-v1-4…k2tx  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         2     649  66.2%  $0.0005
thr-v1-3…d8ap  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         1     544   0.0%  $0.0008
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   1,160  86.0%  $0.0017
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         6   2,353  61.0%  $0.0030

COST (list-price estimate)
Estimate  $0.0030
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (2,353 / 2,353 tokens, 100.0%)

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
      "USD": "0.0030355"
    },
    "priced_requests": 0,
    "default_assumed_requests": 6,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 2353,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4xxb1qx9sn4bjzm8vmgtzak2tx",
      "session": null,
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "parent_thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "parent_session": "00000000-0000-4000-8000-001500000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 400,
        "cache_write": 200,
        "cache_write_5m": 200,
        "cache_write_1h": 0,
        "output": 45,
        "total": 649
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000519"
        },
        "priced_tokens": 649,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 400,
        "inclusive_input_tokens": 604
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-3zw06f2nedcgvm2cdmfzvmd8ap",
      "session": null,
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "parent_thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "parent_session": "00000000-0000-4000-8000-001500000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 0,
        "cache_write": 500,
        "cache_write_5m": 500,
        "cache_write_1h": 0,
        "output": 40,
        "total": 544
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000829"
        },
        "priced_tokens": 544,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 504
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "session": "00000000-0000-4000-8000-001500000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001500000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001500000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 950,
        "cache_write": 150,
        "cache_write_5m": 150,
        "cache_write_1h": 0,
        "output": 55,
        "total": 1160
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0016875"
        },
        "priced_tokens": 1160,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 950,
        "inclusive_input_tokens": 1105
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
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

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
thr-v1-4…k2tx  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         2     649  66.2%  $0.0005
thr-v1-3…d8ap  claude  project  claude-haiku-4-5   2026-09-01  2026-09-01         1     544   0.0%  $0.0008
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         3   1,160  86.0%  $0.0017
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (3)                                                                         6   2,353  61.0%  $0.0030

COST (list-price estimate)
Estimate  $0.0030
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (2,353 / 2,353 tokens, 100.0%)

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
      "USD": "0.0030355"
    },
    "priced_requests": 0,
    "default_assumed_requests": 6,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 2353,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4xxb1qx9sn4bjzm8vmgtzak2tx",
      "session": null,
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "parent_thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "parent_session": "00000000-0000-4000-8000-001500000001",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 400,
        "cache_write": 200,
        "cache_write_5m": 200,
        "cache_write_1h": 0,
        "output": 45,
        "total": 649
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000519"
        },
        "priced_tokens": 649,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 400,
        "inclusive_input_tokens": 604
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-3zw06f2nedcgvm2cdmfzvmd8ap",
      "session": null,
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-haiku-4-5",
      "parent_thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "parent_session": "00000000-0000-4000-8000-001500000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 4,
        "cache_read": 0,
        "cache_write": 500,
        "cache_write_5m": 500,
        "cache_write_1h": 0,
        "output": 40,
        "total": 544
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000829"
        },
        "priced_tokens": 544,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 0,
        "requests_with_cache_write": 1,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 0,
        "inclusive_input_tokens": 504
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-1jrcj9ma1ddd9v8447dhhbqx8h",
      "session": "00000000-0000-4000-8000-001500000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-001500000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-001500000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 950,
        "cache_write": 150,
        "cache_write_5m": 150,
        "cache_write_1h": 0,
        "output": 55,
        "total": 1160
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0016875"
        },
        "priced_tokens": 1160,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 950,
        "inclusive_input_tokens": 1105
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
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
