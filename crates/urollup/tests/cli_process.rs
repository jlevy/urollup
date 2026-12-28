//! Process-level exit and stream contract for the built `urollup` binary.
//!
//! The unit tests in `src/cli.rs` cover stream and exit classification through injected
//! writers; these tests prove `main` carries that classification to the real process
//! status. They run without Node, so every `cargo test` platform checks them.

use std::process::{Command, Output};

fn urollup(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .expect("the urollup binary runs")
}

fn urollup_without_color_environment(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(args)
        .env_remove("NO_COLOR")
        .env_remove("FORCE_COLOR")
        .output()
        .expect("the urollup binary runs")
}

#[test]
fn version_exits_zero_on_stdout() {
    let output = urollup(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("urollup {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn report_command_help_exits_zero_on_stdout() {
    for command in ["report", "daily", "sessions"] {
        let output = urollup(&[command, "--help"]);
        assert_eq!(output.status.code(), Some(0), "{command}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("--format"), "{command}");
        assert!(stdout.contains("--max-ram"), "{command}");
        assert!(stdout.contains("--max-rows"), "{command}");
        assert!(stdout.contains("stricter"), "{command}");
        assert!(output.stderr.is_empty(), "{command}");
    }
}

#[test]
fn explicit_color_controls_real_process_help() {
    let colored = urollup_without_color_environment(&["--color", "always", "--help"]);
    assert!(colored.status.success());
    assert!(colored.stdout.windows(2).any(|bytes| bytes == b"\x1b["));
    assert!(colored.stderr.is_empty());

    let plain = urollup_without_color_environment(&["--color", "never", "--help"]);
    assert!(plain.status.success());
    assert!(!plain.stdout.windows(2).any(|bytes| bytes == b"\x1b["));
    assert!(plain.stderr.is_empty());
}

#[test]
fn usage_errors_exit_two() {
    assert_eq!(urollup(&["--no-such-flag"]).status.code(), Some(2));
    let bare = urollup(&[]);
    assert_eq!(bare.status.code(), Some(2));
    assert!(bare.stdout.is_empty());
    // Run through a full path, as here, the usage line still names `urollup` rather than
    // `urollup.exe` or the path, so CLI goldens hold on every platform.
    let stderr = String::from_utf8_lossy(&bare.stderr);
    assert!(stderr.contains("Usage: urollup [OPTIONS] <COMMAND>"), "{stderr}");
}

/// A JSON report over a multi-source fixture with only `variable` of the urollup tuning
/// variables set, to `value`.
fn fixture_report(variable: &str, value: &str) -> Output {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/workflow-subagents"
    );
    Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--source", source, "--no-default-sources", "--format", "json"])
        .env("NO_COLOR", "1")
        .env_remove("UROLLUP_JOBS")
        .env_remove("UROLLUP_STATS")
        .env_remove("UROLLUP_MAX_RAM")
        .env(variable, value)
        .output()
        .expect("the urollup binary runs")
}

#[test]
fn jobs_variable_sets_workers_without_changing_output() {
    let one = fixture_report("UROLLUP_JOBS", "1");
    assert_eq!(one.status.code(), Some(0), "{}", String::from_utf8_lossy(&one.stderr));
    assert!(!one.stdout.is_empty());
    for jobs in ["2", "8"] {
        let parallel = fixture_report("UROLLUP_JOBS", jobs);
        assert_eq!(parallel.status.code(), Some(0), "UROLLUP_JOBS={jobs}");
        assert_eq!(parallel.stdout, one.stdout, "UROLLUP_JOBS={jobs}");
    }
}

#[test]
fn invalid_jobs_variable_is_a_usage_error() {
    for jobs in ["0", "many"] {
        let output = fixture_report("UROLLUP_JOBS", jobs);
        assert_eq!(output.status.code(), Some(2), "UROLLUP_JOBS={jobs}");
        assert!(output.stdout.is_empty(), "UROLLUP_JOBS={jobs}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("UROLLUP_JOBS must be a whole number"), "{stderr}");
    }
}

#[test]
fn stats_variable_writes_privacy_safe_stats_to_stderr_only() {
    let plain = fixture_report("UROLLUP_STATS", "0");
    assert_eq!(plain.status.code(), Some(0), "{}", String::from_utf8_lossy(&plain.stderr));
    assert!(plain.stderr.is_empty());

    let with_stats = fixture_report("UROLLUP_STATS", "1");
    assert_eq!(with_stats.status.code(), Some(0));
    assert_eq!(with_stats.stdout, plain.stdout, "stats never change stdout");
    let stderr = String::from_utf8(with_stats.stderr).expect("stats are UTF-8");
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(lines.iter().all(|line| line.starts_with("stats: ")), "{stderr}");
    for expected in [
        "stats: workers=",
        "stats: phase=discovery seconds=",
        "stats: phase=claude_ingest seconds=",
        "stats: phase=codex_ingest seconds=",
        "stats: phase=session_index seconds=",
        "stats: phase=query_render seconds=",
        "stats: agent=claude sources=",
        "stats: agent=codex sources=0 observations=0 requests=0 ",
        "stats: total seconds=",
    ] {
        assert!(lines.iter().any(|line| line.starts_with(expected)), "no {expected:?}: {stderr}");
    }
    // Only names, numbers and `key=value` pairs: no path, analytical ID or model name.
    assert!(stderr.chars().all(|c| c.is_ascii_alphanumeric() || " :=._\n".contains(c)), "{stderr}");
    for private in ["workflow", "thr-", "src-", "req-", "claude-", "fixtures"] {
        assert!(!stderr.contains(private), "{private}: {stderr}");
    }
}

#[test]
fn tiny_max_rows_exits_one_with_a_capacity_diagnostic() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/workflow-subagents"
    );
    for (ram, observations, maximum, label) in
        [(None, 2, 1, "1 rows"), (Some("1G"), 2, 1, "1 rows"), (Some("256B"), 2, 1, "256 bytes")]
    {
        let mut command = Command::new(env!("CARGO_BIN_EXE_urollup"));
        command.args([
            "report",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "json",
            "--max-rows",
            if ram == Some("256B") { "10" } else { "1" },
        ]);
        if let Some(ram) = ram {
            command.args(["--max-ram", ram]);
        }
        let output = command
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_JOBS")
            .env_remove("UROLLUP_STATS")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("the urollup binary runs");
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "error: {observations} request observations exceed the reconciliation capacity of {maximum} compact rows ({label}); raise --max-ram / --max-rows or pass narrower --source roots with --no-default-sources\n"
            ),
        );
    }
    // Zero-row budgets (`--max-rows 0` and `--max-ram 1B`) are usage errors (`uro-r55i`).
    for bad in [&["--max-rows", "0"][..], &["--max-ram", "1B"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(["report", "--source", source, "--no-default-sources", "--format", "json"])
            .args(bad)
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("the urollup binary runs");
        assert_eq!(output.status.code(), Some(2), "expected usage error for {bad:?}");
    }
}

#[test]
fn invalid_max_ram_variable_is_a_usage_error() {
    let output = fixture_report("UROLLUP_MAX_RAM", "many");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("UROLLUP_MAX_RAM is invalid"), "{stderr}");
}

#[test]
fn invalid_stats_variable_is_a_usage_error() {
    for value in ["2", "yes"] {
        let output = fixture_report("UROLLUP_STATS", value);
        assert_eq!(output.status.code(), Some(2), "UROLLUP_STATS={value}");
        assert!(output.stdout.is_empty(), "UROLLUP_STATS={value}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.starts_with("error: UROLLUP_STATS must be 1"), "{stderr}");
    }
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn percent_budget_works_without_helper_programs_and_keeps_home_untouched() {
    let home = tempfile::tempdir().expect("isolated HOME");
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/workflow-subagents"
    );
    // An explicit percent requires real RAM discovery: falling back to 2 GiB would
    // fail this command. No shell/helper executable is available through PATH.
    let output = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--source",
            source,
            "--no-default-sources",
            "--no-cache",
            "--format",
            "json",
            "--max-ram",
            "25%",
        ])
        .env("PATH", home.path())
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("APPDATA", home.path())
        .env("LOCALAPPDATA", home.path())
        .env("NO_COLOR", "1")
        .env_remove("UROLLUP_JOBS")
        .env_remove("UROLLUP_STATS")
        .env_remove("UROLLUP_MAX_RAM")
        .output()
        .expect("the urollup binary runs");
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(!output.stdout.is_empty());
    assert_eq!(std::fs::read_dir(home.path()).expect("HOME remains readable").count(), 0);
}

/// Copies a fixture case, storing each `.jsonl` file as `.jsonl<suffix>` encoded by
/// `encode` and every other file, such as a subagent's `.meta.json`, unchanged.
fn copy_compressed(
    case: &std::path::Path,
    destination: &std::path::Path,
    suffix: &str,
    encode: fn(&[u8]) -> Vec<u8>,
) {
    let mut pending = vec![case.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("fixture directory is readable") {
            let path = entry.expect("fixture entry is readable").path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let mut target =
                destination.join(path.strip_prefix(case).expect("file is under its case"));
            std::fs::create_dir_all(target.parent().expect("target has a parent"))
                .expect("target directory is writable");
            let mut contents = std::fs::read(&path).expect("fixture file is readable");
            if path.extension().is_some_and(|extension| extension == "jsonl") {
                let name = format!(
                    "{}{suffix}",
                    target.file_name().expect("fixture file has a name").to_string_lossy()
                );
                target.set_file_name(name);
                contents = encode(&contents);
            }
            std::fs::write(target, contents).expect("copy is writable");
        }
    }
}

fn gzip(contents: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(contents).expect("gzip encodes in memory");
    encoder.finish().expect("gzip finishes in memory")
}

fn zstd(contents: &[u8]) -> Vec<u8> {
    zstd::stream::encode_all(contents, 3).expect("zstd encodes in memory")
}

fn json_view(args: &[&str], source: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(args)
        .arg("--source")
        .arg(source)
        .args(["--no-default-sources", "--format", "json", "--timezone", "UTC"])
        .env("NO_COLOR", "1")
        .env_remove("UROLLUP_STATS")
        .output()
        .expect("the urollup binary runs")
}

#[test]
fn gzip_and_zstd_logs_report_exactly_like_plain_logs() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    for case in ["claude-project/workflow-subagents", "codex-rollout/legacy-subagent-prefix"] {
        let plain = fixtures.join(case);
        for (suffix, encode) in [(".gz", gzip as fn(&[u8]) -> Vec<u8>), (".zst", zstd)] {
            let copy = tempfile::tempdir().expect("temporary directory is created");
            copy_compressed(&plain, copy.path(), suffix, encode);
            for view in [&["report", "--all"][..], &["daily", "--all"], &["sessions", "--all"]] {
                let expected = json_view(view, &plain);
                assert_eq!(expected.status.code(), Some(0), "{case} {view:?}");
                let actual = json_view(view, copy.path());
                assert_eq!(
                    actual.status.code(),
                    Some(0),
                    "{case}{suffix} {view:?}: {}",
                    String::from_utf8_lossy(&actual.stderr)
                );
                if view[0] == "sessions" {
                    let normalize_paths = |raw: &[u8], root: &std::path::Path, ext: &str| {
                        let mut doc: serde_json::Value =
                            serde_json::from_slice(raw).expect("sessions json");
                        let root_str = root.to_string_lossy().replace('\\', "/");
                        for row in doc["rows"].as_array_mut().expect("rows") {
                            if let Some(sp) = row.get_mut("source_path")
                                && let Some(s) = sp.as_str()
                            {
                                let rel = s
                                    .strip_prefix(root_str.as_str())
                                    .expect("source_path under root");
                                let stripped =
                                    rel.strip_suffix(ext).expect("source_path has expected suffix");
                                *sp = serde_json::Value::String(stripped.to_owned());
                            }
                            if let Some(sps) = row.get_mut("source_paths")
                                && let Some(arr) = sps.as_array_mut()
                            {
                                for item in arr {
                                    let s = item.as_str().expect("path string");
                                    let rel = s
                                        .strip_prefix(root_str.as_str())
                                        .expect("source_paths entry under root");
                                    let stripped = rel
                                        .strip_suffix(ext)
                                        .expect("source_paths entry has expected suffix");
                                    *item = serde_json::Value::String(stripped.to_owned());
                                }
                            }
                        }
                        doc
                    };
                    assert_eq!(
                        normalize_paths(&actual.stdout, copy.path(), suffix),
                        normalize_paths(&expected.stdout, &plain, ""),
                        "{case}{suffix} {view:?}"
                    );
                } else {
                    assert_eq!(
                        String::from_utf8_lossy(&actual.stdout),
                        String::from_utf8_lossy(&expected.stdout),
                        "{case}{suffix} {view:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_compressed_transcript_path_selects_its_session() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    let plain = fixtures.join("claude-project/workflow-subagents");
    let copy = tempfile::tempdir().expect("temporary directory is created");
    copy_compressed(&plain, copy.path(), ".gz", gzip);
    let transcript = "projects/-Users-example-project/00000000-0000-4000-8000-001100000001.jsonl";

    let by_plain_path = json_view(
        &[
            "report",
            "--scope",
            "descendants",
            "--session",
            &plain.join(transcript).to_string_lossy(),
        ],
        &plain,
    );
    let by_gzip_path = json_view(
        &[
            "report",
            "--scope",
            "descendants",
            "--session",
            &copy.path().join(format!("{transcript}.gz")).to_string_lossy(),
        ],
        copy.path(),
    );
    assert_eq!(
        by_plain_path.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&by_plain_path.stderr)
    );
    assert_eq!(
        by_gzip_path.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&by_gzip_path.stderr)
    );
    assert_eq!(by_gzip_path.stdout, by_plain_path.stdout);

    // One compressed file named directly is classified and read like its directory.
    let single = json_view(&["report", "--all"], &copy.path().join(format!("{transcript}.gz")));
    assert_eq!(single.status.code(), Some(0), "{}", String::from_utf8_lossy(&single.stderr));
}

#[test]
fn a_damaged_compressed_rollout_is_reported_without_stopping_any_report() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    let clean = fixtures.join("codex-rollout/token-usage-records");
    let copy = tempfile::tempdir().expect("temporary directory is created");
    copy_compressed(&clean, copy.path(), "", <[u8]>::to_vec);
    // An interrupted compressor leaves an empty `.jsonl.gz` for another thread.
    std::fs::write(
        copy.path().join(
            "sessions/2026/09/04/\
             rollout-2026-09-04T10-00-00-019f0000-0000-7000-8000-00ee00000001.jsonl.gz",
        ),
        b"",
    )
    .expect("damaged rollout is writable");
    let parse = |output: &Output| -> serde_json::Value {
        serde_json::from_slice(&output.stdout).expect("the report is JSON")
    };

    for (view, under) in [
        (&["report", "--all"][..], ""),
        (&["report", "--session", "019f0000-0000-7000-8000-000500000001"], ""),
        // A directory without the standard layout is classified by reading its files.
        (&["report", "--all"], "sessions"),
    ] {
        let damaged = json_view(view, &copy.path().join(under));
        assert_eq!(
            damaged.status.code(),
            Some(0),
            "{view:?} {under}: {}",
            String::from_utf8_lossy(&damaged.stderr)
        );
        let report = parse(&damaged);
        assert_eq!(report["coverage"]["complete"], false, "{view:?} {under}");
        let diagnostics = report["diagnostics"].as_array().expect("diagnostics array");
        assert_eq!(diagnostics.len(), 1, "{view:?} {under}: {diagnostics:?}");
        assert_eq!(diagnostics[0]["code"], "source-incomplete", "{view:?} {under}");
        assert_eq!(diagnostics[0]["count"], 1, "{view:?} {under}");
        let detail = diagnostics[0]["detail"].as_str().expect("detail string");
        assert!(
            detail.starts_with(
                "a Codex rollout could not be read completely: incomplete-compressed-frame ("
            ) && detail.contains(
                "rollout-2026-09-04T10-00-00-019f0000-0000-7000-8000-00ee00000001.jsonl.gz"
            ),
            "{view:?} {under}: unexpected detail: {detail}"
        );
        let expected = parse(&json_view(view, &clean.join(under)));
        assert_eq!(report["totals"], expected["totals"], "{view:?} {under}: readable totals");
    }
}

#[test]
fn an_unverifiable_codex_fork_boundary_does_not_stop_the_report() {
    let claude = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/workflow-subagents"
    );
    let codex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/codex-rollout/unverified-fork-boundary"
    );
    let run = |command: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args([command, "--source", claude, "--source", codex, "--no-default-sources"])
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_JOBS")
            .env_remove("UROLLUP_STATS")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("the urollup binary runs");
        assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("JSON output")
    };

    let sessions = run("sessions");
    let agents: Vec<&str> = sessions["rows"]
        .as_array()
        .expect("session rows")
        .iter()
        .filter(|row| row["tokens"]["total"].as_u64().is_some_and(|total| total > 0))
        .filter_map(|row| row["agent"].as_str())
        .collect();
    assert!(agents.contains(&"claude"), "Claude still reports: {agents:?}");
    assert!(agents.contains(&"codex"), "the healthy Codex sessions still report: {agents:?}");

    let report = run("report");
    assert_eq!(report["coverage"]["complete"], serde_json::Value::Bool(false));
    let diagnostic_codes: Vec<&str> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .collect();
    assert!(
        diagnostic_codes.contains(&"codex-history-boundary-unverified"),
        "{diagnostic_codes:?}"
    );
}

#[test]
fn an_inconsistent_codex_record_is_a_gap_beside_a_claude_session() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    let claude = fixtures.join("claude-project/missing-request-id");
    let codex = tempfile::tempdir().expect("temporary directory is created");
    copy_compressed(
        &fixtures.join("codex-rollout/cache-write-input"),
        codex.path(),
        "",
        <[u8]>::to_vec,
    );
    let thread = "019f0000-0000-7000-8000-002200000001";
    let lines = [
        serde_json::json!({"timestamp":"2026-09-21T15:00:00.000Z","type":"session_meta","payload":{"id":thread,"cli_version":"0.154.0","source":"cli","model_provider":"openai"}}),
        // Below its cache reads plus writes, and below its cache reads alone.
        serde_json::json!({"timestamp":"2026-09-21T15:00:10.000Z","type":"token_usage_record","payload":{"thread_id":thread,"response_id":"writes","usage":{"input_tokens":100,"cached_input_tokens":60,"cache_write_input_tokens":50,"output_tokens":5}}}),
        serde_json::json!({"timestamp":"2026-09-21T15:00:20.000Z","type":"token_usage_record","payload":{"thread_id":thread,"response_id":"reads","usage":{"input_tokens":10,"cached_input_tokens":11,"cache_write_input_tokens":0,"output_tokens":1}}}),
        serde_json::json!({"timestamp":"2026-09-21T15:00:30.000Z","type":"token_usage_record","payload":{"thread_id":thread,"response_id":"valid","usage":{"input_tokens":40,"cached_input_tokens":10,"cache_write_input_tokens":0,"output_tokens":4}}}),
    ];
    let bad = codex.path().join("sessions/2026/09/21");
    std::fs::create_dir_all(&bad).expect("rollout directory is created");
    let text = lines.iter().map(serde_json::Value::to_string).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(bad.join(format!("rollout-2026-09-21T08-00-00-{thread}.jsonl")), text)
        .expect("rollout is writable");
    let run = |command: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args([command, "--no-default-sources", "--source"])
            .arg(&claude)
            .arg("--source")
            .arg(codex.path())
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_JOBS")
            .env_remove("UROLLUP_STATS")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("the urollup binary runs");
        assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("complete JSON output")
    };

    let sessions = run("sessions");
    let totals: std::collections::BTreeMap<String, u64> = sessions["rows"]
        .as_array()
        .expect("session rows")
        .iter()
        .filter_map(|row| {
            Some((row["session"].as_str()?.to_owned(), row["tokens"]["total"].as_u64()?))
        })
        .collect();
    let agents: std::collections::BTreeSet<&str> = sessions["rows"]
        .as_array()
        .expect("session rows")
        .iter()
        .filter_map(|row| row["agent"].as_str())
        .collect();
    assert_eq!(agents, ["claude", "codex"].into(), "both agents report");
    assert_eq!(totals.get(thread), Some(&44), "only the consistent record counts: {totals:?}");
    assert_eq!(totals.get("019f0000-0000-7000-8000-002000000001"), Some(&2_810));

    let report = run("report");
    assert_eq!(report["coverage"]["complete"], serde_json::Value::Bool(false));
    assert_eq!(
        report["diagnostics"],
        serde_json::json!([{
            "code": "codex-inclusive-input-underflow",
            "count": 2,
            "detail": format!(
                "Codex input_tokens 100 is below its 60 cached and 50 cache-write tokens at \
                 2026/09/21/rollout-2026-09-21T08-00-00-{thread}.jsonl:2, so that usage is \
                 excluded as a coverage gap; 2 records or counter steps of this rollout are \
                 excluded"
            ),
        }])
    );
}

#[test]
fn require_priced_exits_zero_when_fully_priced_and_three_when_unpriced() {
    let priced_fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/block-record-selection"
    );
    let unpriced_fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/antigravity/planner-and-checkpoint"
    );
    let run = |source: &str| {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args([
                "report",
                "--all",
                "--source",
                source,
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
                "--require-priced",
            ])
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_JOBS")
            .env_remove("UROLLUP_STATS")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("urollup runs")
    };

    let ok = run(priced_fixture);
    assert_eq!(ok.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&ok.stderr));
    let ok_json: serde_json::Value = serde_json::from_slice(&ok.stdout).expect("valid JSON");
    assert!(ok_json["pricing"]["known_amounts"]["USD"].as_str().is_some());

    let unmet = run(unpriced_fixture);
    assert_eq!(
        unmet.status.code(),
        Some(3),
        "unpriced fixture must exit 3 under --require-priced; stderr: {}",
        String::from_utf8_lossy(&unmet.stderr)
    );
    let unmet_json: serde_json::Value =
        serde_json::from_slice(&unmet.stdout).expect("stdout still carries JSON on exit 3");
    assert!(unmet_json["pricing"]["unpriced_requests"].as_u64().unwrap_or(0) > 0);
    assert!(
        String::from_utf8_lossy(&unmet.stderr).contains("pricing coverage unmet"),
        "stderr: {}",
        String::from_utf8_lossy(&unmet.stderr)
    );
}

