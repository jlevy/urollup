//! End-to-end adapter tests over the frozen public dialect fixtures.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;
use urollup_core::accounting::totals::{LedgerTotals, ledger_totals, selection_totals};
use urollup_core::adapters::claude_project::ingest_root;
use urollup_core::adapters::codex_rollout::ingest_root as ingest_codex;
use urollup_core::ledger::diagnostics::DiagnosticCode;
use urollup_core::ledger::entities::{Confidence, ProviderLimitObservation, RelationshipKind};
use urollup_core::ledger::scope::IdentityBasis;
use urollup_core::ledger::tokens::TokenMeasures;
use urollup_core::selection::{Agent, Scope, SelectionQuery, SessionIndex};

fn fixture(case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude-project").join(case)
}

fn codex_fixture(case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex-rollout").join(case)
}

fn assert_request_counts(totals: &LedgerTotals, expected: &Value, name: &str) {
    let requests = &expected["totals"]["requests"];
    let count = |field: &str| {
        requests[field].as_u64().expect("fixture request count must be an unsigned integer")
    };
    assert_eq!(totals.total.requests, count("unique"), "{name}: requests");
    assert_eq!(totals.owned.requests, count("owned"), "{name}: owned");
    assert_eq!(totals.ambiguous.requests, count("ambiguous"), "{name}: ambiguous");
    assert_eq!(totals.unknown.requests, count("unknown"), "{name}: unknown");
    assert_eq!(
        totals.unresolved.requests,
        expected["totals"]["unresolved"]["requests"]
            .as_u64()
            .expect("fixture unresolved request count must be an unsigned integer"),
        "{name}: unresolved"
    );
}

fn assert_limit_observations(actual: &[ProviderLimitObservation], expected: &Value, name: &str) {
    let expected = expected["limit_observations"]
        .as_array()
        .expect("fixture limit observations must be an array");
    assert_eq!(actual.len(), expected.len(), "{name}: limit observations");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(
            actual.limit_name.as_ref().map(|name| name.as_str()),
            expected["limit"].as_str(),
            "{name}: limit {index}"
        );
        assert_eq!(
            actual.window.as_ref().map(|name| name.as_str()),
            expected["window"].as_str(),
            "{name}: window {index}"
        );
        let native: Value =
            serde_json::from_str(actual.native.as_str()).expect("native fields are JSON");
        assert_eq!(native, expected["native"], "{name}: native limit fields {index}");
    }
}

fn assert_diagnostic_counts(
    actual: &[urollup_core::ledger::diagnostics::Diagnostic],
    expected: &Value,
    name: &str,
) {
    let mut actual_counts = BTreeMap::new();
    for diagnostic in actual {
        *actual_counts.entry(diagnostic.code.token()).or_insert(0_u64) += diagnostic.occurrences;
    }
    let mut expected_counts = BTreeMap::new();
    for diagnostic in
        expected["diagnostics"].as_array().expect("fixture diagnostics must be an array")
    {
        let code = diagnostic["code"].as_str().expect("diagnostic code must be a string");
        let references = diagnostic["refs"].as_array().expect("diagnostic refs must be an array");
        let count = u64::try_from(references.len()).expect("diagnostic count fits in u64");
        *expected_counts.entry(code).or_insert(0_u64) += count.max(1);
    }
    assert_eq!(actual_counts, expected_counts, "{name}: diagnostic occurrence counts");
}

#[test]
fn adapters_degrade_unreadable_discovery_paths_to_coverage_gaps() {
    let root = tempfile::NamedTempFile::new().unwrap();

    for result in [ingest_root(root.path()), ingest_codex(root.path())] {
        let ingested = result.expect("unreadable discovery path degrades instead of aborting");
        assert!(
            ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::SourceIncomplete),
            "expected source-incomplete diagnostic"
        );
        assert!(
            ingested
                .ledger
                .gaps
                .iter()
                .any(|g| g.reason
                    == urollup_core::ledger::coverage::UnobservedReason::UnreadableSource),
            "expected unreadable-source gap"
        );
    }
}

#[test]
fn claude_degrades_malformed_subagent_metadata_without_losing_transcript() {
    let root = tempfile::tempdir().unwrap();
    let subagents = root.path().join("projects/example/session/subagents");
    std::fs::create_dir_all(&subagents).unwrap();
    let fixture = fixture("workflow-subagents").join(
        "projects/-Users-example-project/00000000-0000-4000-8000-001100000001/subagents/agent-a0000000000110001.jsonl",
    );
    std::fs::copy(fixture, subagents.join("agent-example.jsonl")).unwrap();
    std::fs::write(subagents.join("agent-example.meta.json"), b"{").unwrap();

    let ingested = ingest_root(root.path()).expect("malformed sidecar loses only linkage");
    assert!(!ingested.ledger.requests.is_empty(), "transcript usage is still counted");
    assert!(
        ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::SourceIncomplete),
        "expected source-incomplete diagnostic for malformed sidecar"
    );
}

#[test]
fn release_discovery_keeps_the_ledger_after_session_index_copies_threads() {
    let ingested = ingest_root(&fixture("brief-double-counting")).unwrap();
    let requests = ingested.ledger.requests.len();
    let threads = ingested.threads.len();
    assert!(requests > 0 && threads > 0);

    let mut index = SessionIndex::default();
    index.add(Agent::Claude, &ingested).unwrap();
    assert_eq!(index.sessions().count(), threads);

    let mut ingested = ingested;
    ingested.release_discovery();
    assert!(ingested.manifest.entries.is_empty());
    assert!(ingested.sources.is_empty());
    assert!(ingested.threads.is_empty());
    assert!(ingested.relationships.is_empty());
    assert_eq!(ingested.ledger.requests.len(), requests);
    assert_eq!(index.sessions().count(), threads);
}

#[test]
fn claude_keeps_sessions_without_usage_records() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("session-without-usage.jsonl"),
        concat!(
            r#"{"type":"user","sessionId":"session-without-usage","cwd":"/workspace/example","version":"2.1.270"}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_root(root.path()).unwrap();

    assert!(ingested.ledger.requests.is_empty());
    assert_eq!(ingested.threads.len(), 1);
    let thread = ingested.threads.values().next().unwrap();
    assert_eq!(thread.project.value().map(String::as_str), Some("example"));
    assert_eq!(ingested.sources[0].dialect_version.value().map(String::as_str), Some("2.1.270"));
}

#[test]
fn claude_block_records_are_selected_once() {
    let ingested = ingest_root(&fixture("brief-double-counting")).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();

    assert_eq!(totals.total.requests, 1);
    assert_eq!(totals.total.tokens.uncached_input, Some(3));
    assert_eq!(totals.total.tokens.cache_read, Some(40_000));
    assert_eq!(totals.total.tokens.output, Some(600));
    assert_eq!(ingested.ledger.coverage.copies, 1);
    assert_eq!(ingested.manifest.entries.len(), 2);
}

#[test]
fn claude_inline_sidechains_are_fallback_children_in_descendant_scope() {
    let ingested = ingest_root(&fixture("inline-sidechains")).unwrap();
    let main_session = "00000000-0000-4000-8000-001500000001";
    let fallback_threads: Vec<_> = ingested
        .threads
        .values()
        .filter(|thread| thread.basis == IdentityBasis::Fallback)
        .collect();

    assert_eq!(fallback_threads.len(), 2);
    assert!(fallback_threads.iter().all(|thread| thread.native_key.is_empty()));
    assert!(
        ingested.relationships.iter().all(|edge| edge.kind == RelationshipKind::InlineSidechain
            && edge.confidence == Confidence::Inferred
            && edge.evidence.len() == 2)
    );

    let mut index = SessionIndex::default();
    index.add(Agent::Claude, &ingested).unwrap();
    let main = index.resolve(main_session.as_ref()).unwrap();
    let descendants = index
        .select(&SelectionQuery {
            sessions: vec![main_session.into()],
            ..SelectionQuery::default()
        })
        .unwrap();
    assert_eq!(descendants.len(), 3);
    assert_eq!(selection_totals(&ingested.ledger, &descendants).unwrap().counted.requests, 6);

    let own = index
        .select(&SelectionQuery {
            sessions: vec![main.to_string().into()],
            scope: Some(Scope::SelfOnly),
            ..SelectionQuery::default()
        })
        .unwrap();
    assert_eq!(own.len(), 1);
    assert_eq!(selection_totals(&ingested.ledger, &own).unwrap().counted.requests, 3);
}

#[test]
fn claude_advisor_usage_keeps_its_model_breakdown() {
    let ingested = ingest_root(&fixture("advisor-iterations")).unwrap();
    let request = ingested
        .ledger
        .requests
        .values()
        .find(|request| {
            request.usage.as_ref().is_some_and(|usage| usage.revision.model_usage.len() == 2)
        })
        .unwrap();
    let model_usage: Vec<_> = request.usage.as_ref().unwrap().revision.model_usage.iter().collect();

    assert_eq!(model_usage[0].model.as_ref().unwrap().name, "claude-sonnet-4-5");
    assert_eq!(TokenMeasures::from(model_usage[0].usage).output, Some(530));
    assert_eq!(model_usage[1].model.as_ref().unwrap().name, "claude-opus-4-5");
    assert_eq!(TokenMeasures::from(model_usage[1].usage).output, Some(7_200));
}

#[test]
fn every_claude_fixture_matches_its_reconciled_totals() {
    let dialect = fixture("");
    let mut cases: Vec<_> = std::fs::read_dir(&dialect)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("expected.json").is_file())
        .collect();
    cases.sort();

    for case in cases {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(case.join("expected.json")).unwrap()).unwrap();
        let ingested = ingest_root(&case).unwrap();
        let totals = ledger_totals(&ingested.ledger).unwrap();
        let name = case.file_name().unwrap().to_string_lossy();
        let token = |field: &str| expected["totals"]["tokens"][field].as_u64();

        assert_request_counts(&totals, &expected, &name);
        assert_eq!(totals.total.tokens.uncached_input, token("uncached_input"), "{name}: input");
        assert_eq!(totals.total.tokens.cache_read, token("cache_read"), "{name}: cache read");
        assert_eq!(
            totals.total.tokens.cache_write().unwrap(),
            token("cache_write"),
            "{name}: cache write"
        );
        assert_eq!(totals.total.tokens.output, token("output"), "{name}: output");
        assert_eq!(totals.total.tokens.reasoning, token("reasoning"), "{name}: reasoning");
        assert_eq!(
            ingested.ledger.coverage.copies,
            expected["copies"].as_array().unwrap().len() as u64,
            "{name}: copies"
        );
    }
}

