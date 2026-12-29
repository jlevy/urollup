#!/usr/bin/env node
// Repeatable, privacy-safe local alpha acceptance runner (`make alpha-accept`).
//
// Inspired by fdu's `stability_pass.py`: runs local release-binary acceptance checks
// against the maintainer's consented local logs and writes an aggregate-only summary
// outside tracked paths (`target/alpha-accept` by default). Never reads local logs
// without explicit opt-in (`--consent` or `CONSENT_LOCAL_LOGS=1`), and never writes
// file paths, session/thread IDs, project names, titles, prompts, or raw diagnostic
// detail strings into its summary files.
//
// Exit codes:
//   0  Every selected step passed
//   1  One or more steps failed
//   2  Missing consent or invalid arguments
//   3  No step failed, but one or more steps were skipped

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const SKIPPED_EXIT = 3;
export const USAGE_EXIT = 2;
export const ALL_STEPS = ["cache-equivalence", "parallel-determinism", "e2e-local", "parity-local"];

export class UsageError extends Error {}

/** Default frozen UTC date (yesterday) so active agent sessions cannot race sequential comparisons. */
export function defaultUntilDate(now = new Date()) {
  return new Date(now.getTime() - 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
}

export function parseArgs(argv) {
  const options = {
    binary: path.join(ROOT, "target", "release", process.platform === "win32" ? "urollup.exe" : "urollup"),
    out: path.join(ROOT, "target", "alpha-accept"),
    consent: false,
    skipE2eLocal: false,
    skipParity: false,
    only: null,
    until: defaultUntilDate(),
    live: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--consent") {
      options.consent = true;
    } else if (arg === "--skip-e2e-local") {
      options.skipE2eLocal = true;
    } else if (arg === "--skip-parity") {
      options.skipParity = true;
    } else if (arg === "--live") {
      options.live = true;
      options.until = null;
    } else if (arg === "--binary" || arg === "--out" || arg === "--only" || arg === "--until") {
      const value = argv[index + 1];
      if (value === undefined || value.startsWith("--")) {
        throw new UsageError(`${arg} requires a value`);
      }
      index += 1;
      if (arg === "--binary") {
        options.binary = path.resolve(value);
      } else if (arg === "--out") {
        options.out = path.resolve(value);
      } else if (arg === "--until") {
        options.until = value;
        options.live = false;
      } else {
        const steps = value.split(",").map((step) => step.trim()).filter(Boolean);
        if (steps.length === 0 || steps.some((step) => !ALL_STEPS.includes(step))) {
          throw new UsageError(`--only must name one or more of: ${ALL_STEPS.join(", ")}`);
        }
        options.only = new Set(steps);
      }
    } else {
      throw new UsageError(`unknown option ${arg}`);
    }
  }
  return options;
}

export function hasConsent(options, env = process.env) {
  return Boolean(options.consent || env.CONSENT_LOCAL_LOGS === "1" || env.UROLLUP_CONSENT_LOCAL_LOGS === "1");
}

/** Sum a urollup `RequestCounts` object (`{ owned, ambiguous, unknown }`). */
export function sumRequestCounts(counts) {
  if (typeof counts === "number") {
    return counts;
  }
  if (!counts || typeof counts !== "object") {
    return 0;
  }
  return Number(counts.owned ?? 0) + Number(counts.ambiguous ?? 0) + Number(counts.unknown ?? 0);
}

/**
 * Extract strictly privacy-safe aggregate metrics from a urollup `ReportDocument` JSON
 * (`schema_version: 2`). Drops all paths, session/thread IDs, project names, titles,
 * prompts, and diagnostic detail text so the written acceptance summary can never leak
 * private log metadata.
 */
export function redactReportSummary(doc) {
  const totals = doc?.totals ?? {};
  const tokens = totals?.tokens ?? {};
  const pricing = doc?.pricing ?? {};
  const coverage = doc?.coverage ?? {};
  const knownAmounts =
    pricing.known_amounts && typeof pricing.known_amounts === "object"
      ? Object.fromEntries(
          Object.entries(pricing.known_amounts)
            .sort(([a], [b]) => a.localeCompare(b))
            .map(([currency, amount]) => [String(currency), String(amount)]),
        )
      : {};
  const diagnostics = Array.isArray(doc?.diagnostics)
    ? doc.diagnostics
        .map((diag) => ({ code: String(diag.code ?? "unknown"), count: Number(diag.count ?? 0) }))
        .sort((a, b) => a.code.localeCompare(b.code))
    : [];
  const agents = Array.isArray(doc?.breakdowns?.agent)
    ? doc.breakdowns.agent
        .map((row) => ({
          agent: String(row.value ?? "unknown"),
          requests: sumRequestCounts(row.requests),
          tokens: Number(row.tokens?.total ?? 0),
        }))
        .sort((a, b) => a.agent.localeCompare(b.agent))
    : [];
  return {
    schema_version: doc?.schema_version ?? null,
    requests: sumRequestCounts(totals.requests),
    requests_owned: Number(totals.requests?.owned ?? 0),
    requests_ambiguous: Number(totals.requests?.ambiguous ?? 0),
    requests_unknown: Number(totals.requests?.unknown ?? 0),
    tokens_total: Number(tokens.total ?? 0),
    known_amounts: knownAmounts,
    cost_usd: knownAmounts.USD ?? null,
    priced_requests: Number(pricing.priced_requests ?? 0),
    default_assumed_requests: Number(pricing.default_assumed_requests ?? 0),
    partially_priced_requests: Number(pricing.partially_priced_requests ?? 0),
    unpriced_requests: Number(pricing.unpriced_requests ?? 0),
    unknown_usage_requests: Number(pricing.unknown_usage_requests ?? 0),
    coverage_complete: Boolean(coverage.complete),
    copies_excluded: Number(coverage.copies_excluded ?? 0),
    diagnostics,
    agents,
  };
}