#[test]
fn agent_and_time_window_flags_filter_and_validate() {
    let claude = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/claude-project/workflow-subagents"
    );
    let codex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/codex-rollout/token-usage-records"
    );
    let antigravity = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/antigravity/planner-and-checkpoint"
    );
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args([
                "sessions",
                "--source",
                claude,
                "--source",
                codex,
                "--source",
                antigravity,
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ])
            .args(extra)
            .env("NO_COLOR", "1")
            .env_remove("UROLLUP_JOBS")
            .env_remove("UROLLUP_STATS")
            .env_remove("UROLLUP_MAX_RAM")
            .output()
            .expect("urollup runs")
    };

    // Single agent filter keeps only that agent.
    let only_codex = run(&["--agent", "codex"]);
    assert_eq!(
        only_codex.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&only_codex.stderr)
    );
    let codex_json: serde_json::Value = serde_json::from_slice(&only_codex.stdout).unwrap();
    assert_eq!(codex_json["query"]["agents"], serde_json::json!(["codex"]));
    let rows = codex_json["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r["agent"] == "codex"));

    // Comma-delimited and repeated --agent filters compose.
    let two = run(&["--agent", "claude,antigravity"]);
    assert_eq!(two.status.code(), Some(0), "{}", String::from_utf8_lossy(&two.stderr));
    let two_json: serde_json::Value = serde_json::from_slice(&two.stdout).unwrap();
    let agents: std::collections::BTreeSet<&str> =
        two_json["rows"].as_array().unwrap().iter().filter_map(|r| r["agent"].as_str()).collect();
    assert_eq!(agents, std::collections::BTreeSet::from(["antigravity", "claude"]));

    // Invalid time range exits 2.
    let bad_range = run(&["--since", "2026-09-10", "--until", "2026-09-01"]);
    assert_eq!(bad_range.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_range.stderr).contains("must be earlier than"));

    // Out-of-range time window produces empty table with helpful hint, and clean JSON.
    let empty_table = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            claude,
            "--no-default-sources",
            "--timezone",
            "UTC",
            "--since",
            "2099-01-01",
        ])
        .env("NO_COLOR", "1")
        .env_remove("UROLLUP_JOBS")
        .env_remove("UROLLUP_STATS")
        .env_remove("UROLLUP_MAX_RAM")
        .output()
        .expect("urollup runs");
    assert_eq!(empty_table.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&empty_table.stdout);
    assert!(
        stdout.contains("No matching sessions or requests found"),
        "expected empty-run hint, got:\n{stdout}"
    );

    // A2: Nested CLAUDE_CODE_SESSION_ID + CODEX_THREAD_ID disambiguates via --current --agent codex,
    // while excluding the only active current agent exits 2 with an explicit message.
    let clear_agent_env = |cmd: &mut Command| {
        for var in [
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_THREAD_ID",
            "CODEX_SESSION_ID",
            "ANTIGRAVITY_CONVERSATION_ID",
            "PI_SESSION_ID",
            "PI_SESSION_FILE",
            "UROLLUP_JOBS",
            "UROLLUP_STATS",
            "UROLLUP_MAX_RAM",
        ] {
            cmd.env_remove(var);
        }
    };

    let mut dis_cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    clear_agent_env(&mut dis_cmd);
    let disambiguated = dis_cmd
        .args([
            "report",
            "--current",
            "--agent",
            "codex",
            "--source",
            claude,
            "--source",
            codex,
            "--no-default-sources",
            "--format",
            "json",
            "--timezone",
            "UTC",
        ])
        .env("NO_COLOR", "1")
        .env("CLAUDE_CODE_SESSION_ID", "00000000-0000-4000-8000-001100000001")
        .env("CODEX_THREAD_ID", "019f0000-0000-7000-8000-000500000001")
        .output()
        .expect("urollup runs");
    assert_eq!(
        disambiguated.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&disambiguated.stderr)
    );
    let dis_json: serde_json::Value = serde_json::from_slice(&disambiguated.stdout).unwrap();
    assert_eq!(dis_json["query"]["agents"], serde_json::json!(["codex"]));
    assert!(dis_json["totals"]["requests"]["owned"].as_u64().unwrap_or(0) > 0);

    let mut excl_cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    clear_agent_env(&mut excl_cmd);
    let excluded = excl_cmd
        .args([
            "report",
            "--current",
            "--agent",
            "codex",
            "--source",
            claude,
            "--no-default-sources",
            "--timezone",
            "UTC",
        ])
        .env("NO_COLOR", "1")
        .env("CLAUDE_CODE_SESSION_ID", "00000000-0000-4000-8000-001100000001")
        .output()
        .expect("urollup runs");
    assert_eq!(excluded.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&excluded.stderr)
            .contains("current session is from claude, which is excluded by --agent"),
        "stderr: {}",
        String::from_utf8_lossy(&excluded.stderr)
    );
}

#[test]
fn yaml_jsonl_and_markdown_formats_work_across_commands_and_suppress_color() {
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../urollup-core/tests/fixtures/claude-project/block-record-selection");
    let source = fixture.to_str().expect("utf-8 path");

    for command in ["report", "daily", "sessions"] {
        for format in ["yaml", "jsonl", "markdown", "md"] {
            let output = Command::new(env!("CARGO_BIN_EXE_urollup"))
                .args([
                    command,
                    "--all",
                    "--source",
                    source,
                    "--no-default-sources",
                    "--format",
                    format,
                    "--color",
                    "always",
                    "--timezone",
                    "UTC",
                ])
                .env("FORCE_COLOR", "1")
                .output()
                .expect("urollup runs");
            assert_eq!(
                output.status.code(),
                Some(0),
                "{command} --format {format} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
            assert!(
                !stdout.contains('\u{1b}'),
                "{command} --format {format} must never emit ANSI escapes"
            );
            match format {
                "yaml" => {
                    assert!(stdout.contains("schema_version: 2\n"), "{stdout}");
                    assert!(stdout.contains("pricing:\n"), "{stdout}");
                    assert!(stdout.contains("coverage:\n"), "{stdout}");
                }
                "jsonl" => {
                    let lines: Vec<serde_json::Value> = stdout
                        .lines()
                        .map(|line| {
                            serde_json::from_str(line)
                                .unwrap_or_else(|e| panic!("invalid jsonl line: {e}\n{line}"))
                        })
                        .collect();
                    assert!(!lines.is_empty());
                    assert_eq!(lines[0]["record"], "summary");
                    assert_eq!(lines[0]["schema_version"], 2);
                }
                "markdown" | "md" => {
                    assert!(stdout.starts_with(&format!("# urollup {command}\n")), "{stdout}");
                    assert!(stdout.contains("| ---"), "{stdout}");
                }
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn visual_text_color_bars_compact_and_no_cost_work_end_to_end() {
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../urollup-core/tests/fixtures/claude-project/block-record-selection");
    let source = fixture.to_str().expect("utf-8 path");

    // `--format text` defaults to 10-cell share bars, emits ANSI under `--color always`, and
    // stays plain under `--color never`.
    let text_plain = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "text",
            "--color",
            "never",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(text_plain.status.code(), Some(0));
    let plain_out = String::from_utf8(text_plain.stdout).unwrap();
    assert!(plain_out.contains("BAR"), "{plain_out}");
    assert!(plain_out.contains("SHARE"), "{plain_out}");
    assert!(plain_out.contains("██████████"), "{plain_out}");
    assert!(!plain_out.contains('\u{1b}'));

    let text_color = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "text",
            "--color",
            "always",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(text_color.status.code(), Some(0));
    let color_out = String::from_utf8(text_color.stdout).unwrap();
    assert!(color_out.contains('\u{1b}'));

    // `--bar-size 0` hides bars even on `--format text`, and `--compact --no-cost` works cleanly.
    let compact = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "text",
            "--bar-size",
            "0",
            "--compact",
            "--no-cost",
            "--color",
            "never",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(compact.status.code(), Some(0));
    let compact_out = String::from_utf8(compact.stdout).unwrap();
    assert!(!compact_out.contains("BAR"), "{compact_out}");
    assert!(!compact_out.contains("Estimate  "), "{compact_out}");
    assert!(compact_out.contains("Coverage  "), "{compact_out}");

    // Piped `--format text` defaults to plain; `FORCE_COLOR=1` enables ANSI; `NO_COLOR=1` disables it.
    let text_forced = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .env("FORCE_COLOR", "1")
        .env_remove("NO_COLOR")
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "text",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(text_forced.status.code(), Some(0));
    assert!(String::from_utf8(text_forced.stdout).unwrap().contains('\u{1b}'));

    let text_no_color = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "1")
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "text",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(text_no_color.status.code(), Some(0));
    assert!(!String::from_utf8(text_no_color.stdout).unwrap().contains('\u{1b}'));

    // `--no-cost` omits `known_amounts` from JSON, JSONL, and YAML while preserving pricing coverage counts,
    // and omits the COST column and Estimate line from Markdown.
    let json_no_cost = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "json",
            "--no-cost",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(json_no_cost.status.code(), Some(0));
    let json_val: serde_json::Value = serde_json::from_slice(&json_no_cost.stdout).unwrap();
    assert!(json_val["pricing"].get("known_amounts").is_none());
    assert!(json_val["pricing"]["priced_tokens"].as_u64().unwrap_or(0) > 0);
    assert!(!String::from_utf8_lossy(&json_no_cost.stdout).contains("\"known_amounts\""));

    let yaml_no_cost = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "yaml",
            "--no-cost",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(yaml_no_cost.status.code(), Some(0));
    let yaml_no_cost_out = String::from_utf8(yaml_no_cost.stdout).unwrap();
    assert!(!yaml_no_cost_out.contains("known_amounts"));
    assert!(yaml_no_cost_out.contains("priced_tokens:"));

    let ndjson_no_cost = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "jsonl",
            "--no-cost",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(ndjson_no_cost.status.code(), Some(0));
    assert!(!String::from_utf8(ndjson_no_cost.stdout).unwrap().contains("known_amounts"));

    let md_no_cost = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            source,
            "--no-default-sources",
            "--format",
            "md",
            "--no-cost",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(md_no_cost.status.code(), Some(0));
    let md_no_cost_out = String::from_utf8(md_no_cost.stdout).unwrap();
    assert!(!md_no_cost_out.contains("| COST |"));
    assert!(!md_no_cost_out.contains("**Estimate:**"));
    assert!(md_no_cost_out.contains("**Coverage:**"));

    // `--no-cost` still enforces `--require-priced` (exit 3 on unpriced data).
    let unpriced_fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../urollup-core/tests/fixtures/antigravity/planner-and-checkpoint"
    );
    let req_priced = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            unpriced_fixture,
            "--no-default-sources",
            "--no-cost",
            "--require-priced",
            "--timezone",
            "UTC",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(req_priced.status.code(), Some(3));

    // Oversized `--bar-size` exits 2 immediately without needing valid session selection.
    let bad_bar = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--no-default-sources", "--bar-size", "9999"])
        .output()
        .expect("urollup runs");
    assert_eq!(bad_bar.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_bar.stderr).contains("--bar-size"));
}

#[test]
fn multi_view_full_report_and_last_and_sessions_top_work_end_to_end() {
    let fixtures =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    let claude = fixtures.join("claude-project/advisor-iterations");
    let codex = fixtures.join("codex-rollout/token-usage-records");
    let antigravity = fixtures.join("antigravity/planner-and-checkpoint");
    let base_sources = [
        "--source",
        claude.to_str().unwrap(),
        "--source",
        codex.to_str().unwrap(),
        "--source",
        antigravity.to_str().unwrap(),
        "--no-default-sources",
        "--timezone",
        "UTC",
    ];

    // Single-command `--full --format text` produces combined totals, breakdowns, daily,
    // and per-agent sections for all three agents with share bars.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--format", "text", "--color", "never"])
        .args(base_sources);
    let text_full = cmd.output().expect("urollup runs");
    assert_eq!(text_full.status.code(), Some(0));
    let text_out = String::from_utf8(text_full.stdout).unwrap();
    assert!(text_out.contains("Views summary,breakdowns,daily,agents"), "{text_out}");
    assert!(text_out.contains("AGENT BREAKDOWN"), "{text_out}");
    assert!(text_out.contains("DAILY"), "{text_out}");
    assert!(text_out.contains("AGENT: CLAUDE"), "{text_out}");
    assert!(text_out.contains("AGENT: CODEX"), "{text_out}");
    assert!(text_out.contains("AGENT: ANTIGRAVITY"), "{text_out}");
    assert!(text_out.contains("BAR"), "{text_out}");
    assert!(text_out.contains('█'), "{text_out}");

    // `--full --format json` carries views, daily, and 3 agents whose tokens conserve totals.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--format", "json"]).args(base_sources);
    let json_full = cmd.output().expect("urollup runs");
    assert_eq!(json_full.status.code(), Some(0));
    let doc: serde_json::Value = serde_json::from_slice(&json_full.stdout).unwrap();
    assert_eq!(doc["views"], serde_json::json!(["summary", "breakdowns", "daily", "agents"]));
    assert!(doc["daily"]["rows"].as_array().is_some_and(|rows| !rows.is_empty()));
    let agents = doc["agents"].as_array().expect("agents array");
    assert_eq!(agents.len(), 3);
    let sum_agent_tokens: u64 =
        agents.iter().map(|a| a["totals"]["tokens"]["total"].as_u64().unwrap_or(0)).sum();
    assert_eq!(sum_agent_tokens, doc["totals"]["tokens"]["total"].as_u64().unwrap_or(0));

    // `--full --format yaml` emits valid YAML including all three agent sections.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--format", "yaml"]).args(base_sources);
    let yaml_full = cmd.output().expect("urollup runs");
    assert_eq!(yaml_full.status.code(), Some(0));
    let yaml_out = String::from_utf8(yaml_full.stdout).unwrap();
    assert!(yaml_out.contains("views:\n"), "{yaml_out}");
    assert!(yaml_out.contains("agents:\n"), "{yaml_out}");
    assert!(yaml_out.contains("agent: claude"), "{yaml_out}");
    assert!(yaml_out.contains("agent: codex"), "{yaml_out}");
    assert!(yaml_out.contains("agent: antigravity"), "{yaml_out}");

    // `--full --format markdown` produces hierarchical Markdown with `## Agent:` sections.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--format", "md"]).args(base_sources);
    let md_full = cmd.output().expect("urollup runs");
    assert_eq!(md_full.status.code(), Some(0));
    let md_out = String::from_utf8(md_full.stdout).unwrap();
    assert!(md_out.contains("## Agent: Claude"), "{md_out}");
    assert!(md_out.contains("## Agent: Codex"), "{md_out}");
    assert!(md_out.contains("## Agent: Antigravity"), "{md_out}");
    assert!(!md_out.contains('\u{1b}'));

    // `--view full,sessions --format jsonl` emits every record kind as valid compact JSON.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--view", "full,sessions", "--format", "jsonl"])
        .args(base_sources);
    let stream_full = cmd.output().expect("urollup runs");
    assert_eq!(stream_full.status.code(), Some(0));
    let stream_out = String::from_utf8(stream_full.stdout).unwrap();
    let records: Vec<serde_json::Value> = stream_out
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid JSONL line"))
        .collect();
    for expected_kind in [
        "summary",
        "breakdown",
        "daily",
        "agent_summary",
        "agent_breakdown",
        "agent_daily",
        "session",
    ] {
        assert!(
            records.iter().any(|rec| rec["record"] == expected_kind),
            "missing record kind {expected_kind}"
        );
    }

    // `daily --last 1` and `sessions --top 1` work end to end.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["daily", "--all", "--last", "1", "--format", "json"]).args(base_sources);
    let daily_last = cmd.output().expect("urollup runs");
    assert_eq!(daily_last.status.code(), Some(0));
    let daily_val: serde_json::Value = serde_json::from_slice(&daily_last.stdout).unwrap();
    assert_eq!(daily_val["rows"].as_array().unwrap().len(), 1);

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["sessions", "--all", "--top", "1", "--color", "never"]).args(base_sources);
    let sessions_top = cmd.output().expect("urollup runs");
    assert_eq!(sessions_top.status.code(), Some(0));
    let sessions_out = String::from_utf8(sessions_top.stdout).unwrap();
    assert!(sessions_out.contains("other ("), "{sessions_out}");

    // `--full` conflicts with `--view` -> exit 2; `--last 0` -> exit 2.
    let conflict = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--full", "--view", "summary", "--no-default-sources"])
        .output()
        .expect("urollup runs");
    assert_eq!(conflict.status.code(), Some(2));

    let bad_last = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["daily", "--all", "--last", "0", "--no-default-sources"])
        .output()
        .expect("urollup runs");
    assert_eq!(bad_last.status.code(), Some(2));

    // `report --last <N>` without a daily-bearing view exits 2 immediately (no silent ignore).
    let report_last_no_daily = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--last", "7", "--no-default-sources"])
        .output()
        .expect("urollup runs");
    assert_eq!(report_last_no_daily.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&report_last_no_daily.stderr).contains("--last"));

    // `--view agents` alone renders only agent sections (no top-level TOTALS).
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--view", "agents", "--color", "never"]).args(base_sources);
    let agents_only = cmd.output().expect("urollup runs");
    assert_eq!(agents_only.status.code(), Some(0));
    let agents_only_out = String::from_utf8(agents_only.stdout).unwrap();
    assert!(agents_only_out.contains("AGENT: CLAUDE"), "{agents_only_out}");
    assert!(agents_only_out.find("AGENT:").unwrap() < agents_only_out.find("TOTALS").unwrap());

    // `--full --no-cost --require-priced` omits `known_amounts` in JSON and still exits 3 on unpriced Antigravity rows.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--no-cost", "--require-priced", "--format", "json"])
        .args(base_sources);
    let full_nocost_req = cmd.output().expect("urollup runs");
    assert_eq!(full_nocost_req.status.code(), Some(3));
    assert!(!String::from_utf8_lossy(&full_nocost_req.stdout).contains("\"known_amounts\""));

    // `--full --since` keeps every day in the window (does not apply the default 14-day cap).
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
    cmd.args(["report", "--all", "--full", "--since", "2020-01-01", "--format", "json"])
        .args(base_sources);
    let full_since = cmd.output().expect("urollup runs");
    assert_eq!(full_since.status.code(), Some(0));
    let full_since_val: serde_json::Value = serde_json::from_slice(&full_since.stdout).unwrap();
    assert_eq!(full_since_val["daily"]["shown_days"], full_since_val["daily"]["total_days"]);
}

#[test]
fn skill_command_prints_and_installs_across_project_user_and_agent_base_scopes() {
    // `urollup skill` prints plain Markdown with version substituted and no ANSI escapes.
    let printed = urollup_without_color_environment(&["--color", "always", "skill"]);
    assert_eq!(printed.status.code(), Some(0), "{}", String::from_utf8_lossy(&printed.stderr));
    assert!(printed.stderr.is_empty());
    let skill_text = String::from_utf8(printed.stdout).expect("skill is UTF-8");
    assert!(skill_text.starts_with("---\nname: urollup\n"), "{skill_text}");
    assert!(skill_text.contains("<!-- generated by urollup"), "{skill_text}");
    assert!(skill_text.contains(&format!("urollup `{}`", env!("CARGO_PKG_VERSION"))));
    assert!(!skill_text.contains("{{VERSION}}"));
    assert!(!skill_text.contains('\u{1b}'));

    // Project scope: running from a nested directory inside a git repo installs at the repo root.
    let sandbox = tempfile::tempdir().expect("tempdir");
    let repo = sandbox.path().join("repo");
    let nested = repo.join("crates").join("sub");
    std::fs::create_dir_all(&nested).expect("nested dir");
    std::fs::create_dir(repo.join(".git")).expect(".git dir");

    let run_in = |dir: &std::path::Path, args: &[&str], home: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .current_dir(dir)
            .args(args)
            .env("NO_COLOR", "1")
            .env("HOME", home)
            .env("USERPROFILE", home)
            .output()
            .expect("urollup skill runs")
    };
    let fake_home = sandbox.path().join("home");
    std::fs::create_dir_all(&fake_home).expect("fake home");

    let project_install = run_in(&nested, &["skill", "--install"], &fake_home);
    assert_eq!(
        project_install.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&project_install.stderr)
    );
    let agents_file = repo.join(".agents/skills/urollup/SKILL.md");
    let claude_file = repo.join(".claude/skills/urollup/SKILL.md");
    assert_eq!(std::fs::read_to_string(&agents_file).unwrap(), skill_text);
    assert_eq!(std::fs::read_to_string(&claude_file).unwrap(), skill_text);

    // Rerunning at project scope is idempotent (`unchanged`).
    let project_rerun = run_in(&repo, &["skill", "--install"], &fake_home);
    assert_eq!(project_rerun.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&project_rerun.stdout),
        "unchanged .agents/skills/urollup/SKILL.md\nunchanged .claude/skills/urollup/SKILL.md\n"
    );

    // User scope (`--install --user`) writes under both `~/.agents` and `~/.claude`.
    let user_install = run_in(&nested, &["skill", "--install", "--user"], &fake_home);
    assert_eq!(
        user_install.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&user_install.stderr)
    );
    let user_agents = fake_home.join(".agents/skills/urollup/SKILL.md");
    let user_claude = fake_home.join(".claude/skills/urollup/SKILL.md");
    assert_eq!(std::fs::read_to_string(&user_agents).unwrap(), skill_text);
    assert_eq!(std::fs::read_to_string(&user_claude).unwrap(), skill_text);

    let user_rerun = run_in(&nested, &["skill", "--install", "--user"], &fake_home);
    assert_eq!(user_rerun.status.code(), Some(0));
    let user_rerun_out = String::from_utf8_lossy(&user_rerun.stdout);
    assert_eq!(user_rerun_out.lines().filter(|line| line.starts_with("unchanged ")).count(), 2);

    // Explicit `--agent-base` writes a single target and refuses foreign SKILL.md with exit 2.
    let custom_base = sandbox.path().join("custom-agent");
    let custom_skill = custom_base.join("skills/urollup/SKILL.md");
    std::fs::create_dir_all(custom_skill.parent().unwrap()).unwrap();
    std::fs::write(&custom_skill, "---\nname: urollup\n---\n# Hand-written\n").unwrap();

    let foreign = run_in(
        &nested,
        &["skill", "--install", "--agent-base", custom_base.to_str().unwrap()],
        &fake_home,
    );
    assert_eq!(foreign.status.code(), Some(2));
    assert!(foreign.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&foreign.stderr).contains("urollup did not generate it"),
        "{}",
        String::from_utf8_lossy(&foreign.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&custom_skill).unwrap(),
        "---\nname: urollup\n---\n# Hand-written\n"
    );

    // Invalid flag combinations exit 2.
    assert_eq!(urollup(&["skill", "--user"]).status.code(), Some(2));
    assert_eq!(urollup(&["skill", "--agent-base", "foo"]).status.code(), Some(2));
    assert_eq!(
        urollup(&["skill", "--install", "--user", "--agent-base", "foo"]).status.code(),
        Some(2)
    );
}

