//! Persistent agent-log dialect adapters.
//!
//! Adapters turn source snapshots into the normalized entities and reconciled request
//! ledger shared by every report. They preserve source evidence and keep discovery and
//! decoding separate from selection and accounting.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::ledger::admission::{CapacityError, Component, Hold, MemoryAdmission, Phase, model};
use crate::ledger::coverage::{CoverageGap, UnobservedReason};
use crate::ledger::diagnostics::{Diagnostic, DiagnosticCode};
use crate::ledger::entities::{ProviderLimitObservation, Relationship, SourceArtifact, Thread};
use crate::ledger::identity::AnalyticalId;
use crate::ledger::reconcile::{
    Ledger, ReconcileError, ReconcileInput, ReconcileStage, RevisionSelector, reconcile_with_stages,
};
use crate::progress::{Progress, ProgressPhase};
use crate::selection::Agent;
use crate::sources::evidence::EvidenceRef;
use crate::sources::manifest::{
    CoverageFailure, ManifestEntry, Representation, SkippedLink, SkippedLinkReason,
    SnapshotManifest,
};
use crate::sources::reader::SourceReadError;
use crate::sources::roots::{Discovery, UnreadableEntry};

pub mod antigravity;
pub mod claude_project;
pub mod codex_rollout;
pub mod discovery;

/// Maximum ancestor hops when inheriting a child thread's project from its parent.
pub(crate) const MAX_PROJECT_INHERITANCE_DEPTH: usize = 16;

pub(crate) fn is_windows_drive(segment: &str) -> bool {
    matches!(segment.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':'])
}

fn is_home_prefix(prefix: &[&str]) -> bool {
    match prefix {
        ["Users" | "home", _] | ["root"] => true,
        [drive, users, _] if is_windows_drive(drive) && users.eq_ignore_ascii_case("Users") => true,
        _ => false,
    }
}

/// Splits `path` on `/` and `\` and lexically normalizes `.` and `..` segments without
/// touching the filesystem.
pub(crate) fn normalized_path_segments(path: &str) -> Vec<&str> {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.last().is_some_and(|last| !is_windows_drive(last)) {
                    segments.pop();
                }
            }
            other => segments.push(other),
        }
    }
    segments
}

/// Returns true when `segment` has the canonical 36-byte hyphenated UUID layout
/// (`8-4-4-4-12` ASCII hex digits).
pub(crate) fn looks_like_uuid(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| match index {
        8 | 13 | 18 | 23 => *byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    })
}

/// Classification of an Antigravity `.../antigravity/worktrees/<owner>[/<leaf>...]` path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AntigravityWorktree<'a> {
    /// Repository branch worktree (`.../antigravity/worktrees/<repo>/<branch>[/...]`).
    Repo(&'a str),
    /// Isolated subagent worktree keyed by a parent conversation UUID
    /// (`.../antigravity/worktrees/<uuid>[/<leaf>...]`).
    Subagent { parent_conversation_id: &'a str },
}

/// Classifies an Antigravity worktree from lexically normalized path segments.
///
/// - `.../antigravity/worktrees/<uuid>[/...]` (where `<owner>` is a canonical UUID) is
///   classified as [`AntigravityWorktree::Subagent`] whether or not a leaf segment is
///   present, so neither a raw UUID nor an ephemeral subagent directory name becomes a
///   project name.
/// - `.../antigravity/worktrees/<repo>/<branch>[/...]` (where `<owner>` is not a UUID or
///   Windows drive) is classified as [`AntigravityWorktree::Repo`].
pub(crate) fn classify_antigravity_worktree_segments<'a>(
    segments: &[&'a str],
) -> Option<AntigravityWorktree<'a>> {
    for index in 0..segments.len() {
        if segments[index].eq_ignore_ascii_case("antigravity")
            && segments.get(index + 1).is_some_and(|next| next.eq_ignore_ascii_case("worktrees"))
            && let Some(&owner) = segments.get(index + 2)
        {
            if looks_like_uuid(owner) {
                return Some(AntigravityWorktree::Subagent { parent_conversation_id: owner });
            }
            if segments.get(index + 3).is_some() && !is_windows_drive(owner) {
                return Some(AntigravityWorktree::Repo(owner));
            }
        }
    }
    None
}

/// Returns true when `child` is strictly nested inside `ancestor` after lexical path
/// normalization, excluding filesystem roots (including Windows drive roots) and user
/// home directories so a session started in `/`, `C:\`, or `~` never claims unrelated
/// repositories beneath it.
pub(crate) fn path_is_descendant(child: &str, ancestor: &str) -> bool {
    let ancestor_segs = normalized_path_segments(ancestor);
    let child_segs = normalized_path_segments(child);
    if ancestor_segs.is_empty()
        || (ancestor_segs.len() == 1 && is_windows_drive(ancestor_segs[0]))
        || is_home_prefix(&ancestor_segs)
        || child_segs.len() <= ancestor_segs.len()
    {
        return false;
    }
    ancestor_segs.iter().zip(&child_segs).enumerate().all(|(index, (left, right))| {
        if index == 0 && is_windows_drive(left) && is_windows_drive(right) {
            left.eq_ignore_ascii_case(right)
        } else {
            left == right
        }
    })
}

/// Derives a logical project name from lexically normalized path segments without
/// touching the local filesystem (`uro-f5ss`).
///
/// Recognizes Antigravity repository and subagent worktrees
/// ([`classify_antigravity_worktree_segments`]), nested git worktree directories
/// (`<repo>/.claude/worktrees/<name>`, `<repo>/.codex/worktrees/<name>`,
/// `<repo>/.git/worktrees/<name>`, and `<repo>/.worktrees/<name>`), and Codex's
/// `$CODEX_HOME/worktrees/<id>/<repo>` layout under a user home directory, returning
/// `<repo>` (or `None` for an Antigravity UUID subagent worktree) while keeping the
/// thread's recorded `cwd` untouched.
pub(crate) fn project_name_from_cwd_segments<'a>(segments: &[&'a str]) -> Option<&'a str> {
    if let Some(worktree) = classify_antigravity_worktree_segments(segments) {
        return match worktree {
            AntigravityWorktree::Repo(repo) => Some(repo),
            AntigravityWorktree::Subagent { .. } => None,
        };
    }
    for index in 1..segments.len() {
        let seg = segments[index];
        if seg == ".codex"
            && segments.get(index + 1) == Some(&"worktrees")
            && is_home_prefix(&segments[..index])
        {
            if let Some(&repo) = segments.get(index + 3)
                && !is_windows_drive(repo)
            {
                return Some(repo);
            }
            // Do not fall through to the `<repo>/.codex/worktrees/<name>` rule when the
            // prefix is a user home directory, or a truncated path would return the OS
            // username.
            continue;
        }
        let is_two_part_worktree = matches!(seg, ".claude" | ".codex" | ".git")
            && segments.get(index + 1) == Some(&"worktrees")
            && index + 2 < segments.len();
        let is_one_part_worktree = seg == ".worktrees" && index + 1 < segments.len();
        if is_two_part_worktree || is_one_part_worktree {
            let repo = segments[index - 1];
            if !is_windows_drive(repo) {
                return Some(repo);
            }
        }
    }
    let last = *segments.last()?;
    (!is_windows_drive(last)).then_some(last)
}

