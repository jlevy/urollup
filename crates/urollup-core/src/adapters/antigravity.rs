//! Gemini Antigravity transcript adapter (`antigravity`).
//!
//! Reads per-conversation transcripts under
//! `<app-data-dir>/brain/<conversation-id>/.system_generated/logs/transcript.jsonl`
//! (falling back to `transcript_full.jsonl` when the compact transcript is absent and
//! ignoring `chunks/` copies), and optionally enriches threads with workspace/project
//! names, agent purposes, and parent-subagent spawn relationships from a read-only
//! `<app-data-dir>/conversation_summaries.db` SQLite database.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Component as PathComponent, Path, PathBuf};

use jiff::Timestamp;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;

use super::{AdapterError, Decoding, Ingested};
use crate::ledger::admission::deep_size::DeepSize as _;
use crate::ledger::admission::{Component, MemoryAdmission, model};
use crate::ledger::capacity::ObservationCapacity;
use crate::ledger::coverage::{CoverageGap, UnobservedReason};
use crate::ledger::diagnostics::{Diagnostic, DiagnosticCode};
use crate::ledger::entities::{
    Basis, Confidence, ModelBasis, ModelName, Relationship, RelationshipKind, SourceArtifact,
    SourceCapability, Thread,
};
use crate::ledger::identity::{AnalyticalId, IdPrefix, KeyComponent};
use crate::ledger::names::Name;
use crate::ledger::reconcile::{
    LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
};
use crate::ledger::scope::{ComponentRole, ComponentSlot, IdScope, IdentityBasis, KeySpec};
use crate::ledger::tokens::TokenMeasures;
use crate::progress::Progress;
use crate::selection::{Agent, agent_thread_identity};
use crate::sources::decode::parse_timestamp;
use crate::sources::evidence::{EvidenceRef, SourceTable};
use crate::sources::manifest::{ManifestEntry, SnapshotManifest};
use crate::sources::parallel::{default_workers, source_weight, try_read_in_parallel};
use crate::sources::reader::{RawRecord, ReadOptions, RecordDisposition, SourceSpec, read_source};
use crate::sources::roots::{DiscoveredSource, Discovery, discover_pruning_with_progress};

const DIALECT: &str = "antigravity";
const AGENT_NAMESPACE: &str = "antigravity";

const STEP_SLOTS: &[ComponentSlot] = &[
    ComponentSlot::required("agent", ComponentRole::Namespace),
    ComponentSlot::required("native_id", ComponentRole::NativeId),
];

const AGENT_STEP_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "agent-step",
    precedence: 0,
    basis: IdentityBasis::Native,
    scope: IdScope::Agent,
    slots: STEP_SLOTS,
};

const FALLBACK_STEP_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "agent-step-offset",
    precedence: 1,
    basis: IdentityBasis::Fallback,
    scope: IdScope::Agent,
    slots: STEP_SLOTS,
};

/// Size of one decoded Antigravity record, for the process-wide admission cost model.
pub(crate) const DECODED_RECORD_BYTES: u64 = size_of::<ParsedRecord>() as u64;

/// A single JSONL line from an Antigravity transcript. Unknown fields (`content`,
/// `thinking`, `tool_calls`, `error`, `media`, `truncated_fields`) are validated and
/// skipped without allocation by serde.
#[derive(Debug, Deserialize)]
struct TranscriptLine {
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    step_index: Option<u64>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    input_tokens: Option<u64>,
    #[serde(default)]
    cache_read_tokens: Option<u64>,
    #[serde(default)]
    output_tokens: Option<u64>,
}

/// Compact decoded usage record retained until observation construction.
#[derive(Clone, Debug)]
struct ParsedRecord {
    evidence: EvidenceRef,
    step_index: Option<u64>,
    timestamp: Option<Timestamp>,
    model: Option<String>,
    input_tokens: Option<u64>,
    cache_read_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

/// Metadata loaded from a root's optional `conversation_summaries.db`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct SummaryMetadata {
    parent_conversation_id: Option<String>,
    worktree_parent_id: Option<String>,
    project: Option<String>,
    agent_name: Option<String>,
}

/// Decoded output of one Antigravity transcript source.
#[derive(Debug)]
struct DecodedSource {
    conversation_id: String,
    entry: ManifestEntry,
    records: Vec<ParsedRecord>,
    malformed: Vec<EvidenceRef>,
}

/// Expands Antigravity app-data directories into the discovery roots to walk.
///
/// An app-data directory containing `brain/` contributes its `brain/` subdirectory (and
/// records the parent directory so `conversation_summaries.db` can be read alongside it).
/// Direct `brain/` directories, conversation directories, or single transcript files are
/// kept as passed.
pub fn transcript_roots(homes: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for home in homes {
        let brain = home.join("brain");
        if brain.is_dir() {
            roots.push(brain);
        } else {
            roots.push(home.clone());
        }
    }
    roots
}

/// Filters a raw discovery under Antigravity roots so that:
/// - chunked copies under `chunks/` are excluded;
/// - within `<conversation-id>/.system_generated/logs/`, `transcript.jsonl` is preferred
///   and `transcript_full.jsonl` is kept only when `transcript.jsonl` is absent;
/// - unrelated `.jsonl` files under `brain/` (such as scratch logs outside
///   `.system_generated/logs/`) are ignored unless the root itself was a single file.
pub fn filter_discovery(mut discovery: Discovery) -> Discovery {
    let mut by_conversation: BTreeMap<(PathBuf, String), (bool, Vec<DiscoveredSource>)> =
        BTreeMap::new();
    let mut direct_files = Vec::new();

    for source in discovery.sources {
        let Some(primary_path) = source.files.primary().map(|(path, _)| path) else {
            continue;
        };
        if source.root.is_file() {
            direct_files.push(source);
            continue;
        }
        let Some((conv_id, is_compact)) = classify_transcript_path(primary_path) else {
            continue;
        };
        let entry = by_conversation
            .entry((source.root.clone(), conv_id))
            .or_insert_with(|| (false, Vec::new()));
        if is_compact {
            entry.0 = true;
        }
        entry.1.push(source);
    }

    let mut kept = direct_files;
    for (_, (has_compact, sources)) in by_conversation {
        for source in sources {
            let is_compact = source
                .files
                .primary()
                .and_then(|(path, _)| classify_transcript_path(path))
                .is_some_and(|(_, compact)| compact);
            if !has_compact || is_compact {
                kept.push(source);
            }
        }
    }
    kept.sort_by(|left, right| (&left.root, &left.locator).cmp(&(&right.root, &right.locator)));
    discovery.sources = kept;
    discovery
}

/// Normalizes a path by resolving relative paths against `current_dir` (when available)
/// and collapsing `.` and `..` segments lexically so `classify_transcript_path` never
/// drops `--source .` inside a conversation directory or misreads across `..`.
fn normalize_path_components(path: &Path) -> Vec<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    let mut parts: Vec<String> = Vec::new();
    for component in absolute.components() {
        match component {
            PathComponent::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            PathComponent::ParentDir => {
                parts.pop();
            }
            PathComponent::Prefix(_) | PathComponent::RootDir | PathComponent::CurDir => {}
        }
    }
    parts
}

/// Returns `(conversation_id, is_compact_transcript)` for a path matching
/// `<...>/<conversation-id>/.system_generated/logs/transcript.jsonl` (or
/// `transcript_full.jsonl`, plus `.zst`/`.gz` twins). Returns `None` for `chunks/` or any
/// unrelated `.jsonl` file.
pub fn classify_transcript_path(path: &Path) -> Option<(String, bool)> {
    let name = path.file_name()?.to_str()?;
    let stem = strip_jsonl_extension(name)?;
    let is_compact = match stem {
        "transcript" => true,
        "transcript_full" => false,
        _ => return None,
    };
    let components = normalize_path_components(path);
    if components.len() < 4 {
        return None;
    }
    let len = components.len();
    if components[len - 2] != "logs" || components[len - 3] != ".system_generated" {
        return None;
    }
    let conversation_id = components[len - 4].clone();
    if conversation_id.is_empty() {
        return None;
    }
    Some((conversation_id, is_compact))
}

/// Extracts the conversation ID for an Antigravity source, from its canonical directory
/// path (`<conv-id>/.system_generated/logs/transcript*.jsonl`) or falling back to its
/// parent directory / file stem for direct `--source` files.
pub fn conversation_id_for_source(source: &DiscoveredSource) -> String {
    if let Some((path, _)) = source.files.primary() {
        if let Some((conv_id, _)) = classify_transcript_path(path) {
            return conv_id;
        }
        if let Some(stem) =
            path.file_name().and_then(|name| name.to_str()).and_then(strip_jsonl_extension)
            && !stem.is_empty()
            && stem != "transcript"
            && stem != "transcript_full"
        {
            return stem.to_owned();
        }
        if let Some(parent) = path.parent().and_then(|p| p.file_name()) {
            let parent = parent.to_string_lossy();
            if !parent.is_empty() {
                return parent.into_owned();
            }
        }
    }
    source.locator.clone()
}

