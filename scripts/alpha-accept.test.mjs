import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  SKIPPED_EXIT,
  USAGE_EXIT,
  UsageError,
  hasConsent,
  parseArgs,
  redactReportSummary,
  runAcceptance,
} from "./alpha-accept.mjs";

const SCRIPT = path.join(path.dirname(fileURLToPath(import.meta.url)), "alpha-accept.mjs");

function sampleReport({ requests = 12, tokens = 12345, generatedAt = "2026-12-28T10:00:00Z" } = {}) {
  return {
    schema_version: 2,
    generated_at: generatedAt,
    totals: {
      requests: { owned: requests - 1, ambiguous: 1, unknown: 0 },
      tokens: { total: tokens },
    },
    pricing: {
      table: "urollup-2026.12",
      known_amounts: { USD: "1.250000" },
      priced_requests: requests - 2,
      default_assumed_requests: 2,
      partially_priced_requests: 0,
      unpriced_requests: 0,
      unknown_usage_requests: 0,
    },
    coverage: { complete: true, copies_excluded: 3 },
    breakdowns: {
      agent: [
        { group: "agent", value: "codex", requests: { owned: 5, ambiguous: 0, unknown: 0 }, tokens: { total: 5000 } },
        { group: "agent", value: "claude", requests: { owned: 6, ambiguous: 1, unknown: 0 }, tokens: { total: 7345 } },
      ],
      project: [
        { group: "project", value: "secret-private-repo", requests: { owned: requests, ambiguous: 0, unknown: 0 }, tokens: { total: tokens } },
      ],
    },
    diagnostics: [
      {
        code: "source-incomplete",
        count: 1,
        detail: "could not read /Users/private-user/.codex/archived_sessions/secret.jsonl",
      },
    ],
    rows: [
      {
        session: "sess-private-uuid-999",
        thread: "thr-v1-private",
        project: "secret-private-repo",
        source_path: "/Users/private-user/.claude/projects/-Users-private-user/sess.jsonl",
        title: "Super secret prompt title",
        first_prompt: "Never leak this prompt text",
      },
    ],
  };
}

