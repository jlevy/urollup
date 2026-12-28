---
sandbox: true
path:
  - $UROLLUP_BIN
env:
  CLAUDE_CONFIG_DIR: $GOLDEN_FIXTURES/claude-project/ambiguous-owner
  CODEX_HOME: $GOLDEN_FIXTURES/codex-rollout/ambiguous-owner
  ANTIGRAVITY_APP_DATA_DIR: $GOLDEN_EMPTY_ROOT
  PI_CODING_AGENT_SESSION_DIR: $GOLDEN_EMPTY_ROOT/sessions
---
# Unowned Usage Keeps Its Agent

Both agents’ `ambiguous-owner` fixture cases, read together.
In each, two sessions of one agent both claim one response, so the response has no
single owner, yet its agent is known.
`sessions` keeps one unowned row per agent rather than merging them under an unknown
agent, never guesses a session or project for them, and its rows still add up to the
report’s totals: 6 requests and 30,335 tokens.

## Report Totals

```console
$ urollup report --all --group-by model --timezone UTC
urollup report
Selection all  Scope self  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 4 sessions)
Requests       6 (4 owned, 2 ambiguous, 0 unknown)
Uncached input 6,065
Cache read     22.5K
Cache write    300
Output         1,470
Reasoning      300
Total tokens   30.3K
Averages       5,056 tok/req  $0.04/day  $1.22/M tok

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (30.3K / 30.3K tokens, 100.0%)

CACHE
Requests  6 cache-read  2 cache-write  (6 known / 0 unknown cache)  Read share 77.9%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 6  p50 2,230  p90 12.0K  p99 12.0K  max 12.0K

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
gpt-5.2-codex             3  25.0K   1,300  26.3K    $0.03
claude-sonnet-4-5         3  3,865     170  4,035  $0.0049
-----------------  --------  -----  ------  -----  -------
TOTAL                     6  28.9K   1,470  30.3K    $0.04

DIAGNOSTICS
conflicting-owners x4: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e; proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
? 0
```

## One Unowned Row per Agent

```console
$ urollup sessions --all --timezone UTC
urollup sessions
Selection all  Scope self  Timezone UTC

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
unowned        claude  -        claude-sonnet-4-5  2026-09-05  2026-09-05         1   2,310  89.7%  $0.0026
unowned        codex   -        gpt-5.2-codex      2026-09-05  2026-09-05         1   12.6K  75.0%    $0.02
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1   1,170  89.3%  $0.0015
019f0000…0001  codex   project  gpt-5.2-codex      2026-09-05  2026-09-05         1   8,400  75.0%    $0.01
019f0000…0002  codex   project  gpt-5.2-codex      2026-09-05  2026-09-05         1   5,300  80.0%  $0.0067
00000000…0002  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         1     555  97.1%  $0.0008
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (6)                                                                         6   30.3K  77.9%    $0.04

COST (list-price estimate)
Estimate  $0.04
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  6 priced (6 default-assumed)  0 partial  0 unpriced  (30.3K / 30.3K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

DIAGNOSTICS
conflicting-owners x4: proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e; proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0
? 0
```