fn strip_jsonl_extension(name: &str) -> Option<&str> {
    name.strip_suffix(".jsonl.zst")
        .or_else(|| name.strip_suffix(".jsonl.gz"))
        .or_else(|| name.strip_suffix(".jsonl"))
}

/// Discovers Antigravity transcript sources under `homes`, pruning `chunks`, `steps` and
/// `scratch` directories before filtering so large `brain/` workspaces scan quickly.
pub fn discover_roots(homes: &[PathBuf]) -> Discovery {
    discover_roots_with_progress(homes, None)
}

/// Discovers Antigravity transcript sources under `homes`, reporting walked directories
/// and discovered files to `progress`.
pub fn discover_roots_with_progress(homes: &[PathBuf], progress: Option<&Progress>) -> Discovery {
    let expanded = transcript_roots(homes);
    let raw = discover_pruning_with_progress(
        &expanded,
        |name| matches!(name.to_str(), Some("chunks" | "steps" | "scratch")),
        progress,
    );
    filter_discovery(raw)
}

/// Ingests one Antigravity root directory or file with default settings.
pub fn ingest_root(root: impl Into<PathBuf>) -> Result<Ingested, AdapterError> {
    ingest_roots(&[root.into()], true)
}

/// Ingests one or more Antigravity roots with default workers and unbounded capacity.
pub fn ingest_roots(roots: &[PathBuf], missing_is_error: bool) -> Result<Ingested, AdapterError> {
    let admission = MemoryAdmission::unlimited();
    let discovery = discover_roots(roots);
    let slot = super::worker_slot(&[&discovery]);
    ingest_discovery_with_admission(
        discovery,
        roots,
        missing_is_error,
        &Decoding::new(&admission, default_workers(), slot),
    )
}

/// Ingests one or more Antigravity roots with explicit worker count and row capacity.
pub fn ingest_roots_with_options(
    roots: &[PathBuf],
    missing_is_error: bool,
    workers: NonZeroUsize,
    capacity: &ObservationCapacity,
) -> Result<Ingested, AdapterError> {
    let admission = MemoryAdmission::unlimited().with_row_ceiling(capacity.clone());
    let discovery = discover_roots(roots);
    let slot = super::worker_slot(&[&discovery]);
    ingest_discovery_with_admission(
        discovery,
        roots,
        missing_is_error,
        &Decoding::new(&admission, workers, slot),
    )
}

/// Ingests a pre-discovered Antigravity corpus under `decoding`, enriching threads from
/// any sibling `conversation_summaries.db` under `app_data_roots`.
pub fn ingest_discovery_with_admission(
    discovery: Discovery,
    app_data_roots: &[PathBuf],
    missing_is_error: bool,
    decoding: &Decoding<'_>,
) -> Result<Ingested, AdapterError> {
    if missing_is_error && let Some(missing) = discovery.missing_roots.first() {
        return Err(AdapterError::MissingRoot(missing.clone()));
    }
    let (unreadable_diag, unreadable_gaps) =
        super::unreadable_path_losses(&discovery.unreadable, "Antigravity");

    let active_decoding =
        if discovery.sources.is_empty() { decoding.without_progress() } else { *decoding };
    let decoding = &active_decoding;
    let workers = decoding.begin(Agent::Antigravity, discovery.sources.len())?;
    let loaded = if discovery.sources.is_empty() {
        LoadedSummaries::default()
    } else {
        let wanted: BTreeSet<String> =
            discovery.sources.iter().map(conversation_id_for_source).collect();
        load_summary_metadata(app_data_roots, &wanted, true, Some(decoding.admission))?
    };
    let summaries = loaded.summaries;
    let mut extra_diagnostics = loaded.diagnostics;
    let mut extra_gaps = loaded.gaps;
    extra_diagnostics.extend(unreadable_diag);
    extra_gaps.extend(unreadable_gaps);

    let decoded = match try_read_in_parallel(
        &discovery.sources,
        workers,
        |source| source_weight(&source.files),
        |source| -> Result<DecodedSource, AdapterError> {
            let result = decoding.admission.scope(|| decode_source(source, decoding))?;
            decoding.record_decoded(&result.entry);
            Ok(result)
        },
    ) {
        Ok(decoded) => decoded,
        Err(error) => {
            if let Some(refusal) = decoding.admission.refusal() {
                return Err(refusal.into());
            }
            return Err(error);
        }
    };
    if let Some(refusal) = decoding.admission.refusal() {
        return Err(refusal.into());
    }

    let construction_est = construction_estimate(
        &decoded,
        &summaries,
        &discovery.skipped_links,
        &extra_diagnostics,
        &extra_gaps,
    );
    decoding.construct(Agent::Antigravity, construction_est)?;

    let mut manifest = SnapshotManifest {
        entries: Vec::with_capacity(decoded.len()),
        skipped_links: discovery.skipped_links,
    };
    let mut sources = Vec::with_capacity(decoded.len());
    let source_table = SourceTable::from_ids(
        decoded.iter().filter_map(|item| item.entry.source.as_ref().map(|id| id.id.clone())),
    );
    let mut threads: BTreeMap<AnalyticalId, Thread> = BTreeMap::new();
    let mut thread_ids_by_conv: BTreeMap<String, AnalyticalId> = BTreeMap::new();
    let mut observations: Vec<RequestObservation> = Vec::new();

    for item in decoded {
        let source_id = item.entry.source.as_ref().map(|identity| identity.id.clone());
        let source_slot = source_id.as_ref().and_then(|id| source_table.index_of(id));

        let thread_identity = agent_thread_identity(Agent::Antigravity, &item.conversation_id)?;
        let thread_id = thread_identity.id.clone();
        thread_ids_by_conv.insert(item.conversation_id.clone(), thread_id.clone());

        let meta = summaries.get(&item.conversation_id);
        let thread_entry = threads.entry(thread_id.clone()).or_insert_with(|| {
            let mut native_key = BTreeMap::new();
            native_key.insert("conversation_id".to_owned(), item.conversation_id.clone());
            Thread {
                identity: thread_identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed(DIALECT.to_owned()),
                initiator: Basis::Unknown,
                purpose: meta
                    .and_then(|m| m.agent_name.clone())
                    .map_or(Basis::Unknown, Basis::Observed),
                execution_environment: Basis::Observed("local".to_owned()),
                project: resolve_summary_project(&summaries, &item.conversation_id)
                    .map_or(Basis::Unknown, |project| Basis::Observed(project.to_owned())),
                account: Basis::Unknown,
                evidence: Vec::new(),
            }
        });

        let remap_evidence = |raw: EvidenceRef| -> EvidenceRef {
            source_slot.map_or(raw, |slot| raw.with_source(slot))
        };

        if let Some(first) = item.records.first() {
            thread_entry.evidence.push(remap_evidence(first.evidence));
        } else if let Some(slot) = source_slot {
            // Usage-free transcripts still keep source evidence so `--session <path>` resolves.
            thread_entry.evidence.push(EvidenceRef::new(slot, 0, 0));
        }

        if !item.malformed.is_empty() {
            let malformed_count = u64::try_from(item.malformed.len()).unwrap_or(u64::MAX);
            let evidence: Vec<EvidenceRef> =
                item.malformed.into_iter().map(remap_evidence).collect();
            let diag = Diagnostic::new(
                DiagnosticCode::MalformedLine,
                Some(thread_id.clone()),
                evidence.iter().copied(),
                "malformed Antigravity JSONL record was skipped",
            )
            .with_occurrences(malformed_count);
            decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(&diag))?;
            extra_diagnostics.push(diag);
            let gap = CoverageGap::new(
                UnobservedReason::MalformedLine,
                Some(thread_id.clone()),
                evidence,
            )
            .with_excluded(malformed_count, TokenMeasures::default());
            decoding.admission.try_charge(
                Component::Payloads,
                3 * (size_of::<CoverageGap>() as u64) + gap.heap(),
            )?;
            extra_gaps.push(gap);
        }
        if item.entry.cutoff.pending_tail.is_some() {
            let evidence = source_slot
                .map(|slot| EvidenceRef::new(slot, item.entry.cutoff.complete_through, 0))
                .into_iter();
            let diag = Diagnostic::new(
                DiagnosticCode::PendingTail,
                Some(thread_id.clone()),
                evidence,
                "unterminated trailing record in Antigravity transcript was deferred",
            );
            decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(&diag))?;
            extra_diagnostics.push(diag);
        }

        for record in item.records {
            let evidence = remap_evidence(record.evidence);
            let key = match record.step_index {
                Some(step) => AGENT_STEP_KEY
                    .key(vec![
                        KeyComponent::text(AGENT_NAMESPACE),
                        KeyComponent::text(format!("{}:{step}", item.conversation_id)),
                    ])?
                    .derive()?,
                None => FALLBACK_STEP_KEY
                    .key(vec![
                        KeyComponent::text(AGENT_NAMESPACE),
                        KeyComponent::text(format!(
                            "{}:offset:{}",
                            item.conversation_id, evidence.offset
                        )),
                    ])?
                    .derive()?,
            };
            let tokens = TokenMeasures {
                uncached_input: record.input_tokens,
                cache_read: record.cache_read_tokens,
                cache_write_5m: None,
                cache_write_1h: None,
                cache_write_unspecified: None,
                output: record.output_tokens,
                reasoning: None,
                provider_only: None,
            };
            if !tokens.is_plausible() {
                let diag = Diagnostic::new(
                    DiagnosticCode::UsageInconsistency,
                    Some(thread_id.clone()),
                    [evidence],
                    "Antigravity token count exceeds plausibility bound and was excluded as a coverage gap",
                );
                decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(&diag))?;
                extra_diagnostics.push(diag);
                let gap = CoverageGap::new(
                    UnobservedReason::InconsistentUsage,
                    Some(thread_id.clone()),
                    vec![evidence],
                )
                .with_excluded(1, TokenMeasures::default());
                decoding.admission.try_charge(
                    Component::Payloads,
                    3 * (size_of::<CoverageGap>() as u64) + gap.heap(),
                )?;
                extra_gaps.push(gap);
                continue;
            }
            let (model, effort, usage) = decoding.admission.scope(|| {
                let model = record.model.filter(|m| !m.is_empty()).map(|name| ModelName {
                    name: name.as_str().into(),
                    basis: ModelBasis::Served,
                });
                let effort = model
                    .as_ref()
                    .and_then(|m| effort_from_model_name(m.name.as_str()))
                    .map(Name::new);
                let usage = Some(tokens.into());
                (model, effort, usage)
            });
            if let Some(refusal) = decoding.admission.refusal() {
                return Err(refusal.into());
            }
            let mut observation = RequestObservation::new(evidence);
            observation.keys.push(key);
            observation.role = ObservationRole::Original;
            observation.owner = OwnerEvidence::Proven(thread_id.clone());
            observation.model = model;
            observation.effort = effort;
            observation.timestamp = record.timestamp.map(Into::into);
            observation.usage = usage;
            observations.push(observation);
        }

        sources.push(SourceArtifact {
            dialect_version: Basis::Unknown,
            capability: SourceCapability::Supported,
            snapshot: item.entry.clone(),
        });
        manifest.entries.push(item.entry);
    }

    // Build parent -> child Spawn relationships from conversation_summaries.db.
    let mut relationships = Vec::new();
    let mut orphan_parents: BTreeSet<(AnalyticalId, String)> = BTreeSet::new();
    for (conv_id, child_id) in &thread_ids_by_conv {
        let Some(parent_conv) =
            summaries.get(conv_id).and_then(|meta| meta.parent_conversation_id.as_deref())
        else {
            continue;
        };
        if parent_conv == conv_id {
            continue;
        }
        if let Some(parent_id) = thread_ids_by_conv.get(parent_conv) {
            let evidence = threads
                .get(child_id)
                .and_then(|thread| thread.evidence.first().copied())
                .into_iter()
                .collect();
            relationships.push(Relationship {
                confidence: Confidence::Proven,
                kind: RelationshipKind::Spawn,
                from: parent_id.clone(),
                to: child_id.clone(),
                evidence,
            });
        } else {
            orphan_parents.insert((child_id.clone(), parent_conv.to_owned()));
        }
    }
    relationships.sort();
    relationships.dedup();

    for (child_id, _parent_conv) in orphan_parents {
        let evidence =
            threads.get(&child_id).and_then(|thread| thread.evidence.first().copied()).into_iter();
        extra_diagnostics.push(Diagnostic::new(
            DiagnosticCode::ThreadOrphan,
            Some(child_id),
            evidence,
            "Antigravity conversation names a parent conversation not present in the discovered roots",
        ));
    }

    drop(summaries);
    drop(thread_ids_by_conv);

    let (loss_diag, loss_gaps) =
        super::snapshot_losses(&manifest, "Antigravity transcript", |entry| {
            entry.source.as_ref().and_then(|identity| {
                source_table.index_of(&identity.id).map(|slot| EvidenceRef::new(slot, 0, 0))
            })
        });
    if let Some(diag) = loss_diag {
        extra_diagnostics.push(diag);
    }
    extra_gaps.extend(loss_gaps);
    super::merge_source_incomplete(&mut extra_diagnostics);
    let (link_diag, link_gaps) = super::skipped_link_losses(&manifest.skipped_links, "Antigravity");
    if let Some(diag) = link_diag {
        decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(&diag))?;
        extra_diagnostics.push(diag);
    }
    for gap in link_gaps {
        decoding
            .admission
            .try_charge(Component::Payloads, 3 * (size_of::<CoverageGap>() as u64) + gap.heap())?;
        extra_gaps.push(gap);
    }

    observations.shrink_to_fit();
    let held = manifest.heap().saturating_add(sources.heap());
    let input = ReconcileInput {
        source_table,
        threads: threads.into_values().collect(),
        relationships,
        requests: observations,
        diagnostics: extra_diagnostics,
        gaps: extra_gaps,
        ..ReconcileInput::default()
    };
    let mut ledger = decoding.reconcile(Agent::Antigravity, input, &LatestRevision, held, 0)?;
    let threads = std::mem::take(&mut ledger.threads);
    let relationships = std::mem::take(&mut ledger.relationships);
    let limit_observations = std::mem::take(&mut ledger.limit_observations);
    let ingested =
        Ingested { manifest, sources, threads, relationships, ledger, limit_observations };
    decoding.commit(Agent::Antigravity, &ingested)?;
    Ok(ingested)
}

