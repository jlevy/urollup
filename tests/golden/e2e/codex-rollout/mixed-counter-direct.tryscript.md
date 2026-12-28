---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/mixed-counter-direct
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/mixed-counter-direct

The fixture case
[`codex-rollout/mixed-counter-direct`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/mixed-counter-direct/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-18  (1 active day, 2 sessions)
Requests       7
Uncached input 36.0K
Cache read     98.0K
Cache write    0
Output         5,700
Reasoning      1,750
Total tokens   139.7K
Averages       20.0K tok/req  $0.19/day  $1.33/M tok

COST (list-price estimate)
Estimate  $0.19
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (139.7K / 139.7K tokens, 100.0%)

CACHE
Requests  6 cache-read  0 cache-write  (7 known / 0 unknown cache)  Read share 73.1%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 7  p50 15.0K  p90 34.0K  p99 34.0K  max 34.0K

AGENT BREAKDOWN
VALUE  REQUESTS   INPUT  OUTPUT   TOTAL   COST
-----  --------  ------  ------  ------  -----
codex         7  134.0K   5,700  139.7K  $0.19
-----  --------  ------  ------  ------  -----
TOTAL         7  134.0K   5,700  139.7K  $0.19

MODEL BREAKDOWN
VALUE          REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------------  --------  ------  ------  ------  -----
gpt-5.2-codex         4   87.0K   3,000   90.0K  $0.14
gpt-5.1-codex         3   47.0K   2,700   49.7K  $0.05
-------------  --------  ------  ------  ------  -----
TOTAL                 7  134.0K   5,700  139.7K  $0.19

PROJECT BREAKDOWN
VALUE    REQUESTS   INPUT  OUTPUT   TOTAL   COST
-------  --------  ------  ------  ------  -----
project         7  134.0K   5,700  139.7K  $0.19
-------  --------  ------  ------  ------  -----
TOTAL           7  134.0K   5,700  139.7K  $0.19

EFFORT BREAKDOWN
VALUE   REQUESTS   INPUT  OUTPUT   TOTAL   COST
------  --------  ------  ------  ------  -----
high           4   87.0K   3,000   90.0K  $0.14
medium         3   47.0K   2,700   49.7K  $0.05
------  --------  ------  ------  ------  -----
TOTAL          7  134.0K   5,700  139.7K  $0.19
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
  "first_date": "2026-09-18",
  "last_date": "2026-09-18",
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
      "USD": "0.1863"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 139700,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 6,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 7,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 98000,
    "inclusive_input_tokens": 134000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 7,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 36000,
      "cache_read": 98000,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 5700,
      "reasoning": 1750,
      "total": 139700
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 36000,
          "cache_read": 98000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5700,
          "reasoning": 1750,
          "total": 139700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.1863"
          },
          "priced_tokens": 139700,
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 36000,
          "cache_read": 98000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5700,
          "reasoning": 1750,
          "total": 139700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.1863"
          },
          "priced_tokens": 139700,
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
          "uncached_input": 25000,
          "cache_read": 62000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3000,
          "reasoning": 850,
          "total": 90000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14105"
          },
          "priced_tokens": 90000,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "medium",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 36000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2700,
          "reasoning": 900,
          "total": 49700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.04525"
          },
          "priced_tokens": 49700,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "gpt-5.1-codex",
        "requests": {
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 11000,
          "cache_read": 36000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 2700,
          "reasoning": 900,
          "total": 49700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.04525"
          },
          "priced_tokens": 49700,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "gpt-5.2-codex",
        "requests": {
          "owned": 4,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 25000,
          "cache_read": 62000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 3000,
          "reasoning": 850,
          "total": 90000
        },
        "cost": {
          "known_amounts": {
            "USD": "0.14105"
          },
          "priced_tokens": 90000,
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
          "owned": 7,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 36000,
          "cache_read": 98000,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 5700,
          "reasoning": 1750,
          "total": 139700
        },
        "cost": {
          "known_amounts": {
            "USD": "0.1863"
          },
          "priced_tokens": 139700,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 7,
    "p50": 15000,
    "p90": 34000,
    "p99": 34000,
    "max": 34000
  }
}
? 0
```

## Daily

```console
$ urollup daily --all --timezone UTC
urollup daily
Selection all  Scope self  Timezone UTC

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT   TOTAL   COST
----------  --------  --------  ----------  -----------  ------  ------  -----
2026-09-18         7     36.0K       98.0K            0   5,700  139.7K  $0.19
----------  --------  --------  ----------  -----------  ------  ------  -----
TOTAL              7     36.0K       98.0K            0   5,700  139.7K  $0.19