#[test]
fn ux_polish_scaled_tokens_exact_ordering_bars_and_enriched_sessions_work_end_to_end() {
    let fixtures =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../urollup-core/tests/fixtures");
    let claude = fixtures.join("claude-project/advisor-iterations");
    let codex = fixtures.join("codex-rollout/token-usage-records");
    let antigravity = fixtures.join("antigravity/planner-and-checkpoint");
    let base_sources = [
        "--source",
        claude.to_str().unwrap(),
        "--source",
        codex.to_str().unwrap(),
        "--source",
        antigravity.to_str().unwrap(),
        "--no-default-sources",
        "--timezone",
        "UTC",
    ];

    // 1. Default human report uses scaled tokens, analytical breakdown order, smart ACCOUNT
    //    suppression, executive Period/Averages, and compact Requests.
    let scaled_report = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--color", "never"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(scaled_report.status.code(), Some(0));
    let scaled_out = String::from_utf8(scaled_report.stdout).unwrap();
    assert!(scaled_out.contains("Period         "), "{scaled_out}");
    assert!(scaled_out.contains("Averages       "), "{scaled_out}");
    assert!(!scaled_out.contains("ACCOUNT BREAKDOWN"), "{scaled_out}");
    let agent_pos = scaled_out.find("AGENT BREAKDOWN").unwrap();
    let model_pos = scaled_out.find("MODEL BREAKDOWN").unwrap();
    let project_pos = scaled_out.find("PROJECT BREAKDOWN").unwrap();
    let effort_pos = scaled_out.find("EFFORT BREAKDOWN").unwrap();
    assert!(agent_pos < model_pos && model_pos < project_pos && project_pos < effort_pos);
    // Advisor fixture has 413,975 tokens, so combined total (506,825) scales to 506.8K in default human output.
    assert!(scaled_out.contains("506.8K"), "{scaled_out}");

    // 2. `--exact` restores exact comma-separated integers; `--group-by account` forces ACCOUNT.
    let exact_report = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--exact", "--group-by", "account", "--color", "never"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(exact_report.status.code(), Some(0));
    let exact_out = String::from_utf8(exact_report.stdout).unwrap();
    assert!(exact_out.contains("ACCOUNT BREAKDOWN"), "{exact_out}");
    assert!(exact_out.contains("506,825"), "{exact_out}");

    // 3. Markdown respects `--exact` and analytical ordering too; JSON always keeps exact ints and account.
    let md_exact = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--exact", "--format", "md"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(md_exact.status.code(), Some(0));
    let md_out = String::from_utf8(md_exact.stdout).unwrap();
    assert!(md_out.contains("- **Period:** "), "{md_out}");
    assert!(md_out.contains("- **Averages:** "), "{md_out}");
    assert!(md_out.contains("506,825"), "{md_out}");
    assert!(!md_out.contains("## Account Breakdown"), "{md_out}");

    let json_report = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--format", "json"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(json_report.status.code(), Some(0));
    let json_val: serde_json::Value = serde_json::from_slice(&json_report.stdout).unwrap();
    assert_eq!(json_val["totals"]["tokens"]["total"], 506_825);
    assert!(json_val["breakdowns"].get("account").is_some());

    // 4. `daily --format text` peak-scales day bars so the busiest day fills the bar width.
    let daily_text = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["daily", "--all", "--format", "text", "--color", "never"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(daily_text.status.code(), Some(0));
    let daily_out = String::from_utf8(daily_text.stdout).unwrap();
    let day_lines: Vec<&str> = daily_out.lines().filter(|line| line.contains("2026-")).collect();
    assert!(day_lines.len() >= 2, "expected multiple dates:\n{daily_out}");
    assert!(
        day_lines.iter().any(|line| line.contains("██████████")),
        "busiest day must fill peak-scaled bar:\n{daily_out}"
    );

    // 5. `sessions` includes MODEL and CACHE columns in both table and Markdown formats.
    let sessions_table = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["sessions", "--all", "--color", "never"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(sessions_table.status.code(), Some(0));
    let sessions_out = String::from_utf8(sessions_table.stdout).unwrap();
    assert!(sessions_out.contains("MODEL"), "{sessions_out}");
    assert!(sessions_out.contains("CACHE"), "{sessions_out}");
    assert!(sessions_out.contains('%'), "{sessions_out}");

    let sessions_md = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["sessions", "--all", "--format", "md"])
        .args(base_sources)
        .output()
        .expect("urollup runs");
    assert_eq!(sessions_md.status.code(), Some(0));
    let sessions_md_out = String::from_utf8(sessions_md.stdout).unwrap();
    assert!(
        sessions_md_out.contains("| SESSION | AGENT | PROJECT | MODEL | FIRST | LAST | REQUESTS | TOKENS | CACHE | COST | STATUS |"),
        "{sessions_md_out}"
    );

    // 6. `--full` deduplicates top-level DIAGNOSTICS when covered by per-agent sections.
    let unverified = fixtures.join("codex-rollout/unverified-fork-boundary");
    let full_diag = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--full",
            "--source",
            claude.to_str().unwrap(),
            "--source",
            unverified.to_str().unwrap(),
            "--no-default-sources",
            "--timezone",
            "UTC",
            "--color",
            "never",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(full_diag.status.code(), Some(0));
    let full_diag_out = String::from_utf8(full_diag.stdout).unwrap();
    assert!(
        full_diag_out.contains("1 code across 1 agent (see per-agent sections below)"),
        "{full_diag_out}"
    );
}

#[test]
fn project_filter_works_across_commands_and_matches_worktrees_and_subagents() {
    let sandbox = tempfile::tempdir().expect("tempdir");

    // Claude: `squares` main + `squares/packing` subagent + unrelated `other`.
    let claude_root = sandbox.path().join("claude");
    let sq_sub = claude_root.join("projects/-Users-dev-wrk-squares/sess-sq/subagents");
    let oth_dir = claude_root.join("projects/-Users-dev-wrk-other");
    std::fs::create_dir_all(&sq_sub).expect("claude sq dirs");
    std::fs::create_dir_all(&oth_dir).expect("claude oth dir");
    std::fs::write(
        claude_root.join("projects/-Users-dev-wrk-squares/sess-sq.jsonl"),
        r#"{"type":"assistant","uuid":"u1","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"cache_read_input_tokens":50,"output_tokens":25}}}
"#,
    )
    .expect("write claude sq");
    std::fs::write(
        sq_sub.join("agent-sub1.jsonl"),
        r#"{"type":"assistant","uuid":"u2","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares/packing","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":40,"cache_read_input_tokens":10,"output_tokens":15}}}
"#,
    )
    .expect("write claude sub");
    std::fs::write(
        oth_dir.join("sess-oth.jsonl"),
        r#"{"type":"assistant","uuid":"u3","sessionId":"sess-oth","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:02:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":900,"output_tokens":100}}}
"#,
    )
    .expect("write claude oth");

    // Empty `--project` is a usage error (exit 2).
    let empty_err = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--project",
            "  ",
            "--source",
            claude_root.to_str().unwrap(),
            "--no-default-sources",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(empty_err.status.code(), Some(2));

    // `urollup report --project squares` (without `--all`) defaults to `--all`, includes the
    // `squares/packing` subagent (175 + 65 = 240 tokens), and excludes `other` (1000 tokens).
    let report_json = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            claude_root.to_str().unwrap(),
            "--no-default-sources",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(
        report_json.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&report_json.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&report_json.stdout).unwrap();
    assert_eq!(doc["query"]["projects"], serde_json::json!(["squares"]));
    assert_eq!(doc["totals"]["requests"]["owned"], 2);
    assert_eq!(doc["totals"]["tokens"]["total"], 240);

    // Human & Markdown headers show `Projects squares`.
    let report_text = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--project",
            "squares",
            "--format",
            "text",
            "--color",
            "never",
            "--timezone",
            "UTC",
            "--source",
            claude_root.to_str().unwrap(),
            "--no-default-sources",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(report_text.status.code(), Some(0));
    let text_out = String::from_utf8(report_text.stdout).unwrap();
    assert!(text_out.contains("Projects squares"), "{text_out}");

    // Comma-delimited union works on `sessions` and `daily`.
    let sessions_json = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "sessions",
            "--project",
            "squares,other",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            claude_root.to_str().unwrap(),
            "--no-default-sources",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(sessions_json.status.code(), Some(0));
    let sessions_doc: serde_json::Value = serde_json::from_slice(&sessions_json.stdout).unwrap();
    assert_eq!(sessions_doc["query"]["projects"], serde_json::json!(["other", "squares"]));
    assert_eq!(sessions_doc["rows"].as_array().unwrap().len(), 3);

    let daily_json = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "daily",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            claude_root.to_str().unwrap(),
            "--no-default-sources",
        ])
        .output()
        .expect("urollup runs");
    assert_eq!(daily_json.status.code(), Some(0));
    let daily_doc: serde_json::Value = serde_json::from_slice(&daily_json.stdout).unwrap();
    assert_eq!(daily_doc["query"]["projects"], serde_json::json!(["squares"]));
    assert_eq!(daily_doc["rows"].as_array().unwrap().len(), 1);
    assert_eq!(daily_doc["rows"][0]["tokens"]["total"], 240);
}

fn run_json(args: &[&str]) -> (Option<i32>, serde_json::Value, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_urollup")).args(args).output().expect("urollup runs");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let json = if out.status.success() {
        serde_json::from_slice(&out.stdout).expect("valid json stdout")
    } else {
        serde_json::Value::Null
    };
    (out.status.code(), json, stderr)
}

#[test]
fn project_filter_claude_narrowing_matches_unnarrowed_across_cwd_copies_and_forks() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let claude_root = sandbox.path().join("claude");
    let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
    let oth_dir = claude_root.join("projects/-Users-dev-wrk-other");
    let oth_copied_sub = oth_dir.join("sess-oth/subagents");
    std::fs::create_dir_all(&sq_dir).expect("sq dir");
    std::fs::create_dir_all(&oth_copied_sub).expect("oth sub dir");

    // A1.1: Non-project `cwd` (`"/"` and `"C:\\"`) on early lines must NOT abort project peek.
    std::fs::write(
        sq_dir.join("sess-root-cwd.jsonl"),
        concat!(
            r#"{"type":"user","uuid":"u0","sessionId":"sess-root-cwd","cwd":"/","timestamp":"2026-10-23T09:58:00Z"}"#,
            "\n",
            r#"{"type":"user","uuid":"u0b","sessionId":"sess-root-cwd","cwd":"C:\\","timestamp":"2026-10-23T09:59:00Z"}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u1","sessionId":"sess-root-cwd","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":50}}}"#,
            "\n",
        ),
    )
    .expect("write root cwd transcript");

    // A1.2: Main session in `-Users-dev-wrk-squares` + copied subagent under another encoded
    // project directory (`-Users-dev-wrk-other/sess-oth/subagents/`) whose `sessionId` names
    // `sess-sq` and whose `cwd` is a subdirectory `/Users/dev/wrk/squares/packing`.
    std::fs::write(
        sq_dir.join("sess-sq.jsonl"),
        r#"{"type":"assistant","uuid":"u2","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":125,"output_tokens":50}}}
"#,
    )
    .expect("write sq main");
    std::fs::write(
        oth_copied_sub.join("agent-sub1.jsonl"),
        r#"{"type":"assistant","uuid":"u3","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares/packing","timestamp":"2026-10-23T10:02:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":45,"output_tokens":20}}}
"#,
    )
    .expect("write copied subagent");

    // A6: Forked main transcript in `squares` containing a copied foreign-session record from
    // `sess-orig` (whose own transcript belongs to `other`).
    std::fs::write(
        oth_dir.join("sess-orig.jsonl"),
        r#"{"type":"assistant","uuid":"u4","sessionId":"sess-orig","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:03:00Z","message":{"id":"m4","model":"claude-opus-5-5","usage":{"input_tokens":300,"output_tokens":100}}}
"#,
    )
    .expect("write fork origin");
    std::fs::write(
        sq_dir.join("sess-fork.jsonl"),
        concat!(
            r#"{"type":"user","uuid":"u4a","sessionId":"sess-fork","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:03:30Z"}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u4","sessionId":"sess-orig","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:03:00Z","message":{"id":"m4","model":"claude-opus-5-5","usage":{"input_tokens":300,"output_tokens":100}}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u5","sessionId":"sess-fork","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:04:00Z","message":{"id":"m5","model":"claude-opus-5-5","usage":{"input_tokens":60,"output_tokens":40}}}"#,
            "\n",
        ),
    )
    .expect("write fork");

    let src = claude_root.to_str().unwrap();

    // `squares` total must be 150 (sess-root-cwd) + 175 (sess-sq) + 65 (copied subagent) + 100 (sess-fork) = 490.
    let (code, sq_doc, err) = run_json(&[
        "report",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(sq_doc["totals"]["tokens"]["total"], 490);

    // `packing` must be 0 because `agent-sub1` inherits `squares` from `sess-sq`.
    let (code, pack_doc, err) = run_json(&[
        "report",
        "--project",
        "packing",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(pack_doc["totals"]["tokens"]["total"].as_u64().unwrap_or(0), 0);
    assert_eq!(pack_doc["totals"]["requests"]["owned"], 0);

    // A6: `--project squares,unknown` must NOT materialize `sess-orig` (which is in `other`) as
    // a phantom `unknown`-project thread.
    let (code, sq_unk_sessions, err) = run_json(&[
        "sessions",
        "--project",
        "squares,unknown",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let rows = sq_unk_sessions["rows"].as_array().unwrap();
    assert!(
        rows.iter().all(|row| row["project"].as_str() != Some("unknown")),
        "dropped fork origin must never appear as a phantom unknown-project thread: {rows:?}"
    );
    assert_eq!(rows.len(), 4, "expected only the 4 squares threads: {rows:?}");

    // A6 (solo `unknown`): `--project unknown` must also yield 0 rows (no phantom fork origin).
    let (code, unk_sessions, err) = run_json(&[
        "sessions",
        "--project",
        "unknown",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(unk_sessions["rows"].as_array().unwrap().len(), 0);
}

#[test]
fn project_filter_intersects_explicit_session_selectors_without_unknown_selector_error() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let claude_root = sandbox.path().join("claude");
    let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
    let oth_dir = claude_root.join("projects/-Users-dev-wrk-other");
    std::fs::create_dir_all(&sq_dir).expect("sq dir");
    std::fs::create_dir_all(&oth_dir).expect("oth dir");
    std::fs::write(
        sq_dir.join("sess-sq.jsonl"),
        r#"{"type":"assistant","uuid":"u1","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":50}}}
"#,
    )
    .expect("write sq");
    std::fs::write(
        oth_dir.join("sess-oth.jsonl"),
        r#"{"type":"assistant","uuid":"u2","sessionId":"sess-oth","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":100}}}
"#,
    )
    .expect("write oth");

    let src = claude_root.to_str().unwrap();

    // A2: Single non-matching `--session` + `--project` must exit 0 with empty intersection.
    let (code, empty_doc, err) = run_json(&[
        "report",
        "--session",
        "sess-oth",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "valid session in another project must exit 0: {err}");
    assert_eq!(empty_doc["totals"]["tokens"]["total"].as_u64().unwrap_or(0), 0);
    assert_eq!(empty_doc["totals"]["requests"]["owned"], 0);

    // A2: Mixed `--session` (one other, one matching) + `--project` must exit 0 with `sess-sq`.
    let (code, mixed_doc, err) = run_json(&[
        "report",
        "--session",
        "sess-oth",
        "--session",
        "sess-sq",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(mixed_doc["totals"]["tokens"]["total"], 150);
    assert_eq!(mixed_doc["totals"]["requests"]["owned"], 1);
}

#[test]
fn project_filter_antigravity_preserves_parent_families_without_thread_orphan_diagnostics() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let ag_root = sandbox.path().join("antigravity");
    let parent_id = "11111111-1111-4111-8111-000000000201";
    let child_id = "11111111-1111-4111-8111-000000000202";
    for (id, tokens) in [(parent_id, 300), (child_id, 120)] {
        let dir = ag_root.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag brain dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"step_index":0,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-09T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tokens},"cache_read_tokens":0,"output_tokens":30}}
"#
            ),
        )
        .expect("write ag transcript");
    }

    let db = rusqlite::Connection::open(ag_root.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
        (parent_id, "", r#"["file:///Users/dev/wrk/other"]"#, ""),
    )
    .expect("insert parent");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
        (child_id, parent_id, r#"["file:///Users/dev/wrk/squares"]"#, "subagent"),
    )
    .expect("insert child");
    drop(db);

    let src = ag_root.to_str().unwrap();
    let (code, doc, err) = run_json(&[
        "report",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"], 150);
    assert_eq!(
        doc["diagnostics"],
        serde_json::json!([]),
        "retaining connected parent family must prevent spurious thread-orphan diagnostics"
    );
}

#[test]
fn project_filter_with_time_window_omits_out_of_window_zero_token_sessions() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let claude_root = sandbox.path().join("claude");
    let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
    std::fs::create_dir_all(&sq_dir).expect("sq dir");
    std::fs::write(
        sq_dir.join("sess-old.jsonl"),
        r#"{"type":"assistant","uuid":"u1","sessionId":"sess-old","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-01T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":50}}}
"#,
    )
    .expect("write old");
    std::fs::write(
        sq_dir.join("sess-new.jsonl"),
        r#"{"type":"assistant","uuid":"u2","sessionId":"sess-new","cwd":"/Users/dev/wrk/squares","timestamp":"2026-12-10T10:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}
"#,
    )
    .expect("write new");

    let src = claude_root.to_str().unwrap();

    // A4: `sessions --project squares --since 2026-12-01` omits `sess-old`.
    let (code, sessions_doc, err) = run_json(&[
        "sessions",
        "--project",
        "squares",
        "--since",
        "2026-12-01",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let rows = sessions_doc["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "out-of-window 0-token sessions must be omitted: {rows:?}");
    assert_eq!(rows[0]["session"], "sess-new");
    assert_eq!(rows[0]["tokens"]["total"], 250);

    // A4: `report --project squares --view full,sessions --since 2026-12-01` also omits `sess-old`.
    let (code, report_doc, err) = run_json(&[
        "report",
        "--project",
        "squares",
        "--view",
        "full,sessions",
        "--since",
        "2026-12-01",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let rep_rows = report_doc["sessions"]["rows"].as_array().unwrap();
    assert_eq!(
        rep_rows.len(),
        1,
        "report sessions view must omit out-of-window rows: {rep_rows:?}"
    );
    assert_eq!(rep_rows[0]["session"], "sess-new");
    assert_eq!(rep_rows[0]["tokens"]["total"], 250);

    // Explicit `--session` + `--project` + `--since` keeps the named out-of-window session
    // with 0 tokens (matching `sessions --session <id> --since <date>` without `--project`).
    let (code, explicit_doc, err) = run_json(&[
        "sessions",
        "--session",
        "sess-old",
        "--project",
        "squares",
        "--since",
        "2026-12-01",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let exp_rows = explicit_doc["rows"].as_array().unwrap();
    assert_eq!(exp_rows.len(), 1, "explicit --session keeps 0-token row: {exp_rows:?}");
    assert_eq!(exp_rows[0]["session"], "sess-old");
}

#[test]
fn project_filter_codex_keeps_legacy_foreign_session_meta_parent_for_prefix_dedup() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let codex_root = sandbox.path().join("codex");
    let day_dir = codex_root.join("sessions/2026/10/23");
    std::fs::create_dir_all(&day_dir).expect("codex dir");

    let parent_id = "019c9611-9b8f-7583-aef3-000000000501";
    let child_id = "019c9611-9b8f-7583-aef3-000000000502";

    // Parent root rollout in `other` with 1000 cumulative tokens.
    std::fs::write(
        day_dir.join(format!("rollout-2026-10-23T10-00-00-{parent_id}.jsonl")),
        format!(
            concat!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                "\n",
                r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                "\n",
            ),
            parent = parent_id,
        ),
    )
    .expect("write codex parent");

    // A5: Legacy counter-only child rollout beginning with foreign `session_meta` (no
    // `parent_thread_id`/`forked_from_id` on line 1), an unnamed `thread_settings_applied`,
    // the copied parent counter (1000), then its own `session_meta` in `squares` + 500 own tokens.
    std::fs::write(
        day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
        format!(
            concat!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                "\n",
                r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:00Z","payload":{{"type":"thread_settings_applied","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                "\n",
                r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                "\n",
                r#"{{"type":"event_msg","timestamp":"2026-10-23T10:01:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1200,"cached_input_tokens":0,"output_tokens":300,"reasoning_output_tokens":0,"total_tokens":1500}},"last_token_usage":{{"input_tokens":400,"cached_input_tokens":0,"output_tokens":100,"reasoning_output_tokens":0,"total_tokens":500}}}}}}}}"#,
                "\n",
            ),
            parent = parent_id,
            child = child_id,
        ),
    )
    .expect("write codex child");

    let src = codex_root.to_str().unwrap();

    // Unnarrowed baseline (`--all`) attributes 1000 to `other` and 500 to `squares`.
    let (code, all_doc, err) = run_json(&[
        "report",
        "--all",
        "--group-by",
        "project",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let sq_from_all = all_doc["breakdowns"]["project"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["value"] == "squares")
        .expect("squares row in --all")["tokens"]["total"]
        .as_u64()
        .unwrap();
    assert_eq!(sq_from_all, 500);

    // Narrowed `--project squares` must report the exact same 500 tokens (never 1500).
    let (code, sq_doc, err) = run_json(&[
        "report",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(sq_doc["totals"]["tokens"]["total"], 500);
}

#[test]
fn project_filter_codex_scans_header_window_past_line_one_and_multi_hop_forks() {
    // (a) `turn_context` on line 1 + legacy counter-only fork: 500 tokens, zero `thread-orphan`.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let codex_root = sandbox.path().join("codex");
        let day_dir = codex_root.join("sessions/2026/10/23");
        std::fs::create_dir_all(&day_dir).expect("codex dir");

        let parent_id = "019c9611-9b8f-7583-aef3-000000000601";
        let child_id = "019c9611-9b8f-7583-aef3-000000000602";

        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-00-00-{parent_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                    "\n",
                ),
                parent = parent_id,
            ),
        )
        .expect("write parent");
        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"turn_context","timestamp":"2026-10-23T10:00:00Z","payload":{{"cwd":"/Users/dev/wrk/other","model":"gpt-5.4"}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:00Z","payload":{{"type":"thread_settings_applied","model":"gpt-5.4"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","forked_from_id":"{parent}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:01:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1200,"cached_input_tokens":0,"output_tokens":300,"reasoning_output_tokens":0,"total_tokens":1500}},"last_token_usage":{{"input_tokens":400,"cached_input_tokens":0,"output_tokens":100,"reasoning_output_tokens":0,"total_tokens":500}}}}}}}}"#,
                    "\n",
                ),
                parent = parent_id,
                child = child_id,
            ),
        )
        .expect("write child");

        let src = codex_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        let sq_all = all_doc["breakdowns"]["project"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["value"] == "squares")
            .expect("squares in --all")["tokens"]["total"]
            .as_u64()
            .unwrap();
        assert_eq!(sq_all, 500);
        let has_diag = |doc: &serde_json::Value, code: &str| {
            doc["diagnostics"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item["code"] == code))
        };
        assert!(!has_diag(&all_doc, "thread-orphan"));

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 500);
        assert!(
            !has_diag(&sq_doc, "thread-orphan"),
            "turn_context on line 1 must not drop legacy fork parent or emit thread-orphan: {:?}",
            sq_doc["diagnostics"]
        );
        assert_eq!(sq_doc["diagnostics"], all_doc["diagnostics"]);
    }

    // (b) `turn_context` on line 1 + non-legacy parent (`token_usage_record`): zero `thread-orphan`.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let codex_root = sandbox.path().join("codex");
        let day_dir = codex_root.join("sessions/2026/10/23");
        std::fs::create_dir_all(&day_dir).expect("codex dir");

        let parent_id = "019c9611-9b8f-7583-aef3-000000000611";
        let child_id = "019c9611-9b8f-7583-aef3-000000000612";

        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-00-00-{parent_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"token_usage_record","timestamp":"2026-10-23T10:00:01Z","payload":{{"response_id":"resp-p1","thread_id":"{parent}","model":"gpt-5.4","usage":{{"input_tokens":300,"cached_input_tokens":0,"output_tokens":100,"reasoning_output_tokens":0,"total_tokens":400}}}}}}"#,
                    "\n",
                ),
                parent = parent_id,
            ),
        )
        .expect("write non-legacy parent");
        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"turn_context","timestamp":"2026-10-23T10:01:00Z","payload":{{"cwd":"/Users/dev/wrk/squares","model":"gpt-5.4"}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","parent_thread_id":"{parent}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                    "\n",
                    r#"{{"type":"token_usage_record","timestamp":"2026-10-23T10:01:01Z","payload":{{"response_id":"resp-c1","thread_id":"{child}","model":"gpt-5.4","usage":{{"input_tokens":200,"cached_input_tokens":0,"output_tokens":50,"reasoning_output_tokens":0,"total_tokens":250}}}}}}"#,
                    "\n",
                ),
                parent = parent_id,
                child = child_id,
            ),
        )
        .expect("write non-legacy child");

        let src = codex_root.to_str().unwrap();
        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 250);
        assert_eq!(
            sq_doc["diagnostics"],
            serde_json::json!([]),
            "turn_context on line 1 + non-legacy parent must not emit thread-orphan"
        );
    }

    // (c) 2-hop legacy fork (`grandparent` line 1 -> `parent` line 2 -> `child` line 5):
    // 500 tokens, zero `thread-orphan`.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let codex_root = sandbox.path().join("codex");
        let day_dir = codex_root.join("sessions/2026/10/23");
        std::fs::create_dir_all(&day_dir).expect("codex dir");

        let gp_id = "019c9611-9b8f-7583-aef3-000000000621";
        let parent_id = "019c9611-9b8f-7583-aef3-000000000622";
        let child_id = "019c9611-9b8f-7583-aef3-000000000623";

        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T09-59-00-{gp_id}.jsonl")),
            format!(
                r#"{{"type":"session_meta","timestamp":"2026-10-23T09:59:00Z","payload":{{"id":"{gp_id}","cwd":"/Users/dev/wrk/other"}}}}
"#
            ),
        )
        .expect("write grandparent");
        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-00-00-{parent_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                    "\n",
                ),
                parent = parent_id,
            ),
        )
        .expect("write parent");
        std::fs::write(
            day_dir.join(format!("rollout-2026-10-23T10-01-00-{child_id}.jsonl")),
            format!(
                concat!(
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T09:59:00Z","payload":{{"id":"{gp}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:00:00Z","payload":{{"id":"{parent}","cwd":"/Users/dev/wrk/other"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:00Z","payload":{{"type":"thread_settings_applied","model":"gpt-5.4"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:00:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}},"last_token_usage":{{"input_tokens":800,"cached_input_tokens":0,"output_tokens":200,"reasoning_output_tokens":0,"total_tokens":1000}}}}}}}}"#,
                    "\n",
                    r#"{{"type":"session_meta","timestamp":"2026-10-23T10:01:00Z","payload":{{"id":"{child}","forked_from_id":"{parent}","cwd":"/Users/dev/wrk/squares"}}}}"#,
                    "\n",
                    r#"{{"type":"event_msg","timestamp":"2026-10-23T10:01:01Z","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1200,"cached_input_tokens":0,"output_tokens":300,"reasoning_output_tokens":0,"total_tokens":1500}},"last_token_usage":{{"input_tokens":400,"cached_input_tokens":0,"output_tokens":100,"reasoning_output_tokens":0,"total_tokens":500}}}}}}}}"#,
                    "\n",
                ),
                gp = gp_id,
                parent = parent_id,
                child = child_id,
            ),
        )
        .expect("write 2-hop child");

        let src = codex_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        let sq_all = all_doc["breakdowns"]["project"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["value"] == "squares")
            .expect("squares in --all")["tokens"]["total"]
            .as_u64()
            .unwrap();
        assert_eq!(sq_all, 500);
        let has_diag = |doc: &serde_json::Value, code: &str| {
            doc["diagnostics"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item["code"] == code))
        };
        assert!(!has_diag(&all_doc, "thread-orphan"));

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 500);
        assert!(
            !has_diag(&sq_doc, "thread-orphan"),
            "2-hop foreign line-1 session_meta must keep parent for prefix dedup: {:?}",
            sq_doc["diagnostics"]
        );
        assert_eq!(sq_doc["diagnostics"], all_doc["diagnostics"]);
    }
}

