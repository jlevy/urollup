---
sandbox: ../../../../crates/urollup-core/tests/fixtures/antigravity/planner-and-checkpoint
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: $GOLDEN_EMPTY_ROOT
  ANTIGRAVITY_APP_DATA_DIR: .
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: antigravity/planner-and-checkpoint

The fixture case
[`antigravity/planner-and-checkpoint`](../../../../crates/urollup-core/tests/fixtures/antigravity/planner-and-checkpoint/)
read through `ANTIGRAVITY_APP_DATA_DIR` from a sandbox copy, with every other discovery
root empty and HOME hermetic.
`make e2e-results` checks its reconciled results against `expected.json`; this session
records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-11-15  (1 active day, 1 session)
Requests       2
Uncached input 1,700
Cache read     17.2K
Cache write    -
Output         750
Reasoning      -
Total tokens   19.7K
Averages       9,825 tok/req  $0.0093+/day  $0.98/M tok

COST (list-price estimate)
Estimate  $0.0093+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  1 unpriced  (9,500 / 19.7K tokens, 48.3%)
Unpriced  missing-model x1

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 91.0%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 9,200  p90 9,700  p99 9,700  max 9,700

AGENT BREAKDOWN
VALUE        REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------  --------  -----  ------  -----  -------
antigravity         2  18.9K     750  19.7K  $0.0093+
-----------  --------  -----  ------  -----  -------
TOTAL               2  18.9K     750  19.7K  $0.0093+

MODEL BREAKDOWN
VALUE               REQUESTS  INPUT  OUTPUT  TOTAL     COST
------------------  --------  -----  ------  -----  -------
unknown                    1  9,700     450  10.2K        -
gemini-4-neon-high         1  9,200     300  9,500  $0.0093
------------------  --------  -----  ------  -----  -------
TOTAL                      2  18.9K     750  19.7K  $0.0093+

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         2  18.9K     750  19.7K  $0.0093+
-------  --------  -----  ------  -----  -------
TOTAL           2  18.9K     750  19.7K  $0.0093+