fn summary_entry_heap(conv: &str, meta: &SummaryMetadata) -> u64 {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    model::btree_entry(count(size_of::<String>()), count(size_of::<SummaryMetadata>()))
        .saturating_add(model::allocation(count(conv.len())))
        .saturating_add(
            meta.parent_conversation_id.as_ref().map_or(0, |s| model::allocation(count(s.len()))),
        )
        .saturating_add(
            meta.worktree_parent_id.as_ref().map_or(0, |s| model::allocation(count(s.len()))),
        )
        .saturating_add(meta.project.as_ref().map_or(0, |s| model::allocation(count(s.len()))))
        .saturating_add(meta.agent_name.as_ref().map_or(0, |s| model::allocation(count(s.len()))))
}

fn summaries_heap(summaries: &BTreeMap<String, SummaryMetadata>) -> u64 {
    let mut total: u64 = 0;
    for (conv, meta) in summaries {
        total = total.saturating_add(summary_entry_heap(conv, meta));
    }
    total
}

fn construction_estimate(
    decoded: &[DecodedSource],
    summaries: &BTreeMap<String, SummaryMetadata>,
    skipped_links: &[crate::sources::manifest::SkippedLink],
    extra_diagnostics: &[Diagnostic],
    extra_gaps: &[CoverageGap],
) -> u64 {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let mut counts = model::ConstructionCounts::default();
    let mut held: u64 = model::sized_vec(
        count(skipped_links.len()),
        count(size_of::<crate::sources::manifest::SkippedLink>()),
    )
    .saturating_add(model::sized_vec(count(decoded.len()), count(size_of::<DecodedSource>())))
    .saturating_add(model::sized_vec(count(decoded.len()), model::sizes::MANIFEST_ENTRY))
    .saturating_add(model::KEY_DERIVATION)
    .saturating_add(summaries_heap(summaries));
    for diag in extra_diagnostics {
        held = held.saturating_add(model::diagnostic_of(diag));
    }
    for gap in extra_gaps {
        held = held.saturating_add(3 * count(size_of::<CoverageGap>())).saturating_add(gap.heap());
    }
    for item in decoded {
        counts.decoded_records = counts.decoded_records.saturating_add(count(item.records.len()));
        counts.request_records = counts.request_records.saturating_add(count(item.records.len()));
        counts.metadata = counts.metadata.saturating_add(item.entry.heap());
        for record in &item.records {
            if let Some(model_name) = &record.model {
                counts.decoded_payload = counts
                    .decoded_payload
                    .saturating_add(model::allocation(count(model_name.len())));
            }
        }
        held = held
            .saturating_add(model::source_rows(item.entry.heap(), None))
            .saturating_add(item.entry.heap())
            .saturating_add(model::btree_entry(model::sizes::ID, model::sizes::THREAD))
            .saturating_add(model::allocation(count(item.conversation_id.len())).saturating_mul(4))
            .saturating_add(model::btree_entry(count(size_of::<String>()), model::sizes::ID))
            .saturating_add(
                count(item.malformed.len()).saturating_mul(3 * count(size_of::<EvidenceRef>())),
            )
            .saturating_add(model::allocation(256));
    }
    model::construction_estimate(Agent::Antigravity, &counts).total().saturating_add(held)
}