#[test]
fn project_filter_claude_matches_unnarrowed_across_progress_subagents_sidecars_and_cross_project_dedup()
 {
    let project_tokens_from_all = |doc: &serde_json::Value, project: &str| -> u64 {
        doc["breakdowns"]["project"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["value"] == project)
            .map_or(0, |row| row["tokens"]["total"].as_u64().unwrap())
    };

    // 1. `progress` nested `data.message.cwd` without top-level `cwd`.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let claude_root = sandbox.path().join("claude");
        let dir = claude_root.join("projects/-Users-dev-wrk-squares");
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("sess-prog.jsonl"),
            concat!(
                r#"{"type":"progress","sessionId":"sess-prog","timestamp":"2026-10-23T10:00:00Z","data":{"message":{"type":"assistant","sessionId":"sess-prog","uuid":"u1","cwd":"/Users/dev/wrk/squares","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u1","sessionId":"sess-prog","timestamp":"2026-10-23T10:00:01Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}"#,
                "\n",
            ),
        )
        .expect("write progress cwd transcript");

        let src = claude_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(project_tokens_from_all(&all_doc, "squares"), 250);

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 250);
        assert_eq!(sq_doc["diagnostics"], all_doc["diagnostics"]);
    }

    // 2. Copied-then-continued multi-session subagent file.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let claude_root = sandbox.path().join("claude");
        let sub_dir = claude_root.join("projects/-Users-dev-wrk-other/sess-oth/subagents");
        std::fs::create_dir_all(&sub_dir).expect("sub dir");
        std::fs::write(
            sub_dir.join("agent-sub1.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"u1","sessionId":"sess-oth","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":50}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u2","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}"#,
                "\n",
            ),
        )
        .expect("write continued subagent");

        let src = claude_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(project_tokens_from_all(&all_doc, "squares"), 250);

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 250);
        assert_eq!(sq_doc["diagnostics"], all_doc["diagnostics"]);
    }

    // 3. Cross-session `.meta.json` `toolUseId` spawn linkage (`squares` vs `packing`).
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let claude_root = sandbox.path().join("claude");
        let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
        let oth_sub = claude_root.join("projects/-Users-dev-wrk-other/sess-oth/subagents");
        std::fs::create_dir_all(&sq_dir).expect("sq dir");
        std::fs::create_dir_all(&oth_sub).expect("oth sub");
        std::fs::write(
            sq_dir.join("sess-sq.jsonl"),
            r#"{"type":"assistant","uuid":"u-sq","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m-sq","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_spawn_1"}],"usage":{"input_tokens":100,"output_tokens":50}}}
"#,
        )
        .expect("write issuer");
        std::fs::write(
            oth_sub.join("agent-sub1.jsonl"),
            r#"{"type":"assistant","uuid":"u-sub","sessionId":"sess-oth","cwd":"/Users/dev/wrk/squares/packing","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m-sub","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":20}}}
"#,
        )
        .expect("write spawned subagent");
        std::fs::write(
            oth_sub.join("agent-sub1.meta.json"),
            r#"{"agentType":"worker","toolUseId":"toolu_spawn_1"}"#,
        )
        .expect("write sidecar");

        let src = claude_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(project_tokens_from_all(&all_doc, "squares"), 210);
        assert_eq!(project_tokens_from_all(&all_doc, "packing"), 0);

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 210);

        let (code, pack_doc, err) = run_json(&[
            "report",
            "--project",
            "packing",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(pack_doc["totals"]["tokens"]["total"].as_u64().unwrap_or(0), 0);
        assert_eq!(pack_doc["totals"]["requests"]["owned"], 0);
    }

    // 4. Rewritten-`sessionId` shared `uuid`/`message.id` cross-project dedup.
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let claude_root = sandbox.path().join("claude");
        let oth_dir = claude_root.join("projects/-Users-dev-wrk-other");
        let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
        std::fs::create_dir_all(&oth_dir).expect("oth dir");
        std::fs::create_dir_all(&sq_dir).expect("sq dir");
        std::fs::write(
            oth_dir.join("sess-orig.jsonl"),
            r#"{"type":"assistant","uuid":"u-shared","sessionId":"sess-orig","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m-shared","model":"claude-opus-5-5","usage":{"input_tokens":900,"output_tokens":200}}}
"#,
        )
        .expect("write orig");
        std::fs::write(
            sq_dir.join("sess-fork.jsonl"),
            concat!(
                r#"{"type":"assistant","uuid":"u-shared","sessionId":"sess-fork","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m-shared","model":"claude-opus-5-5","usage":{"input_tokens":900,"output_tokens":200}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u-own","sessionId":"sess-fork","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:02:00Z","message":{"id":"m-own","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}"#,
                "\n",
            ),
        )
        .expect("write fork");

        let src = claude_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(project_tokens_from_all(&all_doc, "squares"), 250);

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 250);
        assert_eq!(sq_doc["diagnostics"], all_doc["diagnostics"]);
    }

    // 5. Cross-project `progress` nested copy (zero spurious `claude-nested-copy-without-original`).
    {
        let sandbox = tempfile::tempdir().expect("tempdir");
        let claude_root = sandbox.path().join("claude");
        let oth_dir = claude_root.join("projects/-Users-dev-wrk-other");
        let sq_dir = claude_root.join("projects/-Users-dev-wrk-squares");
        std::fs::create_dir_all(&oth_dir).expect("oth dir");
        std::fs::create_dir_all(&sq_dir).expect("sq dir");
        std::fs::write(
            oth_dir.join("sess-oth.jsonl"),
            r#"{"type":"assistant","uuid":"u-orig","sessionId":"sess-oth","cwd":"/Users/dev/wrk/other","timestamp":"2026-10-23T10:00:00Z","message":{"id":"m-orig","model":"claude-opus-5-5","usage":{"input_tokens":300,"output_tokens":100}}}
"#,
        )
        .expect("write other orig");
        std::fs::write(
            sq_dir.join("sess-sq.jsonl"),
            concat!(
                r#"{"type":"progress","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:30Z","data":{"message":{"type":"assistant","sessionId":"sess-sq","uuid":"u-orig","message":{"id":"m-orig","model":"claude-opus-5-5","usage":{"input_tokens":300,"output_tokens":100}}}}}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u-sq","sessionId":"sess-sq","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m-sq","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":50}}}"#,
                "\n",
            ),
        )
        .expect("write sq nested copy");

        let src = claude_root.to_str().unwrap();
        let (code, all_doc, err) = run_json(&[
            "report",
            "--all",
            "--group-by",
            "project",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(project_tokens_from_all(&all_doc, "squares"), 250);
        assert_eq!(all_doc["diagnostics"], serde_json::json!([]));

        let (code, sq_doc, err) = run_json(&[
            "report",
            "--project",
            "squares",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
        ]);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(sq_doc["totals"]["tokens"]["total"], 250);
        assert_eq!(
            sq_doc["diagnostics"],
            serde_json::json!([]),
            "cross-project progress nested copy must not emit spurious claude-nested-copy-without-original"
        );
    }
}

#[test]
fn project_filter_scope_descendants_handles_cross_project_parent_child_trees() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let ag_root = sandbox.path().join("antigravity");
    let parent_id = "11111111-1111-4111-8111-000000000301";
    let child_id = "11111111-1111-4111-8111-000000000302";
    let unrelated_id = "11111111-1111-4111-8111-000000000303";
    for (id, tokens) in [(parent_id, 300), (child_id, 120), (unrelated_id, 500)] {
        let dir = ag_root.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag brain dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"step_index":0,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-09T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tokens},"cache_read_tokens":0,"output_tokens":30}}