#[test]
fn every_claude_fixture_matches_metadata_counts() {
    let mut cases: Vec<_> = std::fs::read_dir(fixture(""))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("expected.json").is_file())
        .collect();
    cases.sort();

    for case in cases {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(case.join("expected.json")).unwrap()).unwrap();
        let ingested = ingest_root(&case).unwrap();
        let name = case.file_name().unwrap().to_string_lossy();

        assert!(
            ingested.sources.iter().all(|source| source.dialect_version.value().is_some()),
            "{name}: source versions"
        );

        assert_eq!(
            ingested.threads.len(),
            expected["threads"].as_array().unwrap().len(),
            "{name}: threads"
        );
        assert_eq!(
            ingested.relationships.len(),
            expected["threads"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|thread| !thread["parent"].is_null())
                .count(),
            "{name}: relationships"
        );
        assert_eq!(
            ingested.ledger.diagnostics.len(),
            expected["diagnostics"].as_array().unwrap().len(),
            "{name}: diagnostics"
        );
        let mut actual_codes: Vec<_> =
            ingested.ledger.diagnostics.iter().map(|diagnostic| diagnostic.code.token()).collect();
        let mut expected_codes: Vec<_> = expected["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|diagnostic| diagnostic["code"].as_str().unwrap())
            .collect();
        actual_codes.sort_unstable();
        expected_codes.sort_unstable();
        assert_eq!(actual_codes, expected_codes, "{name}: diagnostic codes");
        assert_diagnostic_counts(&ingested.ledger.diagnostics, &expected, &name);
        assert_limit_observations(&ingested.limit_observations, &expected, &name);
    }
}

/// Copies a Claude fixture with its main session names permuted into reverse order.
///
/// Every occurrence of a session ID, in paths and in record contents, is renamed
/// consistently, so the copy describes the same history under different file names.
/// The permutation reuses the fixture's own names, which keeps record lengths and offsets.
fn copy_with_reversed_session_names(case: &std::path::Path, destination: &std::path::Path) {
    let projects = case.join("projects");
    let mut sessions = Vec::new();
    for project in std::fs::read_dir(&projects).expect("fixture projects are readable") {
        for entry in
            std::fs::read_dir(project.expect("project entry").path()).expect("project is readable")
        {
            let path = entry.expect("session entry").path();
            if path.extension().is_some_and(|extension| extension == "jsonl") {
                sessions.push(
                    path.file_stem()
                        .expect("session file has a stem")
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    sessions.sort();
    sessions.dedup();
    let renamed: BTreeMap<_, _> =
        sessions.iter().cloned().zip(sessions.iter().rev().cloned()).collect();
    let rename = |text: &str| {
        let mut text = text.to_owned();
        for (index, session) in sessions.iter().enumerate() {
            text = text.replace(session, &format!("\u{0}{index}\u{0}"));
        }
        for (index, session) in sessions.iter().enumerate() {
            text = text.replace(&format!("\u{0}{index}\u{0}"), &renamed[session]);
        }
        text
    };

    let mut pending = vec![projects.clone()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("fixture directory is readable") {
            let path = entry.expect("fixture entry").path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(case)
                .expect("fixture file is under its case")
                .to_string_lossy()
                .into_owned();
            let target = destination.join(rename(&relative));
            std::fs::create_dir_all(target.parent().expect("target has a parent"))
                .expect("target directory is writable");
            let contents = std::fs::read_to_string(&path).expect("fixture file is UTF-8 text");
            std::fs::write(target, rename(&contents)).expect("renamed fixture is writable");
        }
    }
}

#[test]
fn claude_results_do_not_depend_on_session_file_names() {
    let mut cases: Vec<_> = std::fs::read_dir(fixture(""))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("expected.json").is_file())
        .collect();
    cases.sort();

    for case in cases {
        let name = case.file_name().unwrap().to_string_lossy().into_owned();
        let reversed = tempfile::tempdir().unwrap();
        copy_with_reversed_session_names(&case, reversed.path());

        let original = ingest_root(&case).unwrap();
        let permuted = ingest_root(reversed.path()).unwrap();
        assert_eq!(
            ledger_totals(&permuted.ledger).unwrap(),
            ledger_totals(&original.ledger).unwrap(),
            "{name}: totals under reversed session names"
        );
        assert_eq!(
            permuted.ledger.coverage.copies, original.ledger.coverage.copies,
            "{name}: copies under reversed session names"
        );
        let occurrences = |ingested: &urollup_core::adapters::Ingested| {
            let mut counts = BTreeMap::new();
            for diagnostic in &ingested.ledger.diagnostics {
                *counts.entry(diagnostic.code.token()).or_insert(0_u64) += diagnostic.occurrences;
            }
            counts
        };
        assert_eq!(
            occurrences(&permuted),
            occurrences(&original),
            "{name}: diagnostics under reversed session names"
        );
    }
}

#[test]
fn codex_response_usage_is_normalized_and_copied_history_is_excluded() {
    let ingested = ingest_codex(&codex_fixture("token-usage-records")).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();

    assert_eq!(totals.total.requests, 4);
    assert_eq!(totals.total.tokens.uncached_input, Some(11_000));
    assert_eq!(totals.total.tokens.cache_read, Some(59_000));
    assert_eq!(totals.total.tokens.output, Some(3_200));
    assert_eq!(totals.total.tokens.reasoning, Some(950));
    assert_eq!(ingested.ledger.coverage.copies, 5);
}

#[test]
fn every_codex_fixture_matches_its_reconciled_totals() {
    let dialect = codex_fixture("");
    let mut cases: Vec<_> = std::fs::read_dir(&dialect)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("expected.json").is_file())
        .collect();
    cases.sort();

    for case in cases {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(case.join("expected.json")).unwrap()).unwrap();
        let ingested = ingest_codex(&case).unwrap();
        let totals = ledger_totals(&ingested.ledger).unwrap();
        let name = case.file_name().unwrap().to_string_lossy();
        let token = |field: &str| expected["totals"]["tokens"][field].as_u64();

        assert_request_counts(&totals, &expected, &name);
        assert_eq!(totals.total.tokens.uncached_input, token("uncached_input"), "{name}: input");
        assert_eq!(totals.total.tokens.cache_read, token("cache_read"), "{name}: cache read");
        assert_eq!(
            totals.total.tokens.cache_write().unwrap(),
            token("cache_write"),
            "{name}: cache write"
        );
        assert_eq!(totals.total.tokens.output, token("output"), "{name}: output");
        assert_eq!(totals.total.tokens.reasoning, token("reasoning"), "{name}: reasoning");
        assert_eq!(
            ingested.ledger.coverage.copies,
            expected["copies"].as_array().unwrap().len() as u64,
            "{name}: copies"
        );
    }
}

#[test]
fn every_codex_fixture_matches_metadata_counts() {
    let mut cases: Vec<_> = std::fs::read_dir(codex_fixture(""))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("expected.json").is_file())
        .collect();
    cases.sort();

    for case in cases {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(case.join("expected.json")).unwrap()).unwrap();
        let ingested = ingest_codex(&case).unwrap();
        let name = case.file_name().unwrap().to_string_lossy();

        assert!(
            ingested.sources.iter().all(|source| source.dialect_version.value().is_some()),
            "{name}: source versions"
        );

        assert_eq!(
            ingested.threads.len(),
            expected["threads"].as_array().unwrap().len(),
            "{name}: threads"
        );
        assert_eq!(
            ingested.relationships.len(),
            expected["threads"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|thread| !thread["parent"].is_null())
                .count(),
            "{name}: relationships"
        );
        assert_eq!(
            ingested.ledger.diagnostics.len(),
            expected["diagnostics"].as_array().unwrap().len(),
            "{name}: diagnostics"
        );
        let mut actual_codes: Vec<_> =
            ingested.ledger.diagnostics.iter().map(|diagnostic| diagnostic.code.token()).collect();
        let mut expected_codes: Vec<_> = expected["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|diagnostic| diagnostic["code"].as_str().unwrap())
            .collect();
        actual_codes.sort_unstable();
        expected_codes.sort_unstable();
        assert_eq!(actual_codes, expected_codes, "{name}: diagnostic codes");
        assert_diagnostic_counts(&ingested.ledger.diagnostics, &expected, &name);
        assert_limit_observations(&ingested.limit_observations, &expected, &name);
    }
}

#[test]
fn claude_largest_u64_block_index_wins_equal_output_ties() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    let mut lines = String::new();
    for (block, input) in [(u64::MAX, 100), (1, 1)] {
        let record = serde_json::json!({
            "type": "assistant",
            "sessionId": "boundary-session",
            "requestId": "boundary-request",
            "apiBlockIndex": block,
            "message": {
                "id": "boundary-message",
                "model": "claude-test",
                "usage": {"input_tokens": input, "output_tokens": 10}
            }
        });
        lines.push_str(&record.to_string());
        lines.push('\n');
    }
    std::fs::write(projects.join("boundary-session.jsonl"), lines).unwrap();
    let ingested = ingest_root(root.path()).unwrap();
    assert_eq!(ingested.ledger.requests.len(), 1);
    let request = ingested.ledger.requests.values().next().unwrap();
    let selected = request.usage.as_ref().unwrap();
    let usage = TokenMeasures::from(selected.revision.usage);
    assert_eq!(usage.uncached_input, Some(100));
    assert_eq!(usage.output, Some(10));
}

/// A way to store a fixture's `.jsonl` files compressed.
#[derive(Clone, Copy, Debug)]
enum Compression {
    Gzip,
    Zstd,
}

impl Compression {
    fn suffix(self) -> &'static str {
        match self {
            Self::Gzip => ".gz",
            Self::Zstd => ".zst",
        }
    }

    fn encode(self, contents: &[u8]) -> Vec<u8> {
        use std::io::Write as _;
        match self {
            Self::Gzip => {
                let mut encoder =
                    flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(contents).expect("gzip encodes in memory");
                encoder.finish().expect("gzip finishes in memory")
            }
            Self::Zstd => zstd::stream::encode_all(contents, 3).expect("zstd encodes in memory"),
        }
    }
}

/// Copies a fixture case, storing every `.jsonl` file that has no compressed twin as
/// `.jsonl.gz` or `.jsonl.zst` and every other file unchanged. Returns how many files were
/// compressed.
fn copy_compressed(
    case: &std::path::Path,
    destination: &std::path::Path,
    compression: Compression,
) -> usize {
    let mut compressed = 0;
    let mut pending = vec![case.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("fixture directory is readable") {
            let path = entry.expect("fixture entry").path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let target = destination.join(path.strip_prefix(case).expect("file is under its case"));
            std::fs::create_dir_all(target.parent().expect("target has a parent"))
                .expect("target directory is writable");
            let name = path.file_name().expect("fixture file has a name").to_string_lossy();
            let has_twin = [".zst", ".gz"]
                .iter()
                .any(|suffix| path.with_file_name(format!("{name}{suffix}")).exists());
            let contents = std::fs::read(&path).expect("fixture file is readable");
            if name.ends_with(".jsonl") && !has_twin {
                let target = target.with_file_name(format!("{name}{}", compression.suffix()));
                std::fs::write(target, compression.encode(&contents)).expect("copy is writable");
                compressed += 1;
            } else {
                std::fs::write(target, contents).expect("copy is writable");
            }
        }
    }
    compressed
}

