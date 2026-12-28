---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/multi-limit-id
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/multi-limit-id

The fixture case
[`codex-rollout/multi-limit-id`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/multi-limit-id/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-11  (1 active day, 1 session)
Requests       3
Uncached input 2,500
Cache read     12.5K
Cache write    0
Output         450
Reasoning      100
Total tokens   15.5K
Averages       5,150 tok/req  $0.01/day  $0.83/M tok

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (15.5K / 15.5K tokens, 100.0%)

CACHE
Requests  3 cache-read  0 cache-write  (3 known / 0 unknown cache)  Read share 83.3%

COVERAGE
Status complete  Copies excluded 0  Limit observations 5
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 5,000  p90 6,000  p99 6,000  max 6,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----  --------  -----  ------  -----  -----
codex         3  15.0K     450  15.5K  $0.01
-----  --------  -----  ------  -----  -----
TOTAL         3  15.0K     450  15.5K  $0.01

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         3  15.0K     450  15.5K  $0.01
-------------  --------  -----  ------  -----  -----
TOTAL                 3  15.0K     450  15.5K  $0.01

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  15.0K     450  15.5K  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           3  15.0K     450  15.5K  $0.01

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
medium         3  15.0K     450  15.5K  $0.01
------  --------  -----  ------  -----  -----
TOTAL          3  15.0K     450  15.5K  $0.01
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
  "session_count": 1,
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 5,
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
      "USD": "0.0128625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15450,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 12500,
    "inclusive_input_tokens": 15000
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 2500,
      "cache_read": 12500,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 450,
      "reasoning": 100,
      "total": 15450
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
          "uncached_input": 2500,
          "cache_read": 12500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 450,
          "reasoning": 100,
          "total": 15450
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0128625"
          },
          "priced_tokens": 15450,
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
          "uncached_input": 2500,
          "cache_read": 12500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 450,
          "reasoning": 100,
          "total": 15450
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0128625"
          },
          "priced_tokens": 15450,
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
          "uncached_input": 2500,
          "cache_read": 12500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 450,
          "reasoning": 100,
          "total": 15450
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0128625"
          },
          "priced_tokens": 15450,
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
          "uncached_input": 2500,
          "cache_read": 12500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 450,
          "reasoning": 100,
          "total": 15450
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0128625"
          },
          "priced_tokens": 15450,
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
          "uncached_input": 2500,
          "cache_read": 12500,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 450,
          "reasoning": 100,
          "total": 15450
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0128625"
          },
          "priced_tokens": 15450,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 5000,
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

DATE        REQUESTS  UNCACHED  CACHE READ  CACHE WRITE  OUTPUT  TOTAL   COST
----------  --------  --------  ----------  -----------  ------  -----  -----
2026-09-11         3     2,500       12.5K            0     450  15.5K  $0.01
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3     2,500       12.5K            0     450  15.5K  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (15.5K / 15.5K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 5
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
    "limit_observations": 5,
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
      "USD": "0.0128625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15450,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-11",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2500,
        "cache_read": 12500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 450,
        "reasoning": 100,
        "total": 15450
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0128625"
        },
        "priced_tokens": 15450,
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
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-11  2026-09-11         3   15.5K  83.3%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   15.5K  83.3%  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (15.5K / 15.5K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 5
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
    "limit_observations": 5,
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
      "USD": "0.0128625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15450,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-74rqwy240nk98217c69xef6qfz",
      "session": "019f0000-0000-7000-8000-001200000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T10-00-00-019f0000-0000-7000-8000-001200000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T10-00-00-019f0000-0000-7000-8000-001200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2500,
        "cache_read": 12500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 450,
        "reasoning": 100,
        "total": 15450
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0128625"
        },
        "priced_tokens": 15450,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 12500,
        "inclusive_input_tokens": 15000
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

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-11  2026-09-11         3   15.5K  83.3%  $0.01
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    3   15.5K  83.3%  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (15.5K / 15.5K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 5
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
    "limit_observations": 5,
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
      "USD": "0.0128625"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 15450,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-74rqwy240nk98217c69xef6qfz",
      "session": "019f0000-0000-7000-8000-001200000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/11/rollout-2026-09-11T10-00-00-019f0000-0000-7000-8000-001200000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/11/rollout-2026-09-11T10-00-00-019f0000-0000-7000-8000-001200000001.jsonl"
      ],
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 2500,
        "cache_read": 12500,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 450,
        "reasoning": 100,
        "total": 15450
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0128625"
        },
        "priced_tokens": 15450,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 3,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 3,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 12500,
        "inclusive_input_tokens": 15000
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