/** Canonical deep-equal comparison for two JSON values (object-key order independent). */
export function canonicalJson(value) {
  if (Array.isArray(value)) {
    return `[${value.map(canonicalJson).join(",")}]`;
  }
  if (value !== null && typeof value === "object") {
    return `{${Object.keys(value)
      .sort()
      .map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`)
      .join(",")}}`;
  }
  return JSON.stringify(value);
}

/** Compare two JSON reports, ignoring volatile `generated_at` timestamps if present. */
export function stripVolatileFields(doc) {
  if (doc === null || typeof doc !== "object") {
    return doc;
  }
  const clone = structuredClone(doc);
  if (clone.meta && typeof clone.meta === "object") {
    delete clone.meta.generated_at;
  }
  delete clone.generated_at;
  return clone;
}

export function renderSummaryMarkdown(summary) {
  const lines = [
    "# urollup Local Alpha Acceptance Summary",
    "",
    `- **Recorded at:** ${summary.recorded_at}`,
    `- **Binary version:** ${summary.version ?? "(unknown)"}`,
    `- **Overall status:** ${summary.status}`,
    "",
    "## Steps",
    "",
    "| Step | Status | Duration (ms) | Notes |",
    "| --- | --- | ---: | --- |",
    ...summary.steps.map((step) => `| \`${step.name}\` | ${step.status} | ${step.duration_ms} | ${step.detail} |`),
  ];
  if (summary.report_metrics) {
    const m = summary.report_metrics;
    lines.push(
      "",
      "## Aggregate Metrics (Privacy-Redacted)",
      "",
      `- **Requests:** ${m.requests} (owned=${m.requests_owned}, ambiguous=${m.requests_ambiguous}, unknown=${m.requests_unknown})`,
      `- **Total tokens:** ${m.tokens_total}`,
      `- **Known list-price amounts:** ${Object.keys(m.known_amounts).length === 0 ? "none" : Object.entries(m.known_amounts).map(([c, v]) => `${c} ${v}`).join(", ")}`,
      `- **Pricing buckets (priced / default-assumed / partial / unpriced / unknown-usage):** ${m.priced_requests} / ${m.default_assumed_requests} / ${m.partially_priced_requests} / ${m.unpriced_requests} / ${m.unknown_usage_requests}`,
      `- **Coverage complete:** ${m.coverage_complete}`,
      `- **Copies excluded:** ${m.copies_excluded}`,
      `- **Diagnostic codes:** ${m.diagnostics.length === 0 ? "none" : m.diagnostics.map((d) => `${d.code}=${d.count}`).join(", ")}`,
    );
  }
  lines.push("");
  return lines.join("\n");
}