#[test]
fn every_fixture_ingests_identically_from_gzip_and_zstd_files() {
    type Ingest =
        fn(
            &std::path::Path,
        )
            -> Result<urollup_core::adapters::Ingested, urollup_core::adapters::AdapterError>;
    for (dialect, ingest) in
        [("claude-project", ingest_root as Ingest), ("codex-rollout", ingest_codex as Ingest)]
    {
        let mut cases: Vec<_> = std::fs::read_dir(fixture("").join("..").join(dialect))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.join("expected.json").is_file())
            .collect();
        cases.sort();
        assert!(!cases.is_empty(), "{dialect} has fixtures");
        let mut compressed_files = 0;

        for case in cases {
            let name = case.file_name().unwrap().to_string_lossy().into_owned();
            let original = ingest(&case).unwrap();
            for compression in [Compression::Gzip, Compression::Zstd] {
                let copy = tempfile::tempdir().unwrap();
                // A case that already holds compressed twins, such as zst-twin, keeps them.
                compressed_files += copy_compressed(&case, copy.path(), compression);

                let decoded = ingest(copy.path()).unwrap();
                let label = format!("{dialect}/{name} as {compression:?}");
                assert_eq!(decoded.ledger, original.ledger, "{label}: ledger");
                assert_eq!(decoded.threads, original.threads, "{label}: threads");
                assert_eq!(decoded.relationships, original.relationships, "{label}: relationships");
                assert_eq!(
                    decoded.limit_observations, original.limit_observations,
                    "{label}: limit observations"
                );
                assert_eq!(
                    decoded.manifest.entries.len(),
                    original.manifest.entries.len(),
                    "{label}: one source per logical file"
                );
            }
        }
        assert!(compressed_files > 0, "{dialect}: sources were compressed");
    }
}

#[test]
fn a_source_deleted_after_discovery_leaves_partial_totals_with_a_diagnostic() {
    use urollup_core::accounting::totals::{Completeness, PartialReason};
    use urollup_core::adapters::claude_project::ingest_discovery;
    use urollup_core::sources::roots::discover;

    let root = tempfile::tempdir().unwrap();
    copy_compressed(&fixture("brief-double-counting"), root.path(), Compression::Gzip);
    let projects = root.path().join("projects");
    let discovery = discover(std::slice::from_ref(&projects));
    let complete = ingest_discovery(discovery.clone(), true).unwrap();
    assert_eq!(ledger_totals(&complete.ledger).unwrap().completeness, Completeness::Complete);

    // Claude Code expires old transcripts; one disappears between discovery and reading.
    let (removed, _) = discovery.sources[0].files.primary().unwrap();
    let vanished = removed.to_path_buf();
    std::fs::remove_file(&vanished).unwrap();
    let partial = ingest_discovery(discovery, true).expect("a vanished source is not fatal");

    let totals = ledger_totals(&partial.ledger).unwrap();
    assert!(
        matches!(&totals.completeness, Completeness::Partial(reasons)
            if reasons.contains(&PartialReason::UnobservedGap)),
        "{:?}",
        totals.completeness
    );
    assert!(totals.total.requests < ledger_totals(&complete.ledger).unwrap().total.requests);
    let incomplete: Vec<_> = partial
        .ledger
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.token() == "source-incomplete")
        .collect();
    assert_eq!(incomplete.len(), 1, "{:?}", partial.ledger.diagnostics);
    assert!(
        incomplete[0]
            .detail
            .starts_with("a Claude Code transcript could not be read completely: vanished ("),
        "{}",
        incomplete[0].detail
    );
    assert!(
        incomplete[0].detail.contains(&vanished.display().to_string()),
        "expected vanished path in detail: {}",
        incomplete[0].detail
    );
}

/// The `source-incomplete` diagnostics of an ingest, as (occurrences, detail).
fn incomplete_sources(ingested: &urollup_core::adapters::Ingested) -> Vec<(u64, String)> {
    ingested
        .ledger
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.token() == "source-incomplete")
        .map(|diagnostic| (diagnostic.occurrences, diagnostic.detail.clone()))
        .collect()
}

#[test]
fn truncated_compressed_rollouts_are_reported_and_leave_readable_totals_unchanged() {
    use urollup_core::accounting::totals::{Completeness, PartialReason};

    let home = tempfile::tempdir().unwrap();
    copy_compressed(&codex_fixture("token-usage-records"), home.path(), Compression::Zstd);
    let readable = ledger_totals(&ingest_codex(home.path()).unwrap().ledger).unwrap();
    assert_eq!(readable.completeness, Completeness::Complete);

    // Two rollouts whose `.jsonl.zst` ends mid-frame, as an interrupted `zstd` leaves it.
    // Neither decodes a record, so neither has a src- ID to tell its diagnostic apart.
    let day = home.path().join("sessions/2026/09/05");
    std::fs::create_dir_all(&day).unwrap();
    for thread in ["019f0000-0000-7000-8000-00dd00000001", "019f0000-0000-7000-8000-00dd00000002"] {
        let rollout = [
            format!(
                r#"{{"timestamp":"2026-09-05T07:00:00.000Z","type":"session_meta","payload":{{"id":"{thread}","cwd":"/work/project","cli_version":"0.160.0"}}}}"#
            ),
            format!(
                r#"{{"timestamp":"2026-09-05T07:00:02.000Z","type":"token_usage_record","payload":{{"thread_id":"{thread}","response_id":"resp-{thread}","usage":{{"input_tokens":100,"cached_input_tokens":0,"cache_write_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":110}}}}}}"#
            ),
        ]
        .join("\n")
            + "\n";
        let compressed = Compression::Zstd.encode(rollout.as_bytes());
        std::fs::write(
            day.join(format!("rollout-2026-09-05T07-00-00-{thread}.jsonl.zst")),
            &compressed[..compressed.len() / 2],
        )
        .unwrap();
    }

    let damaged = ingest_codex(home.path()).expect("an unreadable rollout is not fatal");
    let totals = ledger_totals(&damaged.ledger).unwrap();
    assert_eq!(totals.total, readable.total, "the readable rollouts' totals are unchanged");
    assert!(
        matches!(&totals.completeness, Completeness::Partial(reasons)
            if reasons.contains(&PartialReason::UnobservedGap)),
        "{:?}",
        totals.completeness
    );
    let incomplete = incomplete_sources(&damaged);
    assert_eq!(incomplete.len(), 1, "{incomplete:?}");
    assert_eq!(incomplete[0].0, 2, "each unreadable rollout is counted once");
    assert!(
        incomplete[0].1.starts_with(
            "2 Codex rollouts could not be read completely: incomplete-compressed-frame (2) ("
        ),
        "{}",
        incomplete[0].1
    );
    for thread in ["019f0000-0000-7000-8000-00dd00000001", "019f0000-0000-7000-8000-00dd00000002"] {
        assert!(
            incomplete[0].1.contains(thread),
            "expected offending rollout path for {thread}: {}",
            incomplete[0].1
        );
    }
}

#[test]
fn every_unreadable_transcript_is_counted_once_and_described() {
    let root = tempfile::tempdir().unwrap();
    copy_compressed(&fixture("brief-double-counting"), root.path(), Compression::Gzip);
    let project = root.path().join("projects/-Users-example-project");
    std::fs::write(project.join("bad-1.jsonl.gz"), b"not gzip at all\n").unwrap();
    std::fs::write(project.join("bad-2.jsonl.gz"), b"not gzip either\n").unwrap();
    std::fs::write(project.join("bad-3.jsonl.gz"), b"").unwrap();
    std::fs::write(project.join("bad-4.jsonl.gz"), b"").unwrap();

    let ingested = ingest_root(root.path()).unwrap();
    // One row describes every source with up to 3 sorted paths plus ", and 1 more".
    let incomplete = incomplete_sources(&ingested);
    assert_eq!(incomplete.len(), 1, "{incomplete:?}");
    assert_eq!(incomplete[0].0, 4);
    assert!(
        incomplete[0].1.starts_with(
            "4 Claude Code transcripts could not be read completely: \
             corrupt-compressed-data (2), incomplete-compressed-frame (2) ("
        ),
        "{}",
        incomplete[0].1
    );
    assert!(
        incomplete[0].1.contains("bad-1.jsonl.gz")
            && incomplete[0].1.contains("bad-2.jsonl.gz")
            && incomplete[0].1.contains("bad-3.jsonl.gz")
            && incomplete[0].1.contains(", and 1 more)"),
        "expected bounded sorted offending paths: {}",
        incomplete[0].1
    );
}

#[test]
fn codex_usage_takes_its_model_from_its_own_turn_not_the_root_turn() {
    // A multi-agent subagent's records name the parent's turn as their root, so only
    // `turn_id` matches the subagent's own `turn_context`.
    let home = tempfile::tempdir().unwrap();
    let thread = "019f0000-0000-7000-8000-00aa00000001";
    let day = home.path().join("sessions/2026/10/01");
    std::fs::create_dir_all(&day).unwrap();
    let lines = [
        format!(
            r#"{{"timestamp":"2026-10-01T07:00:00.000Z","type":"session_meta","payload":{{"id":"{thread}","cwd":"/work/project","cli_version":"0.160.0"}}}}"#
        ),
        r#"{"timestamp":"2026-10-01T07:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-own","root_turn_id":"turn-parent","model":"gpt-test","effort":"high"}}"#.to_owned(),
        format!(
            r#"{{"timestamp":"2026-10-01T07:00:02.000Z","type":"token_usage_record","payload":{{"thread_id":"{thread}","response_id":"resp-1","turn_id":"turn-own","root_turn_id":"turn-parent","usage":{{"input_tokens":100,"cached_input_tokens":40,"cache_write_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":2,"total_tokens":110}}}}}}"#
        ),
        // A record without its own turn still falls back to the root turn.
        r#"{"timestamp":"2026-10-01T07:00:03.000Z","type":"turn_context","payload":{"turn_id":"turn-legacy","model":"gpt-legacy","effort":"low"}}"#.to_owned(),
        format!(
            r#"{{"timestamp":"2026-10-01T07:00:04.000Z","type":"token_usage_record","payload":{{"thread_id":"{thread}","response_id":"resp-2","root_turn_id":"turn-legacy","usage":{{"input_tokens":50,"cached_input_tokens":0,"cache_write_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0,"total_tokens":55}}}}}}"#
        ),
    ];
    std::fs::write(
        day.join(format!("rollout-2026-10-01T00-00-00-{thread}.jsonl")),
        lines.join("\n") + "\n",
    )
    .unwrap();

    let ingested = ingest_codex(home.path()).unwrap();
    let mut models: Vec<(String, String)> = ingested
        .ledger
        .requests
        .values()
        .map(|request| {
            let name = |value: Option<&str>| value.unwrap_or("unknown").to_owned();
            (
                name(request.model.as_ref().map(|model| model.name.as_str())),
                name(request.effort.as_ref().map(|effort| effort.as_str())),
            )
        })
        .collect();
    models.sort();
    assert_eq!(
        models,
        vec![
            ("gpt-legacy".to_owned(), "low".to_owned()),
            ("gpt-test".to_owned(), "high".to_owned()),
        ]
    );
}

/// A legacy Codex `token_count` event, with usage as [input, cached, output, reasoning].
fn token_count_line(second: u32, total: [u64; 4], last: [u64; 4]) -> String {
    let usage = |[input, cached, output, reasoning]: [u64; 4]| {
        format!(
            r#"{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":0,"output_tokens":{output},"reasoning_output_tokens":{reasoning},"total_tokens":{}}}"#,
            input + output
        )
    };
    format!(
        r#"{{"timestamp":"2026-10-01T07:00:{second:02}.000Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{},"last_token_usage":{},"model_context_window":272000}},"rate_limits":null}}}}"#,
        usage(total),
        usage(last)
    )
}