fn decode_source(
    source: &DiscoveredSource,
    decoding: &Decoding<'_>,
) -> Result<DecodedSource, AdapterError> {
    let admission = decoding.admission;
    let conversation_id = conversation_id_for_source(source);
    let path = source
        .files
        .primary()
        .map_or_else(|| source.root.join(&source.locator), |(path, _)| path.to_owned());
    let spec = SourceSpec {
        environment: "local",
        dialect: DIALECT,
        locator: &source.locator,
        stable_locator: true,
    };
    let mut records = Vec::new();
    let mut malformed = Vec::new();
    let entry = match read_source(&spec, &source.files, &ReadOptions::default(), admission, |raw| {
        decode_line(raw, admission, &mut records, &mut malformed)
    }) {
        Ok(entry) => entry,
        Err(source) => {
            if let Some(refusal) = admission.refusal() {
                return Err(refusal.into());
            }
            return Err(AdapterError::Read { path, source });
        }
    };
    if let Some(refusal) = admission.refusal() {
        return Err(refusal.into());
    }
    records.shrink_to_fit();
    malformed.shrink_to_fit();
    decoding.charge_source_rows(&entry, None, &path)?;
    let thread_bytes = model::btree_entry(model::sizes::ID, model::sizes::THREAD)
        .saturating_add(
            model::allocation(u64::try_from(conversation_id.len()).unwrap_or(u64::MAX))
                .saturating_mul(3),
        )
        .saturating_add(model::allocation(128));
    decoding.charge(Component::Sources, thread_bytes, &path)?;
    Ok(DecodedSource { conversation_id, entry, records, malformed })
}

fn decode_line(
    raw: &RawRecord<'_>,
    admission: &MemoryAdmission,
    records: &mut Vec<ParsedRecord>,
    malformed: &mut Vec<EvidenceRef>,
) -> RecordDisposition {
    let Ok(line) = serde_json::from_slice::<TranscriptLine>(raw.bytes) else {
        if !admission.charge(Component::Payloads, 3 * (size_of::<EvidenceRef>() as u64)) {
            return RecordDisposition::Stop;
        }
        malformed.push(*raw.evidence);
        return RecordDisposition::Malformed;
    };
    let is_usage_type = matches!(line.kind.as_deref(), Some("PLANNER_RESPONSE" | "CHECKPOINT"));
    let has_tokens = line.input_tokens.is_some()
        || line.cache_read_tokens.is_some()
        || line.output_tokens.is_some();
    if !is_usage_type || !has_tokens {
        return RecordDisposition::Skipped;
    }
    if !admission.reserve_row(Agent::Antigravity) {
        return RecordDisposition::Stop;
    }
    let base = if records.is_empty() { model::grown_vec_base(DECODED_RECORD_BYTES) } else { 0 };
    if !admission
        .charge(Component::Records, model::decoded_record(Agent::Antigravity).saturating_add(base))
        || !admission.charge(Component::Kappa, model::request_structure(Agent::Antigravity).kappa())
    {
        return RecordDisposition::Stop;
    }
    if let Some(model_name) = &line.model
        && !admission.charge(
            Component::Payloads,
            model::allocation(u64::try_from(model_name.len()).unwrap_or(u64::MAX)),
        )
    {
        return RecordDisposition::Stop;
    }
    let timestamp = line.created_at.as_deref().and_then(|text| parse_timestamp(text).ok());
    records.push(ParsedRecord {
        evidence: *raw.evidence,
        step_index: line.step_index,
        timestamp,
        model: line.model,
        input_tokens: line.input_tokens,
        cache_read_tokens: line.cache_read_tokens,
        output_tokens: line.output_tokens,
    });
    RecordDisposition::Decoded
}

/// Returns `child_conversation_id -> parent_conversation_id` links from any readable
/// `conversation_summaries.db` directly under `app_data_roots`, ignoring errors so catalog
/// narrowing stays non-fatal (full ingest reports unreadable metadata DBs).
pub fn summary_parent_links(
    app_data_roots: &[PathBuf],
    discovery: &Discovery,
) -> BTreeMap<String, String> {
    if discovery.sources.is_empty() {
        return BTreeMap::new();
    }
    let wanted: BTreeSet<String> =
        discovery.sources.iter().map(conversation_id_for_source).collect();
    let Ok(loaded) = load_summary_metadata(app_data_roots, &wanted, false, None) else {
        return BTreeMap::new();
    };
    loaded
        .summaries
        .into_iter()
        .filter(|(conv_id, _)| wanted.contains(conv_id))
        .filter_map(|(conv_id, meta)| meta.parent_conversation_id.map(|parent| (conv_id, parent)))
        .collect()
}

/// Resolved projects and parent links loaded in a single pass over
/// `conversation_summaries.db` for pre-decode project narrowing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SummaryProjectIndex {
    /// `conversation_id -> resolved_project` (`None` when unattributed).
    pub projects: BTreeMap<String, Option<String>>,
    /// `child_conversation_id -> parent_conversation_id` links for discovered conversations
    /// and any resolved ancestors.
    pub parent_links: BTreeMap<String, String>,
}

/// Returns resolved projects and parent links from any readable
/// `conversation_summaries.db` directly under `app_data_roots` in a single SQLite pass,
/// resolving multi-hop ancestor inheritance and worktree URIs identically to full ingestion.
///
/// Returns `None` if any `conversation_summaries.db` failed to open or query so callers
/// fall back to full ingestion (which still counts transcripts and emits the incomplete
/// metadata diagnostic).
pub fn summary_project_index(
    app_data_roots: &[PathBuf],
    discovery: &Discovery,
) -> Option<SummaryProjectIndex> {
    if discovery.sources.is_empty() {
        return Some(SummaryProjectIndex::default());
    }
    let wanted: BTreeSet<String> =
        discovery.sources.iter().map(conversation_id_for_source).collect();
    let Ok(loaded) = load_summary_metadata(app_data_roots, &wanted, true, None) else {
        return None;
    };
    if !loaded.gaps.is_empty() {
        return None;
    }
    let projects = wanted
        .into_iter()
        .map(|conv_id| {
            let project = resolve_summary_project(&loaded.summaries, &conv_id).map(str::to_owned);
            (conv_id, project)
        })
        .collect();
    let parent_links = loaded
        .summaries
        .into_iter()
        .filter_map(|(conv_id, meta)| meta.parent_conversation_id.map(|parent| (conv_id, parent)))
        .collect();
    Some(SummaryProjectIndex { projects, parent_links })
}

/// Maximum rows scanned from one `conversation_summaries.db` table to guard against
/// pathological/untrusted databases.
const MAX_SUMMARY_DB_ROWS: usize = 1_000_000;
/// Maximum byte length accepted for a single metadata string from `conversation_summaries.db`.
const MAX_SUMMARY_FIELD_BYTES: usize = 64 * 1024;

#[derive(Default)]
struct LoadedSummaries {
    summaries: BTreeMap<String, SummaryMetadata>,
    diagnostics: Vec<Diagnostic>,
    gaps: Vec<CoverageGap>,
}

/// Maximum ancestor lookups per summary DB to bound work on untrusted/deeply branched DBs.
const MAX_ANCESTOR_LOOKUPS: usize = 10_000;

/// Returns `(canonical_root, db_path)` when `root/conversation_summaries.db` exists as a
/// regular file (or a symlink to a regular file) strictly contained within `canonical_root`.
pub(crate) fn discover_summary_db_for_root(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let canonical_root = fs::canonicalize(root).ok()?;
    let direct = root.join("conversation_summaries.db");
    let meta = fs::symlink_metadata(&direct).ok()?;
    let candidate = if meta.file_type().is_symlink() {
        let target = fs::canonicalize(&direct).ok()?;
        let target_meta = fs::symlink_metadata(&target).ok()?;
        if !target.starts_with(&canonical_root) || !target_meta.file_type().is_file() {
            return None;
        }
        target
    } else if meta.file_type().is_file() {
        fs::canonicalize(&direct).unwrap_or(direct)
    } else {
        return None;
    };
    Some((canonical_root, candidate))
}

/// Discovers and reads optional `conversation_summaries.db` files strictly contained inside
/// `app_data_roots` (never escaping `--source .../brain` to a parent directory, and
/// rejecting symlinks whose canonical target leaves their declared root).
fn load_summary_metadata(
    app_data_roots: &[PathBuf],
    wanted_conversations: &BTreeSet<String>,
    resolve_ancestors: bool,
    admission: Option<&MemoryAdmission>,
) -> Result<LoadedSummaries, AdapterError> {
    if wanted_conversations.is_empty() {
        return Ok(LoadedSummaries::default());
    }
    let db_paths: BTreeSet<PathBuf> = app_data_roots
        .iter()
        .filter_map(|root| discover_summary_db_for_root(root).map(|(_, db)| db))
        .collect();

    let mut summaries = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut gaps = Vec::new();
    let mut failed_dbs: Vec<PathBuf> = Vec::new();

    for db_path in db_paths {
        match read_summary_db(
            &db_path,
            wanted_conversations,
            resolve_ancestors,
            admission,
            &mut summaries,
        ) {
            Ok(()) => {}
            Err(SummaryDbError::Capacity(error)) => return Err(error.into()),
            Err(SummaryDbError::Sqlite) => {
                failed_dbs.push(db_path);
                gaps.push(CoverageGap::new(UnobservedReason::UnreadableSource, None, Vec::new()));
            }
        }
    }

    if !failed_dbs.is_empty() {
        let count = u64::try_from(failed_dbs.len()).unwrap_or(u64::MAX);
        let paths = super::format_offending_paths(failed_dbs.iter().map(PathBuf::as_path));
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::SourceIncomplete,
                None,
                Vec::new(),
                format!(
                    "{count} Antigravity conversation_summaries.db metadata store(s) could not be read; transcript usage was still counted: {paths}"
                ),
            )
            .with_occurrences(count),
        );
    }

    Ok(LoadedSummaries { summaries, diagnostics, gaps })
}