EFFORT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
unknown         1  9,700     450  10.2K        -
high            1  9,200     300  9,500  $0.0093
-------  --------  -----  ------  -----  -------
TOTAL           2  18.9K     750  19.7K  $0.0093+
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
  "first_date": "2026-11-15",
  "last_date": "2026-11-15",
  "active_days": 1,
  "session_count": 1,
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
      "USD": "0.0093"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 9500,
    "unpriced_tokens": 10150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 17200,
    "inclusive_input_tokens": 18900
  },
  "diagnostics": [],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 1700,
      "cache_read": 17200,
      "output": 750,
      "total": 19650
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
          "uncached_input": 1700,
          "cache_read": 17200,
          "output": 750,
          "total": 19650
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0093"
          },
          "priced_tokens": 9500,
          "unpriced_tokens": 10150,
          "complete": false
        }
      }
    ],
    "agent": [
      {
        "group": "agent",
        "value": "antigravity",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1700,
          "cache_read": 17200,
          "output": 750,
          "total": 19650
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0093"
          },
          "priced_tokens": 9500,
          "unpriced_tokens": 10150,
          "complete": false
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
          "uncached_input": 1200,
          "cache_read": 8000,
          "output": 300,
          "total": 9500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0093"
          },
          "priced_tokens": 9500,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "effort",
        "value": "unknown",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 500,
          "cache_read": 9200,
          "output": 450,
          "total": 10150
        },
        "cost": {
          "known_amounts": {},
          "priced_tokens": 0,
          "unpriced_tokens": 10150,
          "complete": false
        }
      }
    ],
    "model": [
      {
        "group": "model",
        "value": "gemini-4-neon-high",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1200,
          "cache_read": 8000,
          "output": 300,
          "total": 9500
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0093"
          },
          "priced_tokens": 9500,
          "unpriced_tokens": 0,
          "complete": true
        }
      },
      {
        "group": "model",
        "value": "unknown",
        "requests": {
          "owned": 1,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 500,
          "cache_read": 9200,
          "output": 450,
          "total": 10150
        },
        "cost": {
          "known_amounts": {},
          "priced_tokens": 0,
          "unpriced_tokens": 10150,
          "complete": false
        }
      }
    ],
    "project": [
      {
        "group": "project",
        "value": "unknown",
        "requests": {
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1700,
          "cache_read": 17200,
          "output": 750,
          "total": 19650
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0093"
          },
          "priced_tokens": 9500,
          "unpriced_tokens": 10150,
          "complete": false
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 9200,
    "p90": 9700,
    "p99": 9700,
    "max": 9700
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
2026-11-15         2     1,700       17.2K            -     750  19.7K  $0.0093+
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              2     1,700       17.2K            -     750  19.7K  $0.0093+

COST (list-price estimate)
Estimate  $0.0093+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  1 unpriced  (9,500 / 19.7K tokens, 48.3%)
Unpriced  missing-model x1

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
      "USD": "0.0093"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 9500,
    "unpriced_tokens": 10150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "date": "2026-11-15",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1700,
        "cache_read": 17200,
        "output": 750,
        "total": 19650
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0093"
        },
        "priced_tokens": 9500,
        "unpriced_tokens": 10150,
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

SESSION        AGENT        PROJECT  MODEL               FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----------  -------  ------------------  ----------  ----------  --------  ------  -----  -------   ------
00000000…0001  antigravity  unknown  gemini-4-neon-high  2026-11-15  2026-11-15         2   19.7K  91.0%  $0.0093+
-------------  -----------  -------  ------------------  ----------  ----------  --------  ------  -----  -------   ------
TOTAL (1)                                                                               2   19.7K  91.0%  $0.0093+

COST (list-price estimate)
Estimate  $0.0093+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  1 unpriced  (9,500 / 19.7K tokens, 48.3%)
Unpriced  missing-model x1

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
      "USD": "0.0093"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 9500,
    "unpriced_tokens": 10150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "thread": "thr-v1-4fqmzrxr24450d10g95hf43s2w",
      "session": "00000000-0000-4000-8000-00a100000001",
      "agent": "antigravity",
      "primary_model": "gemini-4-neon-high",
      "source_path": "./brain/00000000-0000-4000-8000-00a100000001/.system_generated/logs/transcript.jsonl",
      "source_paths": [
        "./brain/00000000-0000-4000-8000-00a100000001/.system_generated/logs/transcript.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1700,
        "cache_read": 17200,
        "output": 750,
        "total": 19650
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0093"
        },
        "priced_tokens": 9500,
        "unpriced_tokens": 10150,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 17200,
        "inclusive_input_tokens": 18900
      },
      "first_date": "2026-11-15",
      "last_date": "2026-11-15",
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

SESSION        AGENT        PROJECT  MODEL               FIRST       LAST        REQUESTS  TOKENS  CACHE     COST   STATUS
-------------  -----------  -------  ------------------  ----------  ----------  --------  ------  -----  -------   ------
00000000…0001  antigravity  unknown  gemini-4-neon-high  2026-11-15  2026-11-15         2   19.7K  91.0%  $0.0093+
-------------  -----------  -------  ------------------  ----------  ----------  --------  ------  -----  -------   ------
TOTAL (1)                                                                               2   19.7K  91.0%  $0.0093+

COST (list-price estimate)
Estimate  $0.0093+
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  1 priced (1 default-assumed)  0 partial  1 unpriced  (9,500 / 19.7K tokens, 48.3%)
Unpriced  missing-model x1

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
      "USD": "0.0093"
    },
    "priced_requests": 0,
    "default_assumed_requests": 1,
    "partially_priced_requests": 0,
    "unpriced_requests": 1,
    "unknown_usage_requests": 0,
    "priced_tokens": 9500,
    "unpriced_tokens": 10150,
    "unpriced_reasons": {
      "missing-model": 1
    }
  },
  "rows": [
    {
      "thread": "thr-v1-4fqmzrxr24450d10g95hf43s2w",
      "session": "00000000-0000-4000-8000-00a100000001",
      "agent": "antigravity",
      "primary_model": "gemini-4-neon-high",
      "source_path": "./brain/00000000-0000-4000-8000-00a100000001/.system_generated/logs/transcript.jsonl",
      "source_paths": [
        "./brain/00000000-0000-4000-8000-00a100000001/.system_generated/logs/transcript.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1700,
        "cache_read": 17200,
        "output": 750,
        "total": 19650
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0093"
        },
        "priced_tokens": 9500,
        "unpriced_tokens": 10150,
        "complete": false
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 17200,
        "inclusive_input_tokens": 18900
      },
      "first_date": "2026-11-15",
      "last_date": "2026-11-15",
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