/// Ingests one legacy Codex rollout of `thread` holding `counts` after its header.
fn ingest_counter_rollout(thread: &str, counts: &[String]) -> urollup_core::adapters::Ingested {
    let home = tempfile::tempdir().expect("temporary Codex home");
    let day = home.path().join("sessions/2026/10/01");
    std::fs::create_dir_all(&day).expect("rollout directory is writable");
    let mut lines = vec![
        format!(
            r#"{{"timestamp":"2026-10-01T07:00:00.000Z","type":"session_meta","payload":{{"id":"{thread}","cwd":"/work/project","cli_version":"0.150.0"}}}}"#
        ),
        r#"{"timestamp":"2026-10-01T07:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-1","model":"gpt-test","effort":"medium"}}"#.to_owned(),
    ];
    lines.extend_from_slice(counts);
    std::fs::write(
        day.join(format!("rollout-2026-10-01T00-00-00-{thread}.jsonl")),
        lines.join("\n") + "\n",
    )
    .expect("rollout is writable");
    ingest_codex(home.path()).expect("the rollout ingests")
}

fn epoch_resets(ingested: &urollup_core::adapters::Ingested) -> usize {
    ingested
        .ledger
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.token() == "codex-counter-epoch-reset")
        .count()
}

#[test]
fn a_codex_total_lowered_at_compaction_counts_only_its_own_request() {
    // Codex lowers its running total at compaction instead of restarting it. The
    // decreasing token_count's last_token_usage is that request's usage; its new total
    // is the session so far.
    let ingested = ingest_counter_rollout(
        "019f0000-0000-7000-8000-00bb00000001",
        &[
            token_count_line(2, [3_000, 0, 300, 0], [3_000, 0, 300, 0]),
            token_count_line(3, [7_000, 2_500, 800, 200], [4_000, 2_500, 500, 200]),
            r#"{"timestamp":"2026-10-01T07:00:04.000Z","type":"compacted","payload":{"message":""}}"#.to_owned(),
            token_count_line(5, [6_000, 2_000, 900, 200], [1_000, 500, 100, 0]),
            token_count_line(6, [7_500, 3_000, 1_000, 200], [1_500, 1_000, 100, 0]),
        ],
    );
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 4);
    let tokens = totals.total.tokens;
    assert_eq!(tokens.uncached_input, Some(3_000 + 1_500 + 500 + 500));
    assert_eq!(tokens.cache_read, Some(2_500 + 500 + 1_000));
    assert_eq!(tokens.output, Some(300 + 500 + 100 + 100));
    assert_eq!(
        epoch_resets(&ingested),
        1,
        "the decrease still opens a new epoch with a diagnostic"
    );
}

#[test]
fn a_codex_total_lowered_without_new_usage_adds_no_request() {
    // A decrease whose last_token_usage reports no input and no output carries no
    // response of its own.
    let ingested = ingest_counter_rollout(
        "019f0000-0000-7000-8000-00cc00000001",
        &[
            token_count_line(2, [3_000, 0, 300, 0], [3_000, 0, 300, 0]),
            token_count_line(3, [2_000, 0, 200, 0], [0, 0, 0, 0]),
            token_count_line(4, [2_500, 0, 250, 0], [500, 0, 50, 0]),
        ],
    );
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 2);
    assert_eq!(totals.total.tokens.uncached_input, Some(3_000 + 500));
    assert_eq!(totals.total.tokens.output, Some(300 + 50));
    assert_eq!(epoch_resets(&ingested), 1, "the decrease still opens a new epoch");
}

#[cfg(unix)]
#[test]
fn dangling_codex_archived_sessions_link_reports_gap_without_aborting() {
    let root = tempfile::tempdir().unwrap();
    let sessions = root.path().join("sessions/2026/09/01");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(
        sessions.join("rollout-2026-09-01T10-00-00-019f0000-0000-7000-8000-00aa00000001.jsonl"),
        concat!(
            r#"{"timestamp":"2026-09-01T10:00:00.000Z","type":"session_meta","payload":{"id":"019f0000-0000-7000-8000-00aa00000001","cli_version":"0.154.0","cwd":"/tmp/demo","source":"cli"}}"#,
            "\n",
            r#"{"timestamp":"2026-09-01T10:00:01.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00aa00000001","response_id":"resp_ok","usage":{"input_tokens":100,"cached_input_tokens":0,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        "/nonexistent/unmounted-volume/archived_sessions",
        root.path().join("archived_sessions"),
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).expect("dangling archived_sessions degrades cleanly");
    assert_eq!(ingested.ledger.requests.len(), 1);
    assert!(ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::SourceIncomplete));
    assert!(ingested.ledger.gaps.iter().any(|g| {
        g.reason == urollup_core::ledger::coverage::UnobservedReason::UnreadableSource
    }));
}

#[test]
fn claude_malformed_line_emits_diagnostic_and_marks_coverage_partial() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("00000000-0000-4000-8000-000000000042.jsonl"),
        concat!(
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000042","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","requestId":"req_1","timestamp":"2026-09-01T10:00:00.000Z","message":{"id":"msg_1","model":"claude-sonnet-4-6","usage":{"input_tokens":100,"output_tokens":25}}}"#,
            "\n",
            r#"{"type":"assistant","broken_json"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_root(root.path()).expect("malformed line degrades cleanly");
    assert_eq!(ingested.ledger.requests.len(), 1);
    assert!(ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::MalformedLine));
    assert!(ingested.ledger.gaps.iter().any(|g| {
        g.reason == urollup_core::ledger::coverage::UnobservedReason::MalformedLine
            && g.excluded_requests == 1
    }));
}

#[test]
fn empty_ids_and_implausible_token_counts_degrade_instead_of_aborting() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("00000000-0000-4000-8000-000000000043.jsonl"),
        concat!(
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000043","cwd":"/tmp/demo","version":"2.1.270","uuid":"","requestId":"","timestamp":"2026-09-01T10:00:00.000Z","message":{"id":"","model":"claude-sonnet-4-6","usage":{"input_tokens":50,"output_tokens":10}}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000043","cwd":"/tmp/demo","version":"2.1.270","uuid":"u2","requestId":"req_huge","timestamp":"2026-09-01T10:00:01.000Z","message":{"id":"msg_huge","model":"claude-sonnet-4-6","usage":{"input_tokens":18446744073709551615,"output_tokens":10}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_root(root.path()).expect("empty IDs and huge counts degrade cleanly");
    let totals = ledger_totals(&ingested.ledger).expect("totals do not overflow");
    assert_eq!(totals.total.requests, 1, "valid request with empty IDs still counts");
    assert_eq!(totals.total.tokens.uncached_input, Some(50));
    assert!(ingested.ledger.gaps.iter().any(|g| {
        g.reason == urollup_core::ledger::coverage::UnobservedReason::InconsistentUsage
    }));
}

#[test]
fn format_drift_warns_for_versions_newer_than_tested_without_changing_totals() {
    let root = tempfile::tempdir().unwrap();
    let sessions = root.path().join("sessions/2026/09/01");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(
        sessions.join("rollout-2026-09-01T10-00-00-019f0000-0000-7000-8000-00bb00000001.jsonl"),
        concat!(
            r#"{"timestamp":"2026-09-01T10:00:00.000Z","type":"session_meta","payload":{"id":"019f0000-0000-7000-8000-00bb00000001","cli_version":"0.200.0","cwd":"/tmp/demo","source":"cli"}}"#,
            "\n",
            r#"{"timestamp":"2026-09-01T10:00:01.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00bb00000001","response_id":"","usage":{"input_tokens":80,"cached_input_tokens":0,"output_tokens":20}}}"#,
            "\n",
            r#"{"timestamp":"2026-09-01T10:00:02.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00bb00000001","response_id":"resp_unknown_keys","usage":{"future_field":999}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).expect("newer version and empty response_id succeed");
    assert!(ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::FormatDrift));
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 2);
    assert_eq!(totals.total.requests_without_usage, 1, "unrecognized usage keys count as no usage");
}

#[test]
fn codex_tested_ceiling_0_180_0_alpha_does_not_emit_format_drift() {
    let root = tempfile::tempdir().unwrap();
    let sessions = root.path().join("sessions/2026/12/20");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(
        sessions.join("rollout-2026-12-20T10-00-00-019f0000-0000-7000-8000-00bb00000002.jsonl"),
        concat!(
            r#"{"timestamp":"2026-12-20T10:00:00.000Z","type":"session_meta","payload":{"id":"019f0000-0000-7000-8000-00bb00000002","cli_version":"0.180.0-alpha.5.1","cwd":"/tmp/demo","source":"cli"}}"#,
            "\n",
            r#"{"timestamp":"2026-12-20T10:00:01.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00bb00000002","response_id":"resp_0180","usage":{"input_tokens":80,"cached_input_tokens":0,"output_tokens":20}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).expect("0.180.0-alpha.5.1 ingests cleanly");
    assert!(
        !ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::FormatDrift),
        "0.180.0-alpha.5.1 must not emit format-drift: {:?}",
        ingested.ledger.diagnostics
    );
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 1);
}

#[test]
fn request_scoped_diagnostics_and_gap_magnitudes_survive_session_selection() {
    use std::collections::BTreeSet;
    use urollup_core::query::{
        QueryMetadata, QuerySource, ResolvedTimeZone, daily, report, sessions,
    };
    use urollup_core::selection::{Scope, SelectionQuery};

    let ingested = ingest_root(&fixture("ambiguous-owner")).unwrap();
    let mut index = SessionIndex::default();
    index.add(Agent::Claude, &ingested).unwrap();
    let all_threads: BTreeSet<_> = index.sessions().map(|(id, _)| id.clone()).collect();
    let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
    let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];

    let rep = report(
        &source,
        &index,
        &all_threads,
        false,
        QueryMetadata::new("report", "session", Scope::Descendants, &tz),
        &BTreeSet::new(),
    )
    .unwrap();
    assert!(
        rep.diagnostics.iter().any(|d| d.code == "conflicting-owners"),
        "request-scoped conflicting-owners must survive --session: {:?}",
        rep.diagnostics
    );

    let codex_unverified = ingest_codex(&codex_fixture("unverified-fork-boundary")).unwrap();
    let mut codex_index = SessionIndex::default();
    codex_index.add(Agent::Codex, &codex_unverified).unwrap();
    let codex_source = [QuerySource { agent: Agent::Codex, ingested: &codex_unverified }];
    let daily_doc = daily(
        &codex_source,
        &codex_index,
        &BTreeSet::new(),
        true,
        QueryMetadata::new("daily", "all", Scope::SelfOnly, &tz),
        &tz,
    )
    .unwrap();
    assert!(!daily_doc.coverage.complete);
    assert!(daily_doc.coverage.partial_reasons.contains(&"unobserved-gap".to_owned()));
    let gap = daily_doc
        .coverage
        .gaps
        .iter()
        .find(|g| g.reason == "unverified-history-boundary")
        .expect("unverified-history-boundary gap summary");
    assert!(gap.excluded_requests > 0, "expected quantified excluded requests: {gap:?}");

    let sessions_doc = sessions(
        &codex_source,
        &codex_index,
        &codex_index.sessions().map(|(id, _)| id.clone()).collect(),
        true,
        QueryMetadata::new("sessions", "all", Scope::SelfOnly, &tz),
        &tz,
    )
    .unwrap();
    assert!(!sessions_doc.coverage.complete);
    assert!(
        sessions_doc.rows.iter().any(|row| row.partial),
        "affected sessions row must be marked partial"
    );
    let _ = SelectionQuery::default();
}

