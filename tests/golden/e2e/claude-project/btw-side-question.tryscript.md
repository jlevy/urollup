---
sandbox: ../../../../crates/urollup-core/tests/fixtures/claude-project/btw-side-question
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: .
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: claude-project/btw-side-question

The fixture case
[`claude-project/btw-side-question`](../../../../crates/urollup-core/tests/fixtures/claude-project/btw-side-question/)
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
Period         2026-09-01  (1 active day, 2 sessions)
Requests       3
Uncached input 10
Cache read     37.1K
Cache write    550
Output         62
Reasoning      -
Total tokens   37.7K
Averages       12.6K tok/req  $0.01/day  $0.38/M tok

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.7K / 37.7K tokens, 100.0%)

CACHE
Requests  3 cache-read  2 cache-write  (3 known / 0 unknown cache)  Read share 98.5%

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 3  p50 18.4K  p90 18.6K  p99 18.6K  max 18.6K

AGENT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL   COST
------  --------  -----  ------  -----  -----
claude         3  37.7K      62  37.7K  $0.01
------  --------  -----  ------  -----  -----
TOTAL          3  37.7K      62  37.7K  $0.01

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL   COST
-----------------  --------  -----  ------  -----  -----
claude-sonnet-4-5         3  37.7K      62  37.7K  $0.01
-----------------  --------  -----  ------  -----  -----
TOTAL                     3  37.7K      62  37.7K  $0.01

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
project         3  37.7K      62  37.7K  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           3  37.7K      62  37.7K  $0.01

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------  --------  -----  ------  -----  -----
unknown         3  37.7K      62  37.7K  $0.01
-------  --------  -----  ------  -----  -----
TOTAL           3  37.7K      62  37.7K  $0.01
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
  "session_count": 2,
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
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.0141525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37722,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 3,
    "requests_with_cache_write": 2,
    "requests_with_known_cache": 3,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 37100,
    "inclusive_input_tokens": 37660
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 3,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 10,
      "cache_read": 37100,
      "cache_write": 550,
      "cache_write_5m": 550,
      "cache_write_1h": 0,
      "output": 62,
      "total": 37722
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
          "uncached_input": 10,
          "cache_read": 37100,
          "cache_write": 550,
          "cache_write_5m": 550,
          "cache_write_1h": 0,
          "output": 62,
          "total": 37722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0141525"
          },
          "priced_tokens": 37722,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 10,
          "cache_read": 37100,
          "cache_write": 550,
          "cache_write_5m": 550,
          "cache_write_1h": 0,
          "output": 62,
          "total": 37722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0141525"
          },
          "priced_tokens": 37722,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 10,
          "cache_read": 37100,
          "cache_write": 550,
          "cache_write_5m": 550,
          "cache_write_1h": 0,
          "output": 62,
          "total": 37722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0141525"
          },
          "priced_tokens": 37722,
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
          "owned": 3,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 10,
          "cache_read": 37100,
          "cache_write": 550,
          "cache_write_5m": 550,
          "cache_write_1h": 0,
          "output": 62,
          "total": 37722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0141525"
          },
          "priced_tokens": 37722,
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
          "uncached_input": 10,
          "cache_read": 37100,
          "cache_write": 550,
          "cache_write_5m": 550,
          "cache_write_1h": 0,
          "output": 62,
          "total": 37722
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0141525"
          },
          "priced_tokens": 37722,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 3,
    "p50": 18403,
    "p90": 18552,
    "p99": 18552,
    "max": 18552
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
2026-09-01         3        10       37.1K          550      62  37.7K  $0.01
----------  --------  --------  ----------  -----------  ------  -----  -----
TOTAL              3        10       37.1K          550      62  37.7K  $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.7K / 37.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.0141525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-01",
      "requests": {
        "owned": 3,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 10,
        "cache_read": 37100,
        "cache_write": 550,
        "cache_write_5m": 550,
        "cache_write_1h": 0,
        "output": 62,
        "total": 37722
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0141525"
        },
        "priced_tokens": 37722,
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   37.0K  98.5%    $0.01
00000000…0001/aaside_q…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         1     735  99.3%  $0.0007
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       3   37.7K  98.5%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.7K / 37.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.0141525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-50ahyfdthb1cyyaa81sg3q9st6",
      "session": "00000000-0000-4000-8000-000400000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 36400,
        "cache_write": 550,
        "cache_write_5m": 550,
        "cache_write_1h": 0,
        "output": 32,
        "total": 36987
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0134775"
        },
        "priced_tokens": 36987,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36400,
        "inclusive_input_tokens": 36955
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-01xc4q47fw48wvrq96dg7ste2f",
      "session": "00000000-0000-4000-8000-000400000001/aaside_question-0000000000040001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001/subagents/agent-aaside_question-0000000000040001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001/subagents/agent-aaside_question-0000000000040001.jsonl"
      ],
      "parent_thread": "thr-v1-50ahyfdthb1cyyaa81sg3q9st6",
      "parent_session": "00000000-0000-4000-8000-000400000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 700,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 30,
        "total": 735
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000675"
        },
        "priced_tokens": 735,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 700,
        "inclusive_input_tokens": 705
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

SESSION                      AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001                claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         2   37.0K  98.5%    $0.01
00000000…0001/aaside_q…0001  claude  project  claude-sonnet-4-5  2026-09-01  2026-09-01         1     735  99.3%  $0.0007
---------------------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (2)                                                                                       3   37.7K  98.5%    $0.01

COST (list-price estimate)
Estimate  $0.01
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  3 priced (3 default-assumed)  0 partial  0 unpriced  (37.7K / 37.7K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 1  Limit observations 0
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
    "reviewed": "2026-12-12",
    "stale": false,
    "known_amounts": {
      "USD": "0.0141525"
    },
    "priced_requests": 0,
    "default_assumed_requests": 3,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 37722,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-50ahyfdthb1cyyaa81sg3q9st6",
      "session": "00000000-0000-4000-8000-000400000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 36400,
        "cache_write": 550,
        "cache_write_5m": 550,
        "cache_write_1h": 0,
        "output": 32,
        "total": 36987
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0134775"
        },
        "priced_tokens": 36987,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 2,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 36400,
        "inclusive_input_tokens": 36955
      },
      "first_date": "2026-09-01",
      "last_date": "2026-09-01",
      "undated_requests": 0,
      "partial": false
    },
    {
      "thread": "thr-v1-01xc4q47fw48wvrq96dg7ste2f",
      "session": "00000000-0000-4000-8000-000400000001/aaside_question-0000000000040001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001/subagents/agent-aaside_question-0000000000040001.jsonl",
      "source_paths": [
        "./projects/-Users-example-project/00000000-0000-4000-8000-000400000001/subagents/agent-aaside_question-0000000000040001.jsonl"
      ],
      "parent_thread": "thr-v1-50ahyfdthb1cyyaa81sg3q9st6",
      "parent_session": "00000000-0000-4000-8000-000400000001",
      "requests": {
        "owned": 1,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 5,
        "cache_read": 700,
        "cache_write": 0,
        "cache_write_5m": 0,
        "cache_write_1h": 0,
        "output": 30,
        "total": 735
      },
      "cost": {
        "known_amounts": {
          "USD": "0.000675"
        },
        "priced_tokens": 735,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 1,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 1,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 700,
        "inclusive_input_tokens": 705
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