"#
            ),
        )
        .expect("write ag transcript");
    }

    let db = rusqlite::Connection::open(ag_root.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
        (parent_id, "", r#"["file:///Users/dev/wrk/other"]"#, ""),
    )
    .expect("insert parent");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
        (child_id, parent_id, r#"["file:///Users/dev/wrk/squares"]"#, "subagent"),
    )
    .expect("insert child");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
        (unrelated_id, "", r#"["file:///Users/dev/wrk/squares"]"#, ""),
    )
    .expect("insert unrelated");
    drop(db);

    let src = ag_root.to_str().unwrap();

    // 1. `--session <parent> --scope descendants --project squares` selects child (150), not unrelated (530).
    let (code, doc, err) = run_json(&[
        "report",
        "--session",
        parent_id,
        "--scope",
        "descendants",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"], 150);

    // 2. `--session <parent> --project squares` (default scope = descendants) also selects child (150).
    let (code, doc, err) = run_json(&[
        "report",
        "--session",
        parent_id,
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"], 150);

    // 3. `--session <parent> --scope self --project squares` is empty (0).
    let (code, doc, err) = run_json(&[
        "report",
        "--session",
        parent_id,
        "--scope",
        "self",
        "--project",
        "squares",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"].as_u64().unwrap_or(0), 0);

    // 4. Filter-only `--project other` (default scope = self) returns only parent (330).
    let (code, doc, err) = run_json(&[
        "report",
        "--project",
        "other",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"], 330);

    // 5. Filter-only `--project other --scope descendants` includes cross-project child (330 + 150 = 480).
    let (code, doc, err) = run_json(&[
        "report",
        "--project",
        "other",
        "--scope",
        "descendants",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(doc["totals"]["tokens"]["total"], 480);
    assert_eq!(doc["diagnostics"], serde_json::json!([]));
}

#[test]
fn prices_and_pricing_file_overrides_price_unknown_models_and_fail_closed_on_errors() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let claude_root = sandbox.path().join("claude");
    let proj_dir = claude_root.join("projects/-Users-dev-wrk-demo");
    std::fs::create_dir_all(&proj_dir).expect("claude dir");
    std::fs::write(
        proj_dir.join("sess-custom.jsonl"),
        r#"{"type":"assistant","uuid":"u1","sessionId":"sess-custom","cwd":"/Users/dev/wrk/demo","timestamp":"2026-12-20T10:00:00Z","message":{"id":"m1","model":"claude-custom-next","usage":{"input_tokens":100000,"cache_read_input_tokens":200000,"cache_creation_input_tokens":0,"output_tokens":10000}}}
"#,
    )
    .expect("write claude session");

    let override_path = sandbox.path().join("custom-prices.json");
    std::fs::write(
        &override_path,
        r#"{
  "schema": "urollup:PriceTable/v1",
  "version": "custom-next-1",
  "reviewed_date": "2026-12-27",
  "rows": [
    {
      "provider": "anthropic",
      "channel": "api",
      "model": "claude-custom-next",
      "effective_from": "2026-12-01",
      "currency": "USD",
      "uncached_input": "5",
      "cache_read": "0.5",
      "cache_write_unspecified": "6.25",
      "output": "25"
    }
  ]
}"#,
    )
    .expect("write override file");

    let src = claude_root.to_str().unwrap();
    let prices = override_path.to_str().unwrap();

    // Without `--prices`, the unknown model is unpriced (and omits `pricing.overrides`).
    let (code, unpriced, err) = run_json(&[
        "report",
        "--all",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(unpriced["pricing"]["unpriced_requests"], 1);
    assert!(unpriced["pricing"].get("overrides").is_none());

    // With `--prices` and `--pricing-file` alias, the custom model prices cleanly ($0.50 + $0.10 + $0.25 = $0.85)
    // and passes `--require-priced` with exit 0.
    for flag in ["--prices", "--pricing-file"] {
        let (code, doc, err) = run_json(&[
            "report",
            "--all",
            "--format",
            "json",
            "--timezone",
            "UTC",
            "--source",
            src,
            "--no-default-sources",
            flag,
            prices,
            "--require-priced",
        ]);
        assert_eq!(code, Some(0), "{flag}: {err}");
        assert_eq!(doc["pricing"]["table"], "urollup-2026.12+custom-next-1");
        assert_eq!(doc["pricing"]["reviewed"], "2026-12-12");
        assert_eq!(doc["pricing"]["unpriced_requests"], 0);
        assert_eq!(doc["pricing"]["known_amounts"]["USD"], "0.85");
        let overrides = doc["pricing"]["overrides"].as_array().expect("overrides array");
        assert_eq!(overrides.len(), 1);
        assert_eq!(overrides[0]["version"], "custom-next-1");
        assert_eq!(overrides[0]["reviewed"], "2026-12-27");
        assert_eq!(overrides[0]["sha256"].as_str().unwrap().len(), 64);
    }

    // Passing the same override file twice creates overlapping override rows -> exit 2 usage error.
    let (code, _, err) = run_json(&[
        "report",
        "--all",
        "--format",
        "json",
        "--timezone",
        "UTC",
        "--source",
        src,
        "--no-default-sources",
        "--prices",
        prices,
        "--prices",
        prices,
    ]);
    assert_eq!(code, Some(2), "overlapping overrides must exit 2: {err}");
    assert!(err.contains("overlapping effective rates"), "{err}");
}

#[test]
fn project_glob_and_exclude_project_work_across_commands_and_descendants() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let ag_root = sandbox.path().join("antigravity");
    let write_conv = |id: &str, tokens: u64| {
        let dir = ag_root.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("logs dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-12-09T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tokens},"cache_read_tokens":0,"output_tokens":0}}"#
            ) + "\n",
        )
        .expect("write transcript");
    };
    let c_alpha = "11111111-1111-4111-8111-00000000a001";
    let c_beta = "11111111-1111-4111-8111-00000000a002";
    let c_tmp = "11111111-1111-4111-8111-00000000a003";
    let c_other = "11111111-1111-4111-8111-00000000a004";
    let c_unknown = "11111111-1111-4111-8111-00000000a005";
    write_conv(c_alpha, 100);
    write_conv(c_beta, 200);
    write_conv(c_tmp, 400);
    write_conv(c_other, 800);
    write_conv(c_unknown, 1600);

    // Hierarchy: c_alpha (proj-alpha) -> c_tmp (proj-tmp) -> c_other (other-one)
    let db = rusqlite::Connection::open(ag_root.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    for (id, parent, uri) in [
        (c_alpha, "", r#"["file:///Users/dev/wrk/proj-alpha"]"#),
        (c_beta, "", r#"["file:///Users/dev/wrk/proj-beta"]"#),
        (c_tmp, c_alpha, r#"["file:///Users/dev/wrk/proj-tmp"]"#),
        (c_other, c_tmp, r#"["file:///Users/dev/wrk/other-one"]"#),
        (c_unknown, "", "[]"),
    ] {
        db.execute("INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, '')", (id, parent, uri))
            .expect("insert");
    }
    drop(db);

    let src = ag_root.to_str().unwrap();
    let run = |extra: &[&str]| -> (Option<i32>, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args(["--source", src, "--no-default-sources", "--no-cache", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .output()
            .expect("urollup runs");
        (
            out.status.code(),
            String::from_utf8(out.stdout).expect("utf8 stdout"),
            String::from_utf8(out.stderr).expect("utf8 stderr"),
        )
    };

    // 1. `--project "proj-*"` matches proj-alpha (100) + proj-beta (200) + proj-tmp (400) = 700, NOT unknown.
    let (code, stdout, err) = run(&["report", "--project", "proj-*", "--format", "json"]);
    assert_eq!(code, Some(0), "{err}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(doc["totals"]["tokens"]["total"], 700);

    // 2. `--exclude-project "other*"` excludes other-one (800) and keeps proj-* + unknown = 2300.
    let (code, stdout, err) = run(&["report", "--exclude-project", "other*", "--format", "json"]);
    assert_eq!(code, Some(0), "{err}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(doc["totals"]["tokens"]["total"], 2300);
    assert_eq!(doc["query"]["exclude_projects"], serde_json::json!(["other*"]));

    // 3. Combined `--project "proj-*" --exclude-project "*-tmp"` -> proj-alpha (100) + proj-beta (200) = 300.
    let (code, stdout, err) =
        run(&["report", "--project", "proj-*", "--exclude-project", "*-tmp", "--format", "json"]);
    assert_eq!(code, Some(0), "{err}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(doc["totals"]["tokens"]["total"], 300);

    // 4. `--project "proj-a*" --exclude-project "proj-tmp" --scope descendants` keeps
    //    c_alpha (100) and grandchild c_other (800) = 900, excluding c_tmp (400).
    let (code, stdout, err) = run(&[
        "report",
        "--project",
        "proj-a*",
        "--exclude-project",
        "proj-tmp",
        "--scope",
        "descendants",
        "--format",
        "json",
    ]);
    assert_eq!(code, Some(0), "{err}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(doc["totals"]["tokens"]["total"], 900);

    // 5. Human and Markdown headers render `Exclude projects`.
    let (code, human, err) = run(&["report", "--exclude-project", "other*", "--format", "table"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(human.contains("Exclude projects other*"), "{human}");
    let (code, md, err) = run(&["report", "--exclude-project", "other*", "--format", "markdown"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(md.contains("**Exclude projects:** `other*`"), "{md}");
}

#[test]
fn sqlite_cache_and_since_pruning_match_uncached_across_all_agents() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Claude: old session (Sept 1), resumed session on Sept 10 that replays Sept 1, and old unrelated session.
    let claude_root = sandbox.path().join("claude/projects/-Users-dev-proj");
    std::fs::create_dir_all(&claude_root).expect("claude dir");
    let claude_old = claude_root.join("sess-old.jsonl");
    std::fs::write(
        &claude_old,
        concat!(
            r#"{"type":"assistant","uuid":"u-old-1","sessionId":"sess-old","requestId":"r-old-1","cwd":"/Users/dev/proj-old","timestamp":"2026-09-01T10:00:00Z","message":{"id":"m-old-1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .expect("write claude old");
    std::fs::write(
        claude_root.join("sess-orig.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-orig-1","sessionId":"sess-orig","requestId":"r-orig-1","cwd":"/Users/dev/proj-new","timestamp":"2026-09-01T12:00:00Z","message":{"id":"m-orig-1","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("write claude orig");
    std::fs::write(
        claude_root.join("sess-resumed.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-orig-1","sessionId":"sess-orig","requestId":"r-orig-1","cwd":"/Users/dev/proj-new","timestamp":"2026-09-01T12:00:00Z","message":{"id":"m-orig-1","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u-res-2","sessionId":"sess-resumed","requestId":"r-res-2","cwd":"/Users/dev/proj-new","timestamp":"2026-09-10T12:00:00Z","message":{"id":"m-res-2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":30}}}"#,
            "\n"
        ),
    )
    .expect("write claude resumed");

    // Codex: old unrelated rollout (Sept 1), plus Sept 1 parent -> Sept 10 child spawn.
    let codex_dir = sandbox.path().join("codex/sessions/2026/09/01");
    std::fs::create_dir_all(&codex_dir).expect("codex dir");
    let cx_old = "019f0000-0000-7000-8000-007000000001";
    let cx_par = "019f0000-0000-7000-8000-007000000002";
    let cx_ch = "019f0000-0000-7000-8000-007000000003";
    std::fs::write(
        codex_dir.join(format!("rollout-2026-09-01T10-00-00-{cx_old}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj-old"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-old","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":80,"cached_input_tokens":0,"output_tokens":15,"reasoning_output_tokens":0,"total_tokens":95}},"last_token_usage":{{"input_tokens":80,"cached_input_tokens":0,"output_tokens":15,"reasoning_output_tokens":0,"total_tokens":95}}}}}}}}"#,
                "\n"
            ),
            id = cx_old
        ),
    )
    .expect("write codex old");
    std::fs::write(
        codex_dir.join(format!("rollout-2026-09-01T11-00-00-{cx_par}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T11:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj-new"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T11:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-new","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T11:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":60,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":70}},"last_token_usage":{{"input_tokens":60,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":70}}}}}}}}"#,
                "\n"
            ),
            id = cx_par
        ),
    )
    .expect("write codex par");
    std::fs::write(
        codex_dir.join(format!("rollout-2026-09-10T11-00-00-{cx_ch}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-10T11:00:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj-new"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T11:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-new","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T11:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":140,"cached_input_tokens":0,"output_tokens":25,"reasoning_output_tokens":0,"total_tokens":165}},"last_token_usage":{{"input_tokens":140,"cached_input_tokens":0,"output_tokens":25,"reasoning_output_tokens":0,"total_tokens":165}}}}}}}}"#,
                "\n"
            ),
            id = cx_ch,
            par = cx_par
        ),
    )
    .expect("write codex child");

    // Antigravity: old conversation (Sept 1) and recent conversation (Sept 10).
    let ag_root = sandbox.path().join("antigravity");
    for (id, ts, tok) in [
        ("11111111-1111-4111-8111-00000000b001", "2026-09-01T10:00:00Z", 75),
        ("11111111-1111-4111-8111-00000000b002", "2026-09-10T10:00:00Z", 125),
    ] {
        let dir = ag_root.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"{ts}","model":"gemini-4-neon-high","input_tokens":{tok},"cache_read_tokens":0,"output_tokens":10}}"#
            ) + "\n",
        )
        .expect("write ag");
    }

    let claude_src = sandbox.path().join("claude");
    let codex_src = sandbox.path().join("codex");
    let run_with = |extra: &[&str], stats: bool| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args(extra)
            .args([
                "--source",
                claude_src.to_str().unwrap(),
                "--source",
                codex_src.to_str().unwrap(),
                "--source",
                ag_root.to_str().unwrap(),
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir);
        if stats {
            cmd.env("UROLLUP_STATS", "1");
        } else {
            cmd.env_remove("UROLLUP_STATS");
        }
        cmd.output().expect("urollup runs")
    };

    // 1. Uncached baselines.
    let uncached_all = run_with(&["report", "--all", "--no-cache"], false);
    assert_eq!(uncached_all.status.code(), Some(0));
    let uncached_since =
        run_with(&["report", "--all", "--since", "2026-09-05", "--no-cache"], false);
    assert_eq!(uncached_since.status.code(), Some(0));
    let uncached_since_doc: serde_json::Value =
        serde_json::from_slice(&uncached_since.stdout).expect("json");

    // 2. Cold cached run populates SQLite cache.
    let cold = run_with(&["report", "--all"], true);
    assert_eq!(cold.status.code(), Some(0), "{}", String::from_utf8_lossy(&cold.stderr));
    assert_eq!(cold.stdout, uncached_all.stdout, "cold cached == uncached");
    let cold_err = String::from_utf8_lossy(&cold.stderr);
    assert!(cold_err.contains("stats: cache hits=0 misses=8 pruned=0 degraded=0"), "{cold_err}");
    assert!(cache_dir.join("discovery-v1.sqlite").is_file());

    // 3. Warm cached `--all` hits all 8 files and matches byte-for-byte.
    let warm = run_with(&["report", "--all"], true);
    assert_eq!(warm.status.code(), Some(0));
    assert_eq!(warm.stdout, uncached_all.stdout, "warm cached == uncached");
    let warm_err = String::from_utf8_lossy(&warm.stderr);
    assert!(warm_err.contains("stats: cache hits=8 misses=0 pruned=0 degraded=0"), "{warm_err}");

    // 4. Warm cached `--since 2026-09-05` prunes the 3 unrelated old files (1 Claude + 1 Codex + 1 AG)
    //    while keeping the Sept 1 -> Sept 10 resumed Claude & spawned Codex components!
    let pruned = run_with(&["report", "--all", "--since", "2026-09-05"], true);
    assert_eq!(pruned.status.code(), Some(0), "{}", String::from_utf8_lossy(&pruned.stderr));
    let pruned_err = String::from_utf8_lossy(&pruned.stderr);
    assert!(pruned_err.contains("pruned=3"), "expected 3 pruned old components: {pruned_err}");
    let pruned_doc: serde_json::Value = serde_json::from_slice(&pruned.stdout).expect("json");
    assert_eq!(pruned_doc["totals"], uncached_since_doc["totals"], "pruned totals == unpruned");
    assert_eq!(pruned_doc["pricing"], uncached_since_doc["pricing"], "pruned pricing == unpruned");
    assert_eq!(
        pruned_doc["breakdowns"], uncached_since_doc["breakdowns"],
        "pruned breakdowns == unpruned"
    );
    assert_eq!(pruned_doc["diagnostics"], serde_json::json!([]));

    // 5. Appending a new Sept 11 record to `sess-old.jsonl` invalidates its cache entry immediately.
    let mut existing = std::fs::read_to_string(&claude_old).expect("read old");
    existing.push_str(
        r#"{"type":"assistant","uuid":"u-old-2","sessionId":"sess-old","requestId":"r-old-2","cwd":"/Users/dev/proj-old","timestamp":"2026-09-11T10:00:00Z","message":{"id":"m-old-2","model":"claude-opus-5-5","usage":{"input_tokens":300,"output_tokens":50}}}"#,
    );
    existing.push('\n');
    std::fs::write(&claude_old, existing).expect("append old");

    let uncached_after =
        run_with(&["report", "--all", "--since", "2026-09-05", "--no-cache"], false);
    let cached_after = run_with(&["report", "--all", "--since", "2026-09-05"], true);
    assert_eq!(cached_after.status.code(), Some(0));
    let after_err = String::from_utf8_lossy(&cached_after.stderr);
    assert!(after_err.contains("hits=7 misses=1"), "modified file must miss cache: {after_err}");
    let uncached_after_doc: serde_json::Value =
        serde_json::from_slice(&uncached_after.stdout).expect("json");
    let cached_after_doc: serde_json::Value =
        serde_json::from_slice(&cached_after.stdout).expect("json");
    assert_eq!(cached_after_doc["totals"], uncached_after_doc["totals"]);

    // 6. Corrupt cache degrades cleanly without failing, and `--rebuild-cache` recovers.
    let db_file = cache_dir.join("discovery-v1.sqlite");
    std::fs::write(&db_file, b"corrupted-not-sqlite").expect("corrupt db");
    let degraded = run_with(&["report", "--all", "--since", "2026-09-05"], true);
    assert_eq!(degraded.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&degraded.stderr).contains("degraded=1"),
        "{}",
        String::from_utf8_lossy(&degraded.stderr)
    );
    assert_eq!(degraded.stdout, uncached_after.stdout);

    let rebuilt = run_with(&["report", "--all", "--rebuild-cache"], true);
    assert_eq!(rebuilt.status.code(), Some(0));
    let rebuilt_err = String::from_utf8_lossy(&rebuilt.stderr);
    assert!(rebuilt_err.contains("hits=0 misses=8 pruned=0 degraded=0"), "{rebuilt_err}");
}

#[test]
fn qualified_session_slash_agent_selector_works_in_cli_process() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let proj = sandbox.path().join("projects/-Users-dev-proj");
    for (sess, tok) in [("sess-one", 111_u64), ("sess-two", 222_u64)] {
        let sub = proj.join(sess).join("subagents");
        std::fs::create_dir_all(&sub).expect("sub dir");
        std::fs::write(
            proj.join(format!("{sess}.jsonl")),
            format!(
                r#"{{"type":"assistant","uuid":"u-{sess}","sessionId":"{sess}","requestId":"r-{sess}","cwd":"/Users/dev/proj","timestamp":"2026-10-01T10:00:00Z","message":{{"id":"m-{sess}","model":"claude-opus-5-5","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
            ) + "\n",
        )
        .expect("main");
        std::fs::write(
            sub.join("agent-shared.jsonl"),
            format!(
                r#"{{"type":"assistant","isSidechain":true,"agentId":"shared","uuid":"u-sub-{sess}","sessionId":"{sess}","requestId":"r-sub-{sess}","cwd":"/Users/dev/proj","timestamp":"2026-10-01T10:01:00Z","message":{{"id":"m-sub-{sess}","model":"claude-opus-5-5","usage":{{"input_tokens":{tok},"output_tokens":0}}}}}}"#
            ) + "\n",
        )
        .expect("sub");
    }

    let src = sandbox.path().to_str().unwrap();
    // Bare `shared` is ambiguous -> usage error (exit 2).
    let ambig = urollup(&[
        "report",
        "--session",
        "shared",
        "--source",
        src,
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
    ]);
    assert_eq!(ambig.status.code(), Some(2));

    // Qualified `<session>/<agent>` selects each subagent uniquely!
    for (selector, expected) in [("sess-one/shared", 111), ("sess-two/shared", 222)] {
        let out = urollup(&[
            "report",
            "--session",
            selector,
            "--source",
            src,
            "--no-default-sources",
            "--no-cache",
            "--format",
            "json",
        ]);
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        assert_eq!(doc["totals"]["tokens"]["total"], expected, "{selector}");
    }
}

#[test]
fn explicit_source_accepts_usage_free_legacy_dir_and_rejects_empty_dir() {
    let sandbox = tempfile::tempdir().expect("tempdir");

    // 1. Directory with 2025 usage-free legacy JSON files -> exits 0 with non-fatal warning.
    let legacy_json = sandbox.path().join("legacy-json");
    std::fs::create_dir_all(&legacy_json).expect("dir");
    std::fs::write(legacy_json.join("rollout-2025.json"), r#"{"id":"legacy","items":[]}"#)
        .expect("write");
    let out = urollup(&[
        "report",
        "--source",
        legacy_json.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(doc["totals"]["requests"]["owned"], 0);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("warning:"),
        "expected non-fatal warning on stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 2. Directory with message-only unrecognized JSONL -> exits 0 with non-fatal warning.
    let legacy_jsonl = sandbox.path().join("legacy-jsonl");
    std::fs::create_dir_all(&legacy_jsonl).expect("dir");
    std::fs::write(
        legacy_jsonl.join("messages.jsonl"),
        "{\"role\":\"user\",\"content\":\"hello\"}\n",
    )
    .expect("write");
    let out2 = urollup(&[
        "report",
        "--source",
        legacy_jsonl.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
    ]);
    assert_eq!(out2.status.code(), Some(0), "{}", String::from_utf8_lossy(&out2.stderr));
    assert!(String::from_utf8_lossy(&out2.stderr).contains("warning:"));

    // 3. Truly empty directory still errors with exit 1.
    let empty_dir = sandbox.path().join("empty");
    std::fs::create_dir_all(&empty_dir).expect("empty dir");
    let err_out = urollup(&[
        "report",
        "--source",
        empty_dir.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
    ]);
    assert_eq!(err_out.status.code(), Some(1));
    assert!(err_out.stdout.is_empty());

    // 4. Directory containing only non-log files (e.g. `.txt`) still errors with exit 1.
    let txt_dir = sandbox.path().join("only-txt");
    std::fs::create_dir_all(&txt_dir).expect("txt dir");
    std::fs::write(txt_dir.join("notes.txt"), "not a usage log\n").expect("write txt");
    let txt_out = urollup(&[
        "report",
        "--source",
        txt_dir.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
    ]);
    assert_eq!(txt_out.status.code(), Some(1));
    assert!(txt_out.stdout.is_empty());
}

#[test]
fn single_claude_subagent_file_source_matches_project_root_subagent_selection() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let proj = sandbox.path().join("projects/-Users-dev-proj");
    let sub_dir = proj.join("sess-alpha/subagents");
    std::fs::create_dir_all(&sub_dir).expect("sub dir");
    std::fs::write(
        proj.join("sess-alpha.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-m","sessionId":"sess-alpha","requestId":"r-m","cwd":"/Users/dev/proj","timestamp":"2026-10-01T10:00:00Z","message":{"id":"m-m","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("write main");
    let sub_line = concat!(
        r#"{"type":"assistant","isSidechain":true,"agentId":"xyz9","uuid":"u-s","sessionId":"sess-alpha","requestId":"r-s","cwd":"/Users/dev/proj","timestamp":"2026-10-01T10:01:00Z","message":{"id":"m-s","model":"claude-opus-5-5","usage":{"input_tokens":120,"output_tokens":30}}}"#,
        "\n"
    );
    let sub_file = sub_dir.join("agent-xyz9.jsonl");
    std::fs::write(&sub_file, sub_line).expect("write sub");

    let via_root = urollup(&[
        "sessions",
        "--source",
        sandbox.path().to_str().unwrap(),
        "--session",
        "sess-alpha/xyz9",
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
        "--timezone",
        "UTC",
    ]);
    assert_eq!(via_root.status.code(), Some(0), "{}", String::from_utf8_lossy(&via_root.stderr));
    let root_doc: serde_json::Value = serde_json::from_slice(&via_root.stdout).expect("json");

    let via_file = urollup(&[
        "sessions",
        "--source",
        sub_file.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
        "--timezone",
        "UTC",
    ]);
    assert_eq!(via_file.status.code(), Some(0), "{}", String::from_utf8_lossy(&via_file.stderr));
    let file_doc: serde_json::Value = serde_json::from_slice(&via_file.stdout).expect("json");

    assert_eq!(root_doc["rows"].as_array().unwrap().len(), 1);
    assert_eq!(file_doc["rows"].as_array().unwrap().len(), 1);
    assert_eq!(file_doc["rows"][0]["thread"], root_doc["rows"][0]["thread"]);
    assert_eq!(file_doc["rows"][0]["session"], serde_json::json!("sess-alpha/xyz9"));
    assert_eq!(file_doc["rows"][0]["tokens"], root_doc["rows"][0]["tokens"]);
}

#[test]
fn current_fast_path_matches_full_walk_across_claude_codex_and_antigravity() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Claude: target session + subagent + unrelated session.
    let claude_root = sandbox.path().join("claude/projects/-Users-dev-proj");
    let claude_sub = claude_root.join("cl-curr/subagents");
    std::fs::create_dir_all(&claude_sub).expect("claude sub");
    std::fs::write(
        claude_root.join("cl-curr.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-cl-1","sessionId":"cl-curr","requestId":"r-cl-1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:00:00Z","message":{"id":"m-cl-1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .expect("cl main");
    std::fs::write(
        claude_sub.join("agent-sub1.jsonl"),
        concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u-cl-2","sessionId":"cl-curr","requestId":"r-cl-2","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:01:00Z","message":{"id":"m-cl-2","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("cl sub");
    std::fs::write(
        claude_root.join("cl-other.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-cl-3","sessionId":"cl-other","requestId":"r-cl-3","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:02:00Z","message":{"id":"m-cl-3","model":"claude-opus-5-5","usage":{"input_tokens":999,"output_tokens":999}}}"#,
            "\n"
        ),
    )
    .expect("cl other");

    // Codex: parent + spawned child + unrelated rollout.
    let codex_home = sandbox.path().join("codex");
    let codex_day = codex_home.join("sessions/2026/10/05");
    std::fs::create_dir_all(&codex_day).expect("codex dir");
    let cx_curr = "019f0000-0000-7000-8000-008000000001";
    let cx_child = "019f0000-0000-7000-8000-008000000002";
    let cx_other = "019f0000-0000-7000-8000-008000000003";
    for (id, parent, tok) in
        [(cx_curr, None, 200_u64), (cx_child, Some(cx_curr), 50), (cx_other, None, 999)]
    {
        let par_json = parent.map_or(String::new(), |p| format!(r#","parent_thread_id":"{p}""#));
        std::fs::write(
            codex_day.join(format!("rollout-2026-10-05T10-00-00-{id}.jsonl")),
            format!(
                concat!(
                    r#"{{"timestamp":"2026-10-05T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"{par}}}}}"#,
                    "\n",
                    r#"{{"timestamp":"2026-10-05T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                    "\n",
                    r#"{{"timestamp":"2026-10-05T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{tok},"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":{tot}}},"last_token_usage":{{"input_tokens":{tok},"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":{tot}}}}}}}}}"#,
                    "\n"
                ),
                id = id,
                par = par_json,
                tok = tok,
                tot = tok + 10
            ),
        )
        .expect("write codex");
    }

    // Antigravity: parent + child in conversation_summaries.db + unrelated.
    let ag_home = sandbox.path().join("antigravity");
    let ag_curr = "11111111-1111-4111-8111-00000000c001";
    let ag_child = "11111111-1111-4111-8111-00000000c002";
    let ag_other = "11111111-1111-4111-8111-00000000c003";
    for (id, tok) in [(ag_curr, 300_u64), (ag_child, 70), (ag_other, 999)] {
        let dir = ag_home.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-10-05T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tok},"cache_read_tokens":0,"output_tokens":10}}"#
            ) + "\n",
        )
        .expect("write ag");
    }
    let db = rusqlite::Connection::open(ag_home.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/proj\"]', '')",
        [ag_curr],
    )
    .expect("ins curr");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, '[\"file:///Users/dev/proj\"]', 'sub')",
        (ag_child, ag_curr),
    )
    .expect("ins child");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/proj\"]', '')",
        [ag_other],
    )
    .expect("ins other");
    drop(db);

    let claude_config = sandbox.path().join("claude");
    let run_env = |args: &[&str], env_var: Option<(&str, &str)>| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args(args)
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_STATS", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .env("CLAUDE_CONFIG_DIR", &claude_config)
            .env("CODEX_HOME", &codex_home)
            .env("ANTIGRAVITY_APP_DATA_DIR", &ag_home)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE");
        if let Some((k, v)) = env_var {
            cmd.env(k, v);
        }
        cmd.output().expect("urollup runs")
    };

    // Warm the cache first so Codex's cache-backed `--current` fast path activates.
    let warm = run_env(&["report", "--all"], None);
    assert_eq!(warm.status.code(), Some(0), "{}", String::from_utf8_lossy(&warm.stderr));

    for (agent, env_key, id, expected_desc_total, expected_self_total) in [
        ("claude", "CLAUDE_CODE_SESSION_ID", "cl-curr", 170_u64, 120_u64),
        ("codex", "CODEX_THREAD_ID", cx_curr, 270, 210),
        ("antigravity", "ANTIGRAVITY_CONVERSATION_ID", ag_curr, 390, 310),
    ] {
        // Descendants scope: `--current` matches `--session --no-cache` full walk!
        let fast = run_env(&["report", "--current", "--scope", "descendants"], Some((env_key, id)));
        assert_eq!(
            fast.status.code(),
            Some(0),
            "{agent}: {}",
            String::from_utf8_lossy(&fast.stderr)
        );
        let fast_err = String::from_utf8_lossy(&fast.stderr);
        if agent == "codex" {
            // Codex `--scope descendants` does a full Codex-only walk (skipping Claude &
            // Antigravity completely) so newly spawned subagents/forks are never missed.
            assert!(
                fast_err.contains("agent=claude sources=0")
                    && fast_err.contains("agent=antigravity sources=0"),
                "codex --current must still skip other agents: {fast_err}"
            );
        } else {
            assert!(
                fast_err.contains(&format!("stats: discovery_fast_path={agent}")),
                "expected fast path for {agent}: {fast_err}"
            );
        }
        let full =
            run_env(&["report", "--session", id, "--scope", "descendants", "--no-cache"], None);
        assert_eq!(full.status.code(), Some(0));
        let fast_doc: serde_json::Value = serde_json::from_slice(&fast.stdout).expect("json");
        let full_doc: serde_json::Value = serde_json::from_slice(&full.stdout).expect("json");
        assert_eq!(fast_doc["totals"]["tokens"]["total"], expected_desc_total, "{agent} desc");
        assert_eq!(fast_doc["totals"], full_doc["totals"], "{agent} fast == full");
        assert_eq!(fast_doc["pricing"], full_doc["pricing"], "{agent} pricing fast == full");

        // Self scope: Claude and Antigravity activate their direct-probe fast paths, while
        // Codex runs a Codex-only walk (skipping Claude & Antigravity) so incoming
        // child/fork rollouts and `payload.session_id` rollouts are never omitted.
        let fast_self = run_env(&["report", "--current", "--scope", "self"], Some((env_key, id)));
        assert_eq!(fast_self.status.code(), Some(0));
        let self_err = String::from_utf8_lossy(&fast_self.stderr);
        if agent == "codex" {
            assert!(
                self_err.contains("agent=claude sources=0")
                    && self_err.contains("agent=antigravity sources=0"),
                "codex --current --scope self must skip other agents: {self_err}"
            );
        } else {
            assert!(
                self_err.contains(&format!("stats: discovery_fast_path={agent}")),
                "expected --scope self fast path for {agent}: {self_err}"
            );
        }
        let self_doc: serde_json::Value = serde_json::from_slice(&fast_self.stdout).expect("json");
        assert_eq!(self_doc["totals"]["tokens"]["total"], expected_self_total, "{agent} self");
    }

    // Newly spawned Codex subagent (created AFTER cache warming) must NEVER be missed by
    // `--current --scope descendants`, and a newly added Codex twin/duplicate for `cx_curr`
    // must NEVER be missed by `--current --scope self`.
    let cx_new_sub = "019f0000-0000-7000-8000-008000000009";
    std::fs::write(
        codex_day.join(format!("rollout-2026-10-05T10-05-00-{cx_new_sub}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-10-05T10:05:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:05:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:05:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":45,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":50}},"last_token_usage":{{"input_tokens":45,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":50}}}}}}}}"#,
                "\n"
            ),
            id = cx_new_sub,
            par = cx_curr,
        ),
    )
    .expect("write newly spawned codex subagent");

    let desc_after_spawn = run_env(
        &["report", "--current", "--scope", "descendants"],
        Some(("CODEX_THREAD_ID", cx_curr)),
    );
    assert_eq!(desc_after_spawn.status.code(), Some(0));
    let desc_doc: serde_json::Value =
        serde_json::from_slice(&desc_after_spawn.stdout).expect("json");
    assert_eq!(
        desc_doc["totals"]["tokens"]["total"], 320,
        "newly spawned Codex subagent (+50) must be included in --current --scope descendants"
    );

    // Add a duplicate rollout in `archived_sessions/` for `cx_curr` after cache warming;
    // `--current --scope self` must still discover it and match `--session --no-cache`.
    let archived = codex_home.join("archived_sessions");
    std::fs::create_dir_all(&archived).expect("archived dir");
    std::fs::copy(
        codex_day.join(format!("rollout-2026-10-05T10-00-00-{cx_curr}.jsonl")),
        archived.join(format!("rollout-2026-10-05T10-00-00-{cx_curr}.jsonl")),
    )
    .expect("copy archived twin");
    let self_with_dup =
        run_env(&["report", "--current", "--scope", "self"], Some(("CODEX_THREAD_ID", cx_curr)));
    let full_self_with_dup =
        run_env(&["report", "--session", cx_curr, "--scope", "self", "--no-cache"], None);
    assert_eq!(self_with_dup.status.code(), Some(0));
    let self_dup_doc: serde_json::Value =
        serde_json::from_slice(&self_with_dup.stdout).expect("json");
    let full_dup_doc: serde_json::Value =
        serde_json::from_slice(&full_self_with_dup.stdout).expect("json");
    assert_eq!(self_dup_doc["totals"], full_dup_doc["totals"]);
    assert_eq!(self_dup_doc["diagnostics"], full_dup_doc["diagnostics"]);
}

#[test]
fn partial_runs_and_header_peeks_do_not_poison_cache_entries() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Codex parent + child where child has a `FormatDrift` (future cli_version) so complete
    // cache row sets `may_have_external_copies = 1`, plus an orphan subdir missing parent.
    let codex_home = sandbox.path().join("codex");
    let day = codex_home.join("sessions/2026/09/01");
    std::fs::create_dir_all(&day).expect("day dir");
    let cx_par = "019f0000-0000-7000-8000-009000000001";
    let cx_child = "019f0000-0000-7000-8000-009000000002";
    let child_path = day.join(format!("rollout-2026-09-01T10-05-00-{cx_child}.jsonl"));
    std::fs::write(
        day.join(format!("rollout-2026-09-01T10-00-00-{cx_par}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj-a"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-a","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}},"last_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}}}}}}}}"#,
                "\n"
            ),
            id = cx_par
        ),
    )
    .expect("write parent");
    std::fs::write(
        &child_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:05:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj-a","cli_version":"99.0.0"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:05:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-a","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:05:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}},"last_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}}}}}}}}"#,
                "\n"
            ),
            id = cx_child,
            par = cx_par
        ),
    )
    .expect("write child");

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args(["--no-default-sources", "--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // 1. Run a single-file partial `--source` on the child alone (orphaned) FIRST:
    //    must NOT populate a poisoned row that hides parent linkage or safety flags.
    let single = run(&["report", "--all", "--source", child_path.to_str().unwrap()]);
    assert_eq!(single.status.code(), Some(0));

    // 2. Full run populates complete cache rows (with `may_have_external_copies = 1` on child
    //    because of `FormatDrift`).
    let full = run(&["report", "--all", "--source", codex_home.to_str().unwrap()]);
    assert_eq!(full.status.code(), Some(0));

    // 3. A `--project other` run triggers Codex header peeks on `child_path` (which is marked
    //    `may_have_external_copies = 1` so `narrow_codex_by_project_with_cache` re-peeks it and
    //    emits a `header_upsert`). `put_if_absent_batch` must NOT clobber the complete row!
    let proj_other =
        run(&["report", "--project", "other", "--source", codex_home.to_str().unwrap()]);
    assert_eq!(proj_other.status.code(), Some(0));

    // 4. Subsequent `--all --since 2026-09-10` with cache MUST still match `--no-cache`
    //    (including the `FormatDrift` diagnostic from the older child file!).
    let cached_since = run(&[
        "report",
        "--all",
        "--since",
        "2026-09-10",
        "--source",
        codex_home.to_str().unwrap(),
    ]);
    let uncached_since = run(&[
        "report",
        "--all",
        "--since",
        "2026-09-10",
        "--no-cache",
        "--source",
        codex_home.to_str().unwrap(),
    ]);
    assert_eq!(cached_since.status.code(), Some(0));
    assert_eq!(uncached_since.status.code(), Some(0));
    let cached_doc: serde_json::Value =
        serde_json::from_slice(&cached_since.stdout).expect("cached json");
    let uncached_doc: serde_json::Value =
        serde_json::from_slice(&uncached_since.stdout).expect("uncached json");
    assert_eq!(cached_doc["diagnostics"], uncached_doc["diagnostics"]);
    assert_eq!(cached_doc["coverage"], uncached_doc["coverage"]);
    assert_eq!(cached_doc["totals"], uncached_doc["totals"]);
    assert!(
        !cached_doc["diagnostics"].as_array().unwrap().is_empty(),
        "FormatDrift diagnostic must survive warm cache + header peek + --since"
    );
}

#[test]
fn since_pruning_is_sound_for_backdated_antigravity_and_late_claude_foreign_session() {
    use std::fmt::Write as _;

    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // 1. Backdated Antigravity file: file mtime is in 2020, while `created_at` is 2026-09-10.
    let ag_root = sandbox.path().join("antigravity");
    let ag_id = "11111111-1111-4111-8111-00000000d001";
    let ag_dir = ag_root.join("brain").join(ag_id).join(".system_generated/logs");
    std::fs::create_dir_all(&ag_dir).expect("ag dir");
    let ag_file = ag_dir.join("transcript.jsonl");
    std::fs::write(
        &ag_file,
        concat!(
            r#"{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-09-10T10:00:00Z","model":"gemini-4-neon-high","input_tokens":123,"cache_read_tokens":0,"output_tokens":7}"#,
            "\n"
        ),
    )
    .expect("write ag");
    let old_mtime =
        std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_577_836_800);
    std::fs::File::options()
        .write(true)
        .open(&ag_file)
        .expect("open ag")
        .set_modified(old_mtime)
        .expect("backdate mtime");

    // 2. Claude: old original session (Sept 1), plus an uncached resumed session whose foreign
    //    `sessionId` only appears past line 32 (line 36).
    let claude_root = sandbox.path().join("claude");
    let claude_proj = claude_root.join("projects/-Users-dev-proj");
    std::fs::create_dir_all(&claude_proj).expect("claude dir");
    std::fs::write(
        claude_proj.join("sess-orig.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-orig-late","sessionId":"sess-orig","requestId":"r-orig-late","cwd":"/Users/dev/proj","timestamp":"2026-09-01T10:00:00Z","message":{"id":"m-orig-late","model":"claude-opus-5-5","usage":{"input_tokens":80,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .expect("write orig");

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args([
                "--source",
                ag_root.to_str().unwrap(),
                "--source",
                claude_root.to_str().unwrap(),
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // Warm cache with only `ag_file` and `sess-orig.jsonl` present.
    let warm = run(&["report", "--all"]);
    assert_eq!(warm.status.code(), Some(0));

    // Now add a brand-new (uncached!) Claude resumed file with 35 filler lines before a
    // replayed record referencing `sess-orig` at line 36 (past the 32-line peek window!).
    let mut resumed_body = String::new();
    for i in 0..35 {
        let _ = writeln!(
            resumed_body,
            r#"{{"type":"user","sessionId":"sess-late-resume","timestamp":"2026-09-10T10:00:{i:02}Z","message":{{"role":"user","content":"pad-{i}"}}}}"#
        );
    }
    // Replayed Sept 1 record referencing `sess-orig` (should be excluded as copy, NOT double-counted,
    // and NOT emit `copy-without-original` because `sess-orig.jsonl` must NOT be pruned!).
    resumed_body.push_str(
        r#"{"type":"assistant","uuid":"u-orig-late","sessionId":"sess-orig","requestId":"r-orig-late","cwd":"/Users/dev/proj","timestamp":"2026-09-10T10:01:00Z","message":{"id":"m-orig-late","model":"claude-opus-5-5","usage":{"input_tokens":80,"output_tokens":20}}}"#,
    );
    resumed_body.push('\n');
    resumed_body.push_str(
        r#"{"type":"assistant","uuid":"u-own-late","sessionId":"sess-late-resume","requestId":"r-own-late","cwd":"/Users/dev/proj","timestamp":"2026-09-10T10:02:00Z","message":{"id":"m-own-late","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":10}}}"#,
    );
    resumed_body.push('\n');
    std::fs::write(claude_proj.join("sess-late-resume.jsonl"), resumed_body)
        .expect("write late resumed");

    let uncached = run(&["report", "--all", "--since", "2026-09-05", "--no-cache"]);
    let cached = run(&["report", "--all", "--since", "2026-09-05"]);
    assert_eq!(uncached.status.code(), Some(0));
    assert_eq!(cached.status.code(), Some(0));

    let uncached_doc: serde_json::Value =
        serde_json::from_slice(&uncached.stdout).expect("uncached json");
    let cached_doc: serde_json::Value =
        serde_json::from_slice(&cached.stdout).expect("cached json");

    // Backdated Antigravity (130) + Claude own request (210) = 340 tokens under BOTH modes!
    assert_eq!(uncached_doc["totals"]["tokens"]["total"], 340);
    assert_eq!(cached_doc["totals"], uncached_doc["totals"]);
    assert_eq!(cached_doc["coverage"], uncached_doc["coverage"]);
    assert_eq!(cached_doc["diagnostics"], uncached_doc["diagnostics"]);
}

#[test]
fn since_pruning_preserves_older_limit_observations_coverage_gaps_and_format_drift() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");
    let codex_home = sandbox.path().join("codex");
    let day = codex_home.join("sessions/2026/09/01");
    std::fs::create_dir_all(&day).expect("codex dir");

    // Older file 1 (Sept 1): carries a `rate_limits` ProviderLimitObservation.
    let cx_limit = "019f0000-0000-7000-8000-00a000000001";
    std::fs::write(
        day.join(format!("rollout-2026-09-01T09-00-00-{cx_limit}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T09:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T09:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T09:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}},"last_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}}}},"rate_limits":{{"limit_id":"codex","primary":{{"used_percent":42.0,"window_minutes":300,"resets_at":1788264000}}}}}}}}"#,
                "\n"
            ),
            id = cx_limit
        ),
    )
    .expect("write limit file");

    // Older file 2 (Sept 1): carries a `CoverageGap` (inclusive input underflow: input < cached).
    let cx_gap = "019f0000-0000-7000-8000-00a000000002";
    std::fs::write(
        day.join(format!("rollout-2026-09-01T10-00-00-{cx_gap}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":10,"cached_input_tokens":50,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":15}},"last_token_usage":{{"input_tokens":10,"cached_input_tokens":50,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":15}}}}}}}}"#,
                "\n"
            ),
            id = cx_gap
        ),
    )
    .expect("write gap file");

    // Older file 3 (Sept 1): carries a `FormatDrift` diagnostic (future `cli_version`).
    let cx_drift = "019f0000-0000-7000-8000-00a000000003";
    std::fs::write(
        day.join(format!("rollout-2026-09-01T11-00-00-{cx_drift}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T11:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj","cli_version":"99.0.0"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T11-00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T11-00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}},"last_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}}}}}}}}"#,
                "\n"
            ),
            id = cx_drift
        ),
    )
    .expect("write drift file");

    // Recent file (Sept 10): clean session inside `--since`.
    let cx_recent = "019f0000-0000-7000-8000-00a000000004";
    std::fs::write(
        day.join(format!("rollout-2026-09-10T10-00-00-{cx_recent}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-10T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":25,"reasoning_output_tokens":0,"total_tokens":125}},"last_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":25,"reasoning_output_tokens":0,"total_tokens":125}}}}}}}}"#,
                "\n"
            ),
            id = cx_recent
        ),
    )
    .expect("write recent file");

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args([
                "--source",
                codex_home.to_str().unwrap(),
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // Warm the cache first.
    let warm = run(&["report", "--all"]);
    assert_eq!(warm.status.code(), Some(0));

    // Compare warm cached `--all --since 2026-09-05` vs `--no-cache`.
    let uncached = run(&["report", "--all", "--since", "2026-09-05", "--no-cache"]);
    let cached = run(&["report", "--all", "--since", "2026-09-05"]);
    assert_eq!(uncached.status.code(), Some(0));
    assert_eq!(cached.status.code(), Some(0));

    let uncached_doc: serde_json::Value =
        serde_json::from_slice(&uncached.stdout).expect("uncached json");
    let cached_doc: serde_json::Value =
        serde_json::from_slice(&cached.stdout).expect("cached json");

    assert_eq!(cached_doc["totals"], uncached_doc["totals"]);
    assert_eq!(cached_doc["coverage"], uncached_doc["coverage"]);
    assert_eq!(cached_doc["diagnostics"], uncached_doc["diagnostics"]);
    assert!(
        cached_doc["coverage"]["limit_observations"].as_u64().unwrap_or(0) >= 1,
        "older limit observation must remain counted: {}",
        cached_doc["coverage"]
    );
    assert!(
        !cached_doc["coverage"]["gaps"].as_array().unwrap().is_empty(),
        "older coverage gap must remain reported: {}",
        cached_doc["coverage"]
    );
    assert!(
        cached_doc["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "format-drift"),
        "older format-drift diagnostic must remain reported: {}",
        cached_doc["diagnostics"]
    );
}

#[test]
fn codex_since_pruning_and_current_handle_unsafe_cached_links_and_multiline_headers() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");
    let codex_home = sandbox.path().join("codex");
    let day = codex_home.join("sessions/2026/09/01");
    std::fs::create_dir_all(&day).expect("codex dir");

    let parent_id = "019f0000-0000-7000-8000-00b100000001";
    let child_id = "019f0000-0000-7000-8000-00b100000002";
    let multiline_child_id = "019f0000-0000-7000-8000-00b100000003";

    let parent_path = day.join(format!("rollout-2026-09-01T10-00-00-{parent_id}.jsonl"));
    let parent_backup = sandbox.path().join("parent-backup.jsonl");
    let child_path = day.join(format!("rollout-2026-09-10T10-00-00-{child_id}.jsonl"));
    let multiline_child_path =
        day.join(format!("rollout-2026-09-10T11-00-00-{multiline_child_id}.jsonl"));

    std::fs::write(
        &parent_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":20,"reasoning_output_tokens":0,"total_tokens":120}},"last_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":20,"reasoning_output_tokens":0,"total_tokens":120}}}}}}}}"#,
                "\n"
            ),
            id = parent_id
        ),
    )
    .expect("write parent");

    let empty_claude = sandbox.path().join("empty-claude/projects");
    let empty_ag = sandbox.path().join("empty-ag/brain");
    std::fs::create_dir_all(&empty_claude).expect("empty claude dir");
    std::fs::create_dir_all(&empty_ag).expect("empty ag dir");

    let run = |args: &[&str], env_var: Option<(&str, &str)>| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args(args)
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .env("CODEX_HOME", &codex_home)
            .env("CLAUDE_CONFIG_DIR", sandbox.path().join("empty-claude"))
            .env("ANTIGRAVITY_APP_DATA_DIR", sandbox.path().join("empty-ag"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE");
        if let Some((k, v)) = env_var {
            cmd.env(k, v);
        }
        cmd.output().expect("urollup runs")
    };

    // Part 1 (B1.1): Warm cache with `parent` alone (clean, last_ts_ns < since).
    assert_eq!(run(&["report", "--all"], None).status.code(), Some(0));

    // Move `parent` aside, add `child`, and warm cache so `child` is cached with
    // `may_have_external_copies = true` (from `ThreadOrphan`) and `linked_threads = []`.
    std::fs::rename(&parent_path, &parent_backup).expect("move parent away");
    std::fs::write(
        &child_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-10T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}},"last_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":60}}}}}}}}"#,
                "\n"
            ),
            id = child_id,
            par = parent_id
        ),
    )
    .expect("write child");
    assert_eq!(run(&["report", "--all"], None).status.code(), Some(0));

    // Restore `parent` (preserving its inode/mtime so it STILL hits its clean cache row,
    // while `child` hits its unsafe cache row with `linked_threads = []`).
    std::fs::rename(&parent_backup, &parent_path).expect("restore parent");

    let cached_since = run(&["report", "--all", "--since", "2026-09-05"], None);
    let uncached_since = run(&["report", "--all", "--since", "2026-09-05", "--no-cache"], None);
    assert_eq!(cached_since.status.code(), Some(0));
    assert_eq!(uncached_since.status.code(), Some(0));
    let cached_doc: serde_json::Value =
        serde_json::from_slice(&cached_since.stdout).expect("cached json");
    let uncached_doc: serde_json::Value =
        serde_json::from_slice(&uncached_since.stdout).expect("uncached json");
    assert_eq!(cached_doc["diagnostics"], serde_json::json!([]), "no spurious thread-orphan");
    assert_eq!(cached_doc["diagnostics"], uncached_doc["diagnostics"]);
    assert_eq!(cached_doc["coverage"], uncached_doc["coverage"]);
    assert_eq!(cached_doc["totals"], uncached_doc["totals"]);

    // Part 2 (B1.2): Add a brand-new uncached child with a leading `turn_context` on line 1
    // and foreign parent `session_meta` on line 2 before its own `session_meta` on line 3.
    std::fs::write(
        &multiline_child_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-10T11:00:00Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T11:00:01Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-10T11:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":30,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":35}},"last_token_usage":{{"input_tokens":30,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":35}}}}}}}}"#,
                "\n"
            ),
            id = multiline_child_id,
            par = parent_id
        ),
    )
    .expect("write multiline child");

    // Remove `child_path` so only `parent` (clean cached) + `multiline_child` (uncached) exist.
    std::fs::remove_file(&child_path).expect("remove first child");

    let cached_ml = run(&["report", "--all", "--since", "2026-09-05"], None);
    let uncached_ml = run(&["report", "--all", "--since", "2026-09-05", "--no-cache"], None);
    assert_eq!(cached_ml.status.code(), Some(0));
    assert_eq!(uncached_ml.status.code(), Some(0));
    let cached_ml_doc: serde_json::Value =
        serde_json::from_slice(&cached_ml.stdout).expect("cached ml json");
    let uncached_ml_doc: serde_json::Value =
        serde_json::from_slice(&uncached_ml.stdout).expect("uncached ml json");
    assert_eq!(cached_ml_doc["diagnostics"], uncached_ml_doc["diagnostics"]);
    assert_eq!(cached_ml_doc["coverage"], uncached_ml_doc["coverage"]);
    assert_eq!(cached_ml_doc["totals"], uncached_ml_doc["totals"]);
    assert!(
        !cached_ml_doc["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "thread-orphan"),
        "multiline child must not emit thread-orphan under --since: {}",
        cached_ml_doc["diagnostics"]
    );

    // Also verify `--current --scope self` inside `multiline_child` matches `--session --no-cache`.
    let current_ml = run(
        &["report", "--current", "--scope", "self"],
        Some(("CODEX_THREAD_ID", multiline_child_id)),
    );
    let session_ml =
        run(&["report", "--session", multiline_child_id, "--scope", "self", "--no-cache"], None);
    assert_eq!(current_ml.status.code(), Some(0));
    assert_eq!(session_ml.status.code(), Some(0));
    let current_ml_doc: serde_json::Value =
        serde_json::from_slice(&current_ml.stdout).expect("current ml json");
    let session_ml_doc: serde_json::Value =
        serde_json::from_slice(&session_ml.stdout).expect("session ml json");
    assert_eq!(current_ml_doc["totals"], session_ml_doc["totals"]);
    assert_eq!(current_ml_doc["coverage"], session_ml_doc["coverage"]);
    assert_eq!(current_ml_doc["diagnostics"], session_ml_doc["diagnostics"]);
}