#[test]
fn multi_agent_session_selection_isolates_untouched_agent_gaps_after_release_discovery() {
    use std::collections::BTreeSet;
    use urollup_core::ledger::coverage::{CoverageGap, UnobservedReason};
    use urollup_core::query::{QueryMetadata, QuerySource, ResolvedTimeZone, report};
    use urollup_core::selection::Scope;

    let mut claude = ingest_root(&fixture("brief-double-counting")).unwrap();
    let mut codex = ingest_codex(&codex_fixture("token-usage-records")).unwrap();
    // Inject a threadless unreadable-source gap into Codex (as a dangling archived_sessions link does).
    codex.ledger.gaps.push(CoverageGap::new(UnobservedReason::UnreadableSource, None, Vec::new()));

    let mut index = SessionIndex::default();
    index.add(Agent::Claude, &claude).unwrap();
    index.add(Agent::Codex, &codex).unwrap();
    let claude_threads: BTreeSet<_> = claude.threads.keys().cloned().collect();
    // Mirror CLI's `release_discovery()` before querying.
    claude.release_discovery();
    codex.release_discovery();

    let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();
    let sources = [
        QuerySource { agent: Agent::Claude, ingested: &claude },
        QuerySource { agent: Agent::Codex, ingested: &codex },
    ];
    let rep = report(
        &sources,
        &index,
        &claude_threads,
        false,
        QueryMetadata::new("report", "session", Scope::Descendants, &tz),
        &BTreeSet::new(),
    )
    .unwrap();
    assert!(
        rep.coverage.complete,
        "untouched Codex threadless gap must not taint Claude --session: {:?}",
        rep.coverage
    );
    assert!(rep.coverage.gaps.is_empty());

    // Selecting a 0-request Codex thread in `daily` after `release_discovery()` must still
    // retain Codex's threadless gap (via SessionIndex agent lookup, B1 / uro-28dy).
    let empty_root = tempfile::tempdir().unwrap();
    let empty_sessions = empty_root.path().join("sessions/2026/09/01");
    std::fs::create_dir_all(&empty_sessions).unwrap();
    std::fs::write(
        empty_sessions
            .join("rollout-2026-09-01T10-00-00-019f0000-0000-7000-8000-00cc00000001.jsonl"),
        r#"{"timestamp":"2026-09-01T10:00:00.000Z","type":"session_meta","payload":{"id":"019f0000-0000-7000-8000-00cc00000001","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}"#,
    )
    .unwrap();
    let mut empty_codex = ingest_codex(empty_root.path()).unwrap();
    empty_codex.ledger.gaps.push(CoverageGap::new(
        UnobservedReason::UnreadableSource,
        None,
        Vec::new(),
    ));
    let mut daily_index = SessionIndex::default();
    daily_index.add(Agent::Claude, &claude).unwrap();
    daily_index.add(Agent::Codex, &empty_codex).unwrap();
    let empty_codex_threads: BTreeSet<_> = empty_codex.threads.keys().cloned().collect();
    empty_codex.release_discovery();
    let daily_sources = [
        QuerySource { agent: Agent::Claude, ingested: &claude },
        QuerySource { agent: Agent::Codex, ingested: &empty_codex },
    ];
    let daily_doc = urollup_core::query::daily(
        &daily_sources,
        &daily_index,
        &empty_codex_threads,
        false,
        QueryMetadata::new("daily", "session", Scope::SelfOnly, &tz),
        &tz,
    )
    .unwrap();
    assert!(!daily_doc.coverage.complete, "0-request Codex thread must keep Codex threadless gap");
    assert_eq!(daily_doc.coverage.gaps.len(), 1);
}

#[test]
fn claude_advisor_implausible_token_count_degrades_instead_of_overflowing() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("00000000-0000-4000-8000-000000000044.jsonl"),
        concat!(
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000044","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","requestId":"req_ok","timestamp":"2026-09-01T10:00:00.000Z","message":{"id":"msg_ok","model":"claude-sonnet-4-6","usage":{"input_tokens":100,"output_tokens":20}}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000044","cwd":"/tmp/demo","version":"2.1.270","uuid":"u2","requestId":"req_adv","timestamp":"2026-09-01T10:00:01.000Z","message":{"id":"msg_adv","model":"claude-sonnet-4-6","usage":{"input_tokens":10,"output_tokens":5,"iterations":[{"type":"advisor_message","model":"claude-opus-4-6","input_tokens":18446744073709551615,"output_tokens":10}]}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_root(root.path()).expect("huge advisor count degrades cleanly");
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 1);
    assert!(ingested.ledger.gaps.iter().any(|g| {
        g.reason == urollup_core::ledger::coverage::UnobservedReason::InconsistentUsage
    }));
}