enum SummaryDbError {
    Sqlite,
    Capacity(crate::ledger::admission::CapacityError),
}

impl From<rusqlite::Error> for SummaryDbError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Sqlite
    }
}

fn read_summary_db(
    path: &Path,
    wanted_conversations: &BTreeSet<String>,
    resolve_ancestors: bool,
    admission: Option<&MemoryAdmission>,
    summaries: &mut BTreeMap<String, SummaryMetadata>,
) -> Result<(), SummaryDbError> {
    let conn = open_readonly_sqlite(path)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.execute_batch(
        "PRAGMA query_only = ON; PRAGMA trusted_schema = OFF; PRAGMA busy_timeout = 2000;",
    )?;
    // Verify `conversation_summaries` is a real base table (not a malicious VIEW or
    // VIRTUAL TABLE with recursive CTEs or extension hooks).
    let table_sql: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'conversation_summaries'",
        [],
        |row| row.get(0),
    )?;
    let normalized_sql = table_sql.trim_start().to_ascii_uppercase();
    if normalized_sql.starts_with("CREATE VIRTUAL TABLE") {
        return Err(SummaryDbError::Sqlite);
    }
    // Bound column text returned to Rust via `substr(..., 1, 65537)` so a hostile DB cannot
    // materialize huge column blobs into Rust strings before our MAX_SUMMARY_FIELD_BYTES check.
    let mut stmt = conn.prepare(
        "SELECT substr(conversation_id, 1, 65537), \
                substr(parent_conversation_id, 1, 65537), \
                substr(workspace_uris, 1, 65537), \
                substr(agent_name, 1, 65537) \
         FROM conversation_summaries",
    )?;
    let mut rows = stmt.query([])?;
    let mut scanned = 0_usize;
    while let Some(row) = rows.next()? {
        scanned = scanned.saturating_add(1);
        if scanned > MAX_SUMMARY_DB_ROWS {
            break;
        }
        let conv_id: String = row.get(0)?;
        if conv_id.len() > MAX_SUMMARY_FIELD_BYTES
            || !wanted_conversations.contains(&conv_id)
            || summaries.contains_key(&conv_id)
        {
            continue;
        }
        let parent: Option<String> = row.get(1)?;
        let workspaces: Option<String> = row.get(2)?;
        let agent_name: Option<String> = row.get(3)?;
        let (project, worktree_parent_id) = match workspaces
            .as_deref()
            .filter(|s| s.len() <= MAX_SUMMARY_FIELD_BYTES)
            .and_then(workspace_from_uris)
        {
            Some(WorkspaceProject::Project(name)) => (Some(name), None),
            Some(WorkspaceProject::SubagentWorktree { parent_conversation_id }) => {
                (None, Some(parent_conversation_id))
            }
            None => (None, None),
        };
        let meta = SummaryMetadata {
            parent_conversation_id: parent
                .filter(|s| !s.is_empty() && s.len() <= MAX_SUMMARY_FIELD_BYTES),
            worktree_parent_id,
            project,
            agent_name: agent_name.filter(|s| !s.is_empty() && s.len() <= MAX_SUMMARY_FIELD_BYTES),
        };
        if let Some(admission) = admission {
            let entry_bytes = summary_entry_heap(&conv_id, &meta);
            admission
                .try_charge(Component::Payloads, entry_bytes)
                .map_err(SummaryDbError::Capacity)?;
        }
        summaries.insert(conv_id, meta);
    }
    drop(rows);
    drop(stmt);

    // Resolve ancestor metadata for subagents whose own workspace is a worktree (or empty)
    // and whose parent conversation was not part of the discovered transcript set.
    if !resolve_ancestors {
        return Ok(());
    }
    let mut pending: BTreeSet<String> = BTreeSet::new();
    for meta in summaries.values().filter(|meta| meta.project.is_none()) {
        for candidate in
            [meta.parent_conversation_id.as_deref(), meta.worktree_parent_id.as_deref()]
                .into_iter()
                .flatten()
        {
            if !summaries.contains_key(candidate) {
                pending.insert(candidate.to_owned());
            }
        }
    }
    if !pending.is_empty() && conversation_id_is_indexed(&conn)? {
        let mut by_id = conn.prepare(
            "SELECT substr(parent_conversation_id, 1, 65537), \
                    substr(workspace_uris, 1, 65537) \
             FROM conversation_summaries \
             WHERE conversation_id = ?1 \
             LIMIT 1",
        )?;
        let mut queried: BTreeSet<String> = BTreeSet::new();
        let mut lookups = 0_usize;
        for _ in 0..super::MAX_PROJECT_INHERITANCE_DEPTH {
            if pending.is_empty() || lookups >= MAX_ANCESTOR_LOOKUPS {
                break;
            }
            let mut next_pending = BTreeSet::new();
            for ancestor_id in pending {
                if lookups >= MAX_ANCESTOR_LOOKUPS {
                    break;
                }
                if summaries.contains_key(&ancestor_id) || !queried.insert(ancestor_id.clone()) {
                    continue;
                }
                lookups = lookups.saturating_add(1);
                let mut ancestor_rows = by_id.query([ancestor_id.as_str()])?;
                let Some(row) = ancestor_rows.next()? else { continue };
                let parent: Option<String> = row.get(0)?;
                let workspaces: Option<String> = row.get(1)?;
                let (project, worktree_parent_id) = match workspaces
                    .as_deref()
                    .filter(|s| s.len() <= MAX_SUMMARY_FIELD_BYTES)
                    .and_then(workspace_from_uris)
                {
                    Some(WorkspaceProject::Project(name)) => (Some(name), None),
                    Some(WorkspaceProject::SubagentWorktree { parent_conversation_id }) => {
                        (None, Some(parent_conversation_id))
                    }
                    None => (None, None),
                };
                let meta = SummaryMetadata {
                    parent_conversation_id: parent
                        .filter(|s| !s.is_empty() && s.len() <= MAX_SUMMARY_FIELD_BYTES),
                    worktree_parent_id,
                    project,
                    agent_name: None,
                };
                if meta.project.is_none() {
                    for next_id in
                        [meta.parent_conversation_id.as_deref(), meta.worktree_parent_id.as_deref()]
                            .into_iter()
                            .flatten()
                    {
                        if next_id != ancestor_id
                            && !summaries.contains_key(next_id)
                            && !queried.contains(next_id)
                        {
                            next_pending.insert(next_id.to_owned());
                        }
                    }
                }
                if let Some(admission) = admission {
                    let entry_bytes = summary_entry_heap(&ancestor_id, &meta);
                    admission
                        .try_charge(Component::Payloads, entry_bytes)
                        .map_err(SummaryDbError::Capacity)?;
                }
                summaries.insert(ancestor_id, meta);
            }
            pending = next_pending;
        }
    }
    Ok(())
}

/// Verifies SQLite executes `WHERE conversation_id = ?1 LIMIT 1` via an index/PK `SEARCH`
/// rather than a full-table `SCAN`, preventing quadratic lookup costs on untrusted DBs.
fn conversation_id_is_indexed(conn: &Connection) -> Result<bool, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "EXPLAIN QUERY PLAN \
         SELECT 1 FROM conversation_summaries WHERE conversation_id = ?1 LIMIT 1",
    )?;
    let mut rows = stmt.query(["probe"])?;
    let mut saw_search = false;
    while let Some(row) = rows.next()? {
        let detail: String = row.get(3)?;
        let upper = detail.to_ascii_uppercase();
        if upper.contains("SCAN") {
            return Ok(false);
        }
        if upper.contains("SEARCH") {
            saw_search = true;
        }
    }
    Ok(saw_search)
}

pub(crate) fn open_readonly_sqlite(path: &Path) -> Result<Connection, rusqlite::Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if let Ok(conn) = Connection::open_with_flags(path, flags)
        && conn.query_row("SELECT 1", [], |_| Ok(())).is_ok()
    {
        return Ok(conn);
    }
    // Fallback for read-only directories where SQLite cannot create/open -shm alongside WAL.
    let uri = format!("file:{}?immutable=1", encode_sqlite_uri_path(&path.to_string_lossy()));
    Connection::open_with_flags(uri, flags | OpenFlags::SQLITE_OPEN_URI)
}

/// Percent-encodes a filesystem path for a SQLite `file:` URI, handling Windows verbatim
/// (`\\?\C:\...`, `\\?\UNC\server\share\...`), UNC (`\\server\share\...` / `//...`), and
/// drive paths cleanly without triggering SQLite's `invalid uri authority` check.
pub(crate) fn encode_sqlite_uri_path(raw: &str) -> String {
    let normalized = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        // Empty URI authority (`file://`) followed by `//server/share/...` -> `file:////...`.
        format!("////{}", unc.replace('\\', "/"))
    } else if let Some(verbatim) = raw.strip_prefix(r"\\?\") {
        let slashed = verbatim.replace('\\', "/");
        if slashed.starts_with('/') { slashed } else { format!("/{slashed}") }
    } else {
        let slashed = raw.replace('\\', "/");
        if let Some(rest) = slashed.strip_prefix("//") {
            // Preserve UNC / double-slash paths behind an empty URI authority (`file://`).
            format!("////{rest}")
        } else if slashed.as_bytes().get(1) == Some(&b':') {
            format!("/{slashed}")
        } else {
            slashed
        }
    };
    let mut encoded = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            '?' => encoded.push_str("%3f"),
            '#' => encoded.push_str("%23"),
            '%' => encoded.push_str("%25"),
            other => encoded.push(other),
        }
    }
    encoded
}