#[test]
fn antigravity_current_fast_path_in_child_conversation_includes_parent_without_thread_orphan() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let ag_home = sandbox.path().join("antigravity");
    let gp = "11111111-1111-4111-8111-00000000b201";
    let par = "11111111-1111-4111-8111-00000000b202";
    let child = "11111111-1111-4111-8111-00000000b203";
    let grand = "11111111-1111-4111-8111-00000000b204";
    let other = "11111111-1111-4111-8111-00000000b205";

    for (id, tok) in [(gp, 100_u64), (par, 200), (child, 300), (grand, 40), (other, 999)] {
        let dir = ag_home.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-10-05T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tok},"cache_read_tokens":0,"output_tokens":10}}"#
            ) + "\n",
        )
        .expect("write ag");
    }
    let db = rusqlite::Connection::open(ag_home.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    for (cid, parent) in [(gp, ""), (par, gp), (child, par), (grand, child), (other, "")] {
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, '[\"file:///Users/dev/proj\"]', '')",
            (cid, parent),
        )
        .expect("insert summary");
    }
    drop(db);

    std::fs::create_dir_all(sandbox.path().join("empty-claude/projects"))
        .expect("empty claude dir");
    std::fs::create_dir_all(sandbox.path().join("empty-codex/sessions")).expect("empty codex dir");

    let run = |args: &[&str], current: Option<&str>| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args(args)
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_STATS", "1")
            .env("ANTIGRAVITY_APP_DATA_DIR", &ag_home)
            .env("CLAUDE_CONFIG_DIR", sandbox.path().join("empty-claude"))
            .env("CODEX_HOME", sandbox.path().join("empty-codex"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE");
        if let Some(cid) = current {
            cmd.env("ANTIGRAVITY_CONVERSATION_ID", cid);
        }
        cmd.output().expect("urollup runs")
    };

    for (scope, expected_total) in [("self", 310_u64), ("descendants", 360_u64)] {
        let fast = run(&["report", "--current", "--scope", scope], Some(child));
        let full = run(&["report", "--session", child, "--scope", scope, "--no-cache"], None);
        assert_eq!(fast.status.code(), Some(0), "{}", String::from_utf8_lossy(&fast.stderr));
        assert_eq!(full.status.code(), Some(0));
        let fast_err = String::from_utf8_lossy(&fast.stderr);
        assert!(
            fast_err.contains("stats: discovery_fast_path=antigravity"),
            "expected antigravity fast path for --scope {scope}: {fast_err}"
        );
        let fast_doc: serde_json::Value = serde_json::from_slice(&fast.stdout).expect("fast json");
        let full_doc: serde_json::Value = serde_json::from_slice(&full.stdout).expect("full json");
        assert_eq!(fast_doc["totals"]["tokens"]["total"], expected_total);
        assert_eq!(fast_doc["diagnostics"], serde_json::json!([]), "no spurious thread-orphan");
        assert_eq!(fast_doc["diagnostics"], full_doc["diagnostics"]);
        assert_eq!(fast_doc["coverage"], full_doc["coverage"]);
        assert_eq!(fast_doc["totals"], full_doc["totals"]);
    }
}