#[test]
fn codex_unnamed_copied_settings_event_does_not_hand_parent_prefix_to_child() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&dir).unwrap();
    let parent_id = "019f0000-0000-7000-8000-00ee00000001";
    let child_id = "019f0000-0000-7000-8000-00ee00000002";
    let child_mid_id = "019f0000-0000-7000-8000-00ee00000003";
    // Parent records turns p1 and p2 totaling 3,300 tokens (1,100 + 2,200), with a mid-turn
    // unnamed settings event carrying a parent tier ("priority") before p2's counter.
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-00-00-{parent_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-p1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-5","model_provider_id":"openai","service_tier":"priority"}}}"#.to_owned(),
            r#"{"timestamp":"2026-09-10T10:00:04.000Z","type":"turn_context","payload":{"turn_id":"turn-p2","model":"gpt-5"}}"#.to_owned(),
            token_count_line(5, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();
    // Child 1: owns a session_meta (exercising `legacy_copied_evidence` + `forked_from_id`),
    // copies parent's prefix including the unnamed settings event, then runs own turn c1 (+550).
    // The parent's copied unnamed settings must NOT leak `priority` into child 1's own turn.
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-01-00-{child_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{child_id}","forked_from_id":"{parent_id}","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-p1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-5","model_provider_id":"openai","service_tier":"priority"}}}"#.to_owned(),
            r#"{"timestamp":"2026-09-10T10:00:04.000Z","type":"turn_context","payload":{"turn_id":"turn-p2","model":"gpt-5"}}"#.to_owned(),
            token_count_line(5, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
            r#"{"timestamp":"2026-09-10T10:01:01.000Z","type":"turn_context","payload":{"turn_id":"turn-c1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(7, [3_500, 0, 350, 0], [500, 0, 50, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();
    // Child 2: mid-turn unnamed settings event followed ONLY by parent's copied `token_count(3,300)`
    // before child's own turn `turn-c2` (+440) — requires `parents.totals` keyed by `active_thread` (`A2`).
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-02-00-{child_mid_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-p1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:04.000Z","type":"turn_context","payload":{"turn_id":"turn-p2","model":"gpt-5"}}"#.to_owned(),
            r#"{"timestamp":"2026-09-10T10:00:04.500Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-5","model_provider_id":"openai","service_tier":"priority"}}}"#.to_owned(),
            token_count_line(5, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
            r#"{"timestamp":"2026-09-10T10:02:01.000Z","type":"turn_context","payload":{"turn_id":"turn-c2","model":"gpt-5"}}"#.to_owned(),
            token_count_line(8, [3_400, 0, 340, 0], [400, 0, 40, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 4, "parent 2 + child1 1 + child2 1 (uro-lk0l)");
    assert_eq!(
        totals.total.tokens.total().unwrap(),
        Some(4_290),
        "3,300 + 550 + 440, never double-counting parent p2"
    );
    // Verify child 1's own turn (+550) did not inherit parent's copied unnamed `priority` tier.
    let child1_req = ingested
        .ledger
        .requests
        .values()
        .find(|r| {
            r.usage.as_ref().is_some_and(|u| {
                urollup_core::ledger::tokens::TokenMeasures::from(u.revision.usage).total().unwrap()
                    == Some(550)
            })
        })
        .expect("child 1 request");
    assert!(
        child1_req.pricing.and_then(|p| p.service_tier).is_none(),
        "copied unnamed parent settings must not leak tier into child (A5): {:?}",
        child1_req.pricing
    );
}

#[test]
fn codex_absent_parent_bounded_legacy_prefix_stays_complete() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&dir).unwrap();
    let absent_parent = "019f0000-0000-7000-8000-00ea00000001";
    let child_id = "019f0000-0000-7000-8000-00ea00000002";
    // Valid absent-parent legacy child with 2 copied parent turns cleanly ended by
    // `thread_settings_applied(child)` before the child's own turn (+550) (`A1`).
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-01-00-{child_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{absent_parent}","cli_version":"0.150.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"turn_id":"turn-p1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"turn_context","payload":{"turn_id":"turn-p2","model":"gpt-5"}}"#.to_owned(),
            token_count_line(4, [2_000, 0, 200, 0], [1_000, 0, 100, 0]),
            format!(r#"{{"timestamp":"2026-09-10T10:01:00.000Z","type":"event_msg","payload":{{"type":"thread_settings_applied","thread_id":"{child_id}"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:01:01.000Z","type":"turn_context","payload":{"turn_id":"turn-c1","model":"gpt-5"}}"#.to_owned(),
            token_count_line(6, [2_500, 0, 250, 0], [500, 0, 50, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 1);
    assert_eq!(totals.total.tokens.total().unwrap(), Some(550));
    assert!(
        !ingested
            .ledger
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CodexHistoryBoundaryUnverified),
        "explicitly ended legacy prefix must not emit false unverified diagnostic (A1): {:?}",
        ingested.ledger.diagnostics
    );
    assert!(ingested.ledger.gaps.is_empty(), "expected no gaps: {:?}", ingested.ledger.gaps);
}

#[test]
fn codex_present_pre0100_parent_totals_stay_copies_and_extra_step_is_gap() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&dir).unwrap();
    let parent_id = "019f0000-0000-7000-8000-00eb00000001";
    let idle_child = "019f0000-0000-7000-8000-00eb00000002";
    let active_child = "019f0000-0000-7000-8000-00eb00000003";
    // Present pre-0.100 parent with 2 turns lacking `turn_id` totaling 3,300.
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-00-00-{parent_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.99.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(4, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();
    // Idle fork: only verified parent totals — must produce ZERO unverified gaps (`A2`).
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-01-00-{idle_child}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.99.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(4, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();
    // Active fork: verified parent totals + 1 extra unverified step (+550) — only that 1 extra step is a gap.
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-02-00-{active_child}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{parent_id}","cli_version":"0.99.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(4, [3_000, 0, 300, 0], [2_000, 0, 200, 0]),
            r#"{"timestamp":"2026-09-10T10:02:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(6, [3_500, 0, 350, 0], [500, 0, 50, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 2);
    assert_eq!(totals.total.tokens.total().unwrap(), Some(3_300));
    assert_eq!(
        ingested.ledger.gaps.len(),
        1,
        "only active_child has a gap: {:?}",
        ingested.ledger.gaps
    );
    assert_eq!(ingested.ledger.gaps[0].excluded_requests, 1);
    assert_eq!(ingested.ledger.gaps[0].excluded_tokens.total().unwrap(), Some(550));
}

#[test]
fn codex_unended_legacy_prefix_reports_unverified_gap_instead_of_silent_copy() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&dir).unwrap();
    let absent_parent = "019f0000-0000-7000-8000-00ef00000001";
    let child_id = "019f0000-0000-7000-8000-00ef00000002";
    // Child whose parent rollout is absent, with turns lacking turn_id: step 2 past the
    // copied baseline cannot be proven copy vs child own usage (uro-v65i).
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-01-00-{child_id}.jsonl")),
        [
            format!(r#"{{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{{"id":"{absent_parent}","cli_version":"0.99.0","cwd":"/tmp/demo","source":"cli"}}}}"#),
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(2, [1_000, 0, 100, 0], [1_000, 0, 100, 0]),
            r#"{"timestamp":"2026-09-10T10:01:01.000Z","type":"turn_context","payload":{"model":"gpt-5"}}"#.to_owned(),
            token_count_line(4, [3_500, 0, 350, 0], [2_500, 0, 250, 0]),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).unwrap();
    assert!(
        ingested
            .ledger
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CodexHistoryBoundaryUnverified),
        "unended legacy prefix must emit codex-history-boundary-unverified (uro-v65i)"
    );
    assert!(ingested.ledger.gaps.iter().any(|g| {
        g.reason == urollup_core::ledger::coverage::UnobservedReason::UnverifiedHistoryBoundary
            && g.excluded_requests >= 1
    }));
}

#[test]
fn codex_latest_revision_reports_disagreement_when_usage_differs() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&dir).unwrap();
    let thread_id = "019f0000-0000-7000-8000-00f000000001";
    std::fs::write(
        dir.join(format!("rollout-2026-09-10T10-00-00-{thread_id}.jsonl")),
        concat!(
            r#"{"timestamp":"2026-09-10T10:00:00.000Z","type":"session_meta","payload":{"id":"019f0000-0000-7000-8000-00f000000001","cli_version":"0.154.0","cwd":"/tmp/demo","source":"cli"}}"#,
            "\n",
            r#"{"timestamp":"2026-09-10T10:00:01.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00f000000001","response_id":"resp_conflict","usage":{"input_tokens":10000,"cached_input_tokens":0,"output_tokens":700}}}"#,
            "\n",
            r#"{"timestamp":"2026-09-10T10:00:02.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00f000000001","response_id":"resp_conflict","usage":{"input_tokens":50000,"cached_input_tokens":0,"output_tokens":9000}}}"#,
            "\n",
            // Identical duplicate with None vs Some(0) cache_write_input_tokens must NOT fire disagreement (`A6`, `A7`).
            r#"{"timestamp":"2026-09-10T10:00:03.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00f000000001","response_id":"resp_same","usage":{"input_tokens":1000,"cached_input_tokens":0,"output_tokens":100}}}"#,
            "\n",
            r#"{"timestamp":"2026-09-10T10:00:04.000Z","type":"token_usage_record","payload":{"thread_id":"019f0000-0000-7000-8000-00f000000001","response_id":"resp_same","usage":{"input_tokens":1000,"cached_input_tokens":0,"cache_write_input_tokens":0,"output_tokens":100}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_codex(root.path()).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 2);
    assert_eq!(totals.total.tokens.total().unwrap(), Some(60_100), "59,000 + 1,100");
    let disagreements: Vec<_> = ingested
        .ledger
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::RevisionDisagreement)
        .collect();
    assert_eq!(
        disagreements.len(),
        1,
        "only resp_conflict (not resp_same) should emit revision-disagreement: {disagreements:?}"
    );
}

#[test]
fn claude_distinct_message_ids_sharing_request_id_stay_separate() {
    let root = tempfile::tempdir().unwrap();
    let projects = root.path().join("projects/example");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("00000000-0000-4000-8000-000000000045.jsonl"),
        concat!(
            // Two streaming blocks for msg_first (must still collapse to 100 output),
            // plus msg_second sharing the same requestId (must stay separate),
            // plus a progress copy of msg_first carrying requestId (must not join msg_second).
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000045","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1a","requestId":"req_shared","timestamp":"2026-09-01T10:00:00.000Z","message":{"id":"msg_first","model":"claude-sonnet-4-6","usage":{"input_tokens":1000,"output_tokens":40}}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000045","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1b","requestId":"req_shared","timestamp":"2026-09-01T10:00:00.500Z","message":{"id":"msg_first","model":"claude-sonnet-4-6","usage":{"input_tokens":1000,"output_tokens":100}}}"#,
            "\n",
            r#"{"type":"progress","sessionId":"00000000-0000-4000-8000-000000000045","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1p","requestId":"req_shared","timestamp":"2026-09-01T10:00:00.600Z","data":{"message":{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000045","uuid":"u1b","requestId":"req_shared","message":{"id":"msg_first","model":"claude-sonnet-4-6","usage":{"input_tokens":1000,"output_tokens":100}}}}}"#,
            "\n",
            r#"{"type":"assistant","sessionId":"00000000-0000-4000-8000-000000000045","cwd":"/tmp/demo","version":"2.1.270","uuid":"u2","requestId":"req_shared","timestamp":"2026-09-01T10:00:01.000Z","message":{"id":"msg_second","model":"claude-sonnet-4-6","usage":{"input_tokens":2000,"output_tokens":50}}}"#,
            "\n"
        ),
    )
    .unwrap();

    let ingested = ingest_root(root.path()).unwrap();
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 2, "distinct message.id responses must not merge (uro-pw9i)");
    assert_eq!(totals.total.tokens.total().unwrap(), Some(3_150));
}

/// `uro-x146`: sibling and nested Claude fork sidecars with parent `S.jsonl` deleted must
/// drop replayed prefix `tool_uses` up to their own spawning `tool_use_id` and break any
/// spawn cycle deterministically across worker counts and discovery orders.
#[test]
fn claude_fork_sidecars_drop_replayed_prefix_tool_uses_and_break_spawn_cycles() {
    use std::num::NonZeroUsize;
    use urollup_core::adapters::claude_project::ingest_discovery_with_workers;
    use urollup_core::ledger::entities::RelationshipKind;
    use urollup_core::selection::{Agent, agent_thread_identity};
    use urollup_core::sources::roots::discover;

    let session = "00000000-0000-4000-8000-000000000099";
    let root = tempfile::tempdir().unwrap();
    let subagents = root.path().join(format!("projects/example/{session}/subagents"));
    std::fs::create_dir_all(&subagents).unwrap();

    // Parent S.jsonl is deleted; sibling forks A and B both replay S's assistant message
    // containing both spawning tool_uses (tool_a and tool_b). Fork A then spawns nested
    // fork C via tool_c after its own spawning message.
    let replayed_parent_msg = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_parent","timestamp":"2026-09-01T10:00:00.000Z","message":{{"id":"msg_parent","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_a","name":"Agent","input":{{}}}},{{"type":"tool_use","id":"tool_b","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":500,"output_tokens":50}}}}}}"#
    );
    let a_spawns_c = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_a1","timestamp":"2026-09-01T10:01:00.000Z","message":{{"id":"msg_a1","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_c","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#
    );
    let b_own = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_b1","timestamp":"2026-09-01T10:02:00.000Z","message":{{"id":"msg_b1","model":"claude-sonnet-4-6","usage":{{"input_tokens":2000,"output_tokens":200}}}}}}"#
    );
    let c_own = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_c1","timestamp":"2026-09-01T10:03:00.000Z","message":{{"id":"msg_c1","model":"claude-sonnet-4-6","usage":{{"input_tokens":300,"output_tokens":30}}}}}}"#
    );

    std::fs::write(
        subagents.join("agent-a.jsonl"),
        format!("{replayed_parent_msg}\n{a_spawns_c}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-a.meta.json"),
        r#"{"agentType":"worker","toolUseId":"tool_a"}"#,
    )
    .unwrap();
    std::fs::write(subagents.join("agent-b.jsonl"), format!("{replayed_parent_msg}\n{b_own}\n"))
        .unwrap();
    std::fs::write(
        subagents.join("agent-b.meta.json"),
        r#"{"agentType":"worker","toolUseId":"tool_b"}"#,
    )
    .unwrap();
    // Nested fork C replays S + A's spawning message + its own turn.
    std::fs::write(
        subagents.join("agent-c.jsonl"),
        format!("{replayed_parent_msg}\n{a_spawns_c}\n{c_own}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-c.meta.json"),
        r#"{"agentType":"nested","toolUseId":"tool_c"}"#,
    )
    .unwrap();

    // Also add two sidecars D and E forming a pure synthetic spawn cycle (neither contains
    // its own spawning tool_use_id, so prefix cutoff does not trigger and `thread_graph`
    // cycle-breaking must re-parent both to S).
    let d_issues_e = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_d1","timestamp":"2026-09-01T10:04:00.000Z","message":{{"id":"msg_d1","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_e","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":100,"output_tokens":10}}}}}}"#
    );
    let e_issues_d = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_e1","timestamp":"2026-09-01T10:05:00.000Z","message":{{"id":"msg_e1","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_d","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":100,"output_tokens":10}}}}}}"#
    );
    std::fs::write(subagents.join("agent-d.jsonl"), format!("{d_issues_e}\n")).unwrap();
    std::fs::write(
        subagents.join("agent-d.meta.json"),
        r#"{"agentType":"cyc","toolUseId":"tool_d"}"#,
    )
    .unwrap();
    std::fs::write(subagents.join("agent-e.jsonl"), format!("{e_issues_d}\n")).unwrap();
    std::fs::write(
        subagents.join("agent-e.meta.json"),
        r#"{"agentType":"cyc","toolUseId":"tool_e"}"#,
    )
    .unwrap();

    let id = |native: &str| agent_thread_identity(Agent::Claude, native).unwrap().id;
    let s_id = id(session);
    let a_id = id(&format!("{session}/a"));
    let b_id = id(&format!("{session}/b"));
    let c_id = id(&format!("{session}/c"));
    let d_id = id(&format!("{session}/d"));
    let e_id = id(&format!("{session}/e"));

    for workers in [1, 8] {
        for reversed in [false, true] {
            let mut discovery = discover(&[root.path().to_owned()]);
            if reversed {
                discovery.sources.reverse();
            }
            let ingested =
                ingest_discovery_with_workers(discovery, true, NonZeroUsize::new(workers).unwrap())
                    .unwrap();
            let spawns: Vec<_> = ingested
                .relationships
                .iter()
                .filter(|rel| rel.kind == RelationshipKind::Spawn)
                .map(|rel| (rel.from.clone(), rel.to.clone()))
                .collect();
            assert!(
                spawns.contains(&(s_id.clone(), a_id.clone())),
                "workers={workers} rev={reversed}: A must be spawned by S: {spawns:?}"
            );
            assert!(
                spawns.contains(&(s_id.clone(), b_id.clone())),
                "workers={workers} rev={reversed}: B must be spawned by S: {spawns:?}"
            );
            assert!(
                spawns.contains(&(a_id.clone(), c_id.clone())),
                "workers={workers} rev={reversed}: C must be spawned by A: {spawns:?}"
            );
            assert!(
                spawns.contains(&(s_id.clone(), d_id.clone())),
                "workers={workers} rev={reversed}: cyclic D must re-parent to S: {spawns:?}"
            );
            assert!(
                spawns.contains(&(s_id.clone(), e_id.clone())),
                "workers={workers} rev={reversed}: cyclic E must re-parent to S: {spawns:?}"
            );
            assert!(
                !spawns.contains(&(a_id.clone(), b_id.clone()))
                    && !spawns.contains(&(b_id.clone(), a_id.clone())),
                "siblings must never spawn each other"
            );
        }
    }
}