/// Derives a logical project name from a recorded working directory path without touching
/// the local filesystem (`uro-f5ss`).
pub fn project_name_from_cwd(cwd: &str) -> Option<&str> {
    let segments = normalized_path_segments(cwd);
    project_name_from_cwd_segments(&segments)
}

/// The normalized result of ingesting one or more roots of one dialect.
///
/// Threads, relationships and limit observations are moved out of the reconciled ledger
/// into their own fields rather than copied, so the ledger's copies of them are empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ingested {
    /// Every source snapshot read.
    pub manifest: SnapshotManifest,
    /// Source entities, in manifest order.
    pub sources: Vec<SourceArtifact>,
    /// Threads by analytical ID.
    pub threads: BTreeMap<AnalyticalId, Thread>,
    /// Native relationships between threads.
    pub relationships: Vec<Relationship>,
    /// Reconciled logical requests.
    pub ledger: Ledger,
    /// Provider usage-limit observations.
    pub limit_observations: Vec<ProviderLimitObservation>,
}

impl Ingested {
    /// Drops source, thread and relationship tables after
    /// [`crate::selection::SessionIndex`] has copied what selection needs.
    ///
    /// Query reads the ledger and limit observations. Discovery tables would otherwise
    /// stay resident while the next dialect ingests, which is the whole-history peak.
    pub fn release_discovery(&mut self) {
        self.manifest.entries.clear();
        self.manifest.entries.shrink_to_fit();
        self.manifest.skipped_links.clear();
        self.manifest.skipped_links.shrink_to_fit();
        self.sources.clear();
        self.sources.shrink_to_fit();
        self.threads = BTreeMap::new();
        self.relationships.clear();
        self.relationships.shrink_to_fit();
    }
}

/// Maximum number of offending paths named inline in one diagnostic detail before
/// summarizing the remainder as `", and N more"`.
const MAX_DIAGNOSTIC_PATHS: usize = 3;