#[test]
fn project_filter_with_since_preserves_source_is_active_coverage_and_diagnostics() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Claude: clean old `proj-a` session (Sept 1), no `proj-a` session >= Sept 5, plus an
    // old `proj-b` file carrying a malformed line (`malformed-line` + `CoverageGap` + partial
    // coverage). Under `--project proj-a --since 2026-09-05`, `selected` contains `S_old`, so
    // `source_is_active(claude)` is `true` and agent-level coverage/diagnostics must survive!
    let claude_root = sandbox.path().join("claude");
    let claude_a = claude_root.join("projects/-Users-dev-proj-a");
    let claude_b = claude_root.join("projects/-Users-dev-proj-b");
    std::fs::create_dir_all(&claude_a).expect("claude a");
    std::fs::create_dir_all(&claude_b).expect("claude b");
    std::fs::write(
        claude_a.join("sess-a-old.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-a-1","sessionId":"sess-a-old","requestId":"r-a-1","cwd":"/Users/dev/proj-a","timestamp":"2026-09-01T10:00:00Z","message":{"id":"m-a-1","model":"claude-opus-5-5","usage":{"input_tokens":80,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .expect("write claude a");
    std::fs::write(
        claude_b.join("sess-b-copy.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-b-1","sessionId":"sess-b-copy","requestId":"r-b-1","cwd":"/Users/dev/proj-b","timestamp":"2026-09-01T10:00:00Z","message":{"id":"m-b-1","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u-b-1","sessionId":"sess-b-copy","requestId":"r-b-1","cwd":"/Users/dev/proj-b","timestamp":"2026-09-01T10:00:05Z","message":{"id":"m-b-1","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("write claude b");

    // Codex: clean old `proj-a` rollout (Sept 1), plus a damaged `.jsonl.gz` rollout (0
    // indexed threads, emitting subject-less `source-incomplete` and thread-less
    // `unreadable-source` gap, flipping `coverage.complete` to `false`).
    let codex_home = sandbox.path().join("codex");
    let codex_day = codex_home.join("sessions/2026/09/01");
    std::fs::create_dir_all(&codex_day).expect("codex dir");
    let cx_a = "019f0000-0000-7000-8000-00b300000001";
    let cx_bad = "019f0000-0000-7000-8000-00b300000002";
    std::fs::write(
        codex_day.join(format!("rollout-2026-09-01T10-00-00-{cx_a}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj-a"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj-a","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":70,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":80}},"last_token_usage":{{"input_tokens":70,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":80}}}}}}}}"#,
                "\n"
            ),
            id = cx_a
        ),
    )
    .expect("write codex a");
    std::fs::write(
        codex_day.join(format!("rollout-2026-09-01T10-05-00-{cx_bad}.jsonl.gz")),
        b"corrupt-gzip-payload",
    )
    .expect("write corrupt codex gz");

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args([
                "--source",
                claude_root.to_str().unwrap(),
                "--source",
                codex_home.to_str().unwrap(),
                "--no-default-sources",
                "--format",
                "json",
                "--timezone",
                "UTC",
            ])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // Warm the cache.
    assert_eq!(run(&["report", "--all"]).status.code(), Some(0));

    // Compare warm cached vs `--no-cache` on both `report` and `sessions`.
    for cmd in ["report", "sessions"] {
        let cached = run(&[cmd, "--project", "proj-a", "--since", "2026-09-05"]);
        let uncached = run(&[cmd, "--project", "proj-a", "--since", "2026-09-05", "--no-cache"]);
        assert_eq!(cached.status.code(), Some(0));
        assert_eq!(uncached.status.code(), Some(0));
        let cached_doc: serde_json::Value =
            serde_json::from_slice(&cached.stdout).expect("cached json");
        let uncached_doc: serde_json::Value =
            serde_json::from_slice(&uncached.stdout).expect("uncached json");
        assert_eq!(cached_doc["coverage"], uncached_doc["coverage"], "{cmd} coverage");
        assert_eq!(cached_doc["diagnostics"], uncached_doc["diagnostics"], "{cmd} diagnostics");
        assert_eq!(cached_doc["totals"], uncached_doc["totals"], "{cmd} totals");
        if cmd == "sessions" {
            assert_eq!(cached_doc["rows"], serde_json::json!([]));
            assert_eq!(cached_doc["rows"], uncached_doc["rows"]);
        }
        assert_eq!(
            cached_doc["coverage"]["complete"],
            serde_json::json!(false),
            "{cmd} must stay partial because of unreadable Codex source: {}",
            cached_doc["coverage"]
        );
        assert!(
            cached_doc["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "source-incomplete"),
            "{cmd} must keep subject-less source-incomplete diagnostic: {}",
            cached_doc["diagnostics"]
        );
    }
}

#[test]
fn current_scope_self_matches_full_walk_for_codex_child_limits_and_claude_sibling_subagents() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Part 1 (B4a): Codex parent + child with `rate_limits` + unrelated rollout linked only
    // via `payload.session_id` (filename stem differs from `cx_par`).
    let codex_home = sandbox.path().join("codex");
    let codex_day = codex_home.join("sessions/2026/10/05");
    std::fs::create_dir_all(&codex_day).expect("codex dir");
    let cx_par = "019f0000-0000-7000-8000-00b400000001";
    let cx_child = "019f0000-0000-7000-8000-00b400000002";
    let cx_alias = "019f0000-0000-7000-8000-00b400000003";
    std::fs::write(
        codex_day.join(format!("rollout-2026-10-05T10-00-00-{cx_par}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-10-05T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":110}},"last_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":110}}}}}}}}"#,
                "\n"
            ),
            id = cx_par
        ),
    )
    .expect("write cx_par");
    std::fs::write(
        codex_day.join(format!("rollout-2026-10-05T10-01-00-{cx_child}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-10-05T10:01:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:01:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:01:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}},"last_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}}}},"rate_limits":{{"limit_id":"codex","primary":{{"used_percent":30.0,"window_minutes":300,"resets_at":1791200000}}}}}}}}"#,
                "\n"
            ),
            id = cx_child,
            par = cx_par
        ),
    )
    .expect("write cx_child");
    std::fs::write(
        codex_day.join(format!("rollout-2026-10-05T10-02-00-{cx_alias}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-10-05T10:02:00Z","type":"session_meta","payload":{{"id":"{id}","session_id":"{par}","cwd":"/Users/dev/proj","cli_version":"99.0.0"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:02:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:02:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}},"last_token_usage":{{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":25}}}}}}}}"#,
                "\n"
            ),
            id = cx_alias,
            par = cx_par
        ),
    )
    .expect("write cx_alias");

    // Part 2 (B4b): Claude session with a nested `progress` copy whose original subagent
    // transcript was copied under a sibling session's `other/subagents/` directory.
    let claude_config = sandbox.path().join("claude");
    let claude_proj = claude_config.join("projects/-Users-dev-proj");
    let sibling_sub = claude_proj.join("sess-other/subagents");
    std::fs::create_dir_all(&sibling_sub).expect("sibling subagents");
    std::fs::write(
        claude_proj.join("sess-target.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-main-1","sessionId":"sess-target","requestId":"r-main-1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:00:00Z","message":{"id":"m-main-1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":20}}}"#,
            "\n",
            r#"{"type":"progress","uuid":"u-prog-1","sessionId":"sess-target","timestamp":"2026-10-05T10:01:00Z","data":{"type":"agent_progress","agentId":"subx","message":{"type":"assistant","uuid":"u-subx-1","requestId":"r-subx-1","timestamp":"2026-10-05T10:01:00Z","message":{"id":"m-subx-1","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":10}}}}}"#,
            "\n"
        ),
    )
    .expect("write sess-target");
    std::fs::write(
        sibling_sub.join("agent-subx.jsonl"),
        concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"subx","uuid":"u-subx-1","sessionId":"sess-target","requestId":"r-subx-1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T10:01:00Z","message":{"id":"m-subx-1","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("write sibling subagent");

    std::fs::create_dir_all(sandbox.path().join("empty-ag/brain")).expect("empty ag dir");

    let run = |args: &[&str], env_var: Option<(&str, &str)>| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args(args)
            .args(["--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .env("CLAUDE_CONFIG_DIR", &claude_config)
            .env("CODEX_HOME", &codex_home)
            .env("ANTIGRAVITY_APP_DATA_DIR", sandbox.path().join("empty-ag"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE");
        if let Some((k, v)) = env_var {
            cmd.env(k, v);
        }
        cmd.output().expect("urollup runs")
    };

    // Warm cache first, then compare `--current --scope self` against `--session --scope self --no-cache`.
    assert_eq!(run(&["report", "--all"], None).status.code(), Some(0));

    let codex_current_out =
        run(&["report", "--current", "--scope", "self"], Some(("CODEX_THREAD_ID", cx_par)));
    let codex_full_out =
        run(&["report", "--session", cx_par, "--scope", "self", "--no-cache"], None);
    assert_eq!(codex_current_out.status.code(), Some(0));
    assert_eq!(codex_full_out.status.code(), Some(0));
    let codex_current_doc: serde_json::Value =
        serde_json::from_slice(&codex_current_out.stdout).expect("codex current json");
    let codex_full_doc: serde_json::Value =
        serde_json::from_slice(&codex_full_out.stdout).expect("codex full json");
    assert_eq!(codex_current_doc["totals"], codex_full_doc["totals"]);
    assert_eq!(codex_current_doc["coverage"], codex_full_doc["coverage"]);
    assert_eq!(codex_current_doc["diagnostics"], codex_full_doc["diagnostics"]);
    assert_eq!(codex_current_doc["coverage"]["limit_observations"], serde_json::json!(1));
    assert!(
        codex_current_doc["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "format-drift"),
        "payload.session_id rollout's format-drift must stay in component: {}",
        codex_current_doc["diagnostics"]
    );

    let claude_current_out = run(
        &["report", "--current", "--scope", "self"],
        Some(("CLAUDE_CODE_SESSION_ID", "sess-target")),
    );
    let claude_full_out =
        run(&["report", "--session", "sess-target", "--scope", "self", "--no-cache"], None);
    assert_eq!(claude_current_out.status.code(), Some(0));
    assert_eq!(claude_full_out.status.code(), Some(0));
    let claude_current_doc: serde_json::Value =
        serde_json::from_slice(&claude_current_out.stdout).expect("claude current json");
    let claude_full_doc: serde_json::Value =
        serde_json::from_slice(&claude_full_out.stdout).expect("claude full json");
    assert_eq!(claude_current_doc["totals"], claude_full_doc["totals"]);
    assert_eq!(claude_current_doc["coverage"], claude_full_doc["coverage"]);
    assert_eq!(claude_current_doc["diagnostics"], claude_full_doc["diagnostics"]);
    assert_eq!(
        claude_current_doc["diagnostics"],
        serde_json::json!([]),
        "sibling subagent original must resolve nested copy without diagnostic"
    );
}

#[test]
fn directory_source_subsets_do_not_poison_cache_and_deleted_parent_emits_thread_orphan_under_since()
{
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");

    // Part 1 (B5a): Antigravity orphan conversation whose `conversation_summaries.db` sits
    // at `<ag_home>`, warmed first via a directory subset `--source <ag_home>/brain/<orphan>`.
    let ag_home = sandbox.path().join("antigravity");
    let ag_orphan = "11111111-1111-4111-8111-00000000b501";
    let ag_missing_par = "11111111-1111-4111-8111-00000000b500";
    let ag_par = "11111111-1111-4111-8111-00000000b502";
    let ag_child = "11111111-1111-4111-8111-00000000b503";
    for (id, tok) in [(ag_orphan, 50_u64), (ag_par, 100), (ag_child, 60)] {
        let dir = ag_home.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&dir).expect("ag dir");
        std::fs::write(
            dir.join("transcript.jsonl"),
            format!(
                r#"{{"type":"PLANNER_RESPONSE","step_index":0,"created_at":"2026-09-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":{tok},"cache_read_tokens":0,"output_tokens":10}}"#
            ) + "\n",
        )
        .expect("write ag");
    }
    let db = rusqlite::Connection::open(ag_home.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        )",
        [],
    )
    .expect("create table");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, '[\"file:///Users/dev/proj\"]', '')",
        (ag_orphan, ag_missing_par),
    )
    .expect("ins orphan");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/proj\"]', '')",
        [ag_par],
    )
    .expect("ins ag_par");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, '[\"file:///Users/dev/proj\"]', '')",
        (ag_child, ag_par),
    )
    .expect("ins ag_child");
    drop(db);

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args(["--no-default-sources", "--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // Subset directory run on `<ag_home>/brain/<ag_orphan>` (no `conversation_summaries.db`!).
    let subset_dir = ag_home.join("brain").join(ag_orphan);
    assert_eq!(
        run(&["report", "--all", "--source", subset_dir.to_str().unwrap()]).status.code(),
        Some(0)
    );

    // Full-root `--since` run must NOT be poisoned by the subset run: `thread-orphan` must appear!
    let cached_subset =
        run(&["report", "--all", "--since", "2026-09-10", "--source", ag_home.to_str().unwrap()]);
    let uncached_subset = run(&[
        "report",
        "--all",
        "--since",
        "2026-09-10",
        "--no-cache",
        "--source",
        ag_home.to_str().unwrap(),
    ]);
    assert_eq!(cached_subset.status.code(), Some(0));
    assert_eq!(uncached_subset.status.code(), Some(0));
    let cached_subset_doc: serde_json::Value =
        serde_json::from_slice(&cached_subset.stdout).expect("cached subset");
    let uncached_subset_doc: serde_json::Value =
        serde_json::from_slice(&uncached_subset.stdout).expect("uncached subset");
    assert_eq!(cached_subset_doc["diagnostics"], uncached_subset_doc["diagnostics"]);
    assert!(
        cached_subset_doc["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "thread-orphan"),
        "subset --source run must not hide thread-orphan on full-root --since: {}",
        cached_subset_doc["diagnostics"]
    );

    // Part 2 (B5b): Codex parent + child (Sept 1) alongside Antigravity `ag_par` + `ag_child`
    // (Sept 1). Warm cache cleanly, then delete BOTH parent files and verify `--since` keeps
    // both newly orphaned children and emits `thread-orphan` identically to `--no-cache`.
    let codex_home = sandbox.path().join("codex");
    let codex_day = codex_home.join("sessions/2026/09/01");
    std::fs::create_dir_all(&codex_day).expect("codex dir");
    let cx_par = "019f0000-0000-7000-8000-00b500000001";
    let cx_child = "019f0000-0000-7000-8000-00b500000002";
    let cx_par_path = codex_day.join(format!("rollout-2026-09-01T10-00-00-{cx_par}.jsonl"));
    std::fs::write(
        &cx_par_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:00:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":80,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":90}},"last_token_usage":{{"input_tokens":80,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":90}}}}}}}}"#,
                "\n"
            ),
            id = cx_par
        ),
    )
    .expect("write cx_par");
    std::fs::write(
        codex_day.join(format!("rollout-2026-09-01T10-05-00-{cx_child}.jsonl")),
        format!(
            concat!(
                r#"{{"timestamp":"2026-09-01T10:05:00Z","type":"session_meta","payload":{{"id":"{id}","parent_thread_id":"{par}","cwd":"/Users/dev/proj"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:05:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/proj","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-09-01T10:05:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}},"last_token_usage":{{"input_tokens":40,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":50}}}}}}}}"#,
                "\n"
            ),
            id = cx_child,
            par = cx_par
        ),
    )
    .expect("write cx_child");

    // Warm full cache across both Codex and Antigravity.
    assert_eq!(
        run(&[
            "report",
            "--all",
            "--source",
            codex_home.to_str().unwrap(),
            "--source",
            ag_home.to_str().unwrap(),
        ])
        .status
        .code(),
        Some(0)
    );

    // Delete both parent files while leaving the cached clean children untouched.
    std::fs::remove_file(&cx_par_path).expect("delete codex parent");
    std::fs::remove_dir_all(ag_home.join("brain").join(ag_par)).expect("delete ag parent");

    let cached_orphan = run(&[
        "report",
        "--all",
        "--since",
        "2026-09-10",
        "--source",
        codex_home.to_str().unwrap(),
        "--source",
        ag_home.to_str().unwrap(),
    ]);
    let uncached_orphan = run(&[
        "report",
        "--all",
        "--since",
        "2026-09-10",
        "--no-cache",
        "--source",
        codex_home.to_str().unwrap(),
        "--source",
        ag_home.to_str().unwrap(),
    ]);
    assert_eq!(cached_orphan.status.code(), Some(0));
    assert_eq!(uncached_orphan.status.code(), Some(0));
    let cached_orphan_doc: serde_json::Value =
        serde_json::from_slice(&cached_orphan.stdout).expect("cached orphan");
    let uncached_orphan_doc: serde_json::Value =
        serde_json::from_slice(&uncached_orphan.stdout).expect("uncached orphan");
    assert_eq!(cached_orphan_doc["diagnostics"], uncached_orphan_doc["diagnostics"]);
    assert_eq!(cached_orphan_doc["coverage"], uncached_orphan_doc["coverage"]);
    assert_eq!(cached_orphan_doc["totals"], uncached_orphan_doc["totals"]);
    // 3 thread-orphans total: `ag_orphan`, `ag_child`, and `cx_child`!
    let orphan_diag = cached_orphan_doc["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "thread-orphan")
        .expect("expected thread-orphan diagnostic");
    assert_eq!(orphan_diag["count"], serde_json::json!(3));
}

#[test]
fn claude_deleted_parent_subagent_preserves_project_since_witness_and_diagnostics() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let cache_dir = sandbox.path().join("cache");
    let claude_home = sandbox.path().join("claude");
    let proj_dir = claude_home.join("projects/-wrk-proj-a");
    let sub_dir = proj_dir.join("aaa-parent/subagents");
    std::fs::create_dir_all(&sub_dir).expect("claude sub dir");

    let parent_path = proj_dir.join("aaa-parent.jsonl");
    std::fs::write(
        &parent_path,
        concat!(
            r#"{"type":"assistant","uuid":"u-p1","sessionId":"aaa-parent","cwd":"/wrk/proj-a","timestamp":"2026-09-01T10:00:00Z","message":{"id":"msg_p1","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"tool_use","id":"toolu_sub1","name":"Agent","input":{}}],"usage":{"input_tokens":100,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("write parent");

    // Subagent lives in a subdirectory of parent's cwd (`/wrk/proj-a/subpkg`): while the
    // parent exists it inherits `proj-a`; once the parent file is deleted it resolves to
    // `subpkg`.
    std::fs::write(
        sub_dir.join("agent-a1.jsonl"),
        concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"a1","uuid":"u-a1","sessionId":"aaa-parent","cwd":"/wrk/proj-a/subpkg","timestamp":"2026-09-01T10:01:00Z","message":{"id":"msg_a1","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"done"}],"usage":{"input_tokens":50,"output_tokens":5}}}"#,
            "\n"
        ),
    )
    .expect("write subagent");
    std::fs::write(sub_dir.join("agent-a1.meta.json"), r#"{"toolUseId":"toolu_sub1"}"#)
        .expect("write meta");

    // Second older `proj-a` session that sorts after `aaa-parent`.
    std::fs::write(
        proj_dir.join("zzz-old2.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-o2","sessionId":"zzz-old2","cwd":"/wrk/proj-a","timestamp":"2026-09-01T11:00:00Z","message":{"id":"msg_o2","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"ok"}],"usage":{"input_tokens":80,"output_tokens":8}}}"#,
            "\n"
        ),
    )
    .expect("write old2");

    // Newer unrelated `proj-b` session with an interior malformed line (agent-level gap
    // and subject-less `malformed-line` diagnostic).
    std::fs::write(
        proj_dir.join("zzz-bad.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u-b1","sessionId":"zzz-bad","cwd":"/wrk/proj-b","timestamp":"2026-09-15T10:00:00Z","message":{"id":"msg_b1","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"hi"}],"usage":{"input_tokens":40,"output_tokens":4}}}"#,
            "\n",
            "{not valid json\n",
            r#"{"type":"assistant","uuid":"u-b2","sessionId":"zzz-bad","cwd":"/wrk/proj-b","timestamp":"2026-09-15T10:01:00Z","message":{"id":"msg_b2","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"bye"}],"usage":{"input_tokens":40,"output_tokens":4}}}"#,
            "\n"
        ),
    )
    .expect("write bad");

    let run = |extra: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_urollup"))
            .args(extra)
            .args(["--no-default-sources", "--format", "json", "--timezone", "UTC"])
            .env("NO_COLOR", "1")
            .env("UROLLUP_CACHE_DIR", &cache_dir)
            .output()
            .expect("urollup runs")
    };

    // 1. Warm the cache with a full run while `aaa-parent.jsonl` is still present.
    let warm = run(&["report", "--all", "--source", claude_home.to_str().unwrap()]);
    assert_eq!(warm.status.code(), Some(0));

    // 2. Delete the parent session file, leaving `agent-a1.jsonl` orphaned.
    std::fs::remove_file(&parent_path).expect("remove parent");

    // 3. Verify `cached == uncached` for BOTH `--project proj-a` (would have used stale
    //    `Guaranteed` hint on `agent-a1` and pruned `zzz-old2`) and `--project subpkg`
    //    (would have used stale `Excluded` hint on `agent-a1` and pruned it).
    for project in ["proj-a", "subpkg"] {
        let cached = run(&[
            "report",
            "--source",
            claude_home.to_str().unwrap(),
            "--project",
            project,
            "--since",
            "2026-09-05",
        ]);
        let uncached = run(&[
            "report",
            "--source",
            claude_home.to_str().unwrap(),
            "--project",
            project,
            "--since",
            "2026-09-05",
            "--no-cache",
        ]);
        assert_eq!(cached.status.code(), Some(0));
        assert_eq!(uncached.status.code(), Some(0));
        let cached_doc: serde_json::Value =
            serde_json::from_slice(&cached.stdout).expect("cached json");
        let uncached_doc: serde_json::Value =
            serde_json::from_slice(&uncached.stdout).expect("uncached json");
        assert_eq!(
            cached_doc["diagnostics"], uncached_doc["diagnostics"],
            "diagnostics diverged for --project {project}"
        );
        assert_eq!(
            cached_doc["coverage"], uncached_doc["coverage"],
            "coverage diverged for --project {project}"
        );
        assert_eq!(
            cached_doc["totals"], uncached_doc["totals"],
            "totals diverged for --project {project}"
        );
        assert!(
            cached_doc["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "malformed-line"),
            "expected malformed-line diagnostic for --project {project}: {}",
            cached_doc["diagnostics"]
        );
    }
}

#[test]
fn sessions_exposes_source_paths_parent_lineage_and_opt_in_with_meta_across_all_agents() {
    use std::io::Write as _;

    let sandbox = tempfile::tempdir().expect("tempdir");

    // Claude: parent + subagent, with custom-title, isMeta prompt skip, and long first prompt.
    let cl_proj = sandbox.path().join("claude/projects/-Users-dev-alpha");
    let cl_sub_dir = cl_proj.join("cl-parent/subagents");
    std::fs::create_dir_all(&cl_sub_dir).expect("claude sub dir");
    let long_prompt = format!("{} tail-marker", "word ".repeat(60));
    let cl_parent_path = cl_proj.join("cl-parent.jsonl");
    std::fs::write(
        &cl_parent_path,
        format!(
            concat!(
                r#"{{"type":"user","isMeta":true,"sessionId":"cl-parent","cwd":"/Users/dev/alpha","message":{{"role":"user","content":"DO-NOT-LEAK-META"}}}}"#,
                "\n",
                r#"{{"type":"user","sessionId":"cl-parent","cwd":"/Users/dev/alpha","message":{{"role":"user","content":"{prompt}"}}}}"#,
                "\n",
                r#"{{"type":"assistant","uuid":"u-p1","sessionId":"cl-parent","requestId":"r-p1","cwd":"/Users/dev/alpha","timestamp":"2026-10-05T10:00:00Z","message":{{"id":"m-p1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"output_tokens":20}}}}}}"#,
                "\n",
                r#"{{"type":"custom-title","customTitle":"Claude   Parent   Title"}}"#,
                "\n"
            ),
            prompt = long_prompt
        ),
    )
    .expect("cl parent");
    let cl_child_path = cl_sub_dir.join("agent-sub1.jsonl");
    std::fs::write(
        &cl_child_path,
        concat!(
            r#"{"type":"user","isSidechain":true,"agentId":"sub1","sessionId":"cl-parent","cwd":"/Users/dev/alpha","message":{"role":"user","content":"Subagent task"}}"#,
            "\n",
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u-c1","sessionId":"cl-parent","requestId":"r-c1","cwd":"/Users/dev/alpha","timestamp":"2026-10-05T10:01:00Z","message":{"id":"m-c1","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .expect("cl child");

    // Codex: multi-file parent (rollout + compressed twin) + spawned child.
    let cx_home = sandbox.path().join("codex");
    let cx_day = cx_home.join("sessions/2026/10/05");
    std::fs::create_dir_all(&cx_day).expect("codex dir");
    let cx_parent = "019f0000-0000-7000-8000-009500000001";
    let cx_child = "019f0000-0000-7000-8000-009500000002";
    let cx_parent_plain = cx_day.join(format!("rollout-2026-10-05T10-00-00-{cx_parent}.jsonl"));
    let cx_parent_gz = cx_day.join(format!("rollout-2026-10-05T10-00-00-{cx_parent}.jsonl.gz"));
    let cx_parent_body = format!(
        concat!(
            r#"{{"timestamp":"2026-10-05T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/Users/dev/beta"}}}}"#,
            "\n",
            r#"{{"timestamp":"2026-10-05T10:00:01Z","type":"response_item","payload":{{"type":"message","role":"user","content":[{{"type":"input_text","text":"<env_ctx>"}}]}}}}"#,
            "\n",
            r#"{{"timestamp":"2026-10-05T10:00:02Z","type":"event_msg","payload":{{"type":"user_message","message":"Codex real user prompt"}}}}"#,
            "\n",
            r#"{{"timestamp":"2026-10-05T10:00:03Z","type":"turn_context","payload":{{"cwd":"/Users/dev/beta","model":"gpt-5.4"}}}}"#,
            "\n",
            r#"{{"timestamp":"2026-10-05T10:00:04Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":200,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":210}},"last_token_usage":{{"input_tokens":200,"cached_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":210}}}}}}}}"#,
            "\n"
        ),
        id = cx_parent
    );
    std::fs::write(&cx_parent_plain, &cx_parent_body).expect("cx plain");
    let mut gz = flate2::write::GzEncoder::new(
        std::fs::File::create(&cx_parent_gz).unwrap(),
        flate2::Compression::default(),
    );
    gz.write_all(cx_parent_body.as_bytes()).unwrap();
    gz.finish().unwrap();

    let cx_child_path = cx_day.join(format!("rollout-2026-10-05T10-05-00-{cx_child}.jsonl"));
    std::fs::write(
        &cx_child_path,
        format!(
            concat!(
                r#"{{"timestamp":"2026-10-05T10:05:00Z","type":"session_meta","payload":{{"id":"{cid}","parent_thread_id":"{pid}","cwd":"/Users/dev/beta"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:05:01Z","type":"turn_context","payload":{{"cwd":"/Users/dev/beta","model":"gpt-5.4"}}}}"#,
                "\n",
                r#"{{"timestamp":"2026-10-05T10:05:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":55}},"last_token_usage":{{"input_tokens":50,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":55}}}}}}}}"#,
                "\n"
            ),
            cid = cx_child,
            pid = cx_parent
        ),
    )
    .expect("cx child");

    // Antigravity: parent + child with conversation_summaries.db (`title` + `workspace_uris`).
    let ag_home = sandbox.path().join("antigravity");
    let ag_parent = "33333333-3333-4333-8333-000000000001";
    let ag_child = "33333333-3333-4333-8333-000000000002";
    for (id, prompt, tok) in
        [(ag_parent, "Antigravity parent prompt", 300_u64), (ag_child, "AG child prompt", 60)]
    {
        let logs = ag_home.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&logs).expect("ag logs");
        std::fs::write(
            logs.join("transcript.jsonl"),
            format!(
                concat!(
                    r#"{{"type":"USER_INPUT","step_index":0,"created_at":"2026-10-05T10:00:00Z","content":"{prompt}"}}"#,
                    "\n",
                    r#"{{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-10-05T10:00:05Z","model":"gemini-4-neon-high","input_tokens":{tok},"cache_read_tokens":0,"output_tokens":10}}"#,
                    "\n"
                ),
                prompt = prompt,
                tok = tok
            ),
        )
        .expect("write ag");
    }
    let db = rusqlite::Connection::open(ag_home.join("conversation_summaries.db")).expect("db");
    db.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT,
            title TEXT
        )",
        [],
    )
    .expect("create");
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, '', '[\"file:///Users/dev/gamma\"]', '', 'AG Parent Title')",
        [ag_parent],
    )
    .unwrap();
    db.execute(
        "INSERT INTO conversation_summaries VALUES (?1, ?2, '[\"file:///Users/dev/gamma\"]', 'helper', 'AG Child Title')",
        (ag_child, ag_parent),
    )
    .unwrap();
    drop(db);

    let claude_root = sandbox.path().join("claude");
    let run_sessions = |extra: &[&str]| -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        cmd.args([
            "sessions",
            "--all",
            "--no-default-sources",
            "--no-cache",
            "--timezone",
            "UTC",
            "--source",
            claude_root.to_str().unwrap(),
            "--source",
            cx_home.to_str().unwrap(),
            "--source",
            ag_home.to_str().unwrap(),
        ])
        .args(extra)
        .env("NO_COLOR", "1");
        cmd.output().expect("urollup runs")
    };

    // 1. Default JSON (no `--with-meta`): emits source_path/source_paths/parent_thread/parent_session,
    //    and leaks ZERO prompt/title/cwd metadata!
    let default_out = run_sessions(&["--format", "json"]);
    assert_eq!(
        default_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&default_out.stderr)
    );
    let default_stdout = String::from_utf8_lossy(&default_out.stdout);
    assert!(!default_stdout.contains("Claude Parent Title"));
    assert!(!default_stdout.contains("Codex real user prompt"));
    assert!(!default_stdout.contains("Antigravity parent prompt"));
    assert!(!default_stdout.contains("AG Parent Title"));
    assert!(!default_stdout.contains("DO-NOT-LEAK-META"));

    let doc: serde_json::Value = serde_json::from_slice(&default_out.stdout).expect("json");
    let rows = doc["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 6);
    let find_sess = |native: &str| {
        rows.iter()
            .find(|r| r["session"].as_str() == Some(native))
            .unwrap_or_else(|| panic!("missing session {native} in {rows:?}"))
    };

    // Verify source_path, source_paths (including multi-file Codex), parent_thread, parent_session.
    let claude_parent = find_sess("cl-parent");
    let claude_child = find_sess("cl-parent/sub1");
    assert_eq!(
        claude_parent["source_path"].as_str(),
        Some(cl_parent_path.to_string_lossy().replace('\\', "/").as_str())
    );
    assert_eq!(
        claude_child["source_path"].as_str(),
        Some(cl_child_path.to_string_lossy().replace('\\', "/").as_str())
    );
    assert_eq!(claude_child["parent_thread"], claude_parent["thread"]);
    assert_eq!(claude_child["parent_session"].as_str(), Some("cl-parent"));
    assert!(claude_parent.get("parent_thread").is_none());
    assert!(claude_parent.get("meta").is_none());

    let codex_parent = find_sess(cx_parent);
    let codex_child = find_sess(cx_child);
    assert_eq!(
        codex_parent["source_paths"].as_array().unwrap().len(),
        2,
        "multi-file Codex session"
    );
    assert_eq!(codex_child["parent_thread"], codex_parent["thread"]);
    assert_eq!(codex_child["parent_session"].as_str(), Some(cx_parent));

    let ag_p = find_sess(ag_parent);
    let ag_c = find_sess(ag_child);
    assert_eq!(ag_c["parent_thread"], ag_p["thread"]);
    assert_eq!(ag_c["parent_session"].as_str(), Some(ag_parent));

    // 2. Opt-in `--with-meta` in JSON, JSONL, and YAML populates meta cleanly.
    let meta_out = run_sessions(&["--format", "json", "--with-meta"]);
    assert_eq!(meta_out.status.code(), Some(0), "{}", String::from_utf8_lossy(&meta_out.stderr));
    let meta_doc: serde_json::Value = serde_json::from_slice(&meta_out.stdout).expect("json");
    let meta_rows = meta_doc["rows"].as_array().expect("rows");
    let find_meta =
        |native: &str| meta_rows.iter().find(|r| r["session"].as_str() == Some(native)).unwrap();

    let claude_meta = &find_meta("cl-parent")["meta"];
    assert_eq!(claude_meta["title"].as_str(), Some("Claude Parent Title"));
    assert_eq!(claude_meta["cwd"].as_str(), Some("/Users/dev/alpha"));
    let cl_prompt = claude_meta["first_prompt"].as_str().expect("first_prompt");
    assert!(cl_prompt.ends_with("..."), "expected truncation: {cl_prompt}");
    assert_eq!(cl_prompt.chars().count(), 203);

    let codex_meta = &find_meta(cx_parent)["meta"];
    assert_eq!(codex_meta["first_prompt"].as_str(), Some("Codex real user prompt"));
    assert_eq!(codex_meta["cwd"].as_str(), Some("/Users/dev/beta"));

    let ag_p_meta = &find_meta(ag_parent)["meta"];
    assert_eq!(ag_p_meta["title"].as_str(), Some("AG Parent Title"));
    assert_eq!(ag_p_meta["first_prompt"].as_str(), Some("Antigravity parent prompt"));
    assert_eq!(ag_p_meta["cwd"].as_str(), Some("/Users/dev/gamma"));

    // Verify JSONL and YAML include the new fields cleanly too.
    let jsonl_out = run_sessions(&["--format", "jsonl", "--with-meta"]);
    assert_eq!(jsonl_out.status.code(), Some(0));
    let jsonl_text = String::from_utf8_lossy(&jsonl_out.stdout);
    assert!(jsonl_text.contains("\"parent_session\":\"cl-parent\""));
    assert!(jsonl_text.contains("\"title\":\"AG Parent Title\""));

    let yaml_out = run_sessions(&["--format", "yaml", "--with-meta"]);
    assert_eq!(yaml_out.status.code(), Some(0));
    let yaml_text = String::from_utf8_lossy(&yaml_out.stdout);
    assert!(yaml_text.contains("source_path:"));
    assert!(yaml_text.contains("parent_session:"));
    assert!(yaml_text.contains("first_prompt:"));
}

#[test]
fn sessions_from_and_sources_from_support_files_stdin_and_per_selector_time_bounds() {
    use std::io::Write as _;
    use std::process::Stdio;

    let sandbox = tempfile::tempdir().expect("tempdir");
    let root_a = sandbox.path().join("host-a/projects/-Users-dev-proj");
    let root_b = sandbox.path().join("host-b/projects/-Users-dev-proj");
    std::fs::create_dir_all(root_a.join("coord/subagents")).unwrap();
    std::fs::create_dir_all(&root_b).unwrap();

    // Coordinator: two requests (before T1 = 100+10=110, after T1 = 200+20=220) + spawned subagent
    // with one request before T1 (30+3=33) and one after T1 (40+4=44).
    std::fs::write(
        root_a.join("coord.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u1","sessionId":"coord","requestId":"r1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T09:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":10}}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u2","sessionId":"coord","requestId":"r2","cwd":"/Users/dev/proj","timestamp":"2026-10-05T15:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root_a.join("coord/subagents/agent-sub1.jsonl"),
        concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u3","sessionId":"coord","requestId":"r3","cwd":"/Users/dev/proj","timestamp":"2026-10-05T09:30:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":30,"output_tokens":3}}}"#,
            "\n",
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u4","sessionId":"coord","requestId":"r4","cwd":"/Users/dev/proj","timestamp":"2026-10-05T16:00:00Z","message":{"id":"m4","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":4}}}"#,
            "\n"
        ),
    )
    .unwrap();
    // Worker session on second root: early request (50+5=55) before T1, kept intact when unsliced!
    std::fs::write(
        root_b.join("worker1.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u5","sessionId":"worker1","requestId":"r5","cwd":"/Users/dev/proj","timestamp":"2026-10-04T08:00:00Z","message":{"id":"m5","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":5}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let sources_list = sandbox.path().join("sources.txt");
    std::fs::write(
        &sources_list,
        format!("# host roots\n{}\n\n{}\n", root_a.display(), root_b.display()),
    )
    .unwrap();

    let sessions_list = sandbox.path().join("sessions.tsv");
    std::fs::write(
        &sessions_list,
        "# slice coord (+ descendants) from 12:00Z onward, keep worker1 whole\ncoord\t2026-10-05T12:00:00Z\nworker1\n",
    )
    .unwrap();

    // Check report, daily, and sessions ALL honor per-selector time bounds consistently:
    // coord (220) + coord/sub1 (44) + worker1 (55) = 319 tokens across 3 requests.
    let rep = urollup(&[
        "report",
        "--sources-from",
        sources_list.to_str().unwrap(),
        "--sessions-from",
        sessions_list.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
        "--timezone",
        "UTC",
    ]);
    assert_eq!(rep.status.code(), Some(0), "{}", String::from_utf8_lossy(&rep.stderr));
    let rep_doc: serde_json::Value = serde_json::from_slice(&rep.stdout).expect("json");
    assert_eq!(rep_doc["totals"]["requests"]["owned"], 3);
    assert_eq!(rep_doc["totals"]["tokens"]["total"], 319);

    let day = urollup(&[
        "daily",
        "--sources-from",
        sources_list.to_str().unwrap(),
        "--sessions-from",
        sessions_list.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
        "--timezone",
        "UTC",
    ]);
    assert_eq!(day.status.code(), Some(0), "{}", String::from_utf8_lossy(&day.stderr));
    let day_doc: serde_json::Value = serde_json::from_slice(&day.stdout).expect("json");
    let day_rows = day_doc["rows"].as_array().unwrap();
    assert_eq!(day_rows.len(), 2);
    assert_eq!(day_rows[0]["date"].as_str(), Some("2026-10-04"));
    assert_eq!(day_rows[0]["tokens"]["total"], 55);
    assert_eq!(day_rows[1]["date"].as_str(), Some("2026-10-05"));
    assert_eq!(day_rows[1]["tokens"]["total"], 264);

    let sess = urollup(&[
        "sessions",
        "--sources-from",
        sources_list.to_str().unwrap(),
        "--sessions-from",
        sessions_list.to_str().unwrap(),
        "--no-default-sources",
        "--no-cache",
        "--format",
        "json",
        "--timezone",
        "UTC",
    ]);
    assert_eq!(sess.status.code(), Some(0), "{}", String::from_utf8_lossy(&sess.stderr));
    let sess_doc: serde_json::Value = serde_json::from_slice(&sess.stdout).expect("json");
    let srows = sess_doc["rows"].as_array().unwrap();
    assert_eq!(srows.len(), 3);
    let tok_for = |native: &str| {
        srows.iter().find(|r| r["session"].as_str() == Some(native)).unwrap()["tokens"]["total"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(tok_for("coord"), 220);
    assert_eq!(tok_for("coord/sub1"), 44);
    assert_eq!(tok_for("worker1"), 55);

    // Pipe `--sessions-from -` through real process stdin with two unioned windows on `coord`
    // (before 10:00Z AND after 14:00Z) -> keeps BOTH coord requests (330) + both sub1 (77) = 407.
    let mut child = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--sources-from",
            sources_list.to_str().unwrap(),
            "--sessions-from",
            "-",
            "--no-default-sources",
            "--no-cache",
            "--format",
            "json",
            "--timezone",
            "UTC",
        ])
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn urollup");
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "coord\t\t2026-10-05T10:00:00Z").unwrap();
        writeln!(stdin, "coord\t2026-10-05T14:00:00Z").unwrap();
    }
    let piped = child.wait_with_output().expect("wait");
    assert_eq!(piped.status.code(), Some(0), "{}", String::from_utf8_lossy(&piped.stderr));
    let piped_doc: serde_json::Value = serde_json::from_slice(&piped.stdout).expect("json");
    assert_eq!(piped_doc["totals"]["tokens"]["total"], 407);
}