COST (list-price estimate)
Estimate  $0.19
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (139.7K / 139.7K tokens, 100.0%)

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
      "USD": "0.1863"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 139700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-18",
      "requests": {
        "owned": 7,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 36000,
        "cache_read": 98000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 5700,
        "reasoning": 1750,
        "total": 139700
      },
      "cost": {
        "known_amounts": {
          "USD": "0.1863"
        },
        "priced_tokens": 139700,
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         2   24.2K  34.8%  $0.09
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         5  115.5K  81.1%  $0.10
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (2)                                                                    7  139.7K  73.1%  $0.19

COST (list-price estimate)
Estimate  $0.19
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (139.7K / 139.7K tokens, 100.0%)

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
      "USD": "0.1863"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 139700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4bs081r5c7z8t920qtmrps06f0",
      "session": "019f0000-0000-7000-8000-001700000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T10-00-00-019f0000-0000-7000-8000-001700000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T10-00-00-019f0000-0000-7000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1200,
        "reasoning": 300,
        "total": 24200
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0889"
        },
        "priced_tokens": 24200,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 23000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-262jyyetjxsmg2wc05d3txhh68",
      "session": "019f0000-0000-7000-8000-001700000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T09-00-00-019f0000-0000-7000-8000-001700000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T09-00-00-019f0000-0000-7000-8000-001700000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 21000,
        "cache_read": 90000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 4500,
        "reasoning": 1450,
        "total": 115500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0974"
        },
        "priced_tokens": 115500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 90000,
        "inclusive_input_tokens": 111000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         2   24.2K  34.8%  $0.09
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-18  2026-09-18         5  115.5K  81.1%  $0.10
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (2)                                                                    7  139.7K  73.1%  $0.19

COST (list-price estimate)
Estimate  $0.19
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  7 priced (7 default-assumed)  0 partial  0 unpriced  (139.7K / 139.7K tokens, 100.0%)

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
      "USD": "0.1863"
    },
    "priced_requests": 0,
    "default_assumed_requests": 7,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 139700,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-4bs081r5c7z8t920qtmrps06f0",
      "session": "019f0000-0000-7000-8000-001700000002",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T10-00-00-019f0000-0000-7000-8000-001700000002.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T10-00-00-019f0000-0000-7000-8000-001700000002.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 15000,
        "cache_read": 8000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 1200,
        "reasoning": 300,
        "total": 24200
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0889"
        },
        "priced_tokens": 24200,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 8000,
        "inclusive_input_tokens": 23000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-262jyyetjxsmg2wc05d3txhh68",
      "session": "019f0000-0000-7000-8000-001700000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/18/rollout-2026-09-18T09-00-00-019f0000-0000-7000-8000-001700000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/18/rollout-2026-09-18T09-00-00-019f0000-0000-7000-8000-001700000001.jsonl"
      ],
      "requests": {
        "owned": 5,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 21000,
        "cache_read": 90000,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 4500,
        "reasoning": 1450,
        "total": 115500
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0974"
        },
        "priced_tokens": 115500,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 5,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 5,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 90000,
        "inclusive_input_tokens": 111000
      },
      "first_date": "2026-09-18",
      "last_date": "2026-09-18",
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