/// Review A2 on PR #68: when Claude streams multiple `tool_use` content blocks of one
/// assistant turn across consecutive JSONL lines sharing the same `message.id`, sibling
/// fork sidecars must drop all replayed `tool_uses` from that entire parent turn so
/// deleting `S.jsonl` never fabricates false `F1 -> F2` spawn edges.
#[test]
fn claude_fork_sidecars_drop_sibling_tool_uses_streamed_in_same_assistant_message() {
    use std::num::NonZeroUsize;
    use urollup_core::adapters::claude_project::ingest_discovery_with_workers;
    use urollup_core::ledger::entities::RelationshipKind;
    use urollup_core::selection::{Agent, agent_thread_identity};
    use urollup_core::sources::roots::discover;

    let session = "00000000-0000-4000-8000-00000000009a";
    let root = tempfile::tempdir().unwrap();
    let subagents = root.path().join(format!("projects/example/{session}/subagents"));
    std::fs::create_dir_all(&subagents).unwrap();

    // Parent S.jsonl is deleted; S's assistant turn streamed two tool_use content blocks
    // on consecutive lines sharing `message.id: "msg_streamed"` and `requestId: "req_1"`.
    let streamed_line_1 = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_p1","requestId":"req_1","timestamp":"2026-09-01T10:00:00.000Z","message":{{"id":"msg_streamed","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_f1","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":500,"output_tokens":20}}}}}}"#
    );
    let streamed_line_2 = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_p2","requestId":"req_1","timestamp":"2026-09-01T10:00:00.100Z","message":{{"id":"msg_streamed","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_f2","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":500,"output_tokens":50}}}}}}"#
    );
    let f1_own = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_f1","requestId":"req_f1","timestamp":"2026-09-01T10:01:00.000Z","message":{{"id":"msg_f1","model":"claude-sonnet-4-6","usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#
    );
    let f2_own = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_f2","requestId":"req_f2","timestamp":"2026-09-01T10:02:00.000Z","message":{{"id":"msg_f2","model":"claude-sonnet-4-6","usage":{{"input_tokens":2000,"output_tokens":200}}}}}}"#
    );

    std::fs::write(
        subagents.join("agent-f1.jsonl"),
        format!("{streamed_line_1}\n{streamed_line_2}\n{f1_own}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-f1.meta.json"),
        r#"{"agentType":"worker","toolUseId":"tool_f1"}"#,
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-f2.jsonl"),
        format!("{streamed_line_1}\n{streamed_line_2}\n{f2_own}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-f2.meta.json"),
        r#"{"agentType":"worker","toolUseId":"tool_f2"}"#,
    )
    .unwrap();

    let id = |native: &str| agent_thread_identity(Agent::Claude, native).unwrap().id;
    let s_id = id(session);
    let f1_id = id(&format!("{session}/f1"));
    let f2_id = id(&format!("{session}/f2"));

    for workers in [1, 8] {
        for reversed in [false, true] {
            let mut discovery = discover(&[root.path().to_owned()]);
            if reversed {
                discovery.sources.reverse();
            }
            let ingested =
                ingest_discovery_with_workers(discovery, true, NonZeroUsize::new(workers).unwrap())
                    .unwrap();
            let spawns: Vec<_> = ingested
                .relationships
                .iter()
                .filter(|rel| rel.kind == RelationshipKind::Spawn)
                .map(|rel| (rel.from.clone(), rel.to.clone()))
                .collect();
            assert!(
                spawns.contains(&(s_id.clone(), f1_id.clone())),
                "workers={workers} rev={reversed}: F1 must parent to S: {spawns:?}"
            );
            assert!(
                spawns.contains(&(s_id.clone(), f2_id.clone())),
                "workers={workers} rev={reversed}: F2 must parent to S: {spawns:?}"
            );
            assert!(
                !spawns.contains(&(f1_id.clone(), f2_id.clone()))
                    && !spawns.contains(&(f2_id.clone(), f1_id.clone())),
                "workers={workers} rev={reversed}: streamed sibling forks must never spawn each other: {spawns:?}"
            );
        }
    }
}

/// Review B1 on PR #68: extending the Claude fork prefix cutoff across a streamed
/// spawning turn must skip `forced_copy` (`type: "progress"`) records and stop at the
/// first non-progress record of a new turn. Otherwise a later `progress` record in `F1`
/// echoing the grandparent's spawning `message.id` drags `cutoff` past `F1`'s own
/// `tool_use`, mis-parenting nested subagent `N1` to `S` and dropping `N1` from
/// `--scope descendants` reports rooted at `F1`.
#[test]
fn claude_fork_cutoff_ignores_later_progress_replay_and_preserves_nested_spawn_and_descendants() {
    use std::collections::BTreeSet;
    use std::ffi::OsString;
    use std::num::NonZeroUsize;
    use urollup_core::adapters::claude_project::ingest_discovery_with_workers;
    use urollup_core::ledger::entities::RelationshipKind;
    use urollup_core::query::{QueryMetadata, QuerySource, ResolvedTimeZone, report};
    use urollup_core::selection::{Agent, Scope, SelectionQuery, agent_thread_identity};
    use urollup_core::sources::roots::discover;

    let session = "00000000-0000-4000-8000-00000000009b";
    let root = tempfile::tempdir().unwrap();
    let project_dir = root.path().join("projects/example");
    let subagents = project_dir.join(format!("{session}/subagents"));
    std::fs::create_dir_all(&subagents).unwrap();

    // S spawns forked subagent F1 in `msg_parent` (`tool_f1`).
    let s_spawns_f1 = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_s1","requestId":"req_parent","timestamp":"2026-09-01T10:00:00.000Z","message":{{"id":"msg_parent","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_f1","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":500,"output_tokens":50}}}}}}"#
    );
    // F1 spawns nested forked subagent N1 in its own turn `msg_f1` (`tool_n1`).
    let f1_spawns_n1 = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_f1","requestId":"req_f1","timestamp":"2026-09-01T10:01:00.000Z","message":{{"id":"msg_f1","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_n1","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#
    );
    // Later `type: "progress"` record in F1 replays the grandparent's spawning `msg_parent`.
    let f1_progress_replay = format!(
        r#"{{"type":"progress","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_p1","requestId":"req_parent","timestamp":"2026-09-01T10:01:30.000Z","data":{{"message":{{"type":"assistant","sessionId":"{session}","uuid":"u_s1","requestId":"req_parent","message":{{"id":"msg_parent","model":"claude-sonnet-4-6","content":[{{"type":"tool_use","id":"tool_f1","name":"Agent","input":{{}}}}],"usage":{{"input_tokens":500,"output_tokens":50}}}}}}}}}}"#
    );
    // N1's own turn after its replayed prefix (`msg_parent`, `msg_f1`).
    let n1_own = format!(
        r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u_n1","requestId":"req_n1","timestamp":"2026-09-01T10:02:00.000Z","message":{{"id":"msg_n1","model":"claude-sonnet-4-6","usage":{{"input_tokens":2000,"output_tokens":200}}}}}}"#
    );

    std::fs::write(project_dir.join(format!("{session}.jsonl")), format!("{s_spawns_f1}\n"))
        .unwrap();
    std::fs::write(
        subagents.join("agent-f1.jsonl"),
        format!("{s_spawns_f1}\n{f1_spawns_n1}\n{f1_progress_replay}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-f1.meta.json"),
        r#"{"agentType":"worker","toolUseId":"tool_f1"}"#,
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-n1.jsonl"),
        format!("{s_spawns_f1}\n{f1_spawns_n1}\n{n1_own}\n"),
    )
    .unwrap();
    std::fs::write(
        subagents.join("agent-n1.meta.json"),
        r#"{"agentType":"nested","toolUseId":"tool_n1"}"#,
    )
    .unwrap();

    let id = |native: &str| agent_thread_identity(Agent::Claude, native).unwrap().id;
    let s_id = id(session);
    let f1_id = id(&format!("{session}/f1"));
    let n1_id = id(&format!("{session}/n1"));
    let tz = ResolvedTimeZone::resolve(Some("UTC")).unwrap();

    for workers in [1, 8] {
        for reversed in [false, true] {
            let mut discovery = discover(&[root.path().to_owned()]);
            if reversed {
                discovery.sources.reverse();
            }
            let ingested =
                ingest_discovery_with_workers(discovery, true, NonZeroUsize::new(workers).unwrap())
                    .unwrap();
            let spawns: Vec<_> = ingested
                .relationships
                .iter()
                .filter(|rel| rel.kind == RelationshipKind::Spawn)
                .map(|rel| (rel.from.clone(), rel.to.clone()))
                .collect();
            assert!(
                spawns.contains(&(s_id.clone(), f1_id.clone())),
                "workers={workers} rev={reversed}: F1 must parent to S: {spawns:?}"
            );
            assert!(
                spawns.contains(&(f1_id.clone(), n1_id.clone())),
                "workers={workers} rev={reversed}: N1 must parent to F1 despite later progress replay: {spawns:?}"
            );
            assert!(
                !spawns.contains(&(s_id.clone(), n1_id.clone())),
                "workers={workers} rev={reversed}: N1 must not fall back to S: {spawns:?}"
            );

            let mut index = SessionIndex::default();
            index.add(Agent::Claude, &ingested).unwrap();
            let selected = index
                .select(&SelectionQuery {
                    sessions: vec![OsString::from(f1_id.to_string())],
                    scope: Some(Scope::Descendants),
                    ..SelectionQuery::default()
                })
                .unwrap();
            assert_eq!(
                selected,
                BTreeSet::from([f1_id.clone(), n1_id.clone()]),
                "workers={workers} rev={reversed}: --scope descendants on F1 must include N1"
            );

            let source = [QuerySource { agent: Agent::Claude, ingested: &ingested }];
            let rep = report(
                &source,
                &index,
                &selected,
                false,
                QueryMetadata::new("report", "session", Scope::Descendants, &tz),
                &BTreeSet::new(),
            )
            .unwrap();
            assert_eq!(rep.session_count, 2);
            assert_eq!(rep.totals.requests.total().unwrap(), 2);
            assert_eq!(rep.totals.tokens.uncached_input, Some(3000));
            assert_eq!(rep.totals.tokens.output, Some(300));
            assert_eq!(rep.totals.tokens.total, Some(3300));
        }
    }
}