#[test]
fn current_combined_with_bounded_sessions_from_preserves_per_selector_bounds() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let root = sandbox.path().join("claude/projects/-Users-dev-proj");
    std::fs::create_dir_all(root.join("coord/subagents")).unwrap();

    // Coordinator: 09:00Z (110 tokens) and 15:00Z (220 tokens).
    std::fs::write(
        root.join("coord.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u1","sessionId":"coord","requestId":"r1","cwd":"/Users/dev/proj","timestamp":"2026-10-05T09:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":10}}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"u2","sessionId":"coord","requestId":"r2","cwd":"/Users/dev/proj","timestamp":"2026-10-05T15:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .unwrap();
    // Descendant subagent: 09:30Z (33 tokens) and 16:00Z (44 tokens).
    std::fs::write(
        root.join("coord/subagents/agent-sub1.jsonl"),
        concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u3","sessionId":"coord","requestId":"r3","cwd":"/Users/dev/proj","timestamp":"2026-10-05T09:30:00Z","message":{"id":"m3","model":"claude-opus-5-5","usage":{"input_tokens":30,"output_tokens":3}}}"#,
            "\n",
            r#"{"type":"assistant","isSidechain":true,"agentId":"sub1","uuid":"u4","sessionId":"coord","requestId":"r4","cwd":"/Users/dev/proj","timestamp":"2026-10-05T16:00:00Z","message":{"id":"m4","model":"claude-opus-5-5","usage":{"input_tokens":40,"output_tokens":4}}}"#,
            "\n"
        ),
    )
    .unwrap();
    // Unrelated session listed in `--sessions-from` (excluded by `--current` intersection).
    std::fs::write(
        root.join("worker1.jsonl"),
        concat!(
            r#"{"type":"assistant","uuid":"u5","sessionId":"worker1","requestId":"r5","cwd":"/Users/dev/proj","timestamp":"2026-10-05T15:30:00Z","message":{"id":"m5","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":5}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let sessions_list = sandbox.path().join("sessions.tsv");
    std::fs::write(&sessions_list, "coord\t2026-10-05T12:00:00Z\t2026-10-05T17:00:00Z\nworker1\n")
        .unwrap();

    let run_current = |subcommand: &str, extra_args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_urollup"));
        for var in [
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_THREAD_ID",
            "CODEX_SESSION_ID",
            "ANTIGRAVITY_CONVERSATION_ID",
            "PI_SESSION_ID",
            "PI_SESSION_FILE",
        ] {
            cmd.env_remove(var);
        }
        cmd.args([
            subcommand,
            "--current",
            "--source",
            root.to_str().unwrap(),
            "--sessions-from",
            sessions_list.to_str().unwrap(),
            "--no-default-sources",
            "--no-cache",
            "--format",
            "json",
            "--timezone",
            "UTC",
        ])
        .args(extra_args)
        .env("NO_COLOR", "1")
        .env("CLAUDE_CODE_SESSION_ID", "coord")
        .output()
        .expect("urollup runs")
    };

    // 1. Per-selector bound applies to `--current` and its descendants (drops 09:00Z, 09:30Z,
    //    and non-current `worker1`), leaving coord 15:00Z (220) + sub1 16:00Z (44) = 264.
    let bounded = run_current("report", &[]);
    assert_eq!(bounded.status.code(), Some(0), "{}", String::from_utf8_lossy(&bounded.stderr));
    let bounded_doc: serde_json::Value = serde_json::from_slice(&bounded.stdout).expect("json");
    assert_eq!(bounded_doc["totals"]["requests"]["owned"], 2);
    assert_eq!(bounded_doc["totals"]["tokens"]["total"], 264);

    // 2. Overlapping global + per-selector sub-window `[08:00Z, 15:30Z) ∩ [12:00Z, 17:00Z)`
    //    = `[12:00Z, 15:30Z)` keeps only coord 15:00Z (220), dropping both earlier requests
    //    (09:00Z, 09:30Z) and sub1 16:00Z.
    let subwindow = run_current(
        "report",
        &["--since", "2026-10-05T08:00:00Z", "--until", "2026-10-05T15:30:00Z"],
    );
    assert_eq!(subwindow.status.code(), Some(0), "{}", String::from_utf8_lossy(&subwindow.stderr));
    let subwindow_doc: serde_json::Value = serde_json::from_slice(&subwindow.stdout).expect("json");
    assert_eq!(subwindow_doc["totals"]["requests"]["owned"], 1);
    assert_eq!(subwindow_doc["totals"]["tokens"]["total"], 220);

    // 3. Disjoint global + per-selector window `[, 11:00Z) ∩ [12:00Z, 17:00Z)` = ∅ yields
    //    zero matched requests rather than falling back to the global window.
    let disjoint = run_current("report", &["--until", "2026-10-05T11:00:00Z"]);
    assert_eq!(disjoint.status.code(), Some(0), "{}", String::from_utf8_lossy(&disjoint.stderr));
    let disjoint_doc: serde_json::Value = serde_json::from_slice(&disjoint.stdout).expect("json");
    assert_eq!(disjoint_doc["totals"]["requests"]["owned"], 0);
    assert!(disjoint_doc["totals"]["tokens"]["total"].is_null());

    let disjoint_daily = run_current("daily", &["--until", "2026-10-05T11:00:00Z"]);
    assert_eq!(
        disjoint_daily.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&disjoint_daily.stderr)
    );
    let disjoint_daily_doc: serde_json::Value =
        serde_json::from_slice(&disjoint_daily.stdout).expect("json");
    assert!(disjoint_daily_doc["rows"].as_array().unwrap().is_empty());

    let disjoint_sessions = run_current("sessions", &["--until", "2026-10-05T11:00:00Z"]);
    assert_eq!(
        disjoint_sessions.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&disjoint_sessions.stderr)
    );
    let disjoint_sessions_doc: serde_json::Value =
        serde_json::from_slice(&disjoint_sessions.stdout).expect("json");
    let rows = disjoint_sessions_doc["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter().all(|row| row["requests"]["owned"] == 0 && row["tokens"]["total"].is_null())
    );
}

#[test]
fn urollup_extra_sources_adds_roots_by_default_and_is_ignored_with_no_default_sources() {
    let sandbox = tempfile::tempdir().expect("tempdir");
    let empty_home = sandbox.path().join("empty-home");
    for sub in ["projects", "sessions", "archived_sessions", "brain"] {
        std::fs::create_dir_all(empty_home.join(sub)).unwrap();
    }
    let remote_a = sandbox.path().join("remote-a/projects/-Users-dev-r1");
    let remote_b = sandbox.path().join("remote-b/projects/-Users-dev-r2");
    std::fs::create_dir_all(&remote_a).unwrap();
    std::fs::create_dir_all(&remote_b).unwrap();
    std::fs::write(
        remote_a.join("s-a.jsonl"),
        r#"{"type":"assistant","uuid":"u1","sessionId":"s-a","requestId":"r1","cwd":"/Users/dev/r1","timestamp":"2026-10-05T10:00:00Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":10}}}"#
            .to_owned()
            + "\n",
    )
    .unwrap();
    std::fs::write(
        remote_b.join("s-b.jsonl"),
        r#"{"type":"assistant","uuid":"u2","sessionId":"s-b","requestId":"r2","cwd":"/Users/dev/r2","timestamp":"2026-10-05T11:00:00Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":20}}}"#
            .to_owned()
            + "\n",
    )
    .unwrap();

    let extra_env =
        std::env::join_paths([sandbox.path().join("remote-a"), sandbox.path().join("remote-b")])
            .expect("join_paths");

    // 1. Default discovery includes UROLLUP_EXTRA_SOURCES (110 + 220 = 330).
    let with_extra = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--no-cache", "--format", "json", "--timezone", "UTC"])
        .env("NO_COLOR", "1")
        .env("CLAUDE_CONFIG_DIR", &empty_home)
        .env("CODEX_HOME", &empty_home)
        .env("ANTIGRAVITY_APP_DATA_DIR", &empty_home)
        .env("UROLLUP_EXTRA_SOURCES", &extra_env)
        .output()
        .expect("urollup runs");
    assert_eq!(
        with_extra.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&with_extra.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&with_extra.stdout).expect("json");
    assert_eq!(doc["totals"]["tokens"]["total"], 330);

    // 2. `--no-default-sources` ignores UROLLUP_EXTRA_SOURCES completely (only explicit `--source` counted).
    let hermetic = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args([
            "report",
            "--all",
            "--source",
            sandbox.path().join("remote-a").to_str().unwrap(),
            "--no-default-sources",
            "--no-cache",
            "--format",
            "json",
            "--timezone",
            "UTC",
        ])
        .env("NO_COLOR", "1")
        .env("CLAUDE_CONFIG_DIR", &empty_home)
        .env("CODEX_HOME", &empty_home)
        .env("ANTIGRAVITY_APP_DATA_DIR", &empty_home)
        .env("UROLLUP_EXTRA_SOURCES", &extra_env)
        .output()
        .expect("urollup runs");
    assert_eq!(hermetic.status.code(), Some(0), "{}", String::from_utf8_lossy(&hermetic.stderr));
    let hdoc: serde_json::Value = serde_json::from_slice(&hermetic.stdout).expect("json");
    assert_eq!(hdoc["totals"]["tokens"]["total"], 110);

    // 3. Missing path in UROLLUP_EXTRA_SOURCES reports an error naming UROLLUP_EXTRA_SOURCES.
    let bad = Command::new(env!("CARGO_BIN_EXE_urollup"))
        .args(["report", "--all", "--no-cache", "--format", "json"])
        .env("NO_COLOR", "1")
        .env("CLAUDE_CONFIG_DIR", &empty_home)
        .env("CODEX_HOME", &empty_home)
        .env("ANTIGRAVITY_APP_DATA_DIR", &empty_home)
        .env("UROLLUP_EXTRA_SOURCES", sandbox.path().join("does-not-exist"))
        .output()
        .expect("urollup runs");
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("UROLLUP_EXTRA_SOURCES"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );
}