/// Extracts the reasoning effort encoded in an Antigravity served model suffix
/// (`-low`, `-medium`, `-high`, `-xhigh`), keeping the full served model name intact.
fn effort_from_model_name(model: &str) -> Option<&'static str> {
    for (suffix, effort) in
        [("-xhigh", "xhigh"), ("-high", "high"), ("-medium", "medium"), ("-low", "low")]
    {
        if model.strip_suffix(suffix).is_some_and(|base| !base.is_empty()) {
            return Some(effort);
        }
    }
    None
}

fn resolve_summary_project<'a>(
    summaries: &'a BTreeMap<String, SummaryMetadata>,
    conv_id: &str,
) -> Option<&'a str> {
    let mut stack = vec![(conv_id, 0_usize)];
    let mut visited = BTreeSet::new();
    while let Some((current, depth)) = stack.pop() {
        if depth > super::MAX_PROJECT_INHERITANCE_DEPTH || !visited.insert(current) {
            continue;
        }
        let Some(meta) = summaries.get(current) else {
            continue;
        };
        if let Some(project) = meta.project.as_deref() {
            return Some(project);
        }
        if depth == super::MAX_PROJECT_INHERITANCE_DEPTH {
            continue;
        }
        // Push worktree fallback first so `parent_conversation_id` is popped and tried first.
        if let Some(worktree_parent) = meta.worktree_parent_id.as_deref()
            && Some(worktree_parent) != meta.parent_conversation_id.as_deref()
        {
            stack.push((worktree_parent, depth + 1));
        }
        if let Some(parent) = meta.parent_conversation_id.as_deref() {
            stack.push((parent, depth + 1));
        }
    }
    None
}

#[derive(Debug, Eq, PartialEq)]
enum WorkspaceProject {
    Project(String),
    SubagentWorktree { parent_conversation_id: String },
}

/// Extracts a logical project name (or a subagent worktree parent reference) from
/// `workspace_uris` (a JSON array of `file://` URIs or a single URI string).
fn workspace_from_uris(raw: &str) -> Option<WorkspaceProject> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return None;
    }
    if let Ok(uris) = serde_json::from_str::<Vec<String>>(trimmed) {
        let mut worktree_fallback = None;
        for uri in uris {
            match workspace_from_uri(&uri) {
                Some(WorkspaceProject::Project(name)) => {
                    return Some(WorkspaceProject::Project(name));
                }
                Some(worktree @ WorkspaceProject::SubagentWorktree { .. })
                    if worktree_fallback.is_none() =>
                {
                    worktree_fallback = Some(worktree);
                }
                _ => {}
            }
        }
        return worktree_fallback;
    }
    workspace_from_uri(trimmed)
}

/// Decodes a `file://` (or `file://localhost/`) URI or plain path into a local path string,
/// stripping any `#fragment` and `?query`, percent-decoding UTF-8 sequences, and dropping the
/// leading `/` before a Windows drive letter (`/C:/...` -> `C:/...`).
pub(crate) fn decode_file_uri_path(uri: &str) -> String {
    let trimmed = uri.trim();
    let without_fragment = trimmed.split('#').next().unwrap_or(trimmed);
    let without_query = without_fragment.split('?').next().unwrap_or(without_fragment);
    let path_str = if let Some(rest) = without_query.strip_prefix("file://") {
        if rest.get(.."localhost".len()).is_some_and(|host| host.eq_ignore_ascii_case("localhost"))
            && rest.as_bytes().get("localhost".len()).is_none_or(|&byte| byte == b'/')
        {
            &rest["localhost".len()..]
        } else {
            rest
        }
    } else {
        without_query
    };
    let decoded = percent_decode(path_str);
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded[1..].to_owned()
    } else {
        decoded
    }
}

