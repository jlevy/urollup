---
sandbox: ../../../../crates/urollup-core/tests/fixtures/codex-rollout/pending-tail
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_EMPTY_ROOT
  CODEX_HOME: .
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# E2E: codex-rollout/pending-tail

The fixture case
[`codex-rollout/pending-tail`](../../../../crates/urollup-core/tests/fixtures/codex-rollout/pending-tail/)
read through `CODEX_HOME` from a sandbox copy, with every other discovery root empty and
HOME hermetic. `make e2e-results` checks its reconciled results against `expected.json`;
this session records the complete output of each view for review.

## Report

```console
$ urollup report --all --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-12  (1 active day, 1 session)
Requests       2
Uncached input 1,900
Cache read     5,100
Cache write    0
Output         270
Reasoning      100
Total tokens   7,270
Averages       3,635 tok/req  $0.0080/day  $1.10/M tok

COST (list-price estimate)
Estimate  $0.0080
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (7,270 / 7,270 tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 72.9%

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap malformed-line: 1 gap(s), 1 excluded request(s)

REQUEST SIZES (inclusive input tokens)
Count 2  p50 3,000  p90 4,000  p99 4,000  max 4,000

AGENT BREAKDOWN
VALUE  REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----  --------  -----  ------  -----  -------
codex         2  7,000     270  7,270  $0.0080
-----  --------  -----  ------  -----  -------
TOTAL         2  7,000     270  7,270  $0.0080

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------------  --------  -----  ------  -----  -------
gpt-5.2-codex         2  7,000     270  7,270  $0.0080
-------------  --------  -----  ------  -----  -------
TOTAL                 2  7,000     270  7,270  $0.0080

PROJECT BREAKDOWN
VALUE    REQUESTS  INPUT  OUTPUT  TOTAL     COST
-------  --------  -----  ------  -----  -------
project         2  7,000     270  7,270  $0.0080
-------  --------  -----  ------  -----  -------
TOTAL           2  7,000     270  7,270  $0.0080

EFFORT BREAKDOWN
VALUE   REQUESTS  INPUT  OUTPUT  TOTAL     COST
------  --------  -----  ------  -----  -------
medium         2  7,000     270  7,270  $0.0080
------  --------  -----  ------  -----  -------
TOTAL          2  7,000     270  7,270  $0.0080

DIAGNOSTICS
malformed-line x1: a complete Codex rollout line is malformed
pending-tail x1: the incomplete final Codex rollout line is pending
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
  "first_date": "2026-09-12",
  "last_date": "2026-09-12",
  "active_days": 1,
  "session_count": 1,
  "coverage": {
    "copies_excluded": 0,
    "limit_observations": 0,
    "requests_without_usage": 0,
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "malformed-line",
        "count": 1,
        "threads": 0,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.0079975"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 7270,
    "unpriced_tokens": 0
  },
  "cache": {
    "requests_with_cache_read": 2,
    "requests_with_cache_write": 0,
    "requests_with_known_cache": 2,
    "requests_with_unknown_cache": 0,
    "cache_read_tokens": 5100,
    "inclusive_input_tokens": 7000
  },
  "diagnostics": [
    {
      "code": "malformed-line",
      "count": 1,
      "detail": "a complete Codex rollout line is malformed"
    },
    {
      "code": "pending-tail",
      "count": 1,
      "detail": "the incomplete final Codex rollout line is pending"
    }
  ],
  "totals": {
    "requests": {
      "owned": 2,
      "ambiguous": 0,
      "unknown": 0
    },
    "tokens": {
      "uncached_input": 1900,
      "cache_read": 5100,
      "cache_write": 0,
      "cache_write_unspecified": 0,
      "output": 270,
      "reasoning": 100,
      "total": 7270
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
          "uncached_input": 1900,
          "cache_read": 5100,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 270,
          "reasoning": 100,
          "total": 7270
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0079975"
          },
          "priced_tokens": 7270,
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
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1900,
          "cache_read": 5100,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 270,
          "reasoning": 100,
          "total": 7270
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0079975"
          },
          "priced_tokens": 7270,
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
          "owned": 2,
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1900,
          "cache_read": 5100,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 270,
          "reasoning": 100,
          "total": 7270
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0079975"
          },
          "priced_tokens": 7270,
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
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1900,
          "cache_read": 5100,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 270,
          "reasoning": 100,
          "total": 7270
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0079975"
          },
          "priced_tokens": 7270,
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
          "ambiguous": 0,
          "unknown": 0
        },
        "tokens": {
          "uncached_input": 1900,
          "cache_read": 5100,
          "cache_write": 0,
          "cache_write_unspecified": 0,
          "output": 270,
          "reasoning": 100,
          "total": 7270
        },
        "cost": {
          "known_amounts": {
            "USD": "0.0079975"
          },
          "priced_tokens": 7270,
          "unpriced_tokens": 0,
          "complete": true
        }
      }
    ]
  },
  "sizes": {
    "count": 2,
    "p50": 3000,
    "p90": 4000,
    "p99": 4000,
    "max": 4000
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
2026-09-12         2     1,900       5,100            0     270  7,270  $0.0080
----------  --------  --------  ----------  -----------  ------  -----  -------
TOTAL              2     1,900       5,100            0     270  7,270  $0.0080

COST (list-price estimate)
Estimate  $0.0080
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (7,270 / 7,270 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap malformed-line: 1 gap(s), 1 excluded request(s)

DIAGNOSTICS
malformed-line x1: a complete Codex rollout line is malformed
pending-tail x1: the incomplete final Codex rollout line is pending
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "malformed-line",
        "count": 1,
        "threads": 0,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.0079975"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 7270,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "date": "2026-09-12",
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1900,
        "cache_read": 5100,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 270,
        "reasoning": 100,
        "total": 7270
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0079975"
        },
        "priced_tokens": 7270,
        "unpriced_tokens": 0,
        "complete": true
      }
    }
  ],
  "diagnostics": [
    {
      "code": "malformed-line",
      "count": 1,
      "detail": "a complete Codex rollout line is malformed"
    },
    {
      "code": "pending-tail",
      "count": 1,
      "detail": "the incomplete final Codex rollout line is pending"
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
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-12  2026-09-12         2   7,270  72.9%  $0.0080
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
TOTAL (1)                                                                    2   7,270  72.9%  $0.0080  partial

COST (list-price estimate)
Estimate  $0.0080
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (7,270 / 7,270 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap malformed-line: 1 gap(s), 1 excluded request(s)

DIAGNOSTICS
malformed-line x1: a complete Codex rollout line is malformed
pending-tail x1: the incomplete final Codex rollout line is pending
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "malformed-line",
        "count": 1,
        "threads": 0,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.0079975"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 7270,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-5c3jz5d8fvjsm2zv4tb8rq28aw",
      "session": "019f0000-0000-7000-8000-001400000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/12/rollout-2026-09-12T03-00-00-019f0000-0000-7000-8000-001400000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/12/rollout-2026-09-12T03-00-00-019f0000-0000-7000-8000-001400000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1900,
        "cache_read": 5100,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 270,
        "reasoning": 100,
        "total": 7270
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0079975"
        },
        "priced_tokens": 7270,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5100,
        "inclusive_input_tokens": 7000
      },
      "first_date": "2026-09-12",
      "last_date": "2026-09-12",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "malformed-line",
      "count": 1,
      "detail": "a complete Codex rollout line is malformed"
    },
    {
      "code": "pending-tail",
      "count": 1,
      "detail": "the incomplete final Codex rollout line is pending"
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
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-12  2026-09-12         2   7,270  72.9%  $0.0080
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -------  -------
TOTAL (1)                                                                    2   7,270  72.9%  $0.0080  partial

COST (list-price estimate)
Estimate  $0.0080
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (7,270 / 7,270 tokens, 100.0%)

COVERAGE
Status partial (unobserved-gap)  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
Gap malformed-line: 1 gap(s), 1 excluded request(s)

DIAGNOSTICS
malformed-line x1: a complete Codex rollout line is malformed
pending-tail x1: the incomplete final Codex rollout line is pending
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
    "complete": false,
    "partial_reasons": [
      "unobserved-gap"
    ],
    "gaps": [
      {
        "reason": "malformed-line",
        "count": 1,
        "threads": 0,
        "excluded_requests": 1,
        "excluded_tokens": {}
      }
    ],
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
      "USD": "0.0079975"
    },
    "priced_requests": 0,
    "default_assumed_requests": 2,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 7270,
    "unpriced_tokens": 0
  },
  "rows": [
    {
      "thread": "thr-v1-5c3jz5d8fvjsm2zv4tb8rq28aw",
      "session": "019f0000-0000-7000-8000-001400000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "./sessions/2026/09/12/rollout-2026-09-12T03-00-00-019f0000-0000-7000-8000-001400000001.jsonl",
      "source_paths": [
        "./sessions/2026/09/12/rollout-2026-09-12T03-00-00-019f0000-0000-7000-8000-001400000001.jsonl"
      ],
      "requests": {
        "owned": 2,
        "ambiguous": 0,
        "unknown": 0
      },
      "tokens": {
        "uncached_input": 1900,
        "cache_read": 5100,
        "cache_write": 0,
        "cache_write_unspecified": 0,
        "output": 270,
        "reasoning": 100,
        "total": 7270
      },
      "cost": {
        "known_amounts": {
          "USD": "0.0079975"
        },
        "priced_tokens": 7270,
        "unpriced_tokens": 0,
        "complete": true
      },
      "cache": {
        "requests_with_cache_read": 2,
        "requests_with_cache_write": 0,
        "requests_with_known_cache": 2,
        "requests_with_unknown_cache": 0,
        "cache_read_tokens": 5100,
        "inclusive_input_tokens": 7000
      },
      "first_date": "2026-09-12",
      "last_date": "2026-09-12",
      "undated_requests": 0,
      "partial": false
    }
  ],
  "diagnostics": [
    {
      "code": "malformed-line",
      "count": 1,
      "detail": "a complete Codex rollout line is malformed"
    },
    {
      "code": "pending-tail",
      "count": 1,
      "detail": "the incomplete final Codex rollout line is pending"
    }
  ]
}
? 0
```

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