test("alpha-accept refuses to run without explicit local-log consent", () => {
  const dir = mkdtempSync(path.join(tmpdir(), "urollup-alpha-noconsent-"));
  try {
    assert.equal(hasConsent({ consent: false }, {}), false);
    assert.equal(hasConsent({ consent: true }, {}), true);
    assert.equal(hasConsent({ consent: false }, { CONSENT_LOCAL_LOGS: "1" }), true);
    assert.throws(
      () => runAcceptance({ binary: "/fake/urollup", out: dir, consent: false, skipE2eLocal: false, skipParity: false, only: null }, { env: {} }),
      UsageError,
    );
    const cli = spawnSync(process.execPath, [SCRIPT, "--out", dir], { env: { PATH: process.env.PATH }, encoding: "utf8" });
    assert.equal(cli.status, USAGE_EXIT);
    assert.match(cli.stderr, /CONSENT_LOCAL_LOGS=1/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parseArgs validates --only step names, --until/--live, and required option values", () => {
  const parsed = parseArgs(["--consent", "--skip-parity", "--until", "2026-12-27", "--only", "cache-equivalence,parallel-determinism"]);
  assert.equal(parsed.consent, true);
  assert.equal(parsed.skipParity, true);
  assert.equal(parsed.until, "2026-12-27");
  assert.equal(parsed.live, false);
  assert.deepEqual([...parsed.only], ["cache-equivalence", "parallel-determinism"]);
  const live = parseArgs(["--consent", "--live"]);
  assert.equal(live.live, true);
  assert.equal(live.until, null);
  assert.throws(() => parseArgs(["--only", "nonexistent"]), UsageError);
  assert.throws(() => parseArgs(["--out"]), UsageError);
  assert.throws(() => parseArgs(["--until"]), UsageError);
  assert.throws(() => parseArgs(["--unknown"]), UsageError);
});

test("redactReportSummary strips all paths, IDs, projects, titles, prompts and raw diagnostic details", () => {
  const summary = redactReportSummary(sampleReport());
  const text = JSON.stringify(summary);
  assert.equal(summary.requests, 12);
  assert.equal(summary.requests_owned, 11);
  assert.equal(summary.requests_ambiguous, 1);
  assert.equal(summary.requests_unknown, 0);
  assert.equal(summary.tokens_total, 12345);
  assert.equal(summary.cost_usd, "1.250000");
  assert.deepEqual(summary.known_amounts, { USD: "1.250000" });
  assert.equal(summary.priced_requests, 10);
  assert.equal(summary.default_assumed_requests, 2);
  assert.deepEqual(summary.diagnostics, [{ code: "source-incomplete", count: 1 }]);
  assert.deepEqual(summary.agents, [
    { agent: "claude", requests: 7, tokens: 7345 },
    { agent: "codex", requests: 5, tokens: 5000 },
  ]);
  for (const forbidden of [
    "private-user",
    "secret-private-repo",
    "sess-private-uuid-999",
    "thr-v1-private",
    "Super secret prompt title",
    "Never leak this prompt text",
    "archived_sessions",
  ]) {
    assert.ok(!text.includes(forbidden), `redacted summary must not contain ${forbidden}`);
  }
});

test("runAcceptance passes when warm cache, parallelism, e2e-local and parity-local agree, and redacts written files", () => {
  const out = mkdtempSync(path.join(tmpdir(), "urollup-alpha-pass-"));
  try {
    let callCount = 0;
    const parallelEnvs = [];
    const run = (program, args, { env } = {}) => {
      callCount += 1;
      if (args[0] === "--version") {
        return { status: 0, stdout: "urollup 0.1.0\n", stderr: "", durationMs: 2 };
      }
      if (program === "make") {
        return { status: 0, stdout: "ok\n", stderr: "", durationMs: 10 };
      }
      assert.ok(!args.includes("--jobs"), "urollup uses UROLLUP_JOBS env var, never --jobs CLI flag");
      if (args[0] === "report" && args.includes("--no-cache") && !env?.UROLLUP_CACHE_DIR) {
        assert.ok(args.includes("--until") && args.includes("2026-12-27"), "frozen --until window is forwarded");
        parallelEnvs.push(env?.UROLLUP_JOBS);
      }
      // Vary generated_at between calls to confirm volatile fields are ignored.
      return {
        status: 0,
        stdout: JSON.stringify(sampleReport({ generatedAt: `2026-12-28T10:00:0${callCount}Z` })),
        stderr: "",
        durationMs: 5,
      };
    };
    const { summary, exitCode } = runAcceptance(
      { binary: "/fake/urollup", out, consent: true, skipE2eLocal: false, skipParity: false, only: null, until: "2026-12-27", live: false },
      { run, env: { UROLLUP_JOBS: "1" } },
    );
    assert.equal(exitCode, 0);
    assert.deepEqual(parallelEnvs, ["1", undefined], "parallel-determinism compares UROLLUP_JOBS=1 against unset UROLLUP_JOBS");
    assert.equal(summary.status, "passed");
    assert.equal(summary.steps.length, 4);
    assert.ok(summary.steps.every((step) => step.status === "passed"));
    assert.ok(existsSync(path.join(out, "acceptance-summary.json")));
    assert.ok(existsSync(path.join(out, "acceptance-summary.md")));
    const written = readFileSync(path.join(out, "acceptance-summary.json"), "utf8") + readFileSync(path.join(out, "acceptance-summary.md"), "utf8");
    assert.ok(!written.includes("secret-private-repo"));
    assert.ok(!written.includes("private-user"));
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});

test("runAcceptance returns exit 3 when a step is skipped and exit 1 on cache or determinism divergence", () => {
  const out = mkdtempSync(path.join(tmpdir(), "urollup-alpha-edge-"));
  try {
    const okRun = (program, args) => {
      if (args[0] === "--version") {
        return { status: 0, stdout: "urollup 0.1.0\n", stderr: "", durationMs: 1 };
      }
      if (program === "make") {
        return { status: 0, stdout: "", stderr: "", durationMs: 1 };
      }
      return { status: 0, stdout: JSON.stringify(sampleReport()), stderr: "", durationMs: 1 };
    };
    const skipped = runAcceptance(
      { binary: "/fake/urollup", out, consent: true, skipE2eLocal: false, skipParity: true, only: null },
      { run: okRun, env: {} },
    );
    assert.equal(skipped.exitCode, SKIPPED_EXIT);
    assert.equal(skipped.summary.status, "incomplete");
    assert.equal(skipped.summary.steps.find((step) => step.name === "parity-local").status, "skipped");

    const divergingRun = (program, args, { env } = {}) => {
      if (args[0] === "--version") {
        return { status: 0, stdout: "urollup 0.1.0\n", stderr: "", durationMs: 1 };
      }
      if (args.includes("--no-cache") && args.includes("daily")) {
        return { status: 0, stdout: JSON.stringify(sampleReport({ tokens: 99999 })), stderr: "", durationMs: 1 };
      }
      if (env?.UROLLUP_JOBS === "1") {
        return { status: 0, stdout: JSON.stringify(sampleReport({ requests: 99 })), stderr: "", durationMs: 1 };
      }
      return { status: 0, stdout: JSON.stringify(sampleReport()), stderr: "", durationMs: 1 };
    };
    const failed = runAcceptance(
      { binary: "/fake/urollup", out, consent: true, skipE2eLocal: true, skipParity: true, only: null },
      { run: divergingRun, env: {} },
    );
    assert.equal(failed.exitCode, 1);
    assert.equal(failed.summary.status, "failed");
    assert.match(failed.summary.steps.find((step) => step.name === "cache-equivalence").detail, /diverged for: daily/);
    assert.match(failed.summary.steps.find((step) => step.name === "parallel-determinism").detail, /UROLLUP_JOBS=1 diverged/);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});