/// Formats up to [`MAX_DIAGNOSTIC_PATHS`] sorted, deduplicated offending paths for
/// inclusion in a diagnostic detail string, keeping output deterministic and bounded
/// (`uro-svyd`).
pub(crate) fn format_offending_paths<'a>(paths: impl IntoIterator<Item = &'a Path>) -> String {
    let mut unique: Vec<String> = paths
        .into_iter()
        .map(|path| path.display().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique.is_empty() {
        return String::new();
    }
    let total = unique.len();
    if total > MAX_DIAGNOSTIC_PATHS {
        unique.truncate(MAX_DIAGNOSTIC_PATHS);
        let more = total.saturating_sub(MAX_DIAGNOSTIC_PATHS);
        format!("{}, and {more} more", unique.join(", "))
    } else {
        unique.join(", ")
    }
}

/// Combines multiple subject-less [`DiagnosticCode::SourceIncomplete`] diagnostics emitted
/// by one adapter (for example, a dangling root alongside a damaged source file) into a
/// single diagnostic whose `occurrences` sums all causes and whose `detail` joins all
/// distinct details in deterministic sorted order with `"; "`, so ledger compaction never
/// drops a cause (`uro-h6m9`, `uro-svyd`).
pub(crate) fn merge_source_incomplete(diagnostics: &mut Vec<Diagnostic>) {
    let incomplete_count = diagnostics
        .iter()
        .filter(|diag| diag.code == DiagnosticCode::SourceIncomplete && diag.subject.is_none())
        .count();
    if incomplete_count <= 1 {
        return;
    }
    let mut occurrences = 0_u64;
    let mut evidence = Vec::new();
    let mut details = BTreeSet::new();
    diagnostics.retain(|diag| {
        if diag.code == DiagnosticCode::SourceIncomplete && diag.subject.is_none() {
            occurrences = occurrences.saturating_add(diag.occurrences);
            evidence.extend(diag.evidence.iter().copied());
            details.insert(diag.detail.clone());
            false
        } else {
            true
        }
    });
    let detail = details.into_iter().collect::<Vec<_>>().join("; ");
    diagnostics.push(
        Diagnostic::new(DiagnosticCode::SourceIncomplete, None, evidence, detail)
            .with_occurrences(occurrences),
    );
}

/// Extra detail bytes needed to name the offending paths of `entry` in [`snapshot_losses`],
/// used by adapter admission models when `entry` has losses.
pub(crate) fn snapshot_loss_path_bytes(entry: &ManifestEntry) -> u64 {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let mut bytes = count(entry.file.path.as_os_str().len()).saturating_add(32);
    for failure in &entry.failures {
        match failure {
            CoverageFailure::TwinFingerprintMismatch { path, .. }
            | CoverageFailure::UnreadableTwin { path, .. }
            | CoverageFailure::TwinExtentMismatch { path, .. } => {
                bytes = bytes.saturating_add(count(path.as_os_str().len()).saturating_add(4));
            }
            CoverageFailure::Oversized { .. }
            | CoverageFailure::CorruptCompressedData { .. }
            | CoverageFailure::IncompleteCompressedFrame { .. }
            | CoverageFailure::ReadError { .. } => {}
        }
    }
    bytes
}

/// A single `source-incomplete` diagnostic covering every snapshot that lost data, and an
/// unreadable-source coverage gap for each, so a damaged, truncated, replaced or vanished
/// source makes totals partial instead of silently smaller.
///
/// The diagnostic's occurrences count the losing sources, and its detail names each kind
/// of loss with the number of sources that had it alongside up to [`MAX_DIAGNOSTIC_PATHS`]
/// sorted offending paths (`uro-svyd`). `evidence` cites a source by its `src-` ID; a
/// source with no complete record has none.
pub(crate) fn snapshot_losses(
    manifest: &SnapshotManifest,
    kind: &str,
    evidence: impl Fn(&ManifestEntry) -> Option<EvidenceRef>,
) -> (Option<Diagnostic>, Vec<CoverageGap>) {
    let mut sources: u64 = 0;
    let mut by_loss: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut offending_paths: Vec<&Path> = Vec::new();
    let mut cited = Vec::new();
    let mut gaps = Vec::new();
    for entry in &manifest.entries {
        let losses = entry.losses();
        if losses.is_empty() {
            continue;
        }
        sources = sources.saturating_add(1);
        for loss in losses {
            let count = by_loss.entry(loss).or_default();
            *count = count.saturating_add(1);
        }
        let mut twin_paths = Vec::new();
        let mut has_primary_loss =
            entry.changes.iter().any(crate::sources::manifest::SourceChange::affects_snapshot);
        for failure in &entry.failures {
            match failure {
                CoverageFailure::TwinFingerprintMismatch { path, .. }
                | CoverageFailure::UnreadableTwin { path, .. }
                | CoverageFailure::TwinExtentMismatch { path, .. } => {
                    twin_paths.push(path.as_path());
                }
                CoverageFailure::Oversized { .. }
                | CoverageFailure::CorruptCompressedData { .. }
                | CoverageFailure::IncompleteCompressedFrame { .. }
                | CoverageFailure::ReadError { .. } => {
                    has_primary_loss = true;
                }
            }
        }
        if has_primary_loss || twin_paths.is_empty() {
            offending_paths.push(entry.file.path.as_path());
        }
        offending_paths.extend(twin_paths);
        let evidence: Vec<EvidenceRef> = evidence(entry).into_iter().collect();
        cited.extend(evidence.iter().copied());
        gaps.push(CoverageGap::new(UnobservedReason::UnreadableSource, None, evidence));
    }
    let paths = format_offending_paths(offending_paths);
    let detail = match sources {
        0 => return (None, gaps),
        1 => format!(
            "a {kind} could not be read completely: {} ({paths})",
            by_loss.into_keys().collect::<Vec<_>>().join(", ")
        ),
        _ => format!(
            "{sources} {kind}s could not be read completely: {} ({paths})",
            by_loss
                .iter()
                .map(|(loss, count)| format!("{loss} ({count})"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let diagnostic = Diagnostic::new(DiagnosticCode::SourceIncomplete, None, cited, detail)
        .with_occurrences(sources);
    (Some(diagnostic), gaps)
}

/// Reports broken or outside-root symlinks skipped during discovery as a `skipped-link`
/// diagnostic and `SkippedLink` coverage gap (`uro-0aoi`, `uro-svyd`).
///
/// `AlreadyVisited` links point to directories already walked and do not lose coverage.
pub(crate) fn skipped_link_losses(
    skipped_links: &[SkippedLink],
    kind: &str,
) -> (Option<Diagnostic>, Vec<CoverageGap>) {
    let mut total: u64 = 0;
    let mut by_reason: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut offending_paths: Vec<&Path> = Vec::new();
    let mut gaps = Vec::new();
    for link in skipped_links {
        let token = match link.reason {
            SkippedLinkReason::Broken => "broken",
            SkippedLinkReason::OutsideRoots => "outside-roots",
            SkippedLinkReason::AlreadyVisited => continue,
        };
        total = total.saturating_add(1);
        *by_reason.entry(token).or_default() += 1;
        offending_paths.push(link.path.as_path());
        gaps.push(CoverageGap::new(UnobservedReason::SkippedLink, None, Vec::new()));
    }
    if total == 0 {
        return (None, gaps);
    }
    let summary = by_reason
        .into_iter()
        .map(|(reason, count)| format!("{reason} ({count})"))
        .collect::<Vec<_>>()
        .join(", ");
    let paths = format_offending_paths(offending_paths);
    let detail = format!(
        "{total} symlink(s) skipped during {kind} discovery without following: {summary} ({paths})"
    );
    let diagnostic = Diagnostic::new(DiagnosticCode::SkippedLink, None, Vec::new(), detail)
        .with_occurrences(total);
    (Some(diagnostic), gaps)
}

/// Degrades discovery-walk unreadable paths to a `source-incomplete` diagnostic and
/// `UnreadableSource` coverage gaps (`uro-57db`, `uro-svyd`).
pub(crate) fn unreadable_path_losses(
    unreadable: &[UnreadableEntry],
    kind: &str,
) -> (Option<Diagnostic>, Vec<CoverageGap>) {
    if unreadable.is_empty() {
        return (None, Vec::new());
    }
    let count = u64::try_from(unreadable.len()).unwrap_or(u64::MAX);
    let gaps: Vec<CoverageGap> = unreadable
        .iter()
        .map(|_| CoverageGap::new(UnobservedReason::UnreadableSource, None, Vec::new()))
        .collect();
    let paths = format_offending_paths(unreadable.iter().map(|entry| entry.path.as_path()));
    let detail = format!(
        "{count} {kind} path(s) could not be inspected during discovery and were skipped: {paths}"
    );
    let diagnostic = Diagnostic::new(DiagnosticCode::SourceIncomplete, None, Vec::new(), detail)
        .with_occurrences(count);
    (Some(diagnostic), gaps)
}

/// Parses a dot-separated numeric semver prefix (`major.minor.patch`) for format-drift
/// checks (`uro-4z5o`).
pub(crate) fn parse_semver_prefix(observed: &str) -> Option<(u64, u64, u64)> {
    let trimmed = observed.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next().and_then(|p| p.parse::<u64>().ok())?;
    let minor = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

/// Builds a `format-drift` diagnostic when one or more sources report an agent version
/// newer than the newest tested contract (`uro-4z5o`).
pub(crate) fn format_drift_diagnostic(
    agent_name: &str,
    newest_tested: &str,
    newer_sources: u64,
    highest_observed: &str,
) -> Option<Diagnostic> {
    if newer_sources == 0 {
        return None;
    }
    let detail = format!(
        "{newer_sources} {agent_name} source(s) report a version newer than tested {newest_tested} (highest observed: {highest_observed}); verify format compatibility"
    );
    Some(
        Diagnostic::new(DiagnosticCode::FormatDrift, None, Vec::new(), detail)
            .with_occurrences(newer_sources),
    )
}

/// A persistent-log adapter could not produce a normalized result.
#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    /// A declared root does not exist.
    #[error("source root does not exist: {0}")]
    MissingRoot(PathBuf),
    /// A path below a source root could not be inspected.
    #[error("cannot inspect source path {path}: {kind:?}")]
    UnreadablePath {
        /// The path discovery could not inspect.
        path: PathBuf,
        /// The operating-system error category.
        kind: std::io::ErrorKind,
    },
    /// A source could not be snapshotted.
    #[error("failed to read source {path}: {source}")]
    Read {
        /// The source path.
        path: PathBuf,
        /// Why it could not be read.
        #[source]
        source: SourceReadError,
    },
    /// A Claude subagent metadata sidecar could not be read.
    #[error("cannot read Claude subagent metadata {path}: {source}")]
    MetadataRead {
        /// The sidecar path.
        path: PathBuf,
        /// Why it could not be read.
        #[source]
        source: std::io::Error,
    },
    /// A Claude subagent metadata sidecar exceeds the adapter's hard size limit.
    #[error("Claude subagent metadata {path} exceeds the {maximum}-byte size limit")]
    MetadataTooLarge {
        /// The sidecar path.
        path: PathBuf,
        /// The maximum bytes accepted for one sidecar.
        maximum: u64,
    },
    /// A Claude subagent metadata sidecar is not valid JSON.
    #[error("cannot parse Claude subagent metadata {path}: {source}")]
    MetadataParse {
        /// The sidecar path.
        path: PathBuf,
        /// Why it could not be decoded.
        #[source]
        source: serde_json::Error,
    },
    /// An analytical identity could not be derived.
    #[error(transparent)]
    Identity(#[from] crate::ledger::identity::IdentityError),
    /// A scoped identity key could not be built.
    #[error(transparent)]
    Key(#[from] crate::ledger::scope::KeyScopeError),
    /// Request observations could not be reconciled.
    #[error(transparent)]
    Reconcile(ReconcileError),
    /// Process-wide memory admission refused the invocation. A row-ceiling refusal
    /// converts to [`ReconcileError::CapacityExceeded`] instead, which keeps its message.
    #[error(transparent)]
    Capacity(CapacityError),
    /// Normalized token arithmetic overflowed.
    #[error(transparent)]
    Tokens(#[from] crate::ledger::tokens::TokenOverflow),
    /// A dialect's inclusive input counter was below the cache reads and writes it includes.
    /// The Codex adapter excludes such usage with a diagnostic before it normalizes, so
    /// this reports a broken invariant rather than inconsistent input.
    #[error(transparent)]
    Input(#[from] crate::ledger::tokens::InputBelowCache),
    /// A source-decoding worker thread panicked.
    #[error(transparent)]
    Worker(#[from] crate::sources::parallel::ParallelReadError),
}

impl From<ReconcileError> for AdapterError {
    /// A refusal a reconciliation checkpoint returned is the invocation's capacity error;
    /// any other reconciliation failure stays one.
    fn from(error: ReconcileError) -> Self {
        match error {
            ReconcileError::Admission(error) => error.into(),
            error @ (ReconcileError::Identity(_)
            | ReconcileError::WrongPrefix { .. }
            | ReconcileError::WrongEntityPrefix { .. }
            | ReconcileError::OffsetOutOfRange(_)
            | ReconcileError::InvalidRevisionChoice { .. }
            | ReconcileError::CapacityExceeded { .. }) => Self::Reconcile(error),
        }
    }
}

impl From<CapacityError> for AdapterError {
    fn from(error: CapacityError) -> Self {
        match error {
            CapacityError::Rows { observations, maximum, limit, .. } => {
                Self::Reconcile(ReconcileError::CapacityExceeded { observations, maximum, limit })
            }
            error @ (CapacityError::Memory { .. } | CapacityError::BelowFloor { .. }) => {
                Self::Capacity(error)
            }
        }
    }
}

/// How one agent's sources decode under process-wide admission (scalable-ingestion plan,
/// "Admission Determinism").
#[derive(Clone, Copy, Debug)]
pub struct Decoding<'a> {
    /// The invocation's ledger: it charges the worker slots, every read, and each source's
    /// rows, and its row ceiling, when it has one, also bounds reconciliation.
    pub admission: &'a MemoryAdmission,
    /// The configured worker count: `UROLLUP_JOBS`, or the default bound, which is at
    /// most eight, so it changes the slot count only when an explicit count passes eight.
    pub workers: NonZeroUsize,
    /// One worker slot `b` in bytes, the same for both agents ([`worker_slot`]).
    pub slot: u64,
    /// Optional polled progress handle updated per decoded source and at phase transitions.
    pub progress: Option<&'a Progress>,
}

impl<'a> Decoding<'a> {
    /// Constructs a [`Decoding`] configuration with no attached progress handle.
    pub const fn new(admission: &'a MemoryAdmission, workers: NonZeroUsize, slot: u64) -> Self {
        Self { admission, workers, slot, progress: None }
    }

    /// Attaches `progress` to this decoding configuration.
    #[must_use]
    pub const fn with_progress(mut self, progress: &'a Progress) -> Self {
        self.progress = Some(progress);
        self
    }

    /// Returns a copy of this decoding configuration with any progress handle detached.
    #[must_use]
    pub const fn without_progress(mut self) -> Self {
        self.progress = None;
        self
    }

    /// Records one completed source file's bytes and scanned JSONL records, if a progress
    /// handle is attached.
    pub(crate) fn record_decoded(&self, entry: &ManifestEntry) {
        if let Some(progress) = self.progress {
            progress.add_decoded(1, entry.file_len, entry.counters.records);
        }
    }

    /// The threads decode runs on: `min(workers, slots)`, where the slot count is
    /// `clamp(⌊B / (8 × H × b)⌋, 1, max(8, workers))`. It depends only on the budget, `b`
    /// and an explicit worker count past eight, and fewer threads never change a result.
    pub fn threads(&self) -> NonZeroUsize {
        self.workers.min(self.slots())
    }

    fn slots(&self) -> NonZeroUsize {
        self.admission.worker_slots(self.slot, Some(self.workers))
    }

    /// The decode checkpoint for `agent`, before `sources` decode: charges the worker
    /// slots and the parallel read's work order ([`model::work_order`]), whatever the
    /// thread count, releases the coordinating slot, and returns [`Self::threads`].
    pub(crate) fn begin(&self, agent: Agent, sources: usize) -> Result<NonZeroUsize, AdapterError> {
        let slots = u64::try_from(self.slots().get()).unwrap_or(u64::MAX);
        let sources = u64::try_from(sources).unwrap_or(u64::MAX);
        let estimate = slots.saturating_mul(self.slot).saturating_add(model::work_order(sources));
        self.admission.checkpoint(Phase::Decode(agent), estimate, &[(Hold::Coordinating, 0)])?;
        Ok(self.threads())
    }

    /// Charges a source's rows apart from its threads ([`model::source_rows`]) before the
    /// worker returns its result; a refusal ends the source as admission stopping it.
    pub(crate) fn charge_source_rows(
        &self,
        entry: &ManifestEntry,
        version: Option<&str>,
        path: &std::path::Path,
    ) -> Result<(), AdapterError> {
        use crate::ledger::admission::deep_size::DeepSize as _;
        let version = version.map(|version| u64::try_from(version.len()).unwrap_or(u64::MAX));
        if self.admission.charge(Component::Sources, model::source_rows(entry.heap(), version)) {
            Ok(())
        } else {
            Err(AdapterError::Read { path: path.to_owned(), source: SourceReadError::Stopped })
        }
    }

    /// Charges the dialect versions that source rows copy from another source with the
    /// same source ID, beyond what each source charged for its own version.
    ///
    /// `sources` gives each source's ID and declared version in manifest order. `normalize`
    /// gives every source row of an ID the version of its first source that declared one,
    /// so a source with no version, or a shorter one, holds a longer copy than its worker
    /// charged; two roots holding the same transcript share an ID. Called after the join,
    /// before the rows are built.
    pub(crate) fn charge_shared_versions<'s>(
        &self,
        sources: impl Iterator<Item = (Option<&'s AnalyticalId>, Option<&'s str>)> + Clone,
    ) -> Result<(), AdapterError> {
        let mut first: BTreeMap<&AnalyticalId, &str> = BTreeMap::new();
        for (id, version) in sources.clone() {
            if let (Some(id), Some(version)) = (id, version) {
                first.entry(id).or_insert(version);
            }
        }
        let cost = |version: Option<&str>| {
            version.map_or(0, |version| {
                model::allocation(u64::try_from(version.len()).unwrap_or(u64::MAX))
            })
        };
        let extra = sources
            .map(|(id, own)| {
                let copied = id.and_then(|id| first.get(id).copied());
                cost(copied).saturating_sub(cost(own))
            })
            .fold(0_u64, u64::saturating_add);
        if extra == 0 || self.admission.charge(Component::Sources, extra) {
            return Ok(());
        }
        // A refused charge records its refusal before it returns.
        Err(self.admission.refusal().map_or(
            AdapterError::Read { path: PathBuf::new(), source: SourceReadError::Stopped },
            AdapterError::from,
        ))
    }

    /// The row ceiling reconciliation checks again, or none.
    pub(crate) fn row_ceiling(&self) -> crate::ledger::capacity::ObservationCapacity {
        self.admission
            .row_ceiling()
            .cloned()
            .unwrap_or_else(|| crate::ledger::capacity::ObservationCapacity::from_rows(usize::MAX))
    }

    /// Charges `bytes` of `component` for the source at `path` before they are held: on a
    /// decoding worker, or where a single-threaded phase pushes what its counts cannot
    /// predict. A refusal ends that source's read as admission stopping it, and the ingest
    /// reports the refusal, which ranks above it.
    pub(crate) fn charge(
        &self,
        component: Component,
        bytes: u64,
        path: &std::path::Path,
    ) -> Result<(), AdapterError> {
        if self.admission.charge(component, bytes) {
            Ok(())
        } else {
            Err(AdapterError::Read { path: path.to_owned(), source: SourceReadError::Stopped })
        }
    }

    /// The construction checkpoint for `agent`, once its workers have joined: replaces
    /// decode's charges, its worker slots and the large-record permit's charge with
    /// `estimate`, the modeled heap of building its observations, and refuses before
    /// construction allocates.
    pub(crate) fn construct(&self, agent: Agent, estimate: u64) -> Result<(), AdapterError> {
        if let Some(progress) = self.progress {
            progress.enter(ProgressPhase::Reconciling);
        }
        Ok(self.admission.checkpoint(Phase::Construction(agent), estimate, &[])?)
    }

    /// Reconciles `agent`'s observations under admission (scalable-ingestion plan, "Phases
    /// and Checkpoints"): the grouping checkpoints before the key graph and at
    /// [`ReconcileStage::Order`], the finalize checkpoint once observations are released,
    /// and a charge where reconciliation pushes what its counts cannot predict, each of
    /// which can refuse and stop reconciliation before it allocates further.
    ///
    /// `held` is the adapter's own state beside the input until reconciliation returns, and
    /// `after` what the adapter allocates once it returns and before it commits, both by
    /// their deep size. Each checkpoint also carries the pushed state that stays until the
    /// ledger is finalized.
    pub(crate) fn reconcile(
        &self,
        agent: Agent,
        input: ReconcileInput,
        selector: &dyn RevisionSelector,
        held: u64,
        after: u64,
    ) -> Result<Ledger, AdapterError> {
        if let Some(progress) = self.progress {
            progress.enter(ProgressPhase::Reconciling);
        }
        let counts = model::ReconcileCounts::of(&input);
        debug_assert!(
            meets_thread_precondition(&input),
            "thread reconciliation's estimate needs each thread once and without aliases"
        );
        let admission = self.admission;
        let mut carried: u64 = 0;
        let refused = ReconcileError::Admission;
        let ledger = reconcile_with_stages(input, selector, &self.row_ceiling(), &mut |stage| {
            let (phase, estimate) = match stage {
                ReconcileStage::Start => {
                    (Phase::Grouping(agent), model::grouping_estimate(agent, &counts).total())
                }
                ReconcileStage::Order { largest_group, .. } => {
                    let counts = model::ReconcileCounts { largest_group, ..counts };
                    (Phase::Grouping(agent), model::grouping_estimate(agent, &counts).total())
                }
                ReconcileStage::Released => (
                    Phase::Finalize(agent),
                    model::finalize_estimate(agent, &counts).total().saturating_add(after),
                ),
                ReconcileStage::Pushed { component, bytes, kept } => {
                    admission.try_charge(component, bytes).map_err(refused)?;
                    if kept {
                        carried = carried.saturating_add(bytes);
                    }
                    return Ok(());
                }
                ReconcileStage::Canonical
                | ReconcileStage::KeyGraph
                | ReconcileStage::Requests
                | ReconcileStage::Sorted
                | ReconcileStage::Finalized => return Ok(()),
            };
            let estimate = estimate.saturating_add(held).saturating_add(carried);
            admission.checkpoint(phase, estimate, &[]).map_err(refused)
        });
        // A refusal anywhere in the invocation ranks above what it interrupted.
        if let Some(refusal) = admission.refusal() {
            return Err(refusal.into());
        }
        Ok(ledger?)
    }

    /// Commits `agent`'s ingest: releases its phase charges and discovery hold and holds
    /// what it retains ([`Retained`]).
    pub(crate) fn commit(&self, agent: Agent, ingested: &Ingested) -> Result<(), AdapterError> {
        self.admission.commit(agent, Retained::of(agent, ingested).total())?;
        if let Some(progress) = self.progress {
            progress.add_reconciled(
                u64::try_from(ingested.threads.len()).unwrap_or(u64::MAX),
                u64::try_from(ingested.ledger.requests.len()).unwrap_or(u64::MAX),
            );
        }
        Ok(())
    }
}

/// Whether every thread observation has its own identity and no aliases, as both adapters
/// emit them: the precondition of thread reconciliation's estimate
/// ([`model::thread_reconcile`]).
fn meets_thread_precondition(input: &ReconcileInput) -> bool {
    let mut identities: Vec<&AnalyticalId> =
        input.threads.iter().map(|thread| &thread.identity.id).collect();
    identities.sort_unstable();
    identities.windows(2).all(|pair| pair[0] != pair[1])
        && input.threads.iter().all(|thread| thread.aliases.is_empty())
}

/// What the source rows an adapter builds after reconciliation hold, by their deep size:
/// the row vector, sized once, and per row its copy of its manifest entry and of the
/// dialect version of its source ID, which every source sharing that ID copies.
pub(crate) fn source_rows_after(
    entries: &[ManifestEntry],
    versions: &BTreeMap<AnalyticalId, String>,
) -> u64 {
    use crate::ledger::admission::deep_size::DeepSize as _;
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    entries.iter().fold(
        model::sized_vec(count(entries.len()), model::sizes::SOURCE_ARTIFACT),
        |total, entry| {
            let version = entry.source.as_ref().and_then(|source| versions.get(&source.id));
            total.saturating_add(entry.heap()).saturating_add(
                version.map_or(0, |version| model::allocation(count(version.len()))),
            )
        },
    )
}

/// What an agent's committed ingest holds until exit (scalable-ingestion plan,
/// "Reservation Model"): its retained ledger at its deep size, the query reserve for its
/// requests and the index reserve for its threads, which the session index replaces with
/// its own deep size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Retained {
    /// The deep size of the ingest's result.
    pub ledger: u64,
    /// [`model::QUERY_RESERVE`] per request.
    pub query_reserve: u64,
    /// A bound on what the session index builds from the ingest: one session per thread,
    /// with a copy of its thread, the paths of the sources it matches and its entry in the
    /// index; and each relationship's copy.
    pub index_reserve: u64,
}

impl Retained {
    /// What `agent`'s `ingested` retains.
    pub fn of(agent: Agent, ingested: &Ingested) -> Self {
        use crate::ledger::admission::deep_size::DeepSize as _;
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        Self {
            ledger: ingested.heap(),
            query_reserve: count(ingested.ledger.requests.len())
                .saturating_mul(model::QUERY_RESERVE),
            index_reserve: index_reserve(agent, ingested),
        }
    }

    /// Everything committed.
    pub const fn total(&self) -> u64 {
        self.ledger.saturating_add(self.query_reserve).saturating_add(self.index_reserve)
    }
}

/// A bound on what [`crate::selection::SessionIndex::add`] keeps of `ingested`.
///
/// Each thread becomes a session in a B-tree, holding a copy of the thread (no larger than
/// the thread, whose evidence and aliases the copy drops) and the paths of the sources it
/// matches, in a vector that grows by doubling. A thread that is not an inline sidechain
/// matches the sources its evidence cites, each charged at the costliest source's paths,
/// and a Codex thread also every rollout of its thread ID, which matches no other thread.
/// Each relationship is copied into a vector that grows by doubling and is stable-sorted.
fn index_reserve(agent: Agent, ingested: &Ingested) -> u64 {
    use std::mem::size_of;

    use crate::ledger::admission::deep_size::DeepSize as _;
    use crate::sources::manifest::FileIdentity;
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let paths = |entry: &ManifestEntry| {
        std::iter::once(&entry.file).chain(&entry.twins).fold(
            0,
            |total: u64, file: &FileIdentity| {
                total
                    .saturating_add(model::grown_vec(1, count(size_of::<PathBuf>())))
                    .saturating_add(model::allocation(count(file.path.as_os_str().len())))
            },
        )
    };
    let costliest =
        ingested.sources.iter().map(|source| paths(&source.snapshot)).max().unwrap_or(0);
    let session =
        model::btree_entry(model::sizes::ID, count(size_of::<crate::selection::IndexedSession>()));
    let mut reserve =
        model::btree_node(model::sizes::ID, count(size_of::<crate::selection::IndexedSession>()));
    for thread in ingested.threads.values() {
        reserve = reserve.saturating_add(session).saturating_add(thread.heap());
        if thread.source.value().map(String::as_str) != Some("inline-sidechain") {
            // Evidence is sorted by source first, so each source cited starts a run.
            let sources = thread
                .evidence
                .iter()
                .enumerate()
                .filter(|(index, evidence)| {
                    index
                        .checked_sub(1)
                        .and_then(|previous| thread.evidence.get(previous))
                        .is_none_or(|previous| previous.source != evidence.source)
                })
                .count();
            reserve = reserve.saturating_add(count(sources).saturating_mul(costliest));
        }
    }
    if let Agent::Codex = agent {
        for source in &ingested.sources {
            reserve = reserve.saturating_add(paths(&source.snapshot));
        }
    }
    let relationship = count(size_of::<Relationship>());
    ingested.relationships.iter().fold(reserve, |total, relationship_row| {
        total.saturating_add(4 * relationship).saturating_add(relationship_row.heap())
    })
}

/// The worker slot `b` for an invocation whose discovery found `discoveries`: the plain
/// slot, plus the zstd decoder when any source has a `.zst` file and the gzip decoder when
/// any has a `.gz` file ([`model::worker_slot`]). Both agents' slots are this size.
pub fn worker_slot(discoveries: &[&Discovery]) -> u64 {
    let has = |representation: Representation| {
        discoveries.iter().any(|discovery| {
            discovery
                .sources
                .iter()
                .any(|source| source.files.files().any(|(_, held)| held == representation))
        })
    };
    model::worker_slot(has(Representation::Zstd), has(Representation::Gzip))
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::path::PathBuf;

    use super::{Decoding, worker_slot};
    use crate::ledger::admission::model::allocation;
    use crate::ledger::admission::{
        CapacityError, Hold, MemoryAdmission, Phase, ProcessModel, model,
    };
    use crate::ledger::capacity::MemoryBudget;
    use crate::selection::Agent;
    use crate::sources::manifest::Representation;
    use crate::sources::reader::LogicalSource;
    use crate::sources::roots::{DiscoveredSource, Discovery};

    fn workers(count: usize) -> NonZeroUsize {
        NonZeroUsize::new(count).unwrap()
    }

    fn discovery(representations: &[Representation]) -> Discovery {
        let mut discovery = Discovery::default();
        for (index, representation) in representations.iter().enumerate() {
            let mut files = LogicalSource::default();
            files.insert(
                PathBuf::from(format!("s{index}{}", representation.suffix())),
                *representation,
            );
            discovery.sources.push(DiscoveredSource {
                root: PathBuf::from("root"),
                locator: format!("s{index}"),
                files,
                primary_meta: None,
                canonical_primary: None,
            });
        }
        discovery
    }

    #[test]
    fn the_slot_carries_the_decoders_discovery_found_in_either_agent() {
        let plain = discovery(&[Representation::Plain]);
        let zstd = discovery(&[Representation::Plain, Representation::Zstd]);
        let gzip = discovery(&[Representation::Gzip]);
        assert_eq!(worker_slot(&[]), model::worker_slot(false, false));
        assert_eq!(worker_slot(&[&plain]), model::worker_slot(false, false));
        assert_eq!(worker_slot(&[&plain, &zstd]), model::worker_slot(true, false));
        assert_eq!(worker_slot(&[&gzip, &zstd]), model::worker_slot(true, true));
    }

    #[test]
    fn the_decode_checkpoint_charges_the_slots_and_releases_the_coordinating_slot() {
        let slot = model::worker_slot(false, false);
        // ⌊B / (8 × 1.5 × b)⌋ = 2 slots, so eight workers decode on two threads.
        let admission = MemoryAdmission::new(
            MemoryBudget::exact(24 * slot + slot, "test"),
            ProcessModel::DEFAULT,
        );
        admission.raise_hold(Hold::Coordinating, slot).unwrap();
        admission.raise_hold(Hold::Coordinating, slot / 2).unwrap();
        assert_eq!(admission.charged(), slot, "a smaller hold keeps the larger");
        let decoding = Decoding::new(&admission, workers(8), slot);
        assert_eq!(decoding.threads(), workers(2));
        assert_eq!(decoding.begin(Agent::Codex, 1_000).unwrap(), workers(2));
        assert_eq!(
            admission.charged(),
            2 * slot + model::work_order(1_000),
            "the slots and the work order replace the coordinating slot"
        );
        // The work order is charged whatever the thread count.
        assert!(model::work_order(1_000) >= 3 * allocation(8_000));
        // One worker needs only one thread, and without a budget an explicit count past
        // eight decodes on every thread it names.
        let one = Decoding { workers: workers(1), ..decoding };
        assert_eq!(one.begin(Agent::Claude, 1_000).unwrap(), workers(1));
        assert_eq!(admission.charged(), 2 * slot + model::work_order(1_000));
        let unlimited = MemoryAdmission::unlimited();
        let many = Decoding::new(&unlimited, workers(16), slot);
        assert_eq!(many.begin(Agent::Codex, 0).unwrap(), workers(16));
    }

    #[test]
    fn a_budget_without_room_for_one_slot_refuses_at_the_decode_checkpoint() {
        let slot = model::worker_slot(true, false);
        let budget = ProcessModel::DEFAULT.baseline + slot;
        let admission =
            MemoryAdmission::new(MemoryBudget::exact(budget, "test"), ProcessModel::DEFAULT);
        let decoding = Decoding::new(&admission, workers(8), slot);
        let error = decoding.begin(Agent::Codex, 0).unwrap_err();
        let super::AdapterError::Capacity(CapacityError::Memory { phase, estimate, .. }) = error
        else {
            unreachable!("expected a memory refusal, got {error}");
        };
        assert_eq!(phase, Phase::Decode(Agent::Codex));
        assert_eq!(
            estimate,
            Some(ProcessModel::DEFAULT.whole_process(slot + model::work_order(0)))
        );
    }

    #[test]
    fn project_name_maps_git_worktree_paths_to_repo_name() {
        use super::project_name_from_cwd;

        assert_eq!(project_name_from_cwd("/Users/dev/wrk/urollup"), Some("urollup"));
        assert_eq!(
            project_name_from_cwd("/Users/dev/wrk/urollup/.claude/worktrees/feature-a"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd("/Users/dev/wrk/urollup/.codex/worktrees/wt-1/crates/core"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd("/Users/dev/wrk/urollup/.git/worktrees/wt-2"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd("/Users/dev/wrk/urollup/.worktrees/experiment/sub"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd(r"C:\Users\dev\urollup\.claude\worktrees\win-wt\src"),
            Some("urollup")
        );
        // A3: Codex's standard $CODEX_HOME/worktrees/<id>/<repo> layout under a home directory.
        assert_eq!(
            project_name_from_cwd("/Users/alice/.codex/worktrees/8f3a/urollup"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd("/home/alice/.codex/worktrees/8f3a/urollup/crates/core"),
            Some("urollup")
        );
        assert_eq!(project_name_from_cwd("/root/.codex/worktrees/8f3a/urollup"), Some("urollup"));
        assert_eq!(
            project_name_from_cwd(r"C:\Users\alice\.codex\worktrees\8f3a\urollup\src"),
            Some("urollup")
        );
        assert_eq!(
            project_name_from_cwd(r"c:\users\alice\.codex\worktrees\8f3a\urollup\src"),
            Some("urollup")
        );
        // Truncated home-prefix Codex worktree path must not fall back to the OS username.
        assert_eq!(project_name_from_cwd("/Users/alice/.codex/worktrees/8f3a"), Some("8f3a"));
        // A4: Normalize `..` segments and accept POSIX basenames containing `:`.
        assert_eq!(project_name_from_cwd("/Users/dev/urollup/sub/.."), Some("urollup"));
        assert_eq!(
            project_name_from_cwd("/Users/dev/urollup/sub/../.claude/worktrees/wt"),
            Some("urollup")
        );
        // Antigravity repo branch worktrees (`worktrees/<repo>/<branch>`) map to `<repo>`,
        // including leading `/antigravity/worktrees/...` and branches prefixed `subagent-`.
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/squares/coverage_n1024"
            ),
            Some("squares")
        );
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/squares/coverage_n1024/packing"
            ),
            Some("squares")
        );
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/squares/subagent-refactor"
            ),
            Some("squares")
        );
        assert_eq!(project_name_from_cwd("/antigravity/worktrees/squares/main"), Some("squares"));
        // Antigravity UUID subagent worktrees (full or truncated) never leak the raw UUID or
        // ephemeral subagent directory name as a project.
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/11111111-1111-4111-8111-000000000401/subagent-lane-19"
            ),
            None
        );
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/11111111-1111-4111-8111-000000000499"
            ),
            None
        );
        assert_eq!(
            project_name_from_cwd(
                "/Users/alice/.gemini/antigravity/worktrees/11111111-1111-4111-8111-000000000499/sub/.."
            ),
            None
        );
        assert_eq!(project_name_from_cwd("/work/proj:"), Some("proj:"));
        assert_eq!(project_name_from_cwd("/"), None);
        assert_eq!(project_name_from_cwd(r"C:\"), None);
        assert_eq!(project_name_from_cwd(r"C:\.."), None);
        assert_eq!(project_name_from_cwd(""), None);
    }

    #[test]
    fn path_is_descendant_checks_strict_nesting_and_guards_roots_and_homes() {
        use super::path_is_descendant;

        assert!(path_is_descendant("/Users/dev/wrk/squares/packing", "/Users/dev/wrk/squares"));
        assert!(path_is_descendant(
            "/Users/dev/wrk/squares/.claude/worktrees",
            "/Users/dev/wrk/squares"
        ));
        assert!(path_is_descendant(
            r"c:\Users\dev\wrk\squares\packing\sub",
            r"C:\Users\dev\wrk\squares"
        ));
        assert!(!path_is_descendant("/Users/dev/wrk/squares", "/Users/dev/wrk/squares"));
        assert!(!path_is_descendant("/Users/dev/wrk/squares-extra", "/Users/dev/wrk/squares"));
        assert!(!path_is_descendant("/Users/dev/wrk/fdu", "/Users/dev/wrk/squares"));
        // Roots (including Windows drive roots) and user home directories must not claim
        // unrelated repositories beneath them.
        assert!(!path_is_descendant("/Users/dev/wrk/squares", "/Users/dev"));
        assert!(!path_is_descendant("/home/dev/wrk/squares", "/home/dev"));
        assert!(!path_is_descendant("/root/wrk/squares", "/root"));
        assert!(!path_is_descendant("/Users/dev/wrk/squares", "/"));
        assert!(!path_is_descendant(r"C:\Users\dev\wrk\squares", r"C:\Users\dev"));
        assert!(!path_is_descendant(r"c:\users\dev\wrk\squares", r"c:\users\dev"));
        assert!(!path_is_descendant(r"C:\Users\dev\wrk\squares", r"C:\"));
        assert!(!path_is_descendant(r"C:\wrk\squares", "c:/"));
    }

    #[test]
    fn empty_discovery_ingestion_leaves_progress_phase_and_scope_unchanged() {
        use crate::progress::{Progress, ProgressPhase, ProgressScope};
        use crate::sources::roots::Discovery;

        let admission = MemoryAdmission::unlimited();
        let slot = super::worker_slot(&[]);
        let progress = Progress::new();
        progress.set_agent_scope(Agent::Codex, 0, 2);
        progress.enter(ProgressPhase::Indexing);

        let decoding = Decoding::new(&admission, workers(1), slot).with_progress(&progress);
        let expected_scope =
            Some(ProgressScope::Agent { agent: Agent::Codex, position: 0, count: 2 });

        let codex = super::codex_rollout::ingest_discovery_with_admission(
            Discovery::default(),
            false,
            &decoding,
        )
        .expect("empty codex discovery succeeds");
        assert_eq!(codex.ledger.requests.len(), 0);
        assert_eq!(progress.snapshot().phase, ProgressPhase::Indexing);
        assert_eq!(progress.snapshot().scope, expected_scope);

        let claude = super::claude_project::ingest_discovery_with_admission(
            Discovery::default(),
            false,
            &decoding,
        )
        .expect("empty claude discovery succeeds");
        assert_eq!(claude.ledger.requests.len(), 0);
        assert_eq!(progress.snapshot().phase, ProgressPhase::Indexing);
        assert_eq!(progress.snapshot().scope, expected_scope);

        let antigravity = super::antigravity::ingest_discovery_with_admission(
            Discovery::default(),
            &[],
            false,
            &decoding,
        )
        .expect("empty antigravity discovery succeeds");
        assert_eq!(antigravity.ledger.requests.len(), 0);
        assert_eq!(progress.snapshot().phase, ProgressPhase::Indexing);
        assert_eq!(progress.snapshot().scope, expected_scope);
    }
}