fn workspace_from_uri(uri: &str) -> Option<WorkspaceProject> {
    let decoded = decode_file_uri_path(uri);
    let segments = super::normalized_path_segments(&decoded);
    if let Some(worktree) = super::classify_antigravity_worktree_segments(&segments) {
        return Some(match worktree {
            super::AntigravityWorktree::Repo(repo) => WorkspaceProject::Project(repo.to_owned()),
            super::AntigravityWorktree::Subagent { parent_conversation_id } => {
                WorkspaceProject::SubagentWorktree {
                    parent_conversation_id: parent_conversation_id.to_owned(),
                }
            }
        });
    }
    super::project_name_from_cwd_segments(&segments)
        .map(|name| WorkspaceProject::Project(name.to_owned()))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[index + 1]), hex_val(bytes[index + 2]))
        {
            out.push((hi << 4) | lo);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::num::NonZeroUsize;

    use rusqlite::Connection;
    use tempfile::tempdir;

    use super::*;

    fn write_transcript(root: &Path, conv_id: &str, filename: &str, lines: &[&str]) {
        let dir = root.join("brain").join(conv_id).join(".system_generated").join("logs");
        fs::create_dir_all(&dir).expect("logs dir");
        fs::write(dir.join(filename), lines.join("\n") + "\n").expect("transcript written");
    }

    #[test]
    fn prefers_compact_transcript_ignores_chunks_and_counts_planner_and_checkpoint() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-111111111111";
        let lines = [
            r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-01T10:00:00Z","content":"hello"}"#,
            r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:05Z","model":"gemini-4-neon-high","input_tokens":1200,"cache_read_tokens":8000,"output_tokens":300,"thinking":"...","tool_calls":[{"name":"read_file","args":{}}]}"#,
            r#"{"step_index":2,"source":"SYSTEM","type":"CHECKPOINT","status":"DONE","created_at":"2026-12-01T10:01:00Z","input_tokens":500,"cache_read_tokens":9200,"output_tokens":450,"content":"summary"}"#,
            r#"{"step_index":3,"source":"MODEL","type":"GENERIC","status":"DONE","created_at":"2026-12-01T10:01:02Z","content":"tool output"}"#,
        ];
        write_transcript(dir.path(), conv, "transcript.jsonl", &lines);
        // Twin full transcript and chunked copies must not double count.
        write_transcript(dir.path(), conv, "transcript_full.jsonl", &lines);
        let chunk_dir = dir
            .path()
            .join("brain")
            .join(conv)
            .join(".system_generated")
            .join("logs")
            .join("chunks")
            .join("transcript");
        fs::create_dir_all(&chunk_dir).expect("chunk dir");
        fs::write(chunk_dir.join("00000000.jsonl"), lines.join("\n") + "\n")
            .expect("chunk written");

        let ingested = ingest_root(dir.path()).expect("ingests");
        assert_eq!(ingested.manifest.entries.len(), 1);
        assert_eq!(ingested.ledger.requests.len(), 2);
        let totals = ingested
            .ledger
            .requests
            .values()
            .filter_map(|r| r.usage.as_ref().map(|u| TokenMeasures::from(u.revision.usage)))
            .fold(TokenMeasures::default(), |acc, m| TokenMeasures {
                uncached_input: Some(
                    acc.uncached_input.unwrap_or(0) + m.uncached_input.unwrap_or(0),
                ),
                cache_read: Some(acc.cache_read.unwrap_or(0) + m.cache_read.unwrap_or(0)),
                output: Some(acc.output.unwrap_or(0) + m.output.unwrap_or(0)),
                ..TokenMeasures::default()
            });
        assert_eq!(totals.uncached_input, Some(1_700));
        assert_eq!(totals.cache_read, Some(17_200));
        assert_eq!(totals.output, Some(750));

        // PLANNER_RESPONSE carries Served model; CHECKPOINT carries no model.
        let models: Vec<_> = ingested
            .ledger
            .requests
            .values()
            .map(|r| r.model.as_ref().map(|m| (m.name.as_str(), m.basis)))
            .collect();
        assert!(models.contains(&Some(("gemini-4-neon-high", ModelBasis::Served))));
        assert!(models.contains(&None));
    }

    #[test]
    fn enriches_projects_and_subagent_hierarchy_from_conversation_summaries_db() {
        let dir = tempdir().expect("tempdir");
        let parent = "11111111-1111-4111-8111-000000000001";
        let child = "11111111-1111-4111-8111-000000000002";
        write_transcript(
            dir.path(),
            parent,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":100,"cache_read_tokens":0,"output_tokens":50}"#,
            ],
        );
        write_transcript(
            dir.path(),
            child,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:10Z","model":"gemini-4-hydrogen-high","input_tokens":200,"cache_read_tokens":500,"output_tokens":60}"#,
            ],
        );

        let conn =
            Connection::open(dir.path().join("conversation_summaries.db")).expect("sqlite create");
        conn.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT NOT NULL DEFAULT '',
                workspace_uris TEXT NOT NULL DEFAULT '',
                agent_name TEXT NOT NULL DEFAULT ''
            );",
        )
        .expect("schema");
        conn.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (parent, "", r#"["file:///Users/example/my%20repo"]"#, ""),
        )
        .expect("parent row");
        conn.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (child, parent, r#"["file:///Users/example/my%20repo"]"#, "Codebase Researcher"),
        )
        .expect("child row");
        drop(conn);

        let one = ingest_roots_with_options(
            &[dir.path().to_path_buf()],
            true,
            NonZeroUsize::new(1).expect("1"),
            &ObservationCapacity::from_rows(usize::MAX),
        )
        .expect("1 worker");
        let eight = ingest_roots_with_options(
            &[dir.path().to_path_buf()],
            true,
            NonZeroUsize::new(8).expect("8"),
            &ObservationCapacity::from_rows(usize::MAX),
        )
        .expect("8 workers");
        assert_eq!(one.ledger, eight.ledger);
        assert_eq!(one.relationships.len(), 1);
        assert_eq!(one.relationships[0].kind, RelationshipKind::Spawn);

        let parent_id = agent_thread_identity(Agent::Antigravity, parent).expect("id").id;
        let child_id = agent_thread_identity(Agent::Antigravity, child).expect("id").id;
        assert_eq!(one.relationships[0].from, parent_id);
        assert_eq!(one.relationships[0].to, child_id);
        assert_eq!(one.threads[&parent_id].project, Basis::Observed("my repo".to_owned()));
        assert_eq!(
            one.threads[&child_id].purpose,
            Basis::Observed("Codebase Researcher".to_owned())
        );
    }

    #[test]
    fn corrupt_summary_db_degrades_gracefully_without_losing_transcript_usage() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-000000000099";
        write_transcript(
            dir.path(),
            conv,
            "transcript_full.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":10,"output_tokens":20}"#,
            ],
        );
        fs::write(dir.path().join("conversation_summaries.db"), b"not a sqlite database")
            .expect("corrupt db");

        let ingested = ingest_root(dir.path()).expect("degrades cleanly");
        assert_eq!(ingested.ledger.requests.len(), 1);
        assert!(
            ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::SourceIncomplete)
        );
        assert!(!ingested.ledger.gaps.is_empty());
    }

    #[test]
    fn row_ceiling_refusal_reports_capacity_exceeded_not_read_error() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-000000000101";
        write_transcript(
            dir.path(),
            conv,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":10,"output_tokens":20}"#,
                r#"{"step_index":1,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:05Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":10,"output_tokens":20}"#,
            ],
        );
        let err = ingest_roots_with_options(
            &[dir.path().to_path_buf()],
            true,
            NonZeroUsize::new(1).expect("1"),
            &ObservationCapacity::from_rows(1),
        )
        .expect_err("row ceiling must refuse");
        assert!(
            matches!(
                err,
                AdapterError::Reconcile(
                    crate::ledger::reconcile::ReconcileError::CapacityExceeded { .. }
                )
            ),
            "expected CapacityExceeded, got {err:?}"
        );
    }

    #[test]
    fn empty_discovery_skips_corrupt_summary_db() {
        let dir = tempdir().expect("tempdir");
        fs::create_dir_all(dir.path().join("brain")).expect("brain");
        fs::write(dir.path().join("conversation_summaries.db"), b"not sqlite").expect("corrupt db");
        let ingested = ingest_root(dir.path()).expect("empty ingests cleanly");
        assert!(ingested.ledger.diagnostics.is_empty());
        assert!(ingested.ledger.gaps.is_empty());
    }

    #[test]
    fn malicious_view_in_summary_db_is_rejected_and_degrades_gracefully() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-000000000102";
        write_transcript(
            dir.path(),
            conv,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":10,"output_tokens":20}"#,
            ],
        );
        let db = Connection::open(dir.path().join("conversation_summaries.db")).expect("db");
        db.execute_batch(
            "CREATE VIEW conversation_summaries AS \
             SELECT 'x' AS conversation_id, '' AS parent_conversation_id, '' AS workspace_uris, '' AS agent_name;",
        )
        .expect("view created");
        drop(db);

        let ingested = ingest_root(dir.path()).expect("degrades cleanly");
        assert_eq!(ingested.ledger.requests.len(), 1);
        assert!(
            ingested.ledger.diagnostics.iter().any(|d| d.code == DiagnosticCode::SourceIncomplete)
        );
    }

    #[test]
    fn usage_free_transcript_retains_thread_evidence_for_path_selection() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-000000000103";
        write_transcript(
            dir.path(),
            conv,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"USER_INPUT","status":"DONE","created_at":"2026-12-01T10:00:00Z","content":"hi"}"#,
            ],
        );
        let ingested = ingest_root(dir.path()).expect("ingests");
        assert_eq!(ingested.threads.len(), 1);
        let thread = ingested.threads.values().next().expect("thread");
        assert!(!thread.evidence.is_empty(), "usage-free thread must keep source evidence");
        let mut index = crate::selection::SessionIndex::default();
        index.add(Agent::Antigravity, &ingested).expect("index adds");
        let indexed = index.get(&thread.identity.id).expect("indexed");
        assert!(!indexed.source_paths.is_empty(), "path selection needs source_paths");
    }

    #[test]
    fn uri_encoding_and_project_uri_handle_windows_queries_and_relative_paths() {
        assert_eq!(
            encode_sqlite_uri_path(r"\\?\C:\Users\example\my?db#1%20.sqlite"),
            "/C:/Users/example/my%3fdb%231%2520.sqlite"
        );
        assert_eq!(
            encode_sqlite_uri_path(r"\\?\UNC\server\share\db.sqlite"),
            "////server/share/db.sqlite"
        );
        assert_eq!(
            encode_sqlite_uri_path(r"\\server\share\db.sqlite"),
            "////server/share/db.sqlite"
        );
        assert_eq!(
            encode_sqlite_uri_path("//server/share/db.sqlite"),
            "////server/share/db.sqlite"
        );
        assert_eq!(
            workspace_from_uri("file:///C:/Users/example/my%20repo?foo=1#bar"),
            Some(WorkspaceProject::Project("my repo".to_owned()))
        );
        assert_eq!(
            workspace_from_uri("file:///Users/example/repo/."),
            Some(WorkspaceProject::Project("repo".to_owned()))
        );
        assert_eq!(
            workspace_from_uri(r"C:\Users\example\win-repo\"),
            Some(WorkspaceProject::Project("win-repo".to_owned()))
        );
        let normalized = classify_transcript_path(Path::new(
            "/tmp/brain/conv-a/../conv-b/.system_generated/logs/transcript.jsonl",
        ));
        assert_eq!(normalized, Some(("conv-b".to_owned(), true)));
    }

    #[test]
    fn tight_memory_budget_on_summary_metadata_returns_capacity_error() {
        let dir = tempdir().expect("tempdir");
        let conv = "11111111-1111-4111-8111-000000000104";
        write_transcript(
            dir.path(),
            conv,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-2.5-pro","input_tokens":10,"output_tokens":5}"#,
            ],
        );
        let db = Connection::open(dir.path().join("conversation_summaries.db")).expect("db");
        db.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT
            );",
        )
        .expect("schema");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (conv, "", r#"["file:///Users/example/big-project"]"#, &"a".repeat(32 * 1024)),
        )
        .expect("insert");
        drop(db);

        let discovery = discover_roots(&[dir.path().to_path_buf()]);
        // Budget covers `begin` (baseline + 1 worker slot under 1.5x headroom) plus ~680 B,
        // which fits `begin` cleanly but refuses the 32 KiB summary metadata entry.
        let slot = model::worker_slot(false, false);
        let budget =
            model::BASELINE_BYTES.saturating_add(slot.saturating_mul(3) / 2).saturating_add(1024);
        let admission = MemoryAdmission::new(
            crate::ledger::capacity::MemoryBudget::exact(budget, "tight"),
            crate::ledger::admission::ProcessModel::DEFAULT,
        );
        let decoding = Decoding::new(&admission, NonZeroUsize::new(1).expect("non-zero"), slot);
        let err = ingest_discovery_with_admission(
            discovery,
            &[dir.path().to_path_buf()],
            true,
            &decoding,
        )
        .expect_err("tight budget must refuse summary metadata");
        assert!(
            matches!(err, AdapterError::Capacity(_)),
            "expected AdapterError::Capacity, got {err:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_summary_db_escaping_declared_root_is_ignored() {
        let outside = tempdir().expect("outside tempdir");
        let root = tempdir().expect("root tempdir");
        let conv = "11111111-1111-4111-8111-000000000105";
        write_transcript(
            root.path(),
            conv,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-2.5-pro","input_tokens":10,"output_tokens":5}"#,
            ],
        );
        let outside_db = outside.path().join("conversation_summaries.db");
        let db = Connection::open(&outside_db).expect("outside db");
        db.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT
            );",
        )
        .expect("schema");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (conv, "", r#"["file:///Users/example/escaped-project"]"#, "escaped-agent"),
        )
        .expect("insert");
        drop(db);
        std::os::unix::fs::symlink(&outside_db, root.path().join("conversation_summaries.db"))
            .expect("symlink");

        let ingested = ingest_root(root.path()).expect("ingests");
        let thread = ingested.threads.values().next().expect("thread");
        assert_eq!(thread.project, Basis::Unknown, "escaping symlink DB must not enrich thread");
        assert_eq!(thread.purpose, Basis::Unknown, "escaping symlink DB must not enrich thread");
    }

    #[test]
    fn extracts_effort_from_model_suffix_and_inherits_parent_project_for_subagent_worktrees() {
        let root = tempdir().expect("tempdir");
        let parent = "11111111-1111-4111-8111-000000000201";
        let child = "11111111-1111-4111-8111-000000000202";
        let grandchild = "11111111-1111-4111-8111-000000000203";

        write_transcript(
            root.path(),
            parent,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-xhigh","input_tokens":100,"cache_read_tokens":500,"output_tokens":50}"#,
            ],
        );
        write_transcript(
            root.path(),
            child,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:01:00Z","model":"gemini-4-hydrogen-medium","input_tokens":40,"cache_read_tokens":200,"output_tokens":20}"#,
                r#"{"step_index":1,"type":"CHECKPOINT","status":"DONE","created_at":"2026-12-01T10:01:30Z","input_tokens":10,"cache_read_tokens":50,"output_tokens":5}"#,
            ],
        );
        write_transcript(
            root.path(),
            grandchild,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:02:00Z","model":"gemini-4-neon-low","input_tokens":20,"cache_read_tokens":100,"output_tokens":10}"#,
            ],
        );

        let db = Connection::open(root.path().join("conversation_summaries.db")).expect("db");
        db.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT
            );",
        )
        .expect("schema");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (parent, "", r#"["file:///Users/example/work/urollup"]"#, "main"),
        )
        .expect("insert parent");
        // Child uses an Antigravity subagent worktree URI with parent_conversation_id set.
        let child_uri = format!(
            r#"["file:///Users/example/.gemini/antigravity/worktrees/{parent}/subagent-reviewer-abc123"]"#
        );
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (child, parent, child_uri, "reviewer"),
        )
        .expect("insert child");
        // Grandchild has empty parent_conversation_id but worktree URI naming child -> inherits parent's project across two hops.
        let grandchild_uri = format!(
            r#"["file:///Users/example/.gemini/antigravity/worktrees/{child}/subagent-helper-def456"]"#
        );
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (grandchild, "", grandchild_uri, "helper"),
        )
        .expect("insert grandchild");
        drop(db);

        let ingested = ingest_root(root.path()).expect("ingests");
        for thread in ingested.threads.values() {
            assert_eq!(
                thread.project,
                Basis::Observed("urollup".to_owned()),
                "all threads including worktree subagents must inherit parent project"
            );
        }

        let efforts: BTreeSet<Option<&str>> =
            ingested.ledger.requests.values().map(|r| r.effort.map(Name::as_str)).collect();
        assert_eq!(efforts, BTreeSet::from([None, Some("low"), Some("medium"), Some("xhigh")]));
    }

    #[test]
    fn inherits_project_from_undiscovered_ancestors_in_summary_db_and_falls_back_to_worktree() {
        let root = tempdir().expect("tempdir");
        let ancestor = "11111111-1111-4111-8111-000000000301";
        let mid = "11111111-1111-4111-8111-000000000302";
        let leaf = "11111111-1111-4111-8111-000000000303";
        let missing_parent = "11111111-1111-4111-8111-000000000399";

        // Only `leaf` has a transcript on disk; `mid` and `ancestor` exist only in SQLite.
        write_transcript(
            root.path(),
            leaf,
            "transcript.jsonl",
            &[
                r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-01T10:00:00Z","model":"gemini-4-neon-high","input_tokens":50,"cache_read_tokens":200,"output_tokens":25}"#,
            ],
        );

        let db = Connection::open(root.path().join("conversation_summaries.db")).expect("db");
        db.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT
            );",
        )
        .expect("schema");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (ancestor, "", r#"["file:///Users/example/work/inherited-repo"]"#, "root"),
        )
        .expect("insert ancestor");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (mid, ancestor, "[]", "mid"),
        )
        .expect("insert mid");
        // `leaf` points `parent_conversation_id` at a missing row, and its worktree URI points
        // at `mid`, proving both SQLite ancestor lookup and fallback to `worktree_parent_id`.
        let leaf_uri = format!(
            r#"["file:///Users/example/.gemini/antigravity/worktrees/{mid}/subagent-worker-xyz"]"#
        );
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (leaf, missing_parent, leaf_uri, "worker"),
        )
        .expect("insert leaf");
        drop(db);

        let ingested = ingest_root(root.path()).expect("ingests");
        assert_eq!(ingested.threads.len(), 1);
        let thread = ingested.threads.values().next().expect("leaf thread");
        assert_eq!(thread.project, Basis::Observed("inherited-repo".to_owned()));
    }

    #[test]
    fn attributes_repo_branch_worktrees_and_their_subagents_without_leaking_orphan_uuids() {
        let root = tempdir().expect("tempdir");
        let parent = "11111111-1111-4111-8111-000000000401";
        let child = "11111111-1111-4111-8111-000000000402";
        let orphan = "11111111-1111-4111-8111-000000000403";
        let truncated_orphan = "11111111-1111-4111-8111-000000000404";
        let subagent_branch = "11111111-1111-4111-8111-000000000405";
        let missing_parent = "11111111-1111-4111-8111-000000000499";

        for conv in [parent, child, orphan, truncated_orphan, subagent_branch] {
            write_transcript(
                root.path(),
                conv,
                "transcript.jsonl",
                &[
                    r#"{"step_index":0,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-09T10:00:00Z","model":"gemini-4-neon-xhigh","input_tokens":50,"cache_read_tokens":200,"output_tokens":25}"#,
                ],
            );
        }

        let db = Connection::open(root.path().join("conversation_summaries.db")).expect("db");
        db.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT,
                workspace_uris TEXT,
                agent_name TEXT
            );",
        )
        .expect("schema");
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (
                parent,
                "",
                r#"["file:///Users/example/.gemini/antigravity/worktrees/squares/squares_coverage_n1024"]"#,
                "",
            ),
        )
        .expect("insert parent");
        let child_uri = format!(
            r#"["file:///Users/example/.gemini/antigravity/worktrees/{parent}/subagent-lane-19"]"#
        );
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (child, parent, child_uri, "self"),
        )
        .expect("insert child");
        let orphan_uri = format!(
            r#"["file:///Users/example/.gemini/antigravity/worktrees/{missing_parent}/custom-branch-dir"]"#
        );
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (orphan, "", orphan_uri, "self"),
        )
        .expect("insert orphan");
        // Truncated UUID worktree (no leaf segment) must also stay Unknown rather than leaking UUID.
        let truncated_uri =
            format!(r#"["file:///Users/example/.gemini/antigravity/worktrees/{missing_parent}"]"#);
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (truncated_orphan, "", truncated_uri, "self"),
        )
        .expect("insert truncated orphan");
        // Repo branch whose name happens to start with `subagent-` still attributes to `<repo>`.
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (
                subagent_branch,
                "",
                r#"["file:///Users/example/.gemini/antigravity/worktrees/urollup/subagent-fix"]"#,
                "",
            ),
        )
        .expect("insert subagent branch");
        drop(db);

        let ingested = ingest_root(root.path()).expect("ingests");
        let by_conv: BTreeMap<&str, &Basis<String>> = ingested
            .threads
            .values()
            .filter_map(|thread| {
                thread.native_key.get("conversation_id").map(|id| (id.as_str(), &thread.project))
            })
            .collect();
        assert_eq!(by_conv.get(parent), Some(&&Basis::Observed("squares".to_owned())));
        assert_eq!(by_conv.get(child), Some(&&Basis::Observed("squares".to_owned())));
        assert_eq!(
            by_conv.get(orphan),
            Some(&&Basis::Unknown),
            "UUID worktree owner without a known ancestor must never become a project name"
        );
        assert_eq!(
            by_conv.get(truncated_orphan),
            Some(&&Basis::Unknown),
            "truncated UUID worktree without a leaf segment must never leak the raw UUID"
        );
        assert_eq!(
            by_conv.get(subagent_branch),
            Some(&&Basis::Observed("urollup".to_owned())),
            "repo branch named subagent-* must still attribute to the repository"
        );

        let discovery = discover_roots(&[root.path().to_path_buf()]);
        let summary_index = super::summary_project_index(&[root.path().to_path_buf()], &discovery)
            .expect("db readable");
        assert_eq!(summary_index.projects.get(parent).and_then(Option::as_deref), Some("squares"));
        assert_eq!(summary_index.projects.get(child).and_then(Option::as_deref), Some("squares"));
        assert_eq!(summary_index.projects.get(orphan).and_then(Option::as_deref), None);
        assert_eq!(summary_index.projects.get(truncated_orphan).and_then(Option::as_deref), None);
        assert_eq!(
            summary_index.projects.get(subagent_branch).and_then(Option::as_deref),
            Some("urollup")
        );
        assert_eq!(summary_index.parent_links.get(child).map(String::as_str), Some(parent));
    }
}