/// Review A1 on PR #68: a mode-000 compressed twin beside a valid plain primary must
/// never hard-abort ingest; it counts the primary and records `unreadable-twin`.
#[cfg(unix)]
#[test]
fn codex_ingest_counts_primary_and_records_unreadable_twin_when_compressed_twin_is_chmod_000() {
    use std::os::unix::fs::PermissionsExt as _;

    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&sessions).unwrap();
    let id = "019f0000-0000-7000-8000-00dd000000a1";
    let plain_path = sessions.join(format!("rollout-2026-09-10T10-00-00-{id}.jsonl"));
    let twin_path = sessions.join(format!("rollout-2026-09-10T10-00-00-{id}.jsonl.zst"));
    let plain_body = format!(
        concat!(
            r#"{{"timestamp":"2026-09-10T10:00:00Z","type":"session_meta","payload":{{"id":"{id}","cwd":"/tmp/demo"}}}}"#,
            "\n",
            r#"{{"timestamp":"2026-09-10T10:00:01Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":20,"reasoning_output_tokens":0,"total_tokens":120}},"last_token_usage":{{"input_tokens":100,"cached_input_tokens":0,"output_tokens":20,"reasoning_output_tokens":0,"total_tokens":120}}}}}}}}"#,
            "\n"
        ),
        id = id
    );
    std::fs::write(&plain_path, &plain_body).unwrap();
    std::fs::write(&twin_path, zstd::stream::encode_all(plain_body.as_bytes(), 1).unwrap())
        .unwrap();
    std::fs::set_permissions(&twin_path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let bypasses_modes = std::fs::File::open(&twin_path).is_ok();

    let result = ingest_codex(home.path());
    std::fs::set_permissions(&twin_path, std::fs::Permissions::from_mode(0o644)).unwrap();

    if bypasses_modes {
        eprintln!("skipped mode-000 twin ingest check: this process bypasses file mode bits");
        return;
    }
    let ingested = result.expect("ingest must succeed when only a secondary twin is mode 000");
    let totals = ledger_totals(&ingested.ledger).unwrap();
    assert_eq!(totals.total.requests, 1, "primary rollout must be counted");
    assert_eq!(totals.total.tokens.total().unwrap(), Some(120));
    let incomplete = incomplete_sources(&ingested);
    assert_eq!(incomplete.len(), 1, "{incomplete:?}");
    assert!(
        incomplete[0].1.contains("unreadable-twin"),
        "expected unreadable-twin diagnostic: {}",
        incomplete[0].1
    );
}

/// `uro-2teg`: renamed Claude main transcripts whose filename != `sessionId` adopt their
/// recorded session ID so single-session exports count cleanly and renamed resumed
/// transcripts keep the old prefix as copies, while normal UUID-named resumed transcripts
/// with a deleted parent still treat the foreign prefix as copies.
#[test]
fn renamed_claude_main_transcripts_adopt_recorded_session_without_counting_foreign_prefixes() {
    // 1. Renamed single-session transcript counts all requests cleanly.
    let single_root = tempfile::tempdir().unwrap();
    let single_dir = single_root.path().join("projects/example");
    std::fs::create_dir_all(&single_dir).unwrap();
    let s1 = "00000000-0000-4000-8000-000000000101";
    let s2 = "00000000-0000-4000-8000-000000000102";
    std::fs::write(
        single_dir.join("exported-chat.jsonl"),
        format!(
            concat!(
                r#"{{"type":"user","sessionId":"{s1}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u0","timestamp":"2026-09-01T10:00:00.000Z"}}"#,
                "\n",
                r#"{{"type":"assistant","sessionId":"{s1}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","requestId":"r1","timestamp":"2026-09-01T10:00:01.000Z","message":{{"id":"m1","model":"claude-sonnet-4-6","usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#,
                "\n",
                r#"{{"type":"assistant","sessionId":"{s1}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u2","requestId":"r2","timestamp":"2026-09-01T10:00:02.000Z","message":{{"id":"m2","model":"claude-sonnet-4-6","usage":{{"input_tokens":2000,"output_tokens":200}}}}}}"#,
                "\n"
            ),
            s1 = s1
        ),
    )
    .unwrap();
    let single = ingest_root(single_root.path()).unwrap();
    let single_totals = ledger_totals(&single.ledger).unwrap();
    assert_eq!(single_totals.total.requests, 2);
    assert_eq!(single_totals.total.tokens.total().unwrap(), Some(3_300));
    assert_eq!(single_totals.copy_only.requests, 0);

    // 2. Renamed resumed transcript keeps S1 prefix as copy and counts S2's own turns.
    let resumed_root = tempfile::tempdir().unwrap();
    let resumed_dir = resumed_root.path().join("projects/example");
    std::fs::create_dir_all(&resumed_dir).unwrap();
    std::fs::write(
        resumed_dir.join("archived-resumed.jsonl"),
        format!(
            concat!(
                r#"{{"type":"assistant","sessionId":"{s1}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","requestId":"r1","timestamp":"2026-09-01T10:00:01.000Z","message":{{"id":"m1","model":"claude-sonnet-4-6","usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#,
                "\n",
                r#"{{"type":"user","sessionId":"{s2}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u2","timestamp":"2026-09-01T10:01:00.000Z"}}"#,
                "\n",
                r#"{{"type":"assistant","sessionId":"{s2}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u3","requestId":"r2","timestamp":"2026-09-01T10:01:01.000Z","message":{{"id":"m2","model":"claude-sonnet-4-6","usage":{{"input_tokens":500,"output_tokens":50}}}}}}"#,
                "\n"
            ),
            s1 = s1,
            s2 = s2
        ),
    )
    .unwrap();
    let resumed = ingest_root(resumed_root.path()).unwrap();
    let resumed_totals = ledger_totals(&resumed.ledger).unwrap();
    assert_eq!(resumed_totals.total.requests, 1, "only S2's own turn counts");
    assert_eq!(resumed_totals.total.tokens.total().unwrap(), Some(550));
    assert_eq!(resumed_totals.copy_only.requests, 1, "S1 prefix stays copy-only");

    // 3. Normal UUID-named resumed transcript with deleted parent still treats S1's
    // foreign prefix as copy-only, even when S2 has no lines naming S2 yet.
    let normal_root = tempfile::tempdir().unwrap();
    let normal_dir = normal_root.path().join("projects/example");
    std::fs::create_dir_all(&normal_dir).unwrap();
    std::fs::write(
        normal_dir.join(format!("{s2}.jsonl")),
        format!(
            concat!(
                r#"{{"type":"assistant","sessionId":"{s1}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","requestId":"r1","timestamp":"2026-09-01T10:00:01.000Z","message":{{"id":"m1","model":"claude-sonnet-4-6","usage":{{"input_tokens":1000,"output_tokens":100}}}}}}"#,
                "\n"
            ),
            s1 = s1
        ),
    )
    .unwrap();
    let normal = ingest_root(normal_root.path()).unwrap();
    let normal_totals = ledger_totals(&normal.ledger).unwrap();
    assert_eq!(normal_totals.total.requests, 0, "foreign S1 prefix must not count");
    assert_eq!(normal_totals.copy_only.requests, 1);
}

/// `uro-svyd` + `uro-h6m9`: offending paths appear in `source-incomplete` and
/// `skipped-link` diagnostics, and multiple `source-incomplete` causes within one agent
/// (dangling root + corrupt rollout) both survive ledger compaction.
#[cfg(unix)]
#[test]
fn source_incomplete_and_skipped_link_diagnostics_name_offending_paths_and_keep_all_causes() {
    use std::os::unix::fs::symlink;

    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions/2026/09/10");
    std::fs::create_dir_all(&sessions).unwrap();
    let corrupt_path =
        sessions.join("rollout-2026-09-10T10-00-00-019f0000-0000-7000-8000-00dd00000099.jsonl.gz");
    std::fs::write(&corrupt_path, b"not gzip").unwrap();
    let broken_link = sessions.join("broken-rollout.jsonl");
    symlink(home.path().join("no-such-target.jsonl"), &broken_link).unwrap();
    let archived = home.path().join("archived_sessions");
    symlink(home.path().join("unmounted-volume/archived"), &archived).unwrap();

    let ingested = ingest_codex(home.path()).unwrap();
    let incomplete = incomplete_sources(&ingested);
    assert_eq!(incomplete.len(), 1, "{incomplete:?}");
    assert_eq!(incomplete[0].0, 2, "both dangling root and corrupt file counted");
    assert!(
        incomplete[0].1.contains(&archived.display().to_string()),
        "expected dangling root path in detail: {}",
        incomplete[0].1
    );
    assert!(
        incomplete[0].1.contains(&corrupt_path.display().to_string()),
        "expected corrupt rollout path in detail: {}",
        incomplete[0].1
    );
    assert!(
        incomplete[0].1.contains("; "),
        "both distinct causes joined with '; ': {}",
        incomplete[0].1
    );

    let skipped: Vec<_> = ingested
        .ledger
        .diagnostics
        .iter()
        .filter(|diag| diag.code == DiagnosticCode::SkippedLink)
        .collect();
    assert_eq!(skipped.len(), 1, "{:?}", ingested.ledger.diagnostics);
    assert!(
        skipped[0].detail.contains(&broken_link.display().to_string()),
        "expected skipped symlink path in detail: {}",
        skipped[0].detail
    );

    // Claude sidecar failure names the offending `.meta.json` path.
    let claude_root = tempfile::tempdir().unwrap();
    let session = "00000000-0000-4000-8000-000000000199";
    let subagents = claude_root.path().join(format!("projects/example/{session}/subagents"));
    std::fs::create_dir_all(&subagents).unwrap();
    std::fs::write(
        subagents.join("agent-bad.jsonl"),
        format!(
            r#"{{"type":"assistant","sessionId":"{session}","cwd":"/tmp/demo","version":"2.1.270","uuid":"u1","timestamp":"2026-09-01T10:00:00.000Z","message":{{"id":"m1","model":"claude-sonnet-4-6","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
        ) + "\n",
    )
    .unwrap();
    let bad_sidecar = subagents.join("agent-bad.meta.json");
    std::fs::write(&bad_sidecar, b"{not valid json").unwrap();
    let claude = ingest_root(claude_root.path()).unwrap();
    let claude_incomplete = incomplete_sources(&claude);
    assert_eq!(claude_incomplete.len(), 1, "{claude_incomplete:?}");
    assert!(
        claude_incomplete[0].1.contains(&bad_sidecar.display().to_string()),
        "expected sidecar path in detail: {}",
        claude_incomplete[0].1
    );

    // Antigravity unreadable summary DB names the offending `conversation_summaries.db` path.
    let agy_root = tempfile::tempdir().unwrap();
    let logs = agy_root.path().join("brain/conv-1/.system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("transcript.jsonl"),
        r#"{"type":"PLANNER_RESPONSE","step_index":1,"created_at":"2026-09-01T10:00:00Z","model":"gemini-3-pro","input_tokens":10,"output_tokens":5}"#
            .to_owned()
            + "\n",
    )
    .unwrap();
    let bad_db = agy_root.path().join("conversation_summaries.db");
    std::fs::write(&bad_db, b"not a sqlite database").unwrap();
    let agy = urollup_core::adapters::antigravity::ingest_root(agy_root.path()).unwrap();
    let agy_incomplete = incomplete_sources(&agy);
    assert_eq!(agy_incomplete.len(), 1, "{agy_incomplete:?}");
    assert!(
        agy_incomplete[0].1.contains("conversation_summaries.db"),
        "expected summary DB path in detail: {}",
        agy_incomplete[0].1
    );
}