In JSON an unowned row has a null `thread` and `session`, no `project`, and its source
agent.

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
      "USD": "0.036945"
    },
    "priced_requests": 0,
    "default_assumed_requests": 6,
    "partially_priced_requests": 0,
    "unpriced_requests": 0,
    "unknown_usage_requests": 0,
    "priced_tokens": 30335,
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
      "thread": "thr-v1-552thqtbre5b2fbhx3xrwcvz1e",
      "session": "00000000-0000-4000-8000-001700000001",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "[GOLDEN_FIXTURES]/claude-project/ambiguous-owner/projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl",
      "source_paths": [
        "[GOLDEN_FIXTURES]/claude-project/ambiguous-owner/projects/-Users-example-project/00000000-0000-4000-8000-001700000001.jsonl"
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
      "thread": "thr-v1-262jyyetjxsmg2wc05d3txhh68",
      "session": "019f0000-0000-7000-8000-001700000001",
      "agent": "codex",
      "project": "project",
      "primary_model": "gpt-5.2-codex",
      "source_path": "[GOLDEN_FIXTURES]/codex-rollout/ambiguous-owner/sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl",
      "source_paths": [
        "[GOLDEN_FIXTURES]/codex-rollout/ambiguous-owner/sessions/2026/09/05/rollout-2026-09-05T03-00-00-019f0000-0000-7000-8000-001700000001.jsonl"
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
      "source_path": "[GOLDEN_FIXTURES]/codex-rollout/ambiguous-owner/sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl",
      "source_paths": [
        "[GOLDEN_FIXTURES]/codex-rollout/ambiguous-owner/sessions/2026/09/05/rollout-2026-09-05T03-00-40-019f0000-0000-7000-8000-001700000002.jsonl"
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
    },
    {
      "thread": "thr-v1-1ctftnp1tgm3qwb85vbdshjahb",
      "session": "00000000-0000-4000-8000-001700000002",
      "agent": "claude",
      "project": "project",
      "primary_model": "claude-sonnet-4-5",
      "source_path": "[GOLDEN_FIXTURES]/claude-project/ambiguous-owner/projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl",
      "source_paths": [
        "[GOLDEN_FIXTURES]/claude-project/ambiguous-owner/projects/-Users-example-project/00000000-0000-4000-8000-001700000002.jsonl"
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
      "count": 4,
      "detail": "proven owners thr-v1-1ctftnp1tgm3qwb85vbdshjahb, thr-v1-552thqtbre5b2fbhx3xrwcvz1e; proven owners thr-v1-262jyyetjxsmg2wc05d3txhh68, thr-v1-4bs081r5c7z8t920qtmrps06f0"
    }
  ]
}
? 0
```

## Exact Session Selection Counts the Shared Response

Exact `--session` selection reads only the selected session’s files, so it never sees
the other session’s claim on the shared response.
Each single-session run below counts that response as the selected session’s own, and
its report shows `Possible 0`, where design §4.2 would report the response as possible
usage (`uro-s71z`). The whole-history rows above give each session only its own
response. These blocks pin today’s behavior, so the fix appears here as a deliberate
diff.

```console
$ urollup sessions --session 00000000-0000-4000-8000-001700000001 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0001  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         2   3,480  89.6%  $0.0041
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   3,480  89.6%  $0.0041

COST (list-price estimate)
Estimate  $0.0041
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (3,480 / 3,480 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

```console
$ urollup sessions --session 00000000-0000-4000-8000-001700000002 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION        AGENT   PROJECT  MODEL              FIRST       LAST        REQUESTS  TOKENS  CACHE     COST  STATUS
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
00000000…0002  claude  project  claude-sonnet-4-5  2026-09-05  2026-09-05         2   2,865  91.1%  $0.0034
-------------  ------  -------  -----------------  ----------  ----------  --------  ------  -----  -------  ------
TOTAL (1)                                                                         2   2,865  91.1%  $0.0034

COST (list-price estimate)
Estimate  $0.0034
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (2,865 / 2,865 tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

```console
$ urollup report --session 00000000-0000-4000-8000-001700000002 --group-by model --timezone UTC
urollup report
Selection session  Scope descendants  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 1 session)
Requests       2
Uncached input 45
Cache read     2,500
Cache write    200
Output         120
Reasoning      -
Total tokens   2,865
Averages       1,433 tok/req  $0.0034/day  $1.20/M tok

COST (list-price estimate)
Estimate  $0.0034
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (2,865 / 2,865 tokens, 100.0%)

CACHE
Requests  2 cache-read  1 cache-write  (2 known / 0 unknown cache)  Read share 91.1%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 515  p90 2,230  p99 2,230  max 2,230

MODEL BREAKDOWN
VALUE              REQUESTS  INPUT  OUTPUT  TOTAL     COST
-----------------  --------  -----  ------  -----  -------
claude-sonnet-4-5         2  2,745     120  2,865  $0.0034
-----------------  --------  -----  ------  -----  -------
TOTAL                     2  2,745     120  2,865  $0.0034
? 0
```

```console
$ urollup sessions --session 019f0000-0000-7000-8000-001700000001 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0001  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   21.0K  75.0%  $0.03
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    2   21.0K  75.0%  $0.03

COST (list-price estimate)
Estimate  $0.03
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (21.0K / 21.0K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

```console
$ urollup sessions --session 019f0000-0000-7000-8000-001700000002 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

SESSION        AGENT  PROJECT  MODEL          FIRST       LAST        REQUESTS  TOKENS  CACHE   COST  STATUS
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
019f0000…0002  codex  project  gpt-5.2-codex  2026-09-05  2026-09-05         2   17.9K  76.5%  $0.02
-------------  -----  -------  -------------  ----------  ----------  --------  ------  -----  -----  ------
TOTAL (1)                                                                    2   17.9K  76.5%  $0.02

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (17.9K / 17.9K tokens, 100.0%)

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0
? 0
```

```console
$ urollup report --session 019f0000-0000-7000-8000-001700000002 --group-by model --timezone UTC
urollup report
Selection session  Scope descendants  Timezone UTC

TOTALS
Period         2026-09-05  (1 active day, 1 session)
Requests       2
Uncached input 4,000
Cache read     13.0K
Cache write    0
Output         900
Reasoning      200
Total tokens   17.9K
Averages       8,950 tok/req  $0.02/day  $1.22/M tok

COST (list-price estimate)
Estimate  $0.02
Table     urollup-2026.12 (reviewed 2026-12-12)
Coverage  2 priced (2 default-assumed)  0 partial  0 unpriced  (17.9K / 17.9K tokens, 100.0%)

CACHE
Requests  2 cache-read  0 cache-write  (2 known / 0 unknown cache)  Read share 76.5%

COVERAGE
Status complete  Copies excluded 0  Limit observations 0
Unresolved 0  Possible 0  Requests without usage 0

REQUEST SIZES (inclusive input tokens)
Count 2  p50 5,000  p90 12.0K  p99 12.0K  max 12.0K

MODEL BREAKDOWN
VALUE          REQUESTS  INPUT  OUTPUT  TOTAL   COST
-------------  --------  -----  ------  -----  -----
gpt-5.2-codex         2  17.0K     900  17.9K  $0.02
-------------  --------  -----  ------  -----  -----
TOTAL                 2  17.0K     900  17.9K  $0.02
? 0
```

Selecting both sessions of one agent restores the ambiguity: the shared response returns
to that agent’s unowned row, and the other agent’s sessions stay out.
These runs print no DIAGNOSTICS section, although `sessions --all` reports
`conflicting-owners` for the same response: exact selection still drops diagnostics
whose subject is a request (`uro-1vg5`), so that fix will also appear here as a diff.

```console
$ urollup sessions --session 00000000-0000-4000-8000-001700000001 --session 00000000-0000-4000-8000-001700000002 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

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

```console
$ urollup sessions --session 019f0000-0000-7000-8000-001700000001 --session 019f0000-0000-7000-8000-001700000002 --timezone UTC
urollup sessions
Selection session  Scope descendants  Timezone UTC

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

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