function defaultRun(program, args, { env = process.env, cwd = ROOT } = {}) {
  const start = Date.now();
  const result = spawnSync(program, args, { cwd, env, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  return { ...result, durationMs: Date.now() - start };
}

function runJsonCommand(run, binary, args, env) {
  const result = run(binary, args, { env });
  if (result.error || result.status !== 0) {
    throw new Error(`${path.basename(binary)} ${args.join(" ")} failed (${result.error?.message ?? `exit ${result.status}`})`);
  }
  return { doc: JSON.parse(result.stdout), durationMs: result.durationMs };
}

export function runAcceptance(options, { run = defaultRun, env = process.env, tmpdir = os.tmpdir() } = {}) {
  if (!hasConsent(options, env)) {
    throw new UsageError(
      "alpha-accept reads your default local agent logs; pass --consent or set CONSENT_LOCAL_LOGS=1",
    );
  }
  const want = (step) => !options.only || options.only.has(step);
  const versionRun = run(options.binary, ["--version"], { env });
  const version = versionRun.status === 0 ? (versionRun.stdout ?? "").trim() : null;
  if (!version) {
    throw new Error(`could not run ${options.binary} --version (${versionRun.error?.message ?? `exit ${versionRun.status}`})`);
  }

  const steps = [];
  let reportMetrics = null;
  const runStep = (name, skipReason, body) => {
    if (!want(name)) {
      return;
    }
    if (skipReason) {
      steps.push({ name, status: "skipped", duration_ms: 0, detail: skipReason });
      return;
    }
    const start = Date.now();
    try {
      const detail = body();
      steps.push({ name, status: "passed", duration_ms: Date.now() - start, detail });
    } catch (error) {
      steps.push({ name, status: "failed", duration_ms: Date.now() - start, detail: error.message });
    }
  };

  const untilArgs = options.until && !options.live ? ["--until", options.until] : [];

  runStep("cache-equivalence", null, () => {
    const cacheDir = mkdtempSync(path.join(tmpdir, "urollup-alpha-cache-"));
    try {
      const cachedEnv = { ...env, NO_COLOR: "1", UROLLUP_CACHE_DIR: cacheDir };
      const mismatches = [];
      for (const command of ["report", "daily", "sessions"]) {
        const baseArgs = [command, "--all", ...untilArgs, "--format", "json", "--timezone", "UTC"];
        // Cold run warms the isolated cache; warm run exercises cached reads.
        runJsonCommand(run, options.binary, baseArgs, cachedEnv);
        const warm = runJsonCommand(run, options.binary, baseArgs, cachedEnv);
        const uncached = runJsonCommand(run, options.binary, [...baseArgs, "--no-cache"], cachedEnv);
        if (command === "report") {
          reportMetrics = redactReportSummary(uncached.doc);
        }
        if (canonicalJson(stripVolatileFields(warm.doc)) !== canonicalJson(stripVolatileFields(uncached.doc))) {
          mismatches.push(command);
        }
      }
      if (mismatches.length > 0) {
        throw new Error(`warm-cache vs --no-cache diverged for: ${mismatches.join(", ")}`);
      }
      return `warm cache matched --no-cache across report, daily, and sessions${options.until && !options.live ? ` (--until ${options.until})` : ""}`;
    } finally {
      rmSync(cacheDir, { recursive: true, force: true });
    }
  });

  runStep("parallel-determinism", null, () => {
    const singleEnv = { ...env, NO_COLOR: "1", UROLLUP_JOBS: "1" };
    const parallelEnv = { ...env, NO_COLOR: "1" };
    delete parallelEnv.UROLLUP_JOBS;
    const args = ["report", "--all", ...untilArgs, "--format", "json", "--timezone", "UTC", "--no-cache"];
    const single = runJsonCommand(run, options.binary, args, singleEnv);
    const parallel = runJsonCommand(run, options.binary, args, parallelEnv);
    if (!reportMetrics) {
      reportMetrics = redactReportSummary(parallel.doc);
    }
    if (canonicalJson(stripVolatileFields(single.doc)) !== canonicalJson(stripVolatileFields(parallel.doc))) {
      throw new Error("report with UROLLUP_JOBS=1 diverged from default parallel workers");
    }
    return `report with UROLLUP_JOBS=1 matched default parallel workers exactly${options.until && !options.live ? ` (--until ${options.until})` : ""}`;
  });

  runStep("e2e-local", options.skipE2eLocal ? "skipped by --skip-e2e-local" : null, () => {
    const result = run("make", ["e2e-local", "CONSENT_LOCAL_LOGS=1"], { env: { ...env, CONSENT_LOCAL_LOGS: "1" } });
    if (result.error || result.status !== 0) {
      throw new Error(`make e2e-local failed (${result.error?.message ?? `exit ${result.status}`})`);
    }
    return "make e2e-local passed";
  });

  runStep("parity-local", options.skipParity ? "skipped by --skip-parity" : null, () => {
    const result = run("make", ["parity-local", "CONSENT_LOCAL_LOGS=1"], { env: { ...env, CONSENT_LOCAL_LOGS: "1" } });
    if (result.error || result.status !== 0) {
      throw new Error(`make parity-local failed (${result.error?.message ?? `exit ${result.status}`})`);
    }
    return "make parity-local passed";
  });

  const failed = steps.some((step) => step.status === "failed");
  const skipped = steps.some((step) => step.status === "skipped");
  const status = failed ? "failed" : skipped ? "incomplete" : "passed";
  const exitCode = failed ? 1 : skipped ? SKIPPED_EXIT : 0;
  const summary = {
    schema: "urollup-alpha-acceptance/v1",
    recorded_at: new Date().toISOString(),
    version,
    status,
    steps,
    report_metrics: reportMetrics,
  };
  mkdirSync(options.out, { recursive: true });
  writeFileSync(path.join(options.out, "acceptance-summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
  writeFileSync(path.join(options.out, "acceptance-summary.md"), renderSummaryMarkdown(summary));
  return { summary, exitCode };
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (!existsSync(options.binary) && hasConsent(options)) {
    throw new Error(`release binary not found at ${options.binary}; build it with cargo build --locked --release -p urollup`);
  }
  const { summary, exitCode } = runAcceptance(options);
  for (const step of summary.steps) {
    const label = step.status === "passed" ? "ok  " : step.status === "skipped" ? "SKIP" : "FAIL";
    console.log(`${label}  ${step.name} (${step.duration_ms}ms): ${step.detail}`);
  }
  console.log(`alpha-accept: ${summary.status} (summary written to ${options.out})`);
  process.exitCode = exitCode;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    main();
  } catch (error) {
    console.error(`alpha-accept: ${error.message}`);
    process.exitCode = error instanceof UsageError ? USAGE_EXIT : 1;
  }
}
