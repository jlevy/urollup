//! Codex rollout adapter (`codex-rollout`).
//!
//! Decoding keeps memory proportional to relevant records, not to log bytes:
//!
//! - A line the byte prefilter rules out is only validated. Any other line is read by a
//!   typed first pass, which borrows its strings and builds no JSON document. A
//!   `rate_limits` object is reduced to compact native JSON while it is read.
//! - A decoded record is a compact row that allocates nothing of its own: the strings it
//!   names are interned in its rollout's string table, its usage counts are packed into
//!   its rollout's count buffer, and consecutive identical rate-limit snapshots share one
//!   value.
//! - Session metadata is summarized per rollout while it decodes, and each rollout's
//!   records are freed as soon as its observations are built.

mod line;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use self::line::{
    DecodedLimits, EventType, HistoryBoundary, Line, Payload, RecordType, UsageFields,
};
use super::{AdapterError, Decoding, Ingested};
use crate::ledger::admission::deep_size::DeepSize;
use crate::ledger::admission::{Component, MemoryAdmission, model};
use crate::ledger::capacity::ObservationCapacity;
use crate::ledger::counters::{CounterEvent, RunningTotal};
use crate::ledger::coverage::{CoverageGap, UnobservedReason};
use crate::ledger::diagnostics::{Diagnostic, DiagnosticCode, SAMPLE_EVIDENCE_LIMIT};
use crate::ledger::entities::{
    Basis, CompactTimestamp, Confidence, ModelBasis, ModelName, Pricing, PricingContext,
    ProviderLimitObservation, Relationship, RelationshipKind, ServiceTier, SourceArtifact,
    SourceCapability, Thread, TierBasis,
};
use crate::ledger::identity::{AnalyticalId, IdPrefix, KeyComponent, StoredIdentity, sha256_128};
use crate::ledger::names::Name;
use crate::ledger::reconcile::{
    LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
};
use crate::ledger::scope::{ComponentRole, ComponentSlot, IdScope, IdentityBasis, KeySpec};
use crate::ledger::tokens::{
    InputBelowCache, InputSemantics, NativeInput, TokenMeasures, normalize_input,
};
use crate::selection::{Agent, agent_thread_identity};
use crate::sources::decode::{parse_timestamp, validate_record};
use crate::sources::evidence::{EvidenceRef, SourceTable};
use crate::sources::manifest::{ManifestEntry, Representation, SnapshotManifest};
use crate::sources::parallel::{default_workers, source_weight, try_read_in_parallel};
use crate::sources::reader::{RawRecord, ReadOptions, RecordDisposition, SourceSpec, read_source};
use crate::sources::roots::{DiscoveredSource, Discovery, discover};

const DIALECT: &str = "codex-rollout";
const PROVIDER_NAMESPACE: &str = "openai";

const PROVIDER_RESPONSE_SLOTS: &[ComponentSlot] = &[
    ComponentSlot::required("provider", ComponentRole::Namespace),
    ComponentSlot::required("response_id", ComponentRole::NativeId),
];

const RESPONSE_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "provider-response",
    precedence: 0,
    basis: IdentityBasis::Native,
    scope: IdScope::Provider,
    slots: PROVIDER_RESPONSE_SLOTS,
};

const COUNTER_SLOTS: &[ComponentSlot] = &[
    ComponentSlot::required("thread", ComponentRole::Parent),
    ComponentSlot::required("cumulative_usage", ComponentRole::Digest),
];

const COUNTER_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "thread-counter-digest",
    precedence: 1,
    basis: IdentityBasis::Fallback,
    scope: IdScope::Thread,
    slots: COUNTER_SLOTS,
};

/// The largest a decoded record may be.
///
/// One record is held for every relevant line of every rollout until its rollout's
/// observations are built, so this size bounds that phase: the 508,000 records of a 12 GB
/// Codex history take 39 MiB inline, with no allocation of their own. The layout is
/// 76 bytes padded to 80: 16 of evidence position, an 8-byte count of skipped lines, a
/// 16-byte optional ordinal, a 12-byte optional timestamp, and a 24-byte kind whose
/// largest variants are a usage record (three 4-byte symbols and a 2-byte count mask,
/// behind an option), a turn context (a symbol and two 8-byte names) and a token count (a
/// count mask, an 8-byte shared rate-limit pointer and a 1-byte role).
const _: () =
    assert!(size_of::<ParsedRecord>() <= 80, "a decoded Codex record outgrew its size budget");

/// The bytes of one decoded record, which admission charges while its rollout waits to be
/// observed (`ledger::admission::model::decoded_record`).
pub(crate) const DECODED_RECORD_BYTES: u64 = size_of::<ParsedRecord>() as u64;

/// Per request-bearing record while `normalize` builds observations, beside the observation:
/// a counter-only parent root's token count adds its total's digest to
/// `ParentEvidence::totals` while `counter_totals` builds the rollout's own set (two tables
/// at once), or a usage record adds its response to its rollout's `own_responses`. A record
/// adds to at most one, so the larger bounds both.
pub(crate) const CONSTRUCTION_STATE_PER_RECORD: u64 = {
    use crate::ledger::admission::model::hash_entry;
    let digest = 2 * hash_entry(size_of::<TotalDigest>() as u64);
    let response = hash_entry(size_of::<Sym>() as u64);
    if digest > response { digest } else { response }
};

/// Per `turn_context` record while `normalize` builds observations: its digest in the root
/// rollout's `root_turns` (collected, so 3 ×), its entry in `KnownTurns`, and its entry in
/// its rollout's turn map.
pub(crate) const TURN_STATE_PER_CONTEXT: u64 = {
    use crate::ledger::admission::model::hash_entry;
    3 * size_of::<TurnDigest>() as u64
        + hash_entry(size_of::<TurnDigest>() as u64)
        + hash_entry(size_of::<(Sym, TurnContext)>() as u64)
};

/// The `(index, result)` pair a worker of the parallel join holds per rollout.
pub(crate) const JOIN_PAIR_BYTES: u64 =
    size_of::<(usize, Option<Result<(ManifestEntry, DecodedRollout), AdapterError>>)>() as u64;

/// What decoding and observing a rollout charge beside its records and κ, by the costing
/// rule (scalable-ingestion plan, "Reservation Model"): the one-time bases of the
/// structures a rollout grows, charged at its first push into each, and the per-entry
/// shares of those it pushes into.
mod charges {
    use std::mem::size_of;

    use super::{
        Diagnostic, ParsedRecord, PricingContext, ProviderLimitObservation, RateLimits,
        RollbackWindow, SettingsSnapshot, Sym, TotalDigest, TurnContext, TurnDigest,
    };
    use crate::ledger::admission::model::{grown_vec_base, hash_base, hash_entry};
    use crate::ledger::coverage::CoverageGap;

    const fn size<T>() -> u64 {
        size_of::<T>() as u64
    }

    /// Per new symbol of a rollout's string table: its end offset and its index's link to
    /// the previous symbol with its hash, each in a vector that grows by doubling, and its
    /// hash entry. Its text adds 3 × its bytes, as the text grows by doubling too.
    pub(super) const SYMBOL: u64 =
        3 * size::<usize>() + 3 * size::<Option<Sym>>() + hash_entry(size::<(u64, Sym)>());

    /// A rollout's string table before its first symbol: its text, end offsets, links and
    /// hash index.
    pub(super) const STRING_TABLE: u64 = grown_vec_base(1)
        + grown_vec_base(size::<usize>())
        + grown_vec_base(size::<Option<Sym>>())
        + hash_base(size::<(u64, Sym)>());

    /// A rollout's record vector before its first record.
    pub(super) const RECORDS: u64 = grown_vec_base(size::<ParsedRecord>());

    /// A rollout's packed usage counts before their first byte; each byte adds 3, as the
    /// buffer grows by doubling.
    pub(super) const COUNTS: u64 = grown_vec_base(1);

    /// A `thread_settings_applied` record's boxed snapshot.
    pub(super) const SETTINGS: u64 =
        crate::ledger::admission::model::allocation(size::<SettingsSnapshot>());

    /// A thread's pricing context in observation's per-thread map, per `session_meta` or
    /// settings record that sets one.
    pub(super) const PRICING_ENTRY: u64 = hash_entry(size::<(Sym, PricingContext)>());

    /// The per-rollout maps and vectors observation builds before their first entry: the
    /// turn contexts, the thread pricing contexts, each thread's latest response and the
    /// rollout's own responses (whose entries κ's construction share covers), the limit
    /// streams' first node, and the vectors of limit rows, diagnostics and gaps; and the
    /// transient scratch of one observation at a time, its key's derivation
    /// ([`KEY_DERIVATION`]) and the text of its counter signature and limit stream.
    ///
    /// [`KEY_DERIVATION`]: crate::ledger::admission::model::KEY_DERIVATION
    pub(super) const OBSERVE_BASES: u64 = crate::ledger::admission::model::KEY_DERIVATION
        + hash_base(size::<(Sym, TurnContext)>())
        + hash_base(size::<(Sym, PricingContext)>())
        + hash_base(size::<(&str, Sym)>())
        + hash_base(size::<Sym>())
        + super::STREAM_NODE
        + grown_vec_base(size::<ProviderLimitObservation>())
        + grown_vec_base(size::<Diagnostic>())
        + grown_vec_base(size::<Sym>())
        + grown_vec_base(size::<TotalDigest>())
        + grown_vec_base(size::<RollbackWindow>())
        + GAPS;

    /// A rollout's coverage gaps: at most two, one for unverified usage and one for
    /// inconsistent usage, each citing at most [`SAMPLE_EVIDENCE_LIMIT`] records.
    ///
    /// [`SAMPLE_EVIDENCE_LIMIT`]: crate::ledger::diagnostics::SAMPLE_EVIDENCE_LIMIT
    pub(super) const GAPS: u64 =
        crate::ledger::admission::model::grown_vec(2, size::<CoverageGap>())
            + 2 * crate::ledger::admission::model::grown_vec(
                crate::ledger::diagnostics::SAMPLE_EVIDENCE_LIMIT as u64,
                size::<crate::sources::evidence::EvidenceRef>(),
            );

    /// A distinct rate-limit snapshot's shared allocation, beside its text and windows.
    pub(super) const SNAPSHOT: u64 = crate::ledger::admission::model::arc(size::<RateLimits>());

    /// A root rollout's turn digests before the first, collected and shrunk.
    pub(super) const ROOT_TURNS: u64 = grown_vec_base(size::<TurnDigest>());

    /// What `normalize` builds before its first entry, beside the per-rollout rows
    /// decoding charged ([`super::normalized_rows`]): the source table's collected
    /// vector and its sort's minimum scratch; the first nodes of the version, native
    /// thread, metadata and thread maps; the bases of its relationship, observation, limit,
    /// diagnostic and gap vectors; the duplicate-location index's and the loss summary's
    /// first nodes, its cited evidence and its detail's first buffer; and the bases of its
    /// turn, lineage, complete, inferring and total maps.
    pub(super) const NORMALIZE_BASES: u64 = {
        use crate::ledger::admission::model::{allocation, btree_node, sized_vec, sizes};
        let string = size::<String>();
        grown_vec_base(sizes::ID)
            + sized_vec(48, sizes::ID)
            + btree_node(sizes::ID, string)
            + btree_node(string, 0)
            + btree_node(
                string,
                size::<(super::SessionMeta, crate::sources::evidence::EvidenceRef)>(),
            )
            + btree_node(sizes::ID, sizes::THREAD)
            + grown_vec_base(size::<crate::ledger::entities::Relationship>())
            + grown_vec_base(sizes::OBSERVATION)
            + grown_vec_base(size::<ProviderLimitObservation>())
            + grown_vec_base(size::<Diagnostic>())
            + grown_vec_base(size::<CoverageGap>())
            + btree_node(sizes::STR, sizes::LIST)
            + btree_node(sizes::STR, size::<u64>())
            + grown_vec_base(size::<crate::sources::evidence::EvidenceRef>())
            + allocation(super::LOSS_DETAIL)
            + 2 * hash_base(string + size::<std::collections::HashSet<TurnDigest>>())
            + hash_base(string + size::<Vec<RollbackWindow>>())
            + hash_base(string)
            + hash_base(sizes::STR + size::<(bool, u32)>())
            + 2 * hash_base(sizes::STR)
    };
}

/// The node of the per-rollout map from limit stream to its latest snapshot, which
/// observation charges at its first stream.
const STREAM_NODE: u64 = crate::ledger::admission::model::btree_node(
    size_of::<LimitStream>() as u64,
    size_of::<Arc<RateLimits>>() as u64,
);

/// Each new limit stream's entry in that map, with the copy of its limit name its key
/// holds.
const STREAM_ENTRY: u64 = crate::ledger::admission::model::btree_entry(
    size_of::<LimitStream>() as u64,
    size_of::<Arc<RateLimits>>() as u64,
);

/// Everything one rollout contributes before normalization.
struct ParsedSource {
    /// The source ID every record of the rollout shares; `None` only without records.
    id: Option<AnalyticalId>,
    /// The thread the rollout's file name records.
    file_thread: Sym,
    /// The rollout's path below its root, which diagnostics name.
    locator: String,
    /// The table that this rollout's symbols index.
    strings: Strings,
    /// The usage counts of this rollout's records, packed in record order.
    counts: Vec<u8>,
    records: Vec<ParsedRecord>,
    metas: SourceMetas,
    /// Lines skipped after the last record.
    trailing_skipped: u64,
    /// Which `token_count` events the counter rules account for.
    counter_scope: CounterScope,
    /// Records that can become request or limit observations: usage, compacted, and
    /// token-count lines. Session meta and turn context stay in `records` but do not
    /// reserve observation slots.
    observation_slots: usize,
    /// Turn-ID digests from this rollout, collected while decoding so normalization does
    /// not walk every record again to build [`KnownTurns`] (`uro-r8si`).
    turns: Vec<TurnDigest>,
    /// Rollback total windows from this rollout when it is a root (`uro-eh0d`).
    rollback_windows: Vec<RollbackWindow>,
    /// The limit rows decoding charged: one per window of each distinct rate-limit
    /// snapshot. Observation charges any row past these where it pushes it.
    limit_rows: u64,
    /// The rows decoding charged for this rollout's thread and for normalization's
    /// per-thread and per-source state ([`normalized_rows`]), which construction holds.
    rows: u64,
}

/// One rollout after decode: usage-bearing files are observed on the worker so their
/// records never sit in the join result.
enum DecodedRollout {
    Observed(ObservedSource),
    Pending(ParsedSource),
}

/// A rollout whose records were observed and dropped on the decoding worker.
struct ObservedSource {
    id: Option<AnalyticalId>,
    /// The rows decoding charged for its thread and normalization ([`ParsedSource::rows`]).
    rows: u64,
    file_thread: String,
    metas: SourceMetas,
    turns: Vec<TurnDigest>,
    /// Distinct cumulative total digests from this rollout when it is a root, feeding
    /// [`ParentEvidence::totals`] (`uro-zq65`, `uro-p12c`, `uro-eh0d`).
    counter_totals: Vec<TotalDigest>,
    /// Rollback total windows from this rollout when it is a root (`uro-eh0d`).
    rollback_windows: Vec<RollbackWindow>,
    observations: Vec<RequestObservation>,
    limit_observations: Vec<ProviderLimitObservation>,
    diagnostics: Vec<Diagnostic>,
    gaps: Vec<CoverageGap>,
    copied_regions: u64,
}

/// Observations, limits, diagnostics and coverage gaps from one rollout.
struct SourceObserve {
    observations: Vec<RequestObservation>,
    limit_observations: Vec<ProviderLimitObservation>,
    diagnostics: Vec<Diagnostic>,
    gaps: Vec<CoverageGap>,
    copied_regions: u64,
}

/// The accounting fields of one relevant rollout record.
///
/// Its evidence source is its rollout's source ID, and the strings and counts it names
/// are in its rollout's tables.
struct ParsedRecord {
    offset: u64,
    length: u64,
    /// Lines skipped since the previous record.
    skipped_before: u64,
    /// The record's 1-based line in the decoded stream, which diagnostics name.
    line: u32,
    ordinal: Option<u64>,
    timestamp: Option<CompactTimestamp>,
    kind: RecordKind,
}

/// The relevant record kinds and the fields the adapter reads from each.
enum RecordKind {
    SessionMeta {
        id: Option<Sym>,
        provider: Option<Name>,
    },
    TurnContext {
        turn_id: Option<Sym>,
        model: Option<Name>,
        effort: Option<Name>,
    },
    UsageRecord(UsageRecord),
    /// A compaction, with the latest usage record it copies when the field is present.
    Compacted(Option<UsageRecord>),
    /// A token count, whose total usage is in count slot 0 and last usage in slot 1.
    TokenCount {
        usage: UsageMask,
        limits: Option<Arc<RateLimits>>,
        /// How the accounting treats it, decided when the rollout finishes decoding.
        role: CounterRole,
    },
    ThreadSettingsApplied {
        thread_id: Option<Sym>,
        /// The event's settings snapshot, when `thread_settings` is an object.
        settings: Option<Box<SettingsSnapshot>>,
    },
}

/// The pricing fields of a `thread_settings_applied` snapshot, which Codex writes whole
/// with every settings update.
#[derive(Clone, Copy)]
struct SettingsSnapshot {
    /// The thread's selected tier; a snapshot without one has cleared it.
    service_tier: Option<Name>,
    /// The thread's provider, when the snapshot records one.
    provider: Option<Name>,
}

impl ParsedRecord {
    fn evidence(&self, source: u32) -> EvidenceRef {
        EvidenceRef::new(source, self.offset, self.length)
    }
}

/// A `token_usage_record` payload, or the latest one a `compacted` record copies, whose
/// usage is in count slot 0.
#[derive(Clone, Copy)]
struct UsageRecord {
    thread_id: Option<Sym>,
    response_id: Option<Sym>,
    /// The turn whose context applies: the record's `turn_id`, else its `root_turn_id`.
    /// A subagent's records name its parent's turn as their root, so only `turn_id`
    /// matches the subagent's own `turn_context`.
    turn: Option<Sym>,
    usage: UsageMask,
}

impl UsageRecord {
    fn payload<'a>(&self, strings: &'a Strings, usage: Option<CodexUsage>) -> UsagePayload<'a> {
        UsagePayload {
            thread_id: self.thread_id.map(|thread| strings.resolve(thread)),
            response_id: self.response_id.map(|response| strings.resolve(response)),
            usage,
            turn: self.turn,
        }
    }
}

/// A usage record with its strings and counts read back.
struct UsagePayload<'a> {
    thread_id: Option<&'a str>,
    response_id: Option<&'a str>,
    usage: Option<CodexUsage>,
    turn: Option<Sym>,
}

/// Where a record is and when it was written, as the observations built from it cite it.
struct RecordView {
    evidence: EvidenceRef,
    timestamp: Option<CompactTimestamp>,
}

/// The session metadata a rollout records for its own thread.
#[derive(Clone, Default)]
struct SessionMeta {
    source: Option<String>,
    thread_source: Option<String>,
    /// The final component of the recorded working directory, never the path.
    project: Option<String>,
    parent_thread_id: Option<String>,
    forked_from_id: Option<String>,
    subagent_history_start_ordinal: HistoryBoundary,
    /// Whether `history_mode` is `paginated`: a native paginated thread, or a legacy
    /// rollout that Codex's legacy-to-paginated migration rewrote.
    paginated: bool,
    /// Whether a `history_base` is declared: the rollout references another rollout's
    /// prefix instead of copying it.
    history_base: bool,
    /// Whether `source` is a subagent source other than memory consolidation, which Codex's
    /// legacy-to-paginated migration, like a `subagent` `thread_source`, always bounds.
    subagent_source: bool,
}

impl SessionMeta {
    fn parent(&self) -> Option<&str> {
        self.parent_thread_id.as_deref().or(self.forked_from_id.as_deref())
    }
}

impl DeepSize for SessionMeta {
    fn heap(&self) -> u64 {
        let Self {
            source,
            thread_source,
            project,
            parent_thread_id,
            forked_from_id,
            subagent_history_start_ordinal: _,
            paginated: _,
            history_base: _,
            subagent_source: _,
        } = self;
        [source, thread_source, project, parent_thread_id, forked_from_id]
            .into_iter()
            .fold(0, |total, text| total.saturating_add(text.heap()))
    }
}

impl DeepSize for SourceMetas {
    fn heap(&self) -> u64 {
        let Self { cli_version, root: _, own, parent_sym: _, foreign: _, lineage: _ } = self;
        let own = own.as_ref().map_or(0, |own| {
            crate::ledger::admission::model::allocation(count(
                size_of::<(SessionMeta, EvidenceRef)>(),
            ))
            .saturating_add(own.0.heap())
        });
        cli_version.heap().saturating_add(own)
    }
}

/// What normalization reads from a rollout's `session_meta` records, summarized while
/// the rollout decodes.
#[derive(Default)]
struct SourceMetas {
    /// The first `cli_version` any session meta reports.
    cli_version: Option<String>,
    /// Whether the first session meta names the rollout's own thread with neither a parent
    /// (top-level or nested `source.subagent.thread_spawn.parent_thread_id`) nor a fork
    /// origin; `None` before any session meta.
    root: Option<bool>,
    /// The first session meta that names the rollout's own thread, with its evidence.
    own: Option<Box<(SessionMeta, EvidenceRef)>>,
    /// The rollout's own direct parent thread (`parent_thread_id`, nested `thread_spawn`
    /// parent, or `forked_from_id`), interned in the rollout's string table so
    /// [`resolve_foreign_turn`] can return and track it as a [`Sym`].
    parent_sym: Option<Sym>,
    /// Whether any session meta names another thread.
    foreign: bool,
    /// Whether any session meta is not the rollout's own, names a parent (top-level
    /// `parent_thread_id` or nested `source.subagent.thread_spawn.parent_thread_id`) or
    /// fork origin, or declares `subagent_history_start_ordinal`: the rollout is not a
    /// complete root and can hold another thread's history or parent-seeded totals.
    lineage: bool,
}

/// Native Codex usage counters, each `None` when missing, null or not a count.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct CodexUsage {
    input: Option<u64>,
    cached_input: Option<u64>,
    cache_write_input: Option<u64>,
    output: Option<u64>,
    reasoning_output: Option<u64>,
    total: Option<u64>,
}

/// The number of counters in a [`CodexUsage`].
const USAGE_COUNTS: usize = 6;

impl CodexUsage {
    fn counts(self) -> [Option<u64>; USAGE_COUNTS] {
        [
            self.input,
            self.cached_input,
            self.cache_write_input,
            self.output,
            self.reasoning_output,
            self.total,
        ]
    }

    fn from_counts(counts: [Option<u64>; USAGE_COUNTS]) -> Self {
        let [input, cached_input, cache_write_input, output, reasoning_output, total] = counts;
        Self { input, cached_input, cache_write_input, output, reasoning_output, total }
    }
}

/// Which usage objects a record carries, in numbered slots, and which of their counts are
/// present: each slot has a presence bit followed by one bit per count, in
/// [`CodexUsage::counts`] order. The present counts are packed into the rollout's count
/// buffer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct UsageMask(u16);

impl UsageMask {
    const SLOT_BITS: u32 = 7;

    fn has(self, bit: u32) -> bool {
        self.0 & (1 << bit) != 0
    }
}

/// Packs a usage object into `slot`, writing each present count as an LEB128 varint.
fn pack_usage(counts: &mut Vec<u8>, mask: &mut UsageMask, slot: u32, usage: Option<CodexUsage>) {
    let Some(usage) = usage else { return };
    let base = slot * UsageMask::SLOT_BITS;
    mask.0 |= 1 << base;
    for (bit, count) in (base + 1..).zip(usage.counts()) {
        let Some(mut value) = count else { continue };
        mask.0 |= 1 << bit;
        loop {
            let low = value.to_le_bytes()[0] & 0x7f;
            value >>= 7;
            if value == 0 {
                counts.push(low);
                break;
            }
            counts.push(low | 0x80);
        }
    }
}

/// Reads a rollout's packed counts back, record by record in record order.
#[derive(Clone)]
struct CountReader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> CountReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The usage objects of the next record, by slot.
    fn record(&mut self, kind: &RecordKind) -> [Option<CodexUsage>; 2] {
        match kind {
            RecordKind::UsageRecord(record) | RecordKind::Compacted(Some(record)) => {
                [self.usage(record.usage, 0), None]
            }
            RecordKind::TokenCount { usage, .. } => [self.usage(*usage, 0), self.usage(*usage, 1)],
            RecordKind::SessionMeta { .. }
            | RecordKind::TurnContext { .. }
            | RecordKind::Compacted(None)
            | RecordKind::ThreadSettingsApplied { .. } => [None, None],
        }
    }

    fn usage(&mut self, mask: UsageMask, slot: u32) -> Option<CodexUsage> {
        let base = slot * UsageMask::SLOT_BITS;
        if !mask.has(base) {
            return None;
        }
        let mut counts = [None; USAGE_COUNTS];
        for (bit, count) in (base + 1..).zip(&mut counts) {
            if mask.has(bit) {
                *count = Some(self.varint());
            }
        }
        Some(CodexUsage::from_counts(counts))
    }

    fn varint(&mut self) -> u64 {
        let mut value = 0_u64;
        let mut shift = 0_u32;
        while let Some(&byte) = self.bytes.get(self.at) {
            self.at = self.at.saturating_add(1);
            value |= u64::from(byte & 0x7f).checked_shl(shift).unwrap_or(0);
            if byte & 0x80 == 0 {
                break;
            }
            shift = shift.saturating_add(7);
        }
        value
    }
}

/// One `rate_limits` object: its limit name, the windows it reports, and its fields as
/// sorted compact JSON. Consecutive identical snapshots in a rollout share one value.
struct RateLimits {
    limit_name: Option<String>,
    windows: Vec<&'static str>,
    native: String,
}

impl DeepSize for RateLimits {
    fn heap(&self) -> u64 {
        let Self { limit_name, windows, native } = self;
        limit_name.heap().saturating_add(windows.heap()).saturating_add(native.heap())
    }
}

/// A turn's model, reasoning effort and pricing context.
#[derive(Clone, Copy, Debug, Default)]
struct TurnContext {
    model: Option<Name>,
    effort: Option<Name>,
    pricing: Option<Pricing>,
}

/// The turn contexts of one rollout, by turn ID.
type Turns = HashMap<Sym, TurnContext>;

/// A 128-bit SHA-256 digest of a turn ID, which only joins a child's turns to its parent's.
type TurnDigest = [u8; 16];

/// The turn IDs recorded in any rollout of each discovered thread (`uro-r8si`).
type KnownTurns = HashMap<String, HashSet<TurnDigest>>;

fn turn_digest(turn: &str) -> TurnDigest {
    sha256_128(turn.as_bytes())
}

/// A 128-bit SHA-256 digest of a cumulative total, which only matches a child's copied
/// counter to the parent counter it copies.
type TotalDigest = [u8; 16];

/// A missing count reads as 0: Codex's migration re-serializes a legacy counter with
/// `cache_write_input_tokens: 0`, which the unmigrated original omits.
fn total_digest(total: &CodexUsage) -> TotalDigest {
    let mut bytes = Vec::with_capacity(USAGE_COUNTS * 8);
    for count in total.counts() {
        bytes.extend_from_slice(&count.unwrap_or(0).to_le_bytes());
    }
    sha256_128(&bytes)
}

/// A cumulative total range across which a parent rollout skipped rolled-back turns
/// (`uro-eh0d`): an advancing counter step whose delta strictly exceeded its
/// `last_token_usage`, leaving rolled-back totals in `(low, high]` where `low` is the
/// previous total and `high = cur - last`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RollbackWindow {
    low: [u64; 5],
    high: [u64; 5],
}

impl DeepSize for RollbackWindow {
    fn heap(&self) -> u64 {
        0
    }
}

fn measures_array(measures: &TokenMeasures) -> [u64; 5] {
    [
        measures.uncached_input.unwrap_or(0),
        measures.cache_read.unwrap_or(0),
        measures.cache_write_unspecified.unwrap_or(0),
        measures.output.unwrap_or(0),
        measures.reasoning.unwrap_or(0),
    ]
}

fn checked_sub_measures(left: &TokenMeasures, right: &TokenMeasures) -> Option<TokenMeasures> {
    let sub = |a: Option<u64>, b: Option<u64>| a.unwrap_or(0).checked_sub(b.unwrap_or(0));
    let uncached_input = sub(left.uncached_input, right.uncached_input)?;
    let cache_read = sub(left.cache_read, right.cache_read)?;
    let cache_write_unspecified = sub(left.cache_write_unspecified, right.cache_write_unspecified)?;
    let output = sub(left.output, right.output)?;
    let reasoning = sub(left.reasoning, right.reasoning)?;
    Some(TokenMeasures {
        uncached_input: (uncached_input > 0 || left.uncached_input.is_some())
            .then_some(uncached_input),
        cache_read: (cache_read > 0 || left.cache_read.is_some()).then_some(cache_read),
        cache_write_unspecified: (cache_write_unspecified > 0
            || left.cache_write_unspecified.is_some())
        .then_some(cache_write_unspecified),
        output: (output > 0 || left.output.is_some()).then_some(output),
        reasoning: (reasoning > 0 || left.reasoning.is_some()).then_some(reasoning),
        ..TokenMeasures::default()
    })
}

impl RollbackWindow {
    fn contains(&self, total: &TokenMeasures) -> bool {
        let values = measures_array(total);
        let mut strictly_above_low = false;
        for ((value, low), high) in values.into_iter().zip(self.low).zip(self.high) {
            if value < low || value > high {
                return false;
            }
            strictly_above_low |= value > low;
        }
        strictly_above_low
    }
}

fn in_rollback_window(windows: Option<&Vec<RollbackWindow>>, total: &TokenMeasures) -> bool {
    windows.is_some_and(|windows| windows.iter().any(|window| window.contains(total)))
}

/// Whether `seed` matches any cumulative total digest in `parent_totals`.
fn seed_matches_parent(
    seed: &TokenMeasures,
    raw_total_diff: Option<u64>,
    parent_totals: Option<&HashSet<TotalDigest>>,
) -> bool {
    let Some(totals) = parent_totals else { return false };
    let Some(input) = seed
        .uncached_input
        .unwrap_or(0)
        .checked_add(seed.cache_read.unwrap_or(0))
        .and_then(|value| value.checked_add(seed.cache_write_unspecified.unwrap_or(0)))
    else {
        return false;
    };
    let output = seed.output.unwrap_or(0);
    let base = CodexUsage {
        input: Some(input),
        cached_input: Some(seed.cache_read.unwrap_or(0)),
        cache_write_input: Some(seed.cache_write_unspecified.unwrap_or(0)),
        output: Some(output),
        reasoning_output: Some(seed.reasoning.unwrap_or(0)),
        total: input.checked_add(output),
    };
    if totals.contains(&total_digest(&base)) {
        return true;
    }
    if let Some(raw_total) = raw_total_diff
        && Some(raw_total) != base.total
        && totals.contains(&total_digest(&CodexUsage { total: Some(raw_total), ..base }))
    {
        return true;
    }
    base.total != Some(0) && totals.contains(&total_digest(&CodexUsage { total: None, ..base }))
}

/// What other rollouts show about the parent whose history a child's prefix may copy.
#[derive(Default)]
struct ParentEvidence {
    /// The turn IDs recorded in any rollout of each discovered thread (`uro-r8si`).
    turns: KnownTurns,
    /// The roots none of whose rollouts holds lineage, the only ones whose turns and totals
    /// can decide a migrated child's prefix: a thread with a parent link, a boundary or
    /// another thread's header may have dropped turns the child copied, as a bounded
    /// migration of an old-format subagent does.
    complete: HashSet<String>,
    /// The cumulative totals of each complete root (counter-only or with usage records)
    /// needed by waiting children (`uro-zq65`, `uro-p12c`, `uro-eh0d`).
    totals: HashMap<String, HashSet<TotalDigest>>,
    /// Rollback windows of each complete root whose counters skipped rolled-back turns
    /// (`uro-eh0d`).
    rollbacks: HashMap<String, Vec<RollbackWindow>>,
}

/// The cumulative totals a rollout's counters report.
fn counter_totals(source: &ParsedSource) -> HashSet<TotalDigest> {
    let mut counts = CountReader::new(&source.counts);
    let mut totals = HashSet::new();
    for record in &source.records {
        let [total, _] = counts.record(&record.kind);
        if let (RecordKind::TokenCount { .. }, Some(total)) = (&record.kind, total) {
            totals.insert(total_digest(&total));
        }
    }
    totals
}

/// Distinct cumulative total digests from a rollout's counters, stored compactly on
/// [`ObservedSource`] so roots with usage records still supply [`ParentEvidence::totals`].
fn counter_total_digests(source: &ParsedSource) -> Vec<TotalDigest> {
    let mut counts = CountReader::new(&source.counts);
    let mut totals = Vec::new();
    for record in &source.records {
        let [total, _] = counts.record(&record.kind);
        if let (RecordKind::TokenCount { .. }, Some(total)) = (&record.kind, total) {
            totals.push(total_digest(&total));
        }
    }
    totals.sort_unstable();
    totals.dedup();
    totals.shrink_to_fit();
    totals
}

/// Rollback windows in a root rollout: advancing `token_count` steps whose delta strictly
/// exceeds `last_token_usage`, skipping resets/compactions, silent estimates and steps
/// immediately after an unreadable total (`uro-eh0d`).
///
/// A rollout declaring `history_base` continues an earlier rollout of the same thread, so
/// its first counter starts from an inherited baseline rather than zero and must never
/// emit a `(0, prior_total]` window.
fn counter_rollback_windows(
    records: &[ParsedRecord],
    counts: &[u8],
    has_history_base: bool,
) -> Vec<RollbackWindow> {
    let mut reader = CountReader::new(counts);
    let mut tracker: Option<RunningTotal> = None;
    let mut broken_epoch = false;
    let mut windows = Vec::new();
    for record in records {
        let [first, second] = reader.record(&record.kind);
        let RecordKind::TokenCount { .. } = &record.kind else { continue };
        let Some(total) = first.as_ref() else { continue };
        let Ok(total_usage) = codex_measures(total) else {
            tracker = None;
            broken_epoch = true;
            continue;
        };
        if broken_epoch {
            tracker = Some(RunningTotal::inheriting(total_usage));
            broken_epoch = false;
            continue;
        }
        let prev_total = tracker.as_ref().map_or_else(TokenMeasures::default, RunningTotal::total);
        let current = tracker.get_or_insert_with(RunningTotal::new);
        let Ok(step) = current.observe(&total_usage, None) else {
            tracker = None;
            broken_epoch = true;
            continue;
        };
        let Some(last) = second.as_ref() else { continue };
        let silent = last.input.unwrap_or(0) == 0 && last.output.unwrap_or(0) == 0;
        if silent || !matches!(step.event, CounterEvent::Advanced | CounterEvent::Gap { .. }) {
            continue;
        }
        let Ok(last_usage) = codex_measures(last) else { continue };
        if let Some(excess) = checked_sub_measures(&step.delta, &last_usage)
            && !same_usage(&excess, &TokenMeasures::default())
            && let Some(high) = checked_sub_measures(&total_usage, &last_usage)
        {
            let low = measures_array(&prev_total);
            if has_history_base && low == [0; 5] {
                continue;
            }
            windows.push(RollbackWindow { low, high: measures_array(&high) });
        }
    }
    windows.shrink_to_fit();
    windows
}

fn can_emit_observation(kind: &RecordKind) -> bool {
    matches!(
        kind,
        RecordKind::UsageRecord(_) | RecordKind::Compacted(_) | RecordKind::TokenCount { .. }
    )
}

fn turn_digests(records: &[ParsedRecord], strings: &Strings) -> Vec<TurnDigest> {
    let mut turns: Vec<TurnDigest> = records
        .iter()
        .filter_map(|record| match record.kind {
            RecordKind::TurnContext { turn_id, .. } => {
                turn_id.map(|turn| turn_digest(strings.resolve(turn)))
            }
            RecordKind::SessionMeta { .. }
            | RecordKind::UsageRecord(_)
            | RecordKind::Compacted(_)
            | RecordKind::TokenCount { .. }
            | RecordKind::ThreadSettingsApplied { .. } => None,
        })
        .collect();
    turns.shrink_to_fit();
    turns
}

/// Outcome of resolving a `turn_context` with `turn_id` while inside a foreign copied
/// prefix (`uro-r8si`).
enum ForeignTurn {
    /// The turn belongs to `thread` (still inside the copied prefix).
    Copied(Sym),
    /// `thread` is an enclosing foreign thread whose turns were not discovered, so the
    /// prefix cannot be proven ended.
    Unknown(Sym),
    /// Every enclosing foreign thread (and the direct parent, when known) is discovered
    /// and never recorded this turn: the copied prefix has ended.
    Own,
}

fn resolve_foreign_turn(
    foreign_stack: &mut Vec<Sym>,
    active_thread: Sym,
    parent_thread: Option<Sym>,
    turn: Sym,
    strings: &Strings,
    known_turns: &KnownTurns,
) -> ForeignTurn {
    let digest = turn_digest(strings.resolve(turn));
    if foreign_stack.last() != Some(&active_thread) {
        foreign_stack.push(active_thread);
    }
    while let Some(&candidate) = foreign_stack.last() {
        let name = strings.resolve(candidate);
        let Some(turns) = known_turns.get(name) else {
            return ForeignTurn::Unknown(candidate);
        };
        if turns.contains(&digest) {
            return ForeignTurn::Copied(candidate);
        }
        foreign_stack.pop();
    }
    if let Some(parent) = parent_thread {
        let Some(turns) = known_turns.get(strings.resolve(parent)) else {
            foreign_stack.push(parent);
            return ForeignTurn::Unknown(parent);
        };
        if turns.contains(&digest) {
            foreign_stack.push(parent);
            return ForeignTurn::Copied(parent);
        }
    }
    ForeignTurn::Own
}

/// An interned string: its position in its rollout's string table, plus one.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Sym(NonZeroU32);

impl Sym {
    fn index(self) -> usize {
        usize::try_from(self.0.get()).map_or(usize::MAX, |position| position.saturating_sub(1))
    }
}

/// The strings one rollout's records name, each stored once in one buffer.
///
/// Symbols from one table compare equal exactly when their strings do.
#[derive(Debug, Default)]
struct Strings {
    text: String,
    /// Where each symbol's text ends; each starts where the previous one ends.
    ends: Vec<usize>,
}

impl DeepSize for Strings {
    fn heap(&self) -> u64 {
        let Self { text, ends } = self;
        text.heap().saturating_add(ends.heap())
    }
}

impl Strings {
    fn resolve(&self, sym: Sym) -> &str {
        let index = sym.index();
        let start = index.checked_sub(1).map_or(0, |previous| self.ends[previous]);
        &self.text[start..self.ends[index]]
    }
}

/// A rollout's string table while it decodes, with the index that finds a string's symbol.
#[derive(Default)]
struct Interner {
    strings: Strings,
    hasher: RandomState,
    /// The latest symbol with each text hash.
    latest: HashMap<u64, Sym>,
    /// For each symbol, the previous symbol with the same text hash.
    earlier: Vec<Option<Sym>>,
}

impl Interner {
    fn intern(&mut self, text: &str) -> Sym {
        let hash = self.hasher.hash_one(text);
        let mut candidate = self.latest.get(&hash).copied();
        while let Some(sym) = candidate {
            if self.strings.resolve(sym) == text {
                return sym;
            }
            candidate = self.earlier[sym.index()];
        }
        self.strings.text.push_str(text);
        self.strings.ends.push(self.strings.text.len());
        let sym = u32::try_from(self.strings.ends.len())
            .ok()
            .and_then(NonZeroU32::new)
            .map(Sym)
            .expect("a rollout names fewer than 2^32 distinct strings");
        self.earlier.push(self.latest.insert(hash, sym));
        sym
    }

    fn intern_some(&mut self, text: Option<&str>) -> Option<Sym> {
        text.map(|text| self.intern(text))
    }

    /// The finished table, without its index.
    fn finish(self) -> Strings {
        let mut strings = self.strings;
        strings.text.shrink_to_fit();
        strings.ends.shrink_to_fit();
        strings
    }
}

/// Reads one Codex home, including active, archived and compressed rollouts.
pub fn ingest_root(root: &Path) -> Result<Ingested, AdapterError> {
    ingest_roots(&[root.to_owned()], true)
}

/// Reads Codex homes selected by discovery.
///
/// Missing variable- or flag-selected homes are errors; missing conventional defaults
/// are skipped.
pub fn ingest_roots(roots: &[PathBuf], missing_is_error: bool) -> Result<Ingested, AdapterError> {
    let rollout_roots = rollout_roots(roots);
    let discovery = discover(&rollout_roots);
    ingest_discovery(discovery, missing_is_error)
}

/// Reads a previously discovered set of Codex rollouts.
///
/// Callers that need exact session selection can filter `discovery.sources` before
/// invoking this function, avoiding a second walk and full ingestion of unrelated
/// rollouts while preserving paired plain/compressed representations. Rollouts decode on
/// the [default worker bound](default_workers).
pub fn ingest_discovery(
    discovery: Discovery,
    missing_is_error: bool,
) -> Result<Ingested, AdapterError> {
    ingest_discovery_with_workers(discovery, missing_is_error, default_workers())
}

/// Reads discovered Codex rollouts on at most `workers` threads.
///
/// Each rollout decodes independently, and the results merge in discovery order before
/// normalization, so the result is the same for every worker count. A failure returns
/// the error of the first failing rollout in discovery order, as a sequential read does.
/// Exhausting the shared admission budget instead aborts the invocation with a capacity
/// error, taking precedence over errors from sources interrupted by that refusal.
pub fn ingest_discovery_with_workers(
    discovery: Discovery,
    missing_is_error: bool,
    workers: NonZeroUsize,
) -> Result<Ingested, AdapterError> {
    ingest_discovery_with_capacity(
        discovery,
        missing_is_error,
        workers,
        &ObservationCapacity::default(),
    )
}

/// Reads discovered Codex rollouts with an explicit observation ceiling, under an
/// admission ledger of its own that never refuses bytes.
pub fn ingest_discovery_with_capacity(
    discovery: Discovery,
    missing_is_error: bool,
    workers: NonZeroUsize,
    capacity: &ObservationCapacity,
) -> Result<Ingested, AdapterError> {
    let admission = MemoryAdmission::unlimited().with_row_ceiling(capacity.clone());
    let slot = super::worker_slot(&[&discovery]);
    ingest_discovery_with_admission(
        discovery,
        missing_is_error,
        &Decoding::new(&admission, workers, slot),
    )
}

/// Newest tested Codex CLI version for format-drift warnings (`uro-4z5o`, `uro-83sv`, `uro-jg3a`).
const NEWEST_TESTED_CODEX_VERSION: (u64, u64, u64) = (0, 180, 0);
const NEWEST_TESTED_CODEX_LABEL: &str = "0.180.0";

/// Reads discovered Codex rollouts under the invocation's admission ledger.
///
/// The decode checkpoint charges the worker slots and releases the coordinating slot;
/// rollouts then decode on `min(workers, slots)` threads, each read under the ledger.
/// Each retained record is charged before it is pushed: the record, κ when it bears a
/// request, its payloads and limit rows; each rollout's source rows and the rows its
/// thread adds to later phases are charged before its worker returns it, and a rollout
/// observed on its worker charges what observing it builds. New process interns are
/// charged to the ledger on every thread that decodes or normalizes. The construction
/// checkpoint then replaces decode's charges with an estimate from exact counts,
/// reconciliation checkpoints before the key graph, at `Order` and once observations are
/// released, and the commit holds what the ledger retains ([`super::Retained`]).
///
/// A refusal returns [`AdapterError::Capacity`], or, for the row ceiling,
/// [`crate::ledger::reconcile::ReconcileError::CapacityExceeded`].
pub fn ingest_discovery_with_admission(
    discovery: Discovery,
    missing_is_error: bool,
    decoding: &Decoding<'_>,
) -> Result<Ingested, AdapterError> {
    let mut dangling_roots: Vec<PathBuf> = Vec::new();
    for root in &discovery.missing_roots {
        // A dangling symlink (e.g., `archived_sessions` pointing at an unmounted volume)
        // degrades to a coverage gap and diagnostic (`uro-a1tn`, `uro-svyd`) instead of
        // aborting, while a truly nonexistent explicit root still errors.
        if std::fs::symlink_metadata(root).is_ok_and(|meta| meta.file_type().is_symlink()) {
            dangling_roots.push(root.clone());
        } else if missing_is_error {
            return Err(AdapterError::MissingRoot(root.clone()));
        }
    }
    let (unreadable_diag, unreadable_gaps) =
        super::unreadable_path_losses(&discovery.unreadable, "Codex");

    let active_decoding =
        if discovery.sources.is_empty() { decoding.without_progress() } else { *decoding };
    let decoding = &active_decoding;
    let threads = decoding.begin(Agent::Codex, discovery.sources.len())?;
    let thread_ids = Arc::new(thread_ids_from_locators(
        discovery.sources.iter().map(|source| source.locator.as_str()),
    )?);
    let decoded = try_read_in_parallel(
        &discovery.sources,
        threads,
        |source| source_weight(&source.files),
        |source| -> Result<(ManifestEntry, DecodedRollout), AdapterError> {
            let result = decode_rollout(source, &thread_ids, decoding)?;
            decoding.record_decoded(&result.0);
            Ok(result)
        },
    );
    if let Some(refusal) = decoding.admission.refusal() {
        return Err(refusal.into());
    }
    let decoded = decoded?;
    decoding.charge_shared_versions(decoded.iter().map(|(_, rollout)| match rollout {
        DecodedRollout::Observed(observed) => {
            (observed.id.as_ref(), observed.metas.cli_version.as_deref())
        }
        DecodedRollout::Pending(source) => {
            (source.id.as_ref(), source.metas.cli_version.as_deref())
        }
    }))?;
    // Sized once, as each source's rows were charged: `unzip` would reserve at least four
    // rows, the standard minimum capacity, for fewer sources.
    let mut entries = Vec::with_capacity(decoded.len());
    let mut rollouts = Vec::with_capacity(decoded.len());
    for (entry, rollout) in decoded {
        entries.push(entry);
        rollouts.push(rollout);
    }
    let manifest = SnapshotManifest { entries, skipped_links: discovery.skipped_links };

    // The coordinating thread interns as it observes waiting rollouts and reconciles.
    let thread_ids = Arc::unwrap_or_clone(thread_ids);
    decoding.admission.scope(|| {
        normalize(
            rollouts,
            manifest,
            thread_ids,
            decoding,
            &dangling_roots,
            unreadable_diag,
            unreadable_gaps,
        )
    })
}

/// Reads one rollout, independently of every other source, and charges its source rows
/// and the rows its thread adds to normalization and every later phase.
fn decode_source(
    source: &DiscoveredSource,
    decoding: &Decoding<'_>,
) -> Result<(ManifestEntry, ParsedSource), AdapterError> {
    let admission = decoding.admission;
    let rollout = rollout_name(&source.locator);
    let stable_locator = format!("{}/{}", rollout.thread_id, rollout.rollout_id);
    let spec = SourceSpec {
        environment: "local",
        dialect: DIALECT,
        locator: &stable_locator,
        stable_locator: true,
    };
    let path = source
        .files
        .primary()
        .map_or_else(|| source.root.join(&source.locator), |(path, _)| path.to_owned());
    decoding.charge(Component::Payloads, SourceDecoder::charge_new(&rollout.thread_id), &path)?;
    let mut decoder = SourceDecoder::new(&rollout.thread_id);
    let entry = read_source(&spec, &source.files, &ReadOptions::default(), admission, |raw| {
        decoder.decode_with_admission(raw, Some(admission))
    })
    .map_err(|source| AdapterError::Read { path: path.clone(), source })?;
    let mut parsed = decoder.finish();
    parsed.id = entry.source.as_ref().map(|source| source.id.clone());
    // The locator diagnostics name.
    decoding.charge(Component::Payloads, model::allocation(count(source.locator.len())), &path)?;
    parsed.locator.clone_from(&source.locator);
    decoding.charge_source_rows(&entry, parsed.metas.cli_version.as_deref(), &path)?;
    parsed.rows = normalized_rows(&parsed, &entry)?;
    decoding.charge(Component::Sources, parsed.rows, &path)?;
    Ok((entry, parsed))
}

/// The quoted type tokens a relevant rollout record must contain: a record is relevant only
/// when its `type`, or an `event_msg` payload's `type`, is one of these strings.
const RELEVANT_TYPE_TOKENS: [&[u8]; 6] = [
    b"\"session_meta\"",
    b"\"turn_context\"",
    b"\"token_usage_record\"",
    b"\"compacted\"",
    b"\"token_count\"",
    b"\"thread_settings_applied\"",
];

/// Whether a line can be a relevant record. A `false` answer is exact for records whose
/// type strings are written without escapes, as Codex writes them.
fn may_be_relevant(bytes: &[u8]) -> bool {
    RELEVANT_TYPE_TOKENS.iter().any(|token| memchr::memmem::find(bytes, token).is_some())
}

/// The state of one rollout while its lines decode.
struct SourceDecoder {
    id: Option<AnalyticalId>,
    file_thread: Sym,
    interner: Interner,
    counts: Vec<u8>,
    records: Vec<ParsedRecord>,
    metas: SourceMetas,
    /// Lines skipped since the last record.
    skipped: u64,
    last_limits: Option<Arc<RateLimits>>,
    observation_slots: usize,
    /// The limit rows charged so far: one per window of each distinct snapshot.
    limit_rows: u64,
    /// The `turn_context` records decoded so far.
    turn_contexts: u64,
}

/// What a rollout's decoder held before a line, so the line is charged what it added.
struct Footprint {
    text: usize,
    symbols: usize,
    counts: usize,
    metas: u64,
    limits: Option<Arc<RateLimits>>,
}

impl SourceDecoder {
    fn new(file_thread: &str) -> Self {
        let mut interner = Interner::default();
        let file_thread = interner.intern(file_thread);
        Self {
            id: None,
            file_thread,
            interner,
            counts: Vec::new(),
            records: Vec::new(),
            metas: SourceMetas::default(),
            skipped: 0,
            last_limits: None,
            observation_slots: 0,
            limit_rows: 0,
            turn_contexts: 0,
        }
    }

    /// What a decoder for a rollout of `file_thread` holds before its first line: its
    /// string table, with the thread's symbol.
    fn charge_new(file_thread: &str) -> u64 {
        charges::STRING_TABLE + 3 * count(file_thread.len()) + charges::SYMBOL
    }

    fn finish(self) -> ParsedSource {
        let Self {
            id,
            file_thread,
            interner,
            mut counts,
            mut records,
            metas,
            skipped,
            observation_slots,
            limit_rows,
            ..
        } = self;
        // Decoding grows the buffers by doubling; release the unused tails before the
        // records wait for the other rollouts.
        counts.shrink_to_fit();
        records.shrink_to_fit();
        let counter_scope = classify_counters(&mut records, &counts, &metas, file_thread);
        let strings = interner.finish();
        let turns = turn_digests(&records, &strings);
        let has_history_base = metas.own.as_deref().is_some_and(|(meta, _)| meta.history_base);
        let rollback_windows = if metas.root == Some(true) {
            counter_rollback_windows(&records, &counts, has_history_base)
        } else {
            Vec::new()
        };
        ParsedSource {
            id,
            file_thread,
            locator: String::new(),
            strings,
            counts,
            records,
            metas,
            trailing_skipped: skipped,
            counter_scope,
            observation_slots,
            turns,
            rollback_windows,
            limit_rows,
            rows: 0,
        }
    }

    fn skip(&mut self) -> RecordDisposition {
        self.skipped = self.skipped.saturating_add(1);
        RecordDisposition::Skipped
    }

    #[cfg(test)]
    fn decode(&mut self, raw: &RawRecord<'_>) -> RecordDisposition {
        self.decode_with_admission(raw, None)
    }

    fn decode_with_admission(
        &mut self,
        raw: &RawRecord<'_>,
        admission: Option<&MemoryAdmission>,
    ) -> RecordDisposition {
        if admission.is_some_and(MemoryAdmission::stopped) {
            return RecordDisposition::Stop;
        }
        if !may_be_relevant(raw.bytes) {
            // Validate without building a document: most rollout lines are content the
            // adapter skips, and allocating a JSON tree for each one only fragments the heap.
            return if validate_record(raw.bytes).is_ok() {
                self.skip()
            } else {
                RecordDisposition::Malformed
            };
        }
        let Ok(line) = Line::read(raw.bytes) else {
            return RecordDisposition::Malformed;
        };
        let before = self.footprint();
        let Some(kind) = self.record_kind(line.record_type, line.payload, raw.evidence) else {
            return self.skip();
        };
        // A new process intern the record named stops the invocation when it is refused.
        if admission.is_some_and(MemoryAdmission::stopped) {
            return RecordDisposition::Stop;
        }
        let request_bearing = match &kind {
            RecordKind::UsageRecord(_) => true,
            RecordKind::Compacted(latest) => latest.is_some(),
            RecordKind::TokenCount { usage, .. } => usage.0 != 0,
            RecordKind::SessionMeta { .. }
            | RecordKind::TurnContext { .. }
            | RecordKind::ThreadSettingsApplied { .. } => false,
        };
        if request_bearing && admission.is_some_and(|budget| !budget.reserve_row(Agent::Codex)) {
            return RecordDisposition::Stop;
        }
        if let Some(admission) = admission
            && !self.charge(admission, &kind, request_bearing, &before)
        {
            return RecordDisposition::Stop;
        }
        // The `src-` ID lives on the manifest entry; evidence carries a local index.
        if can_emit_observation(&kind) {
            self.observation_slots = self.observation_slots.saturating_add(1);
        }
        self.records.push(ParsedRecord {
            offset: raw.evidence.offset,
            length: u64::from(raw.evidence.length),
            skipped_before: std::mem::take(&mut self.skipped),
            line: u32::try_from(raw.line).unwrap_or(u32::MAX),
            ordinal: line.ordinal,
            timestamp: line
                .timestamp
                .as_deref()
                .and_then(|timestamp| parse_timestamp(timestamp).ok())
                .map(CompactTimestamp::from),
            kind,
        });
        RecordDisposition::Decoded
    }

    fn footprint(&self) -> Footprint {
        Footprint {
            text: self.interner.strings.text.len(),
            symbols: self.interner.strings.ends.len(),
            counts: self.counts.len(),
            metas: self.metas.heap(),
            limits: self.last_limits.clone(),
        }
    }

    /// Charges a decoded record before it is retained (scalable-ingestion plan, "Phases and
    /// Checkpoints"): the record, κ when it bears a request, and its payloads, which are the
    /// strings and counts it added to its rollout's tables, the session metadata it set, its
    /// settings snapshot, its turn state, a thread pricing entry, and a distinct rate-limit
    /// snapshot with its limit rows. The strings and counts were added while the line was
    /// read, so they are charged just after, within the line's own need. `false` when
    /// admission refuses.
    fn charge(
        &mut self,
        admission: &MemoryAdmission,
        kind: &RecordKind,
        request_bearing: bool,
        before: &Footprint,
    ) -> bool {
        let records = model::decoded_record(Agent::Codex)
            + if self.records.is_empty() { charges::RECORDS } else { 0 };
        let kappa = if request_bearing { model::kappa(Agent::Codex) } else { 0 };
        let strings = &self.interner.strings;
        let counts_base =
            if before.counts == 0 && !self.counts.is_empty() { charges::COUNTS } else { 0 };
        let mut payloads = 3 * count(strings.text.len().saturating_sub(before.text))
            + charges::SYMBOL * count(strings.ends.len().saturating_sub(before.symbols))
            + 3 * count(self.counts.len().saturating_sub(before.counts))
            + counts_base
            + self.metas.heap().saturating_sub(before.metas);
        let mut limits = 0;
        match kind {
            RecordKind::TurnContext { .. } => {
                payloads += model::CODEX_TURN_STATE
                    + if self.turn_contexts == 0 { charges::ROOT_TURNS } else { 0 };
                self.turn_contexts += 1;
            }
            RecordKind::SessionMeta { provider, .. } => {
                if provider.is_some() {
                    payloads += charges::PRICING_ENTRY;
                }
            }
            RecordKind::ThreadSettingsApplied { settings, .. } => {
                if settings.is_some() {
                    payloads += charges::SETTINGS + charges::PRICING_ENTRY;
                }
            }
            RecordKind::TokenCount { limits: Some(snapshot), .. } => {
                let shared =
                    before.limits.as_ref().is_some_and(|previous| Arc::ptr_eq(previous, snapshot));
                if !shared {
                    let rows = count(snapshot.windows.len());
                    payloads += charges::SNAPSHOT + snapshot.heap();
                    limits += rows * model::limit_row();
                    self.limit_rows += rows;
                }
            }
            RecordKind::TokenCount { limits: None, .. }
            | RecordKind::UsageRecord(_)
            | RecordKind::Compacted(_) => {}
        }
        [
            (Component::Records, records),
            (Component::Kappa, kappa),
            (Component::Payloads, payloads),
            (Component::Limits, limits),
        ]
        .into_iter()
        .all(|(component, bytes)| bytes == 0 || admission.charge(component, bytes))
    }

    /// The accounting fields of a relevant record, or `None` for a record the adapter skips.
    fn record_kind(
        &mut self,
        record_type: RecordType,
        payload: Payload<'_>,
        evidence: &EvidenceRef,
    ) -> Option<RecordKind> {
        match record_type {
            RecordType::SessionMeta => Some(self.session_meta(payload, evidence)),
            RecordType::TurnContext => Some(RecordKind::TurnContext {
                turn_id: self.interner.intern_some(payload.turn_id.as_deref()),
                model: payload.model.as_deref().map(Name::new),
                effort: payload.effort.as_deref().map(Name::new),
            }),
            RecordType::TokenUsageRecord => Some(RecordKind::UsageRecord(
                self.usage_record(&payload.usage_record, payload.turn_id.as_deref()),
            )),
            RecordType::Compacted => Some(RecordKind::Compacted(
                payload
                    .latest_token_usage_record
                    .as_ref()
                    .map(|latest| self.usage_record(latest, latest.turn_id.as_deref())),
            )),
            RecordType::EventMsg => match payload.event_type {
                EventType::ThreadSettingsApplied => Some(RecordKind::ThreadSettingsApplied {
                    thread_id: self.interner.intern_some(payload.usage_record.thread_id.as_deref()),
                    settings: payload.thread_settings.as_ref().map(|settings| {
                        Box::new(SettingsSnapshot {
                            service_tier: settings.service_tier.as_deref().map(Name::new),
                            provider: settings.model_provider_id.as_deref().map(Name::new),
                        })
                    }),
                }),
                EventType::TokenCount => {
                    let mut usage = UsageMask::default();
                    pack_usage(&mut self.counts, &mut usage, 0, payload.total_token_usage);
                    pack_usage(&mut self.counts, &mut usage, 1, payload.last_token_usage);
                    Some(RecordKind::TokenCount {
                        usage,
                        limits: rate_limits(payload.rate_limits, &mut self.last_limits),
                        role: CounterRole::Counted,
                    })
                }
                EventType::Other => None,
            },
            RecordType::Other => None,
        }
    }

    fn usage_record(&mut self, fields: &UsageFields<'_>, turn_id: Option<&str>) -> UsageRecord {
        let mut usage = UsageMask::default();
        pack_usage(&mut self.counts, &mut usage, 0, fields.usage);
        UsageRecord {
            thread_id: self.interner.intern_some(fields.thread_id.as_deref()),
            response_id: self.interner.intern_some(fields.response_id.as_deref()),
            turn: self.interner.intern_some(turn_id.or(fields.root_turn_id.as_deref())),
            usage,
        }
    }

    fn session_meta(&mut self, payload: Payload<'_>, evidence: &EvidenceRef) -> RecordKind {
        let id = self.interner.intern_some(payload.id.as_deref());
        let provider = payload.model_provider.as_deref().map(Name::new);
        let own = id == Some(self.file_thread);
        if self.metas.cli_version.is_none() {
            self.metas.cli_version = payload.cli_version.map(Cow::into_owned);
        }
        self.metas.lineage |= !own
            || payload.parent_thread_id.is_some()
            || payload.spawn_parent.is_some()
            || payload.forked_from_id.is_some()
            || !matches!(payload.subagent_history_start_ordinal, HistoryBoundary::Missing);
        if self.metas.root.is_none() {
            self.metas.root = Some(
                own && payload.parent_thread_id.is_none()
                    && payload.spawn_parent.is_none()
                    && payload.forked_from_id.is_none(),
            );
        }
        if !own {
            self.metas.foreign |= id.is_some();
        } else if self.metas.own.is_none() {
            let meta = SessionMeta {
                source: payload.source.map(Cow::into_owned),
                thread_source: payload.thread_source.map(Cow::into_owned),
                project: payload
                    .cwd
                    .as_deref()
                    .and_then(super::project_name_from_cwd)
                    .map(str::to_owned),
                parent_thread_id: payload
                    .parent_thread_id
                    .or(payload.spawn_parent)
                    .map(Cow::into_owned),
                forked_from_id: payload.forked_from_id.map(Cow::into_owned),
                subagent_history_start_ordinal: payload.subagent_history_start_ordinal,
                paginated: payload.history_mode.as_deref() == Some("paginated"),
                history_base: payload.history_base,
                subagent_source: payload.subagent_source,
            };
            self.metas.parent_sym = meta.parent().map(|parent| self.interner.intern(parent));
            self.metas.own = Some(Box::new((meta, *evidence)));
        }
        RecordKind::SessionMeta { id, provider }
    }
}

/// A token count's `rate_limits` object, sharing the previous snapshot when identical.
fn rate_limits(
    rate_limits: Option<DecodedLimits>,
    last: &mut Option<Arc<RateLimits>>,
) -> Option<Arc<RateLimits>> {
    let decoded = rate_limits?;
    if let Some(previous) = last.as_ref().filter(|previous| previous.native == decoded.native) {
        return Some(Arc::clone(previous));
    }
    let limits = Arc::new(RateLimits {
        limit_name: decoded.limit_name,
        windows: decoded.windows,
        native: decoded.native,
    });
    *last = Some(Arc::clone(&limits));
    Some(limits)
}

/// Reads one rollout line's fields as decoding reads a line that may be relevant, building
/// no document; `false` when the line is not a valid JSON document.
///
/// Decoding does more with the fields; this is the parse alone, whose heap beside a long
/// line the admission model-bound harness measures. It is not part of the supported API.
#[doc(hidden)]
pub fn read_line_fields(line: &[u8]) -> bool {
    Line::read(line).is_ok()
}

/// Expands Codex homes to the rollout directories the adapter actually reads.
///
/// A root without the standard home layout is kept as-is so an explicit directory of
/// rollout files remains a valid source.
pub fn rollout_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut expanded = Vec::new();
    for root in roots {
        let candidates = [root.join("sessions"), root.join("archived_sessions")];
        let mut found_layout = false;
        for candidate in candidates {
            // Keep dangling symlinks (e.g., an unmounted archive volume) so discovery
            // reports them as a gap instead of silently dropping them (`uro-a1tn`), without
            // misclassifying stray regular files named `sessions`/`archived_sessions`.
            if candidate.is_dir()
                || std::fs::symlink_metadata(&candidate)
                    .is_ok_and(|meta| meta.file_type().is_symlink())
            {
                expanded.push(candidate);
                found_layout = true;
            }
        }
        if !found_layout {
            expanded.push(root.clone());
        }
    }
    expanded
}

/// The discovery metadata a Codex ingest of `discovery` holds until it commits
/// (scalable-ingestion plan, "Reservation Model"): the discovery itself and the map of each
/// rollout's thread ID to its analytical ID, built from the locators before decode, an
/// entry per rollout as an upper bound.
pub fn discovery_heap(discovery: &Discovery) -> u64 {
    use model::{allocation, arc, btree_entry, btree_node, sizes};
    let string = count(size_of::<String>());
    let entries = discovery.sources.iter().fold(0, |total: u64, source| {
        let thread = rollout_name(&source.locator).thread_id;
        total
            .saturating_add(btree_entry(string, sizes::ID))
            .saturating_add(allocation(count(thread.len())))
    });
    discovery
        .heap()
        .saturating_add(arc(count(size_of::<BTreeMap<String, AnalyticalId>>())))
        .saturating_add(btree_node(string, sizes::ID))
        .saturating_add(entries)
}

fn thread_ids_from_locators<'a>(
    locators: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, AnalyticalId>, AdapterError> {
    let mut ids = BTreeMap::new();
    for locator in locators {
        let native = rollout_name(locator).thread_id;
        if let std::collections::btree_map::Entry::Vacant(slot) = ids.entry(native) {
            let identity = thread_identity(slot.key())?;
            slot.insert(identity.id);
        }
    }
    Ok(ids)
}

/// Which of a rollout's `token_count` events the cumulative-counter rules account for.
///
/// From `rust-v0.153.0` Codex writes a `token_usage_record` for each response that
/// reports usage, beside the `token_count` it still writes for that response: the record
/// first, then the counter. Any rollout — root, fork, or subagent — can also hold
/// counter-only usage beside its usage records: a session that a release before 0.153
/// started and a later one resumed, or one that an earlier release appended turns to after
/// a later one wrote it (`uro-r8si`). [`classify_counters`] decides the [`CounterRole`] of
/// each of its counters once, when it decodes; non-root mixed rollouts wait for
/// `normalize` so [`observe_parsed_source`] has [`ParentEvidence`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CounterScope {
    /// Every one: the rollout has no `token_usage_record`.
    All,
    /// None: the rollout has usage records, and every usage-event counter is the twin of
    /// an adjacent same-thread usage record.
    Direct,
    /// Those whose role is [`CounterRole::Counted`]: the rollout has usage records, and at
    /// least one usage-event counter reports usage that no adjacent same-thread usage
    /// record reports.
    Mixed,
}

/// How the accounting treats one `token_count` of a rollout with usage records.
///
/// A counter is a *usage event* when its total differs from the previous counter's and
/// its `last_token_usage` reports input or output; a usage record is always one. Read in
/// order, a usage-event counter is the twin of the adjacent same-thread usage record just
/// before it (the order Codex writes) or, failing that, of the one just after it (the
/// reverse order, accepted too), when that record has exactly the counter's usage, no
/// earlier counter took it, and no `turn_context`, `session_meta`, thread-naming
/// `thread_settings_applied`, `compacted` record, or declared history boundary lies
/// between them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum CounterRole {
    /// The cumulative-counter rules account for it: every counter of a rollout without
    /// usage records; in a rollout with them, a usage-event counter that is not a twin,
    /// and a counter that reports no new usage after one (or before the first usage event
    /// in its thread segment, when that is one).
    #[default]
    Counted,
    /// The twin of an adjacent same-thread usage record, which accounts for its response.
    Twin,
    /// A counter that reports no new usage after a usage record or a twin, or before the
    /// first usage event in its thread segment when that is one.
    Covered,
}

/// The previous usage event while [`classify_counters`] reads a rollout.
#[derive(Clone, Copy)]
enum UsageEvent {
    /// A usage record with its usage, thread (when known), and whether a counter already
    /// took it as its twin.
    Record { usage: Option<CodexUsage>, thread: Option<Sym>, taken: bool },
    /// A usage-event counter, its last usage, active thread (when known), current turn ID
    /// (when opened by a `turn_context`), whether the active thread was explicitly set
    /// since the latest `turn_context`, and whether it is a twin.
    Counter {
        index: usize,
        last: CodexUsage,
        thread: Option<Sym>,
        turn: Option<Sym>,
        explicit: bool,
        twin: bool,
    },
}

fn threads_compatible(left: Option<Sym>, right: Option<Sym>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

/// Whether a `token_count` with this `total` and `last` usage is a usage event, given the
/// previous counter's total.
fn is_usage_event(
    total: Option<&CodexUsage>,
    last: Option<&CodexUsage>,
    previous_total: Option<&CodexUsage>,
) -> bool {
    total.is_some()
        && total != previous_total
        && last.is_some_and(|last| last.input.unwrap_or(0) > 0 || last.output.unwrap_or(0) > 0)
}

/// Whether a rollout cannot hold another thread's history, so every counter and usage
/// record in it is its own thread's: every `session_meta` names its own thread, with
/// neither a parent (top-level or nested `source.subagent.thread_spawn.parent_thread_id`)
/// nor a fork origin and no `subagent_history_start_ordinal`, and no
/// `thread_settings_applied` or usage record names another thread.
fn is_root_rollout(metas: &SourceMetas, records: &[ParsedRecord], file_thread: Sym) -> bool {
    !metas.lineage
        && records.iter().all(|record| match record.kind {
            RecordKind::ThreadSettingsApplied { thread_id, .. } => {
                thread_id.is_none_or(|thread| thread == file_thread)
            }
            RecordKind::UsageRecord(usage) => {
                usage.thread_id.is_none_or(|thread| thread == file_thread)
            }
            RecordKind::SessionMeta { .. }
            | RecordKind::TurnContext { .. }
            | RecordKind::Compacted(_)
            | RecordKind::TokenCount { .. } => true,
        })
}

/// Sets the role of the `token_count` at `index`.
fn set_role(records: &mut [ParsedRecord], index: usize, role: CounterRole) {
    if let Some(ParsedRecord { kind: RecordKind::TokenCount { role: slot, .. }, .. }) =
        records.get_mut(index)
    {
        *slot = role;
    }
}

/// Decides which counters the counter rules account for, and, in any rollout with usage
/// records, each counter's [`CounterRole`] (`uro-r8si`). Twin pairing stays strictly within
/// the same thread and turn/segment, never crossing `turn_context`, `session_meta`,
/// thread-naming `thread_settings_applied`, `compacted`, or a declared history boundary.
fn classify_counters(
    records: &mut [ParsedRecord],
    counts: &[u8],
    metas: &SourceMetas,
    file_thread: Sym,
) -> CounterScope {
    if !records.iter().any(|record| matches!(record.kind, RecordKind::UsageRecord(_))) {
        return CounterScope::All;
    }
    let boundary = NativeBoundary::of(metas.own.as_deref().map(|(meta, _)| meta));
    let mut at_or_past_boundary = false;
    // Twins, pairing each counter with an untaken record next to it within its turn and
    // thread, the one before it first. A counter that reports no new usage is provisionally
    // `Covered`.
    let mut reader = CountReader::new(counts);
    let mut previous_total = None;
    let mut previous = None;
    let mut turn_owner: Option<Sym> = None;
    let mut current_turn: Option<Sym> = None;
    let mut explicit_in_turn = false;
    for index in 0..records.len() {
        if let NativeBoundary::At(ordinal) = boundary
            && !at_or_past_boundary
            && records[index].ordinal.is_some_and(|current| current >= ordinal)
        {
            at_or_past_boundary = true;
            previous = None;
            turn_owner = Some(file_thread);
            current_turn = None;
            explicit_in_turn = true;
        }
        let [first, second] = reader.record(&records[index].kind);
        match records[index].kind {
            RecordKind::UsageRecord(usage) => {
                let record_thread = usage.thread_id;
                let taken = match previous {
                    Some(UsageEvent::Counter {
                        index: counter,
                        last,
                        thread: counter_thread,
                        turn: counter_turn,
                        explicit: counter_explicit,
                        twin: false,
                    }) if (threads_compatible(counter_thread, record_thread)
                        || (!counter_explicit
                            && counter_turn.is_some()
                            && usage.turn == counter_turn))
                        && first.is_some_and(|usage| same_counts(&usage, &last)) =>
                    {
                        set_role(records, counter, CounterRole::Twin);
                        true
                    }
                    Some(UsageEvent::Record { .. } | UsageEvent::Counter { .. }) | None => false,
                };
                if let Some(thread) = record_thread {
                    turn_owner = Some(thread);
                    explicit_in_turn = true;
                }
                previous = Some(UsageEvent::Record {
                    usage: first,
                    thread: record_thread.or(turn_owner),
                    taken,
                });
            }
            RecordKind::TokenCount { .. } => {
                let event =
                    is_usage_event(first.as_ref(), second.as_ref(), previous_total.as_ref());
                if first.is_some() {
                    previous_total = first;
                }
                let (true, Some(last)) = (event, second) else {
                    set_role(records, index, CounterRole::Covered);
                    continue;
                };
                let twin = matches!(
                    previous,
                    Some(UsageEvent::Record {
                        usage: Some(usage),
                        thread: record_thread,
                        taken: false,
                    }) if threads_compatible(record_thread, turn_owner)
                        && same_counts(&usage, &last)
                );
                if twin {
                    set_role(records, index, CounterRole::Twin);
                }
                previous = Some(UsageEvent::Counter {
                    index,
                    last,
                    thread: turn_owner,
                    turn: current_turn,
                    explicit: explicit_in_turn,
                    twin,
                });
            }
            // Codex writes a turn's `turn_context` before any of its responses, never
            // between a response's record and its counter, so no pair spans one. Preserve
            // `turn_owner` across `turn_context` so a foreign counter in a copied turn
            // never pairs with an own usage record that lacks that turn's ID.
            RecordKind::TurnContext { turn_id, .. } => {
                previous = None;
                current_turn = turn_id;
                explicit_in_turn = false;
            }
            RecordKind::SessionMeta { id, .. } => {
                previous = None;
                turn_owner = id;
                current_turn = None;
                explicit_in_turn = id.is_some();
            }
            RecordKind::ThreadSettingsApplied { thread_id: Some(id), .. } => {
                previous = None;
                turn_owner = Some(id);
                current_turn = None;
                explicit_in_turn = true;
            }
            RecordKind::Compacted(Some(usage)) => {
                previous = None;
                if let Some(thread) = usage.thread_id {
                    turn_owner = Some(thread);
                    explicit_in_turn = true;
                }
            }
            RecordKind::Compacted(None) => {
                previous = None;
            }
            RecordKind::ThreadSettingsApplied { thread_id: None, .. } => {}
        }
    }
    // A counter that reports no new usage follows the nearest usage event before it within
    // the same thread segment, or the first one in that segment when none precedes it.
    let event_role = |kind: &RecordKind| match kind {
        RecordKind::TokenCount { role: CounterRole::Counted, .. } => Some(CounterRole::Counted),
        RecordKind::UsageRecord(_) | RecordKind::TokenCount { role: CounterRole::Twin, .. } => {
            Some(CounterRole::Covered)
        }
        RecordKind::TokenCount { role: CounterRole::Covered, .. }
        | RecordKind::SessionMeta { .. }
        | RecordKind::TurnContext { .. }
        | RecordKind::Compacted(_)
        | RecordKind::ThreadSettingsApplied { .. } => None,
    };
    let mut counted = false;
    let mut seg_start = 0;
    let mut seg_past_boundary = false;
    while seg_start < records.len() {
        if let NativeBoundary::At(ordinal) = boundary
            && records[seg_start].ordinal.is_some_and(|current| current >= ordinal)
        {
            seg_past_boundary = true;
        }
        let mut seg_end = seg_start + 1;
        while seg_end < records.len() {
            let crosses_boundary = matches!(boundary, NativeBoundary::At(ordinal)
                if !seg_past_boundary
                    && records[seg_end].ordinal.is_some_and(|current| current >= ordinal));
            let starts_new_segment = crosses_boundary
                || matches!(
                    records[seg_end].kind,
                    RecordKind::SessionMeta { .. }
                        | RecordKind::ThreadSettingsApplied { thread_id: Some(_), .. }
                );
            if starts_new_segment {
                if crosses_boundary {
                    seg_past_boundary = true;
                }
                break;
            }
            seg_end += 1;
        }
        let segment = &mut records[seg_start..seg_end];
        let mut current = segment
            .iter()
            .find_map(|record| event_role(&record.kind))
            .unwrap_or(CounterRole::Covered);
        for record in segment.iter_mut() {
            if let Some(role) = event_role(&record.kind) {
                counted |= role == CounterRole::Counted;
                current = role;
            } else if let RecordKind::TokenCount { role, .. } = &mut record.kind {
                *role = current;
            }
        }
        seg_start = seg_end;
    }
    if counted { CounterScope::Mixed } else { CounterScope::Direct }
}

/// Whether a bounded-migrated child with a declared boundary and a self-naming `compacted`
/// record before it needs its parent's cumulative totals to discount a verified parent
/// seed from the dropped-response check (`uro-zq65`).
fn needs_seed_parent_totals(source: &ParsedSource) -> bool {
    let own_meta = source.metas.own.as_deref().map(|(meta, _)| meta);
    let boundary = NativeBoundary::of(own_meta);
    own_meta.and_then(SessionMeta::parent).is_some()
        && boundary.is_declared()
        && source.records.iter().any(|record| {
            boundary.precedes(record.ordinal)
                && matches!(
                    record.kind,
                    RecordKind::Compacted(Some(usage)) if usage.thread_id == Some(source.file_thread)
                )
        })
}

/// Whether a decoded rollout must wait for `normalize` so `observe_parsed_source` has
/// [`ParentEvidence`] (`uro-r8si`, `uro-zq65`, `uro-p12c`, `uro-eh0d`).
fn needs_parent_evidence(parsed: &ParsedSource) -> bool {
    if parsed.counter_scope == CounterScope::All {
        return true;
    }
    if parsed.counter_scope == CounterScope::Mixed
        && !is_root_rollout(&parsed.metas, &parsed.records, parsed.file_thread)
    {
        return true;
    }
    needs_seed_parent_totals(parsed)
}

/// Decodes one rollout on its worker, with the worker's new process interns charged to the
/// invocation's ledger, and observes it there unless it waits for every rollout.
fn decode_rollout(
    source: &DiscoveredSource,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    decoding: &Decoding<'_>,
) -> Result<(ManifestEntry, DecodedRollout), AdapterError> {
    decoding.admission.scope(|| {
        let (entry, parsed) = decode_source(source, decoding)?;
        if needs_parent_evidence(&parsed) {
            return Ok((entry, DecodedRollout::Pending(parsed)));
        }
        // What observing it holds beside what its records charged: its thread's name, its
        // own observation vector and the tail a contradicted inference splits off, and the
        // bases and transient scratch of the per-rollout state observation builds.
        let thread = parsed.strings.resolve(parsed.file_thread);
        let observing = model::allocation(count(thread.len()))
            + model::source_observations(count(parsed.observation_slots))
            + charges::OBSERVE_BASES;
        if !decoding.admission.charge(Component::Kappa, observing) {
            return Err(AdapterError::Read {
                path: source.root.join(&source.locator),
                source: crate::sources::reader::SourceReadError::Stopped,
            });
        }
        let observed = observe_to_observed(
            parsed,
            thread_ids,
            &ParentEvidence::default(),
            decoding.admission,
        )?;
        Ok((entry, DecodedRollout::Observed(observed)))
    })
}

/// Where a rollout's own records start, from its own `subagent_history_start_ordinal`, or,
/// in a migrated fork that declares none, from turn evidence alone.
///
/// The boundary places only lines that name no thread: a usage record names the thread
/// that made its request, and that decides its owner wherever it sits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NativeBoundary {
    /// None is declared; ownership follows session headers and settings events.
    Absent,
    /// Lines before this ordinal are inherited history, unless an earlier line names their
    /// owner. A natively created child's inherited prefix never names the child, while
    /// Codex's legacy-to-paginated migration puts the boundary after every line it
    /// migrated, the child's own included.
    At(u64),
    /// The declared value is not an ordinal, so it cannot place any record.
    Invalid,
    /// None is declared, but the rollout may be a legacy user fork whose copied prefix
    /// Codex's legacy-to-paginated migration left unmarked ([`may_be_unmarked_fork`]).
    /// Every line is before an end that no ordinal and no line reaches, so turns, the
    /// parent's totals and lines naming a thread decide where the rollout's own lines
    /// start.
    Unmarked,
}

impl NativeBoundary {
    fn of(meta: Option<&SessionMeta>) -> Self {
        match meta.map(|meta| meta.subagent_history_start_ordinal) {
            None | Some(HistoryBoundary::Missing) => Self::Absent,
            Some(HistoryBoundary::Ordinal(ordinal)) => Self::At(ordinal),
            Some(HistoryBoundary::Invalid) => Self::Invalid,
        }
    }

    /// The boundary a rollout's lines are judged against: the one its own `session_meta`
    /// declares, or [`Self::Unmarked`] for a possible migrated fork whose first counter
    /// `seeded` does not find seeded. Normalization asks before any parent's totals are
    /// known, with a `seeded` that is always false, so it over-approximates the forks whose
    /// parents' totals it collects.
    fn of_rollout(source: &ParsedSource, seeded: impl FnOnce() -> bool) -> Self {
        let meta = source.metas.own.as_deref().map(|(meta, _)| meta);
        match Self::of(meta) {
            Self::Absent
                if meta.is_some_and(|meta| may_be_unmarked_fork(source, meta)) && !seeded() =>
            {
                Self::Unmarked
            }
            boundary @ (Self::Absent | Self::At(_) | Self::Invalid | Self::Unmarked) => boundary,
        }
    }

    /// Whether the rollout's own `session_meta` declares a boundary, valid or not.
    fn is_declared(self) -> bool {
        match self {
            Self::At(_) | Self::Invalid => true,
            Self::Absent | Self::Unmarked => false,
        }
    }

    /// Whether a record at `ordinal` is inherited history before the boundary.
    fn precedes(self, ordinal: Option<u64>) -> bool {
        match self {
            Self::At(boundary) => ordinal.is_some_and(|ordinal| ordinal < boundary),
            Self::Unmarked => true,
            Self::Absent | Self::Invalid => false,
        }
    }

    /// Whether a declared boundary leaves a record at `ordinal` on neither side of it.
    fn cannot_place(self, ordinal: Option<u64>) -> bool {
        match self {
            Self::Absent | Self::Unmarked => false,
            Self::At(_) => ordinal.is_none(),
            Self::Invalid => true,
        }
    }
}

/// Whether a rollout whose own `session_meta` declares no boundary may still hold a copied
/// prefix that nothing marks: a legacy user fork that Codex's legacy-to-paginated
/// migration (from 0.155) rewrote. The migration keeps the fork origin, rewrites the head
/// as paginated with no `history_base` and no boundary, and drops every later
/// `session_meta`, including the copied prefix's header. So it is a counter-only,
/// paginated rollout with a parent link, without another thread's `session_meta`, and
/// without either mark of a rollout that copied nothing:
///
/// - a `history_base`, which a native paginated fork declares when it references its
///   parent's prefix instead of copying it;
/// - a subagent: a `thread_source` of `subagent` or `guardian_review`, or a subagent
///   `source` other than memory consolidation. Codex gives a native paginated subagent
///   that inherits context a boundary, and its migration gives one to every rollout with
///   a subagent `source` or `thread_source`, so such a rollout without one inherited
///   nothing.
///
/// A seeded first counter ([`first_counter_seeded`]) is the third mark; it needs the
/// parent's totals, so [`NativeBoundary::of_rollout`] checks it.
fn may_be_unmarked_fork(source: &ParsedSource, meta: &SessionMeta) -> bool {
    source.counter_scope != CounterScope::Direct
        && !source.metas.foreign
        && meta.paginated
        && meta.parent().is_some()
        && !meta.history_base
        && !meta.subagent_source
        && !matches!(meta.thread_source.as_deref(), Some("subagent" | "guardian_review"))
}

/// Whether the rollout's first counter that reports both a total and a last usage
/// continues a running total from before the rollout's first line: neither its own last
/// usage nor a cumulative total its parent root reported accounts for its total, reading a
/// missing count as 0. A copied prefix starts with a copy of one of its parent's counters,
/// which a root writes from zero, or which a migrated root's rollback planning left
/// carrying a dropped first turn's usage; a native fork's first counter continues the
/// running total Codex seeds from its parent.
fn first_counter_seeded(
    source: &ParsedSource,
    parent_totals: Option<&HashSet<TotalDigest>>,
) -> bool {
    let mut counts = CountReader::new(&source.counts);
    for record in &source.records {
        let [total, last] = counts.record(&record.kind);
        if let (RecordKind::TokenCount { .. }, Some(total), Some(last)) =
            (&record.kind, total, last)
        {
            let silent = last.input.unwrap_or(0) == 0 && last.output.unwrap_or(0) == 0;
            if silent && total.input.unwrap_or(0) == 0 && total.output.unwrap_or(0) == 0 {
                continue;
            }
            return !same_counts(&total, &last)
                && !parent_totals.is_some_and(|totals| totals.contains(&total_digest(&total)));
        }
    }
    false
}

/// What the turns before a declared boundary show about the unnamed lines that no earlier
/// line assigns, in a counter-only rollout that holds no other thread's `session_meta`.
///
/// Codex's migration keeps `turn_context` lines and a child's own turn IDs are its own, so
/// a turn the parent root recorded is copied history, and the first turn it never recorded
/// starts the child's own lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PrefixTurn {
    /// No `turn_context` yet, so nothing places the lines.
    None,
    /// A turn the parent root recorded: the lines are the parent's copy.
    Parent,
    /// A turn the parent's turns cannot place: it has no ID (before `rust-v0.100.0`), or
    /// the parent is not a discovered root.
    Unplaceable,
}

/// Where turn inference started a rollout's own lines before its boundary: the
/// observations and diagnostics built until then, the copied total it continued, and the
/// rollout's saved pricing context so a contradiction restores it (`uro-1uy7`).
struct InferredStart {
    observations: usize,
    diagnostics: usize,
    baseline: Option<TokenMeasures>,
    pricing: Option<PricingContext>,
}

/// Applies a complete `thread_settings_applied` snapshot to `thread`'s pricing context.
fn apply_settings(
    pricing_by_thread: &mut HashMap<Sym, PricingContext>,
    thread: Sym,
    settings: &SettingsSnapshot,
) {
    let context = pricing_by_thread.entry(thread).or_default();
    // Codex writes the whole snapshot and omits the tier when none is selected, so a
    // snapshot without one clears it.
    context.service_tier =
        settings.service_tier.map(|name| ServiceTier { name, basis: TierBasis::ThreadSetting });
    if let Some(provider) = settings.provider {
        context.provider = Some(provider);
    }
}

/// State tracking whether a legacy foreign prefix never proved its end (`uro-v65i`, `uro-q43u`).
#[derive(Default)]
struct ForeignPrefixState {
    pending_unended: UnverifiedUsage,
    unended_turn: bool,
    counter_seen: bool,
}

impl ForeignPrefixState {
    fn clear(&mut self) {
        self.pending_unended = UnverifiedUsage::default();
        self.unended_turn = false;
        self.counter_seen = false;
    }
}

/// Whether a rollout decides the unassigned lines before `boundary` by their turns: a
/// counter-only rollout that holds no other thread's `session_meta`, with a declared
/// ordinal boundary or an unmarked fork's. A native subagent's inherited prefix keeps its
/// parent's header, and Codex's migration drops every one but the rollout's own.
fn infers_prefix_turns(source: &ParsedSource, boundary: NativeBoundary) -> bool {
    source.counter_scope != CounterScope::Direct
        && !source.metas.foreign
        && match boundary {
            NativeBoundary::At(_) | NativeBoundary::Unmarked => true,
            NativeBoundary::Absent | NativeBoundary::Invalid => false,
        }
}

/// Whether two usage objects report the same counts, reading a missing count as 0.
fn same_counts(left: &CodexUsage, right: &CodexUsage) -> bool {
    left.counts()
        .into_iter()
        .zip(right.counts())
        .all(|(left, right)| left.unwrap_or(0) == right.unwrap_or(0))
}

/// Whether `total` reports more of any category than `accounted`.
fn exceeds(total: &TokenMeasures, accounted: &TokenMeasures) -> bool {
    total
        .categories()
        .into_iter()
        .zip(accounted.categories())
        .any(|((_, total), (_, accounted))| total.unwrap_or(0) > accounted.unwrap_or(0))
}

/// Explains a [`DiagnosticCode::CodexHistoryBoundaryUnverified`] without naming a path or
/// any value from the rollout (`uro-akgu`).
const UNVERIFIED_BOUNDARY_DETAIL: &str = concat!(
    "Codex fork-boundary evidence could not prove which usage is this thread's own, so that ",
    "usage is excluded as a coverage gap; check partial rows in `urollup sessions` and ",
    "inspect the rollout's fork boundary metadata (when present), turn IDs against its ",
    "parent's, and token_count totals",
);

/// Explains an unseeded child counter that starts a new epoch above its inherited total.
const UNSEEDED_COUNTER_DETAIL: &str =
    "Codex cumulative usage did not continue the inherited total and opened a new counter epoch";

/// Why a Codex usage object could not be normalized.
#[derive(Clone, Copy, Debug)]
enum CodexUsageError {
    InputBelowCache(InputBelowCache),
    ImplausibleCount,
}

/// Usage objects whose input is below their cache categories or exceed plausibility bounds,
/// which the rollout excludes.
#[derive(Default)]
struct InconsistentUsage {
    /// The first few records, as diagnostic and gap samples.
    evidence: Vec<EvidenceRef>,
    occurrences: u64,
    /// The first excluded line, with its cause when its own usage was inconsistent, which
    /// the diagnostic names.
    first: Option<(u64, Option<CodexUsageError>)>,
}

impl InconsistentUsage {
    /// Excludes a record or step whose own usage is inconsistent.
    fn add(&mut self, evidence: EvidenceRef, line: u64, error: CodexUsageError) {
        self.count(evidence);
        self.first.get_or_insert((line, Some(error)));
    }

    /// Excludes a step that an inconsistent total before it left uncheckable.
    fn exclude(&mut self, evidence: EvidenceRef, line: u64) {
        self.count(evidence);
        self.first.get_or_insert((line, None));
    }

    fn count(&mut self, evidence: EvidenceRef) {
        if self.evidence.len() < SAMPLE_EVIDENCE_LIMIT {
            self.evidence.push(evidence);
        }
        self.occurrences = self.occurrences.saturating_add(1);
    }
}

/// Ends the counter epoch at a step whose usage cannot be read: the next own step is
/// checked as a first step against `readable`, the step's total when that can be read, or
/// else the total the counter had reached, so usage before the step never counts again.
fn break_epoch(
    readable: Option<TokenMeasures>,
    counter: &mut Option<RunningTotal>,
    inherited_total: &mut Option<TokenMeasures>,
    check_next: &mut bool,
) {
    if let Some(baseline) = readable.or_else(|| counter.as_ref().map(RunningTotal::total)) {
        *inherited_total = Some(baseline);
    }
    *counter = None;
    *check_next = true;
}

/// Usage records whose ownership a declared fork boundary could not establish.
#[derive(Default)]
struct UnverifiedUsage {
    /// The first few records, as diagnostic and gap samples.
    evidence: Vec<EvidenceRef>,
    occurrences: u64,
    /// Excluded token measures known for the unverified steps (`uro-x0rm`).
    excluded_tokens: TokenMeasures,
}

impl UnverifiedUsage {
    fn add(&mut self, evidence: EvidenceRef, excluded: Option<TokenMeasures>) {
        if self.evidence.len() < SAMPLE_EVIDENCE_LIMIT {
            self.evidence.push(evidence);
        }
        self.occurrences = self.occurrences.saturating_add(1);
        if let Some(tokens) = excluded {
            self.excluded_tokens = self.excluded_tokens.saturating_add(&tokens);
        }
    }

    fn merge(&mut self, other: Self) {
        for ev in other.evidence {
            if self.evidence.len() < SAMPLE_EVIDENCE_LIMIT {
                self.evidence.push(ev);
            }
        }
        self.occurrences = self.occurrences.saturating_add(other.occurrences);
        self.excluded_tokens = self.excluded_tokens.saturating_add(&other.excluded_tokens);
    }
}

/// How a rollout's first own cumulative total relates to the baseline it may continue.
enum FirstStep {
    /// The baseline accounts for the total, or the step reports no usage it could check:
    /// count from it.
    Continues(RunningTotal),
    /// The total repeats the baseline, so the step adds nothing and the next step that
    /// reports usage is still the one to check.
    Repeated,
    /// The total is the step's own usage alone, so the inherited baseline does not apply.
    Unseeded,
    /// The total fell below the baseline and its own usage is zero: it reports no usage,
    /// so the next step is checked, from this total.
    Lowered,
    /// Neither the baseline nor a zero start accounts for the total.
    Unverified,
}

/// Checks a first own total against `last`, the usage of the request it reports.
///
/// A seeded child continues its parent's running total, so its first delta from the
/// inherited baseline equals `last`; an unseeded one starts from zero, so its total does.
/// Without an inherited baseline, only the zero start can be proven.
fn first_step(
    inherited: Option<TokenMeasures>,
    total: &TokenMeasures,
    last: Option<&TokenMeasures>,
) -> Result<FirstStep, AdapterError> {
    let tracker = inherited.map_or_else(RunningTotal::new, RunningTotal::inheriting);
    let Some(last) = last else { return Ok(FirstStep::Continues(tracker)) };
    let step = tracker.clone().observe(total, None)?;
    let proven = match step.event {
        CounterEvent::Repeated => return Ok(FirstStep::Repeated),
        CounterEvent::Reset
            if !same_usage(total, last) && same_usage(last, &TokenMeasures::default()) =>
        {
            return Ok(FirstStep::Lowered);
        }
        CounterEvent::Reset => same_usage(total, last),
        CounterEvent::Advanced | CounterEvent::Gap { .. } => same_usage(&step.delta, last),
    };
    Ok(if proven {
        FirstStep::Continues(tracker)
    } else if same_usage(total, last) {
        FirstStep::Unseeded
    } else {
        FirstStep::Unverified
    })
}

/// Whether `total` changes the running total the rollout's next own step continues: the
/// counter's, or else the inherited total. A total that only repeats it carries no usage.
fn changes_running_total(
    counter: Option<&RunningTotal>,
    inherited: Option<TokenMeasures>,
    total: &TokenMeasures,
) -> Result<bool, AdapterError> {
    let mut tracker = counter
        .cloned()
        .unwrap_or_else(|| inherited.map_or_else(RunningTotal::new, RunningTotal::inheriting));
    Ok(tracker.observe(total, None)?.event != CounterEvent::Repeated)
}

/// Category-wise equality, reading a missing count as zero.
fn same_usage(left: &TokenMeasures, right: &TokenMeasures) -> bool {
    left.categories()
        .into_iter()
        .zip(right.categories())
        .all(|((_, left), (_, right))| left.unwrap_or(0) == right.unwrap_or(0))
}

/// Builds a rollout's observations, limit rows, diagnostics and gaps.
///
/// Its own observation vector and the per-rollout bases are charged by its caller, and
/// each record's share by decoding; what only observation knows is charged where it is
/// pushed, before it is held: each diagnostic, each limit stream's first entry, and limit
/// rows past those decoding charged for the rollout's distinct snapshots.
fn observe_parsed_source(
    source: &ParsedSource,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    parents: &ParentEvidence,
    admission: &MemoryAdmission,
) -> Result<SourceObserve, AdapterError> {
    let push = |diagnostics: &mut Vec<Diagnostic>, diagnostic: Diagnostic| {
        admission.try_charge(Component::Payloads, model::diagnostic_of(&diagnostic))?;
        diagnostics.push(diagnostic);
        Ok::<(), AdapterError>(())
    };
    let mut limit_charges = LimitCharges { admission, rows: source.limit_rows };
    let mut observations = Vec::with_capacity(source.observation_slots);
    let mut limit_observations = Vec::new();
    let mut diagnostics = Vec::new();
    let mut gaps = Vec::new();
    let mut copied_regions = 0_u64;
    let Some(_source_id) = source.id.as_ref() else {
        return Ok(SourceObserve {
            observations,
            limit_observations,
            diagnostics,
            gaps,
            copied_regions,
        });
    };
    let strings = &source.strings;
    let file_thread = source.file_thread;
    let file_thread_text = strings.resolve(file_thread);
    let scope = source.counter_scope;
    let own_meta = source.metas.own.as_deref().map(|(meta, _)| meta);
    let parent_thread = own_meta.and_then(SessionMeta::parent);
    let parent_sym = source.metas.parent_sym.filter(|&parent| parent != file_thread);
    let complete_parent = parent_thread.filter(|parent| parents.complete.contains(*parent));
    let parent_turns = complete_parent.and_then(|parent| parents.turns.get(parent));
    let legacy_parent_turns = parent_thread.and_then(|parent| parents.turns.get(parent));
    let parent_totals = complete_parent.and_then(|parent| parents.totals.get(parent));
    let parent_rollbacks = complete_parent.and_then(|parent| parents.rollbacks.get(parent));
    let native_boundary =
        NativeBoundary::of_rollout(source, || first_counter_seeded(source, parent_totals));
    let has_foreign_meta = source.metas.foreign;
    let created_0152_plus = source
        .metas
        .cli_version
        .as_deref()
        .and_then(super::parse_semver_prefix)
        .is_some_and(|version| version >= (0, 152, 0));
    let seeded_fork = scope != CounterScope::Direct
        && native_boundary == NativeBoundary::Absent
        && !has_foreign_meta
        && own_meta.is_some_and(|meta| meta.paginated && meta.parent().is_some());
    // A natively created child writes its own settings event at the boundary, while Codex's
    // migration puts the boundary one past the last line it migrated, so no line of a
    // migrated rollout that was never resumed reaches it. An unmarked fork's end is past
    // every line.
    let boundary_unreached = match native_boundary {
        NativeBoundary::At(boundary) => !source
            .records
            .iter()
            .any(|record| record.ordinal.is_some_and(|ordinal| ordinal >= boundary)),
        NativeBoundary::Unmarked => true,
        NativeBoundary::Absent | NativeBoundary::Invalid => false,
    };
    let infers_turns = infers_prefix_turns(source, native_boundary);
    // The responses this rollout's own usage records report: a `compacted` line naming this
    // rollout's thread copies one of them, or else keeps the only record of its response,
    // as when a bounded migration dropped every line before the compaction.
    let own_responses: HashSet<Sym> = if source.records.iter().any(|record| {
        matches!(record.kind, RecordKind::Compacted(Some(usage)) if usage.thread_id == Some(file_thread))
    }) {
        source
            .records
            .iter()
            .filter_map(|record| match record.kind {
                RecordKind::UsageRecord(usage) if usage.thread_id == Some(file_thread) => {
                    usage.response_id
                }
                RecordKind::UsageRecord(_)
                | RecordKind::SessionMeta { .. }
                | RecordKind::TurnContext { .. }
                | RecordKind::Compacted(_)
                | RecordKind::TokenCount { .. }
                | RecordKind::ThreadSettingsApplied { .. } => None,
            })
            .collect()
    } else {
        HashSet::new()
    };
    // Only pure counter-only legacy rollouts (`CounterScope::All`) emit
    // `CodexCopiedHistoryInferred` and count a legacy foreign-header prefix as a
    // `copied_regions` entry without a declared boundary (design §3.4): rollouts with
    // `token_usage_record` lines (`Direct` and `Mixed`) already carry explicit thread
    // ownership on their usage records and count their copied observations individually.
    if parent_thread.is_some()
        && has_foreign_meta
        && (scope == CounterScope::All || native_boundary.is_declared())
    {
        copied_regions = copied_regions.saturating_add(1);
        if scope == CounterScope::All && !native_boundary.is_declared() {
            // Its evidence grows with the copied records, so it is charged before it is
            // collected, at most one reference per record.
            admission.try_charge(
                Component::Payloads,
                model::diagnostic(count(COPIED_DETAIL.len()), count(source.records.len())),
            )?;
            let copied = legacy_copied_evidence(source, parents);
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::CodexCopiedHistoryInferred,
                    thread_ids.get(file_thread_text).cloned(),
                    copied.evidence,
                    COPIED_DETAIL,
                )
                .with_occurrences(copied.occurrences),
            );
        }
    }
    let mut active_thread = file_thread;
    let mut foreign_stack: Vec<Sym> = Vec::new();
    let mut reached_boundary = false;
    // Whether the latest line that named a thread named this rollout's: a settings event,
    // a usage record or a compacted line's record does, and a session header names its own
    // thread before a native prefix, so it does not. Before a declared boundary, only such
    // a line, or the first turn the parent root never recorded, gives the rollout the
    // unnamed lines after it.
    let mut named_own = false;
    // What the turns so far show about unassigned lines before the boundary.
    let mut prefix_turn = PrefixTurn::None;
    // A child's own lines never precede a turn or a total its parent recorded, a parent
    // rollback window, or a line naming another thread, so after a turn-inferred start any
    // of these before the boundary proves the inference wrong, and everything from the
    // start to the boundary is then undecided.
    let mut inferred: Option<InferredStart> = None;
    let mut contradicted = false;
    // Turn-inferred switch out of a legacy foreign copied prefix (`uro-eh0d`, E3).
    let mut legacy_inferred: Option<InferredStart> = None;
    let mut legacy_contradicted = false;
    let mut saw_own_settings = false;
    let mut saw_foreign_named_settings = false;
    let mut checked_seeded_fork = false;
    // The latest running total a counter the counter rules read reported.
    let mut last_total: Option<TokenMeasures> = None;
    // A `compacted` record counted as this rollout's original, whose response's counter, if
    // one follows in a rollout without usage records, must not count it again.
    let mut compacted_twin: Option<CodexUsage> = None;
    // The usage this rollout's own originals report so far, and whether its first running
    // total after a compaction that alone keeps its own record is still to be checked
    // against it.
    let mut accounted = TokenMeasures::default();
    let mut accounted_native_total: Option<u64> = Some(0);
    let mut check_dropped = false;
    // Whether the declared boundary leaves usage-bearing lines to another thread or to none.
    let mut copied_prefix = false;
    let mut turns = Turns::new();
    let mut pricing_by_thread: HashMap<Sym, PricingContext> = HashMap::new();
    let mut pending_settings: Option<SettingsSnapshot> = None;
    let mut current_context: Option<TurnContext> = None;
    let mut last_response_by_thread: HashMap<&str, Sym> = HashMap::new();
    let mut inherited_total = None;
    let mut counter = None;
    let mut unverified = UnverifiedUsage::default();
    // Usage objects whose input is below their cache categories, and whether the next own
    // counter step must be checked as a first step because such a step broke the epoch.
    let mut inconsistent = InconsistentUsage::default();
    let mut check_next = false;
    // The raw total and last usage of the latest inconsistent counter step, which a
    // rate-limit refresh repeats without new usage.
    let mut inconsistent_step: Option<(CodexUsage, Option<CodexUsage>)> = None;
    // A rollout without a parent, boundary or other thread's header inherits no total, so
    // after an inconsistent step its counter rules may still read a decrease as a reset.
    let restarts = parent_thread.is_none() && !native_boundary.is_declared() && !has_foreign_meta;
    let mut previous_limits = BTreeMap::new();
    let mut counts = CountReader::new(&source.counts);
    let mut foreign_prefix = ForeignPrefixState::default();
    let mut stays_foreign_cache: Option<StaysForeignCache> = None;
    let void_start = |start: InferredStart,
                      observations: &mut Vec<RequestObservation>,
                      diagnostics: &mut Vec<Diagnostic>,
                      pricing_by_thread: &mut HashMap<Sym, PricingContext>,
                      current_context: &mut Option<TurnContext>,
                      unverified: &mut UnverifiedUsage| {
        for observation in observations.split_off(start.observations) {
            if observation.role == ObservationRole::Original {
                unverified.add(observation.evidence, observation.usage.map(TokenMeasures::from));
            } else {
                observations.push(observation);
            }
        }
        diagnostics.truncate(start.diagnostics);
        let restored_pricing = start
            .pricing
            .as_ref()
            .filter(|context| **context != PricingContext::default())
            .map(|context| Pricing::new(context.clone()));
        match start.pricing {
            Some(pricing) => {
                pricing_by_thread.insert(file_thread, pricing);
            }
            None => {
                pricing_by_thread.remove(&file_thread);
            }
        }
        if let Some(context) = current_context {
            context.pricing = restored_pricing;
        }
    };
    for (record_index, record) in source.records.iter().enumerate() {
        let [first_usage, second_usage] = counts.record(&record.kind);
        let view = RecordView { evidence: record.evidence(0), timestamp: record.timestamp };
        let line = u64::from(record.line);
        // A usage object whose input is below its cache categories cannot be normalized.
        // Where the rollout would count it, its record or counter step adds no usage and
        // the rollout reports a gap; a copy keeps its evidence without the usage.
        let underflow = [first_usage.as_ref(), second_usage.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|usage| codex_measures(usage).err());
        // Whether the counter rules count this record: any `token_count` of a rollout without
        // usage records, and a counted one of a rollout with mixed usage.
        let cumulative = matches!(
            record.kind,
            RecordKind::TokenCount { role, .. } if scope == CounterScope::All
                || (scope == CounterScope::Mixed && role == CounterRole::Counted)
        );
        if let NativeBoundary::At(boundary) = native_boundary
            && record.ordinal.is_some_and(|ordinal| ordinal >= boundary)
        {
            reached_boundary = true;
            active_thread = file_thread;
            legacy_contradicted = false;
            foreign_stack.clear();
            foreign_prefix.clear();
            pending_settings = None;
        }
        // A paginated prefix need not contain a foreign session header: an explicit
        // ordinal boundary alone assigns the unnamed lines before it to the parent, unless
        // an earlier line names this rollout's thread, as the child's own lines do in a
        // migrated rollout. It establishes ownership of the inherited prefix, not a counter
        // baseline.
        let before_boundary = native_boundary.precedes(record.ordinal);
        if !before_boundary {
            pending_settings = None;
        }
        let is_first_own_settings_0152 = (created_0152_plus || saw_foreign_named_settings)
            && !saw_own_settings
            && matches!(
                record.kind,
                RecordKind::ThreadSettingsApplied { thread_id: Some(thread), .. }
                    if thread == file_thread
            );
        // A line naming another thread is copied history, which never follows the child's
        // own lines.
        let names_other = match &record.kind {
            RecordKind::SessionMeta { id, .. } => id.is_some_and(|thread| thread != file_thread),
            RecordKind::ThreadSettingsApplied { thread_id, .. } => {
                thread_id.is_some_and(|thread| thread != file_thread)
            }
            RecordKind::UsageRecord(usage) | RecordKind::Compacted(Some(usage)) => {
                usage.thread_id.is_some_and(|thread| thread != file_thread)
            }
            RecordKind::TurnContext { .. }
            | RecordKind::Compacted(None)
            | RecordKind::TokenCount { .. } => false,
        };
        let total_contradiction = |baseline: Option<&TokenMeasures>| -> (bool, bool) {
            match (&record.kind, first_usage.as_ref()) {
                (RecordKind::TokenCount { .. }, Some(total)) => {
                    let parsed_total = codex_measures(total).ok();
                    let repeats_baseline = match (baseline, &parsed_total) {
                        (Some(baseline), Some(total)) => same_usage(total, baseline),
                        _ => false,
                    };
                    let reported = !repeats_baseline
                        && parent_totals
                            .is_some_and(|totals| totals.contains(&total_digest(total)));
                    let rollback = !repeats_baseline
                        && parsed_total
                            .as_ref()
                            .is_some_and(|total| in_rollback_window(parent_rollbacks, total));
                    (reported, rollback)
                }
                (_, _) => (false, false),
            }
        };
        let turn_recorded_by = |turns_set: Option<&HashSet<TurnDigest>>| -> bool {
            match &record.kind {
                RecordKind::TurnContext { turn_id: Some(turn), .. } => {
                    turns_set.is_some_and(|recorded| {
                        recorded.contains(&turn_digest(strings.resolve(*turn)))
                    })
                }
                RecordKind::TurnContext { turn_id: None, .. }
                | RecordKind::SessionMeta { .. }
                | RecordKind::UsageRecord(_)
                | RecordKind::Compacted(_)
                | RecordKind::TokenCount { .. }
                | RecordKind::ThreadSettingsApplied { .. } => false,
            }
        };
        let mut voided_by_total = false;
        if let Some(start) = inferred.take() {
            // The window stays open until a line at or past the boundary, or a line naming
            // this rollout's own thread, after which the lines are the child's by name. A
            // line without an ordinal does not say which side of the boundary it is on, and
            // no line reaches an unmarked fork's end, so its window stays open to the end of
            // the file unless a line names the fork.
            let past_boundary = match native_boundary {
                NativeBoundary::At(boundary) => {
                    record.ordinal.is_some_and(|ordinal| ordinal >= boundary)
                }
                NativeBoundary::Unmarked => false,
                NativeBoundary::Absent | NativeBoundary::Invalid => true,
            };
            let (reported_total, in_parent_rollback) = total_contradiction(start.baseline.as_ref());
            let recorded_turn = turn_recorded_by(parent_turns);
            if is_first_own_settings_0152 {
                // Review E3: a 0.152+ child writes its fork-time `thread_settings_applied`
                // before any own turn, so an inferred start opened before it belongs to
                // the copied prefix and is voided, while lines after the event count as
                // the child's own.
                void_start(
                    start,
                    &mut observations,
                    &mut diagnostics,
                    &mut pricing_by_thread,
                    &mut current_context,
                    &mut unverified,
                );
                pending_settings = None;
                counter = None;
                inherited_total = last_total.or(inherited_total);
            } else if !past_boundary
                && (reported_total || in_parent_rollback || recorded_turn || names_other)
            {
                // Every own step counted since the start becomes undecided usage.
                void_start(
                    start,
                    &mut observations,
                    &mut diagnostics,
                    &mut pricing_by_thread,
                    &mut current_context,
                    &mut unverified,
                );
                pending_settings = None;
                contradicted = true;
                named_own = false;
                prefix_turn = PrefixTurn::Unplaceable;
                counter = None;
                inherited_total = last_total.or(inherited_total);
                voided_by_total = reported_total || in_parent_rollback;
            } else if !past_boundary {
                inferred = Some(start);
            }
        }
        if let Some(start) = legacy_inferred.take() {
            let past_boundary = matches!(
                native_boundary,
                NativeBoundary::At(boundary)
                    if record.ordinal.is_some_and(|ordinal| ordinal >= boundary)
            );
            let (reported_total, in_parent_rollback) = total_contradiction(start.baseline.as_ref());
            let recorded_turn = turn_recorded_by(legacy_parent_turns);
            if is_first_own_settings_0152 {
                void_start(
                    start,
                    &mut observations,
                    &mut diagnostics,
                    &mut pricing_by_thread,
                    &mut current_context,
                    &mut unverified,
                );
                counter = None;
                inherited_total = last_total.or(inherited_total);
            } else if !past_boundary
                && (reported_total || in_parent_rollback || recorded_turn || names_other)
            {
                void_start(
                    start,
                    &mut observations,
                    &mut diagnostics,
                    &mut pricing_by_thread,
                    &mut current_context,
                    &mut unverified,
                );
                legacy_contradicted = true;
                counter = None;
                inherited_total = last_total.or(inherited_total);
                voided_by_total |= reported_total || in_parent_rollback;
            } else if !past_boundary {
                legacy_inferred = Some(start);
            }
        }
        let effective_totals = if active_thread == file_thread {
            parent_totals
        } else {
            parents.totals.get(strings.resolve(active_thread))
        };
        let copied_total = matches!(record.kind, RecordKind::TokenCount { .. })
            && effective_totals
                .zip(first_usage.as_ref())
                .is_some_and(|(totals, total)| totals.contains(&total_digest(total)));
        // An unpositioned counter before any line reaches a declared boundary, sitting in a
        // proven parent turn with a verified parent total, is that parent counter's copy.
        let proven_unpositioned_copy = !reached_boundary
            && matches!(native_boundary, NativeBoundary::At(_))
            && record.ordinal.is_none()
            && active_thread == file_thread
            && !named_own
            && prefix_turn == PrefixTurn::Parent
            && copied_total
            && !voided_by_total;
        let inherited = (before_boundary || proven_unpositioned_copy)
            && active_thread == file_thread
            && !named_own;
        let owner = if inherited { parent_thread } else { Some(strings.resolve(active_thread)) };
        // An inherited line in a rollout without another thread's header that no turn of
        // the parent places may be the child's migrated usage or a copied prefix. It is
        // undecided where the region shows migrated content: a turn the parent's turns
        // cannot place, or a boundary no line reaches. Where a line reaches the boundary
        // and no turn precedes, it stays inherited, as in a native prefix.
        // A counter whose cumulative total the copied parent root's own counters report is
        // that counter's copy, whatever turn it sits in, unless it just voided an open
        // inferred start (`uro-uwv0`), in which case it is undecided rather than a silent
        // copy. Look up totals by `active_thread` when inside a foreign prefix, or
        // `complete_parent` for an inherited prefix (`A2`).
        let undecided = (inherited
            && !has_foreign_meta
            && prefix_turn != PrefixTurn::Parent
            && (!copied_total || voided_by_total)
            && (boundary_unreached || prefix_turn == PrefixTurn::Unplaceable))
            || (legacy_contradicted && active_thread == file_thread);
        // Usage that would count as this rollout's own, but that a declared boundary
        // cannot place, is copied history of no proven owner: never the child's usage.
        // A record that names a thread needs no placing.
        // A cumulative total that only repeats the running total carries no usage; Codex
        // re-sends the current totals with every rate-limit refresh.
        let unplaced = ((!proven_unpositioned_copy
            && native_boundary.cannot_place(record.ordinal))
            || undecided)
            && match &record.kind {
                RecordKind::UsageRecord(usage) => {
                    usage.thread_id.is_none() && active_thread == file_thread
                }
                RecordKind::TokenCount { .. } => match &first_usage {
                    Some(total) if cumulative && active_thread == file_thread => {
                        // An inconsistent total is excluded on its own, below.
                        match codex_measures(total) {
                            Ok(total) => {
                                changes_running_total(counter.as_ref(), inherited_total, &total)?
                            }
                            Err(_) => false,
                        }
                    }
                    Some(_) | None => false,
                },
                RecordKind::SessionMeta { .. }
                | RecordKind::TurnContext { .. }
                | RecordKind::Compacted(_)
                | RecordKind::ThreadSettingsApplied { .. } => false,
            };
        if unplaced {
            let excluded = match &record.kind {
                RecordKind::UsageRecord(_) => {
                    first_usage.as_ref().and_then(|u| codex_measures(u).ok())
                }
                RecordKind::TokenCount { .. } => {
                    second_usage.as_ref().and_then(|u| codex_measures(u).ok())
                }
                RecordKind::SessionMeta { .. }
                | RecordKind::TurnContext { .. }
                | RecordKind::Compacted(_)
                | RecordKind::ThreadSettingsApplied { .. } => None,
            };
            unverified.add(view.evidence, excluded);
        }
        let usage_owner = if unplaced { None } else { owner };
        // A usage-bearing line the boundary leaves to another thread, or to none, is part of
        // a copied prefix; a line this rollout owns is not, wherever it sits.
        copied_prefix |= can_emit_observation(&record.kind)
            && match native_boundary {
                NativeBoundary::Absent => false,
                NativeBoundary::At(_) | NativeBoundary::Unmarked => before_boundary,
                NativeBoundary::Invalid => true,
            }
            && match &record.kind {
                RecordKind::UsageRecord(usage) | RecordKind::Compacted(Some(usage)) => usage
                    .thread_id
                    .map_or(usage_owner != Some(file_thread_text), |thread| thread != file_thread),
                RecordKind::TokenCount { .. } => usage_owner != Some(file_thread_text),
                // A compacted line without a record carries no usage, and the other kinds
                // emit no observation.
                RecordKind::Compacted(None)
                | RecordKind::SessionMeta { .. }
                | RecordKind::TurnContext { .. }
                | RecordKind::ThreadSettingsApplied { .. } => false,
            };
        match &record.kind {
            RecordKind::SessionMeta { id, provider } => {
                if let Some(thread_id) = *id {
                    active_thread = thread_id;
                    if active_thread == file_thread {
                        foreign_stack.clear();
                        foreign_prefix.clear();
                    } else if foreign_stack.last() != Some(&thread_id) {
                        foreign_stack.push(thread_id);
                    }
                    named_own = false;
                    inferred = None;
                    legacy_inferred = None;
                    pending_settings = None;
                    if let Some(provider) = provider {
                        pricing_by_thread.entry(thread_id).or_default().provider = Some(*provider);
                    }
                }
            }
            RecordKind::TurnContext { turn_id, model, effort } => {
                // In a native paginated subagent (`has_foreign_meta`), lines strictly before
                // a declared ordinal boundary belong to the copied prefix by boundary alone,
                // so never run foreign-prefix turn resolution or open `legacy_inferred` there
                // (even when the parent later rolled back a copied turn). In migrated rollouts
                // (`!has_foreign_meta`) with a copied foreign settings event, `infers_turns`
                // below owns turn-inferred starts before the boundary (`inferred`), so
                // `legacy_inferred` never opens while `before_boundary` is true.
                if scope != CounterScope::Direct
                    && active_thread != file_thread
                    && !(native_boundary.is_declared() && before_boundary && has_foreign_meta)
                {
                    match *turn_id {
                        Some(turn) => match resolve_foreign_turn(
                            &mut foreign_stack,
                            active_thread,
                            parent_sym,
                            turn,
                            strings,
                            &parents.turns,
                        ) {
                            ForeignTurn::Own => {
                                active_thread = file_thread;
                                foreign_stack.clear();
                                foreign_prefix.clear();
                                if !before_boundary
                                    && legacy_inferred.is_none()
                                    && !legacy_contradicted
                                {
                                    legacy_inferred = Some(InferredStart {
                                        observations: observations.len(),
                                        diagnostics: diagnostics.len(),
                                        baseline: inherited_total,
                                        pricing: pricing_by_thread.get(&file_thread).cloned(),
                                    });
                                }
                            }
                            ForeignTurn::Copied(owner_thread) => {
                                active_thread = owner_thread;
                                // A turn proven to belong to a copied parent clears any
                                // earlier unended-prefix candidates and resets the
                                // unended-turn flag (`uro-q43u`).
                                foreign_prefix.pending_unended = UnverifiedUsage::default();
                                foreign_prefix.unended_turn = false;
                            }
                            ForeignTurn::Unknown(owner_thread) => {
                                active_thread = owner_thread;
                                foreign_prefix.unended_turn = true;
                            }
                        },
                        None => {
                            // Pre-0.100 turn without `turn_id` inside a foreign prefix cannot
                            // prove whether subsequent counters belong to parent or child (`uro-v65i`).
                            foreign_prefix.unended_turn = true;
                        }
                    }
                }
                if infers_turns
                    && !contradicted
                    && before_boundary
                    && active_thread == file_thread
                    && !named_own
                {
                    if let (Some(turn), Some(recorded)) = (*turn_id, parent_turns) {
                        if recorded.contains(&turn_digest(strings.resolve(turn))) {
                            prefix_turn = PrefixTurn::Parent;
                            pending_settings = None;
                        } else {
                            // The first turn the parent never recorded starts this
                            // rollout's own lines; its first counter step is still
                            // checked against the copied total.
                            named_own = true;
                            // An open start keeps `named_own` set, through a settings
                            // event without a thread ID too, so none is open here; the
                            // guard keeps a later unrecorded turn from ever moving one.
                            if inferred.is_none() {
                                let saved_pricing = pricing_by_thread.get(&file_thread).cloned();
                                if let Some(pending) = pending_settings.take() {
                                    apply_settings(&mut pricing_by_thread, file_thread, &pending);
                                }
                                inferred = Some(InferredStart {
                                    observations: observations.len(),
                                    diagnostics: diagnostics.len(),
                                    baseline: inherited_total,
                                    pricing: saved_pricing,
                                });
                            }
                        }
                    } else {
                        prefix_turn = PrefixTurn::Unplaceable;
                        pending_settings = None;
                    }
                } else {
                    pending_settings = None;
                }
                let context = TurnContext {
                    model: *model,
                    effort: *effort,
                    pricing: pricing_by_thread
                        .get(&active_thread)
                        .filter(|context| **context != PricingContext::default())
                        .map(|context| Pricing::new(context.clone())),
                };
                if let Some(turn_id) = *turn_id {
                    turns.insert(turn_id, context);
                }
                current_context = Some(context);
            }
            RecordKind::ThreadSettingsApplied { thread_id, settings } => {
                if let Some(thread) = *thread_id {
                    if thread == file_thread {
                        saw_own_settings = true;
                    } else {
                        saw_foreign_named_settings = true;
                    }
                }
                // An unnamed `thread_settings_applied` event inside a foreign copied prefix
                // names no owner (`uro-lk0l`): keep `active_thread` foreign if any later
                // record before an unrecorded child turn matches an enclosing foreign thread.
                let stays_foreign = thread_id.is_none()
                    && active_thread != file_thread
                    && unnamed_settings_stays_foreign_cached(
                        source,
                        record_index.saturating_add(1),
                        counts.clone(),
                        ForeignLookahead {
                            active_thread,
                            foreign_stack: &foreign_stack,
                            parent_sym,
                        },
                        parents,
                        &mut stays_foreign_cache,
                    );
                if !stays_foreign {
                    active_thread = thread_id.unwrap_or(file_thread);
                    if active_thread == file_thread {
                        foreign_stack.clear();
                        foreign_prefix.clear();
                    } else if foreign_stack.last() != Some(&active_thread) {
                        foreign_stack.push(active_thread);
                    }
                }
                // A settings event without a thread ID (before 0.152) names no owner, so
                // while a turn-inferred start is open the lines after it stay the child's,
                // as the start's evidence says; only a line naming a thread ends the window.
                if thread_id.is_some() || inferred.is_none() {
                    named_own = *thread_id == Some(file_thread);
                }
                if thread_id.is_some() {
                    inferred = None;
                    legacy_inferred = None;
                    if *thread_id == Some(file_thread) {
                        legacy_contradicted = false;
                    }
                    pending_settings = None;
                } else if stays_foreign
                    || !before_boundary
                    || native_boundary.cannot_place(record.ordinal)
                {
                    pending_settings = None;
                }
                // A settings snapshot that names a thread sets that thread's tier and provider
                // wherever it sits, as a usage record's name decides its owner: a migrated
                // child's own settings precede its boundary. One that names no thread sets
                // this rollout's own: anywhere in a rollout without a boundary, at or after
                // a boundary, or inside an open turn-inferred start (`uro-1uy7`). Before a
                // boundary in an inferring rollout with no start open, it is stashed until
                // the next turn proves whether it belongs to the child or the parent.
                match settings {
                    Some(settings) => match *thread_id {
                        Some(thread) => apply_settings(&mut pricing_by_thread, thread, settings),
                        None if stays_foreign || native_boundary.cannot_place(record.ordinal) => {}
                        None if !before_boundary || inferred.is_some() => {
                            apply_settings(&mut pricing_by_thread, file_thread, settings);
                        }
                        None if infers_turns && !contradicted && active_thread == file_thread => {
                            let provider = settings
                                .provider
                                .or_else(|| pending_settings.and_then(|prev| prev.provider));
                            pending_settings = Some(SettingsSnapshot {
                                service_tier: settings.service_tier,
                                provider,
                            });
                        }
                        None => {
                            pending_settings = None;
                        }
                    },
                    None => {
                        pending_settings = None;
                    }
                }
            }
            RecordKind::UsageRecord(usage_record) => {
                pending_settings = None;
                // Codex writes the thread that made the request into its record, and a copy
                // keeps its original's, so a record naming this rollout's thread is its own
                // original and one naming another thread is a copy, wherever either sits.
                // An unnamed record takes the owner its position gives it.
                let mut payload = usage_record.payload(strings, first_usage);
                payload.thread_id = payload.thread_id.or(usage_owner);
                if let (Some(response_id), Some(owner)) =
                    (usage_record.response_id, payload.thread_id)
                {
                    last_response_by_thread.insert(owner, response_id);
                }
                let role = if unplaced { ObservationRole::Copy } else { ObservationRole::Original };
                let original = role == ObservationRole::Original
                    && payload.thread_id == Some(file_thread_text);
                match underflow {
                    Some(error) if original => inconsistent.add(view.evidence, line, error),
                    _ => {
                        if underflow.is_some() {
                            payload.usage = None;
                        }
                        let observation = usage_observation(
                            &view,
                            &payload,
                            role,
                            file_thread_text,
                            thread_ids,
                            &turns,
                        )?;
                        if observation.role == ObservationRole::Original
                            && let Some(usage) = &payload.usage
                        {
                            accounted = accounted.checked_add(&codex_usage(usage)?)?;
                            accounted_native_total = accounted_native_total
                                .zip(usage.total)
                                .and_then(|(sum, value)| sum.checked_add(value));
                        }
                        observations.push(observation);
                    }
                }
                // The counter Codex writes after a record reports the same response, so the
                // lines after a record follow its thread.
                if let Some(thread) = usage_record.thread_id {
                    active_thread = thread;
                    if active_thread == file_thread {
                        foreign_stack.clear();
                        foreign_prefix.clear();
                        legacy_contradicted = false;
                    } else if foreign_stack.last() != Some(&thread) {
                        foreign_stack.push(thread);
                    }
                    named_own = thread == file_thread;
                    inferred = None;
                    legacy_inferred = None;
                }
            }
            RecordKind::Compacted(latest) => {
                if let Some(latest) = latest {
                    pending_settings = None;
                    let mut payload = latest.payload(strings, first_usage);
                    payload.thread_id = payload.thread_id.or(owner);
                    // A compacted line copies the latest record. When it names this
                    // rollout's thread and no usage record here reports its response, it is
                    // the only record left of that response, as after a bounded migration,
                    // so it is the original; any other original of the response has the
                    // same response key and merges with it.
                    let original = latest.thread_id == Some(file_thread)
                        && latest
                            .response_id
                            .is_some_and(|response| !own_responses.contains(&response));
                    match underflow {
                        Some(error) if original => inconsistent.add(view.evidence, line, error),
                        _ => {
                            if underflow.is_some() {
                                payload.usage = None;
                            }
                            observations.push(usage_observation(
                                &view,
                                &payload,
                                if original {
                                    ObservationRole::Original
                                } else {
                                    ObservationRole::Copy
                                },
                                file_thread_text,
                                thread_ids,
                                &turns,
                            )?);
                        }
                    }
                    if original {
                        if underflow.is_none() {
                            if let Some(usage) = &first_usage {
                                accounted = accounted.checked_add(&codex_usage(usage)?)?;
                                accounted_native_total = accounted_native_total
                                    .zip(usage.total)
                                    .and_then(|(sum, value)| sum.checked_add(value));
                            }
                            // A migration that kept only the suffix from this compaction
                            // dropped every earlier line, so a later running total beyond what
                            // this rollout's own records report shows responses it dropped.
                            check_dropped |= before_boundary && scope == CounterScope::Direct;
                        }
                        // Its counter adds nothing, whether its usage counted or was
                        // excluded.
                        if scope == CounterScope::All {
                            compacted_twin = first_usage;
                        }
                    }
                    // A Guardian checkpoint writes the counter of the record it keeps right
                    // after it, so the lines after it follow the record's thread too.
                    if let Some(thread) = latest.thread_id {
                        active_thread = thread;
                        if active_thread == file_thread {
                            foreign_stack.clear();
                            foreign_prefix.clear();
                            legacy_contradicted = false;
                        } else if foreign_stack.last() != Some(&thread) {
                            foreign_stack.push(thread);
                        }
                        named_own = thread == file_thread;
                        inferred = None;
                        legacy_inferred = None;
                        if let (Some(response_id), Some(owner)) =
                            (latest.response_id, payload.thread_id)
                        {
                            last_response_by_thread.insert(owner, response_id);
                        }
                    }
                }
            }
            RecordKind::TokenCount { limits, .. } => {
                if first_usage.is_some() || second_usage.is_some() {
                    pending_settings = None;
                }
                let (total, last) = (first_usage, second_usage);
                // The counter of a response that a compacted original already reports adds
                // no usage, though it still moves the running total.
                let twin = compacted_twin
                    .is_some_and(|usage| last.is_some_and(|last| same_counts(&last, &usage)));
                if last
                    .is_some_and(|last| last.input.unwrap_or(0) > 0 || last.output.unwrap_or(0) > 0)
                {
                    compacted_twin = None;
                }
                if let Some(total) = total.as_ref().filter(|_| check_dropped) {
                    check_dropped = false;
                    // A total that cannot be read cannot show that nothing was dropped.
                    // When the total exceeds what this rollout's own records report, check
                    // whether the difference matches a cumulative total of the complete
                    // parent root: a verified parent seed is discounted rather than filed
                    // as dropped responses (`uro-zq65`).
                    let dropped = match codex_measures(total) {
                        Err(_) => true,
                        Ok(total_measures) if exceeds(&total_measures, &accounted) => {
                            let raw_diff = total
                                .total
                                .zip(accounted_native_total)
                                .and_then(|(total, accounted)| total.checked_sub(accounted));
                            !checked_sub_measures(&total_measures, &accounted).is_some_and(|seed| {
                                seed_matches_parent(&seed, raw_diff, parent_totals)
                            })
                        }
                        Ok(_) => false,
                    };
                    if dropped {
                        unverified.add(view.evidence, None);
                    }
                }
                if let Some(limits) = limits {
                    append_limits(
                        &view,
                        limits,
                        owner,
                        thread_ids,
                        &mut previous_limits,
                        &mut limit_observations,
                        &mut limit_charges,
                    )?;
                }
                if !cumulative && owner != Some(file_thread_text) {
                    if scope == CounterScope::Mixed
                        && let Some(total) = total.as_ref()
                    {
                        match codex_measures(total) {
                            Ok(total_usage) => {
                                last_total = Some(total_usage);
                                inherited_total = Some(total_usage);
                            }
                            Err(_) => {
                                check_next = true;
                            }
                        }
                    }
                    if let Some(usage) = &last {
                        let response = owner
                            .and_then(|owner| last_response_by_thread.get(owner))
                            .map(|response| strings.resolve(*response));
                        observations.push(copied_counter_observation(
                            &view,
                            usage,
                            owner,
                            response,
                            thread_ids,
                            current_context.as_ref(),
                        )?);
                    }
                } else if cumulative {
                    let Some(total) = &total else { continue };
                    let last = last.as_ref();
                    let silent = last.is_some_and(|last| {
                        last.input.unwrap_or(0) == 0 && last.output.unwrap_or(0) == 0
                    });
                    let estimated = silent && last.is_some_and(|last| last.total.unwrap_or(0) > 0);
                    if unplaced {
                        // The next own step is checked against this total, so usage this
                        // record may carry never reaches that step's delta.
                        counter = None;
                    }
                    let mut copy_owner =
                        (usage_owner != Some(file_thread_text)).then_some(usage_owner);
                    let readable_total = codex_measures(total);
                    if copy_owner.is_none() {
                        // An own step reads its total, and its last usage unless it is an
                        // estimate or the twin of a compacted original, which add none.
                        let last_error = last
                            .filter(|_| !estimated && !twin)
                            .and_then(|last| codex_measures(last).err());
                        if let Some(error) = readable_total.err().or(last_error) {
                            // A rate-limit refresh repeats an inconsistent step's total and
                            // last usage without new usage, and a twin adds none.
                            let step = (*total, last.copied());
                            if inconsistent_step != Some(step) && !twin {
                                inconsistent.add(view.evidence, line, error);
                            }
                            inconsistent_step = Some(step);
                            if let Ok(total) = readable_total {
                                last_total = Some(total);
                            }
                            break_epoch(
                                readable_total.ok(),
                                &mut counter,
                                &mut inherited_total,
                                &mut check_next,
                            );
                            continue;
                        }
                    }
                    let Ok(total_usage) = readable_total else {
                        // A copied total that cannot be read is no baseline: the copy keeps
                        // its evidence, and the next own step is checked.
                        check_next = true;
                        if let (Some(copy_owner), Some(last)) = (copy_owner, last) {
                            if scope == CounterScope::Mixed {
                                let response = copy_owner
                                    .and_then(|owner| last_response_by_thread.get(owner))
                                    .map(|response| strings.resolve(*response));
                                observations.push(copied_counter_observation(
                                    &view,
                                    last,
                                    copy_owner,
                                    response,
                                    thread_ids,
                                    current_context.as_ref(),
                                )?);
                            } else {
                                observations.push(counter_observation(
                                    &view,
                                    Some(last),
                                    total,
                                    CounterObservation {
                                        role: ObservationRole::Copy,
                                        owner: copy_owner,
                                        thread_ids,
                                        context: current_context.as_ref(),
                                        delta: None,
                                    },
                                )?);
                            }
                        }
                        continue;
                    };
                    last_total = Some(total_usage);
                    // A counter-only or mixed native paginated fork with no boundary may
                    // have its running total seeded from its parent (`uro-p12c`). Defer
                    // the check across leading estimates and zero-delta silent counters
                    // without initializing `counter`; on the first real counter whose
                    // total does not start from zero, verify `total - last` against the
                    // parent's totals to seed `inherited_total`, or force the first-step
                    // check so an unverified seed becomes a gap.
                    let mut unverified_seed = false;
                    let defer_seeded_check = seeded_fork
                        && !checked_seeded_fork
                        && copy_owner.is_none()
                        && counter.is_none()
                        && inherited_total.is_none()
                        && (estimated
                            || (silent && same_usage(&total_usage, &TokenMeasures::default())));
                    if seeded_fork
                        && !checked_seeded_fork
                        && copy_owner.is_none()
                        && counter.is_none()
                        && inherited_total.is_none()
                        && !defer_seeded_check
                    {
                        checked_seeded_fork = true;
                        if silent {
                            if parent_totals
                                .is_some_and(|totals| totals.contains(&total_digest(total)))
                            {
                                inherited_total = Some(total_usage);
                            } else {
                                unverified_seed = true;
                            }
                        } else if let Some(last) = last {
                            if !same_counts(total, last) {
                                let last_usage = codex_measures(last).ok();
                                let raw_diff = total
                                    .total
                                    .zip(last.total)
                                    .and_then(|(total, last)| total.checked_sub(last));
                                if let Some(seed) = last_usage
                                    .and_then(|last| checked_sub_measures(&total_usage, &last))
                                    && seed_matches_parent(&seed, raw_diff, parent_totals)
                                {
                                    inherited_total = Some(seed);
                                } else {
                                    unverified_seed = true;
                                }
                            }
                        } else if !same_usage(&total_usage, &TokenMeasures::default()) {
                            unverified_seed = true;
                        }
                    }
                    // Without an inherited total, a decrease after an inconsistent step is
                    // the counter rules' own reset, which counts the step's last usage.
                    if check_next
                        && restarts
                        && copy_owner.is_none()
                        && counter.is_none()
                        && let Some(baseline) = inherited_total
                    {
                        let tracker = RunningTotal::inheriting(baseline);
                        if tracker.clone().observe(&total_usage, None)?.event == CounterEvent::Reset
                        {
                            counter = Some(tracker);
                            check_next = false;
                        }
                    }
                    // An unmarked fork's first own step is checked as a declared boundary's
                    // is, even before any copied counter gives it an inherited total.
                    let needs_baseline = check_next
                        || unverified_seed
                        || inherited_total.is_some()
                        || matches!(
                            native_boundary,
                            NativeBoundary::At(_) | NativeBoundary::Unmarked
                        );
                    if copy_owner.is_none() && counter.is_none() && needs_baseline {
                        // Only an estimate or an unreadable twin skips the first-step check;
                        // an omitted `last_token_usage` key checks like `last_token_usage:
                        // null` (`TokenMeasures::default()`) so an unverified delta after a
                        // boundary is never blindly charged (`uro-px9o`).
                        let last_usage = match last {
                            Some(_) if estimated => None,
                            Some(last) => codex_measures(last).ok(),
                            None => Some(TokenMeasures::default()),
                        };
                        let excluded =
                            last.filter(|_| !estimated).and_then(|last| codex_measures(last).ok());
                        match first_step(inherited_total, &total_usage, last_usage.as_ref())? {
                            FirstStep::Continues(tracker) => {
                                counter = Some(tracker);
                                check_next = false;
                            }
                            FirstStep::Repeated => continue,
                            FirstStep::Unseeded => {
                                push(
                                    &mut diagnostics,
                                    Diagnostic::new(
                                        DiagnosticCode::CodexCounterEpochReset,
                                        thread_ids.get(file_thread_text).cloned(),
                                        [view.evidence],
                                        UNSEEDED_COUNTER_DETAIL,
                                    ),
                                )?;
                                counter = Some(RunningTotal::new());
                                check_next = false;
                            }
                            FirstStep::Lowered => {
                                push(
                                    &mut diagnostics,
                                    Diagnostic::new(
                                        DiagnosticCode::CodexCounterEpochReset,
                                        thread_ids.get(file_thread_text).cloned(),
                                        [view.evidence],
                                        "Codex cumulative usage decreased and opened a new counter epoch",
                                    ),
                                )?;
                                inherited_total = Some(total_usage);
                                continue;
                            }
                            FirstStep::Unverified => {
                                // After an inconsistent step, a step that cannot be checked
                                // against it is excluded with it.
                                if check_next {
                                    inconsistent.exclude(view.evidence, line);
                                } else {
                                    unverified.add(view.evidence, excluded);
                                }
                                copy_owner = Some(None);
                            }
                        }
                    }
                    if let Some(copy_owner) = copy_owner {
                        // A verified parent cumulative total proves the foreign prefix up to
                        // this line belongs to the copied parent.
                        if copied_total {
                            foreign_prefix.pending_unended = UnverifiedUsage::default();
                        }
                        // In a legacy foreign prefix with no evidence ending it (absent parent
                        // or pre-0.100 turns without `turn_id`), counter steps past the first
                        // copied baseline that are not verified parent totals cannot be proven
                        // copies (`uro-v65i`). Buffer them in `pending_unended` and flush to
                        // `unverified` at EOF only if the foreign prefix never ended (`A1`).
                        let unended_legacy_step = scope != CounterScope::Direct
                            && !native_boundary.is_declared()
                            && active_thread != file_thread
                            && !copied_total
                            && !unplaced
                            && !silent
                            && (foreign_prefix.unended_turn
                                || !parents.turns.contains_key(strings.resolve(active_thread)))
                            && foreign_prefix.counter_seen
                            && inherited_total.as_ref().is_some_and(|prev| total_usage != *prev);
                        if unended_legacy_step {
                            let last_usage = last
                                .filter(|_| !estimated)
                                .and_then(|last| codex_measures(last).ok());
                            foreign_prefix.pending_unended.add(view.evidence, last_usage);
                        }
                        if active_thread != file_thread {
                            foreign_prefix.counter_seen = true;
                        }
                        inherited_total = Some(total_usage);
                        if let Some(last) = last {
                            if scope == CounterScope::Mixed {
                                let response = copy_owner
                                    .and_then(|owner| last_response_by_thread.get(owner))
                                    .map(|response| strings.resolve(*response));
                                observations.push(copied_counter_observation(
                                    &view,
                                    last,
                                    copy_owner,
                                    response,
                                    thread_ids,
                                    current_context.as_ref(),
                                )?);
                            } else {
                                observations.push(counter_observation(
                                    &view,
                                    Some(last),
                                    total,
                                    CounterObservation {
                                        role: ObservationRole::Copy,
                                        owner: copy_owner,
                                        thread_ids,
                                        context: current_context.as_ref(),
                                        delta: None,
                                    },
                                )?);
                            }
                        }
                        continue;
                    }

                    if defer_seeded_check {
                        if estimated {
                            let context_fill = total.input.unwrap_or(0) == 0
                                && total.output.unwrap_or(0) == 0
                                && total.total.unwrap_or(0) > 0;
                            push(
                                &mut diagnostics,
                                Diagnostic::new(
                                    if context_fill {
                                        DiagnosticCode::CodexEstimateContextWindowFill
                                    } else {
                                        DiagnosticCode::CodexEstimateCompaction
                                    },
                                    thread_ids.get(file_thread_text).cloned(),
                                    [view.evidence],
                                    "Codex emitted an estimate with zero input and output tokens",
                                ),
                            )?;
                        }
                        continue;
                    }

                    let tracker = counter.get_or_insert_with(|| {
                        inherited_total.map_or_else(RunningTotal::new, RunningTotal::inheriting)
                    });
                    let step = tracker.observe(&total_usage, None)?;
                    if step.event == CounterEvent::Reset {
                        push(
                            &mut diagnostics,
                            Diagnostic::new(
                                DiagnosticCode::CodexCounterEpochReset,
                                thread_ids.get(file_thread_text).cloned(),
                                [view.evidence],
                                "Codex cumulative usage decreased and opened a new counter epoch",
                            ),
                        )?;
                    }
                    if estimated {
                        let context_fill = total.input.unwrap_or(0) == 0
                            && total.output.unwrap_or(0) == 0
                            && total.total.unwrap_or(0) > 0;
                        push(
                            &mut diagnostics,
                            Diagnostic::new(
                                if context_fill {
                                    DiagnosticCode::CodexEstimateContextWindowFill
                                } else {
                                    DiagnosticCode::CodexEstimateCompaction
                                },
                                thread_ids.get(file_thread_text).cloned(),
                                [view.evidence],
                                "Codex emitted an estimate with zero input and output tokens",
                            ),
                        )?;
                        continue;
                    }
                    // Codex lowers its running total at compaction rather than restarting
                    // it, so after a decrease the new total is not one request's usage:
                    // the record's own last usage is, which the observation takes when it
                    // has no delta, and a decrease whose last usage is absent or has no
                    // input or output reports no new response (`uro-px9o`). Where the
                    // counter did restart from zero, the new total and the last usage agree.
                    let charged = match step.event {
                        CounterEvent::Repeated => false,
                        CounterEvent::Reset => last.is_some() && !silent,
                        CounterEvent::Advanced | CounterEvent::Gap { .. } => true,
                    };
                    if charged && !twin {
                        observations.push(counter_observation(
                            &view,
                            last,
                            total,
                            CounterObservation {
                                role: ObservationRole::Original,
                                owner: Some(file_thread_text),
                                thread_ids,
                                context: current_context.as_ref(),
                                delta: (step.event != CounterEvent::Reset).then_some(step.delta),
                            },
                        )?);
                    }
                } else if let Some(total) = total.as_ref().filter(|_| scope == CounterScope::Mixed)
                {
                    // In a mixed rollout, usage records account for this counter's response,
                    // so it adds no usage; it still moves the running total a later counted
                    // counter continues, as a counted step would, or that counter's delta
                    // would include it.
                    match codex_measures(total) {
                        Ok(total) => {
                            last_total = Some(total);
                            counter
                                .get_or_insert_with(|| {
                                    inherited_total
                                        .map_or_else(RunningTotal::new, RunningTotal::inheriting)
                                })
                                .observe(&total, None)?;
                        }
                        // Its usage is its record's, so a total that cannot be read excludes
                        // nothing; the next counted step is checked instead.
                        Err(_) => {
                            break_epoch(None, &mut counter, &mut inherited_total, &mut check_next);
                        }
                    }
                }
            }
        }
    }
    if active_thread != file_thread && foreign_prefix.pending_unended.occurrences > 0 {
        unverified.merge(foreign_prefix.pending_unended);
    }
    if parent_thread.is_some() && !has_foreign_meta && copied_prefix {
        copied_regions = copied_regions.saturating_add(1);
    }
    if unverified.occurrences > 0 {
        let subject = thread_ids.get(file_thread_text).cloned();
        let evidence = unverified.evidence;
        push(
            &mut diagnostics,
            Diagnostic::new(
                DiagnosticCode::CodexHistoryBoundaryUnverified,
                subject.clone(),
                evidence.iter().copied(),
                UNVERIFIED_BOUNDARY_DETAIL,
            )
            .with_occurrences(unverified.occurrences),
        )?;
        gaps.push(
            CoverageGap::new(UnobservedReason::UnverifiedHistoryBoundary, subject, evidence)
                .with_excluded(unverified.occurrences, unverified.excluded_tokens),
        );
    }
    if let Some((first_line, error)) = inconsistent.first {
        let subject = thread_ids.get(file_thread_text).cloned();
        let more = match inconsistent.occurrences {
            0 | 1 => String::new(),
            steps => format!("; {steps} records or counter steps of this rollout are excluded"),
        };
        let (code, what) = match error {
            Some(CodexUsageError::InputBelowCache(error)) => (
                DiagnosticCode::CodexInclusiveInputUnderflow,
                format!(
                    "Codex input_tokens {} is below its {} cached and {} cache-write tokens",
                    error.input, error.cache_read, error.cache_write
                ),
            ),
            Some(CodexUsageError::ImplausibleCount) => (
                DiagnosticCode::UsageInconsistency,
                "Codex token count exceeds plausibility bound".to_owned(),
            ),
            None => (
                DiagnosticCode::CodexInclusiveInputUnderflow,
                "Codex cumulative usage cannot be checked against an inconsistent total \
                 before it"
                    .to_owned(),
            ),
        };
        push(
            &mut diagnostics,
            Diagnostic::new(
                code,
                subject.clone(),
                inconsistent.evidence.iter().copied(),
                format!(
                    "{what} at {}:{first_line}, so that usage is excluded as a coverage gap{more}",
                    source.locator,
                ),
            )
            .with_occurrences(inconsistent.occurrences),
        )?;
        gaps.push(
            CoverageGap::new(UnobservedReason::InconsistentUsage, subject, inconsistent.evidence)
                .with_excluded(inconsistent.occurrences, TokenMeasures::default()),
        );
    }
    Ok(SourceObserve { observations, limit_observations, diagnostics, gaps, copied_regions })
}

fn observe_to_observed(
    source: ParsedSource,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    parents: &ParentEvidence,
    admission: &MemoryAdmission,
) -> Result<ObservedSource, AdapterError> {
    let file_thread = source.strings.resolve(source.file_thread).to_owned();
    let counter_totals =
        if source.metas.root == Some(true) { counter_total_digests(&source) } else { Vec::new() };
    let observed = observe_parsed_source(&source, thread_ids, parents, admission)?;
    Ok(ObservedSource {
        id: source.id,
        rows: source.rows,
        file_thread,
        metas: source.metas,
        turns: source.turns,
        counter_totals,
        rollback_windows: source.rollback_windows,
        observations: observed.observations,
        limit_observations: observed.limit_observations,
        diagnostics: observed.diagnostics,
        gaps: observed.gaps,
        copied_regions: observed.copied_regions,
    })
}

fn rollout_id(rollout: &DecodedRollout) -> Option<&AnalyticalId> {
    match rollout {
        DecodedRollout::Observed(observed) => observed.id.as_ref(),
        DecodedRollout::Pending(source) => source.id.as_ref(),
    }
}

fn source_index(table: &SourceTable, id: Option<&AnalyticalId>) -> u32 {
    id.and_then(|id| table.index_of(id)).unwrap_or(0)
}

fn stamp_refs(
    observations: &mut [RequestObservation],
    limits: &mut [ProviderLimitObservation],
    diagnostics: &mut [Diagnostic],
    gaps: &mut [CoverageGap],
    source: u32,
) {
    for observation in observations {
        observation.evidence = observation.evidence.with_source(source);
    }
    for limit in limits {
        limit.evidence = limit.evidence.with_source(source);
    }
    for diagnostic in diagnostics {
        for evidence in &mut diagnostic.evidence {
            *evidence = evidence.with_source(source);
        }
    }
    for gap in gaps {
        for evidence in &mut gap.evidence {
            *evidence = evidence.with_source(source);
        }
    }
}

/// The detail of an inferred legacy copied-history boundary.
const COPIED_DETAIL: &str =
    "Codex copied-history boundary was inferred from legacy rollout records";

/// The diagnostic details `normalize` gives a rollout's own snapshot.
const MALFORMED_DETAIL: &str = "a complete Codex rollout line is malformed";
const PENDING_DETAIL: &str = "the incomplete final Codex rollout line is pending";
const DUPLICATE_DETAIL: &str = "the same Codex thread and rollout were found at multiple locations";
const ORPHAN_DETAIL: &str = "Codex thread names a parent whose rollout was not discovered";

/// The detail `snapshot_losses` writes, beside the loss kinds it lists: at most its
/// literal text and a count, and per loss kind its token and count.
const LOSS_DETAIL: u64 = 64;
const LOSS_ITEM: u64 = 48;

/// The rows one rollout adds to normalization and to every later phase through the session
/// index, beside its source rows ([`model::source_rows`]), charged before its worker
/// returns it (scalable-ingestion plan, "Reservation Model", source and thread rows).
///
/// - **Thread and relationship rows:** its thread's row as `normalize` builds it, sized
///   from its strings without building it ([`thread_row_heap`]), with its entry in the
///   thread map and its slot in the reconciliation input, and its relationship row when
///   its session metadata names a parent.
/// - **The session index's reserve:** the thread's session entry and copy, the paths of
///   this rollout and of the source its evidence cites, and the relationship's copy.
/// - **`normalize`'s per-thread entries:** the thread's name in its set of native threads,
///   its ID map, its metadata map with a copy of the metadata, its turn and total maps and
///   their sets' bases, and the sets of complete, lineage and inferring threads; its
///   dialect version; and an orphan diagnostic when it names a parent.
/// - **Per-source state:** its share of the source table and of the duplicate-location
///   index, and the diagnostics and gap its snapshot can raise.
///
/// A thread several rollouts record is charged once per rollout, an upper bound.
fn normalized_rows(source: &ParsedSource, entry: &ManifestEntry) -> Result<u64, AdapterError> {
    use model::{allocation, btree_entry, diagnostic, grown_vec, hash_base, hash_entry, sizes};
    let size = |bytes: usize| count(bytes);
    let thread = source.strings.resolve(source.file_thread);
    let text = allocation(size(thread.len()));
    let own = source.metas.own.as_deref();
    let parent = own.is_some_and(|(meta, _)| meta.parent().is_some());
    let row = thread_row_heap(thread, &thread_identity(thread)?, own);
    let relationship = size(size_of::<Relationship>());
    let evidence = allocation(size(size_of::<EvidenceRef>()));
    let link = if parent { 3 * relationship + evidence } else { 0 };
    let rows = btree_entry(sizes::ID, sizes::THREAD) + allocation(sizes::THREAD) + row + link;

    let paths = std::iter::once(&entry.file).chain(&entry.twins).fold(0, |total, file| {
        total
            + grown_vec(1, size(size_of::<PathBuf>()))
            + allocation(size(file.path.as_os_str().len()))
    });
    let index = btree_entry(sizes::ID, size(size_of::<crate::selection::IndexedSession>()))
        + row
        + 2 * paths
        + if parent { relationship + link } else { 0 };

    let string = size(size_of::<String>());
    let digest_set = size(size_of::<HashSet<TurnDigest>>());
    let maps = btree_entry(string, 0)
        + btree_entry(string, sizes::ID)
        + own.map_or(0, |(meta, _)| {
            btree_entry(string, size(size_of::<(SessionMeta, EvidenceRef)>())) + text + meta.heap()
        })
        + source
            .metas
            .cli_version
            .as_ref()
            .map_or(0, |version| btree_entry(sizes::ID, string) + allocation(size(version.len())))
        + 2 * (hash_entry(string + digest_set) + text + hash_base(size(size_of::<TurnDigest>())))
        + hash_entry(string + size(size_of::<Vec<RollbackWindow>>()))
        + hash_entry(string)
        + hash_entry(sizes::STR + size(size_of::<(bool, u32)>()))
        + 2 * hash_entry(sizes::STR)
        + 5 * text
        + if parent { diagnostic(size(ORPHAN_DETAIL.len()), 1) } else { 0 };

    let losses = size(entry.failures.len() + entry.changes.len());
    let snapshot = 8 * sizes::ID
        + btree_entry(sizes::STR, sizes::LIST)
        + grown_vec(1, sizes::POINTER)
        + diagnostic(size(DUPLICATE_DETAIL.len()), 1)
        + if entry.first_malformed.is_some() {
            diagnostic(size(MALFORMED_DETAIL.len()), 1)
        } else {
            0
        }
        + if entry.cutoff.pending_tail.is_some() {
            diagnostic(size(PENDING_DETAIL.len()), 1)
        } else {
            0
        }
        + if losses > 0 {
            3 * size(size_of::<CoverageGap>())
                + evidence
                + losses * btree_entry(sizes::STR, size(size_of::<u64>()))
                + diagnostic(
                    LOSS_DETAIL + losses * LOSS_ITEM + super::snapshot_loss_path_bytes(entry),
                    1,
                )
        } else {
            0
        };
    Ok(rows + index + maps + snapshot)
}

/// The thread row `normalize` builds for the native thread `native`, from its own session
/// metadata and the evidence that cites it, when its rollouts record one.
fn thread_row(
    native: &str,
    identity: StoredIdentity,
    meta: Option<&(SessionMeta, EvidenceRef)>,
) -> Thread {
    let (meta, evidence) = meta.map(|(meta, evidence)| (meta, *evidence)).unzip();
    let mut native_key = BTreeMap::new();
    native_key.insert("thread_id".to_owned(), native.to_owned());
    Thread {
        identity,
        basis: IdentityBasis::Native,
        aliases: Vec::new(),
        native_key,
        source: meta.and_then(|meta| meta.source.clone()).map_or(Basis::Unknown, Basis::Observed),
        initiator: meta
            .and_then(|meta| meta.thread_source.clone())
            .map_or(Basis::Unknown, Basis::Observed),
        purpose: Basis::Unknown,
        execution_environment: Basis::Observed("local".to_owned()),
        project: meta.and_then(|meta| meta.project.clone()).map_or(Basis::Unknown, Basis::Inferred),
        account: Basis::Unknown,
        evidence: evidence.map(|evidence| vec![evidence]).unwrap_or_default(),
    }
}

/// The deep size of the row [`thread_row`] builds for `native` with `identity` and `meta`,
/// from the lengths of the strings it copies, without building it: the identity, the
/// native key's one entry, the copied metadata strings, the execution environment and the
/// one-element evidence vector.
fn thread_row_heap(
    native: &str,
    identity: &StoredIdentity,
    meta: Option<&(SessionMeta, EvidenceRef)>,
) -> u64 {
    use model::{allocation, btree_map, sized_vec};
    let text = |text: &str| allocation(count(text.len()));
    let copied = |field: Option<&String>| field.map_or(0, |value| text(value));
    let string = count(size_of::<String>());
    let meta = meta.map(|(meta, _)| meta);
    identity.heap()
        + btree_map(1, string, string)
        + text("thread_id")
        + text(native)
        + copied(meta.and_then(|meta| meta.source.as_ref()))
        + copied(meta.and_then(|meta| meta.thread_source.as_ref()))
        + text("local")
        + copied(meta.and_then(|meta| meta.project.as_ref()))
        + if meta.is_some() { sized_vec(1, count(size_of::<EvidenceRef>())) } else { 0 }
}

/// The modeled heap of building the rollouts' observations (scalable-ingestion plan,
/// "Phases and Checkpoints"), from exact counts once every worker has joined: the
/// construction estimate of the model ([`model::construction_estimate`]) over the waiting
/// rollouts' records and payloads and the observed rollouts' built state; plus, held once,
/// the rows decoding charged for each rollout's thread and normalization
/// ([`normalized_rows`]), 3 × each row of a worker-observed rollout's diagnostics and gaps
/// for `normalize`'s doubling vectors, the per-thread pricing entries and settings
/// snapshots waiting rollouts will observe, one waiting rollout's observation bases at a
/// time, the bases of `normalize`'s own maps and vectors, the manifest and the vector of
/// rollouts. [`model::ConstructionCounts::metadata`] stays zero: these terms replace it.
fn construction_estimate(rollouts: &[DecodedRollout], manifest: &SnapshotManifest) -> u64 {
    let mut counts = model::ConstructionCounts::default();
    let mut held = manifest.entries.heap()
        + model::sized_vec(count(rollouts.len()), count(size_of::<DecodedRollout>()))
        + charges::NORMALIZE_BASES;
    let mut waiting = false;
    for rollout in rollouts {
        match rollout {
            DecodedRollout::Pending(source) => {
                waiting = true;
                held += source.rows;
                counts.decoded_records += count(source.records.len());
                counts.largest_source_slots =
                    counts.largest_source_slots.max(count(source.observation_slots));
                counts.limit_rows += source.limit_rows;
                let mut payload = source.strings.heap()
                    + source.counts.heap()
                    + source.metas.heap()
                    + source.turns.heap()
                    + source.rollback_windows.heap()
                    + source.locator.heap();
                held += model::grown_vec(
                    count(source.rollback_windows.len()),
                    count(size_of::<RollbackWindow>()),
                );
                let mut snapshot: Option<&Arc<RateLimits>> = None;
                for record in &source.records {
                    match &record.kind {
                        RecordKind::TurnContext { .. } => counts.turn_contexts += 1,
                        RecordKind::UsageRecord(_) | RecordKind::Compacted(Some(_)) => {
                            counts.request_records += 1;
                        }
                        RecordKind::Compacted(None) => {}
                        RecordKind::TokenCount { usage, limits, .. } => {
                            counts.request_records += u64::from(usage.0 != 0);
                            if let Some(limits) = limits {
                                if snapshot.is_none_or(|previous| !Arc::ptr_eq(previous, limits)) {
                                    payload += charges::SNAPSHOT + limits.heap();
                                }
                                snapshot = Some(limits);
                            }
                        }
                        RecordKind::SessionMeta { provider, .. } => {
                            if provider.is_some() {
                                held += charges::PRICING_ENTRY;
                            }
                        }
                        RecordKind::ThreadSettingsApplied { settings, .. } => {
                            if settings.is_some() {
                                held += charges::SETTINGS + charges::PRICING_ENTRY;
                            }
                        }
                    }
                }
                counts.decoded_payload += payload;
            }
            DecodedRollout::Observed(observed) => {
                held += observed.rows;
                counts.request_records += count(observed.observations.len());
                counts.turn_contexts += count(observed.turns.len());
                counts.limit_rows += count(observed.limit_observations.len());
                counts.built_observations += observed.observations.heap()
                    + observed.limit_observations.heap()
                    + observed.diagnostics.heap()
                    + observed.gaps.heap();
                // `normalize` appends the rollout's diagnostics and gaps to its own vectors,
                // which double while this rollout's are live: 3 × each row. Their heap moves
                // with the rows. It may also index the root's counter totals and rollback
                // windows into `ParentEvidence`.
                held += 3
                    * (count(observed.diagnostics.len()) * model::sizes::DIAGNOSTIC
                        + count(observed.gaps.len()) * count(size_of::<CoverageGap>()))
                    + count(observed.counter_totals.len())
                        * model::hash_entry(count(size_of::<TotalDigest>()))
                    + model::grown_vec(
                        count(observed.rollback_windows.len()),
                        count(size_of::<RollbackWindow>()),
                    );
                counts.decoded_payload += observed.metas.heap()
                    + observed.turns.heap()
                    + observed.counter_totals.heap()
                    + observed.rollback_windows.heap()
                    + observed.file_thread.heap();
            }
        }
    }
    if waiting {
        held += charges::OBSERVE_BASES;
    }
    model::construction_estimate(Agent::Codex, &counts).total() + held
}

/// Builds the rollouts' observations and threads, reconciles them and commits the ledger,
/// each phase under its admission checkpoint.
fn normalize(
    rollouts: Vec<DecodedRollout>,
    mut manifest: SnapshotManifest,
    mut thread_ids: BTreeMap<String, AnalyticalId>,
    decoding: &Decoding<'_>,
    dangling_roots: &[PathBuf],
    unreadable_diag: Option<Diagnostic>,
    unreadable_gaps: Vec<CoverageGap>,
) -> Result<Ingested, AdapterError> {
    decoding.construct(Agent::Codex, construction_estimate(&rollouts, &manifest))?;
    let source_table = SourceTable::from_ids(
        rollouts.iter().filter_map(rollout_id).cloned().chain(
            manifest
                .entries
                .iter()
                .filter_map(|entry| entry.source.as_ref().map(|source| source.id.clone())),
        ),
    );
    for entry in &mut manifest.entries {
        let Some(id) = entry.source.as_ref() else { continue };
        let Some(index) = source_table.index_of(&id.id) else { continue };
        if let Some(evidence) = &mut entry.first_malformed {
            *evidence = evidence.with_source(index);
        }
    }
    let mut source_versions: BTreeMap<AnalyticalId, String> = BTreeMap::new();
    let mut native_threads: BTreeSet<String> = BTreeSet::new();
    // Session metadata is copied out, one per thread, so each rollout's records can be
    // freed as soon as its observations are built.
    let mut meta_by_thread: BTreeMap<String, (SessionMeta, EvidenceRef)> = BTreeMap::new();
    for rollout in &rollouts {
        let (id, file_thread, metas) = match rollout {
            DecodedRollout::Observed(observed) => {
                (observed.id.as_ref(), observed.file_thread.as_str(), &observed.metas)
            }
            DecodedRollout::Pending(source) => {
                (source.id.as_ref(), source.strings.resolve(source.file_thread), &source.metas)
            }
        };
        if let (Some(id), Some(version)) = (id, &metas.cli_version) {
            source_versions.entry(id.clone()).or_insert_with(|| version.clone());
        }
        native_threads.insert(file_thread.to_owned());
        if let Some(own) = &metas.own {
            let evidence = own.1.with_source(source_index(&source_table, id));
            meta_by_thread
                .entry(file_thread.to_owned())
                .or_insert_with(|| (own.0.clone(), evidence));
        }
    }
    for native in &native_threads {
        if let std::collections::btree_map::Entry::Vacant(slot) = thread_ids.entry(native.clone()) {
            slot.insert(thread_identity(native)?.id);
        }
    }

    let mut threads = BTreeMap::new();
    for native in native_threads {
        let identity = thread_identity(&native)?;
        thread_ids.insert(native.clone(), identity.id.clone());
        let thread = thread_row(&native, identity, meta_by_thread.get(&native));
        threads.insert(thread.identity.id.clone(), thread);
    }

    let mut relationships = Vec::new();
    for (thread, (meta, evidence)) in &meta_by_thread {
        let relation = meta
            .parent_thread_id
            .as_deref()
            .map(|parent| (parent, RelationshipKind::Spawn))
            .or_else(|| {
                meta.forked_from_id.as_deref().map(|parent| (parent, RelationshipKind::Fork))
            });
        let Some((parent, kind)) = relation else { continue };
        let (Some(from), Some(to)) = (thread_ids.get(parent), thread_ids.get(thread)) else {
            continue;
        };
        relationships.push(Relationship {
            kind,
            from: from.clone(),
            to: to.clone(),
            confidence: Confidence::Proven,
            evidence: vec![*evidence],
        });
    }

    // Reserve per rollout after earlier observation vectors have been moved. A single
    // reserve for every row would allocate the 232-byte observation table while every
    // worker result still holds its own copy.
    let charge_diag = |diag: &Diagnostic| -> Result<(), AdapterError> {
        decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(diag))?;
        Ok(())
    };
    let charge_gap = |gap: &CoverageGap| -> Result<(), AdapterError> {
        let bytes = 3 * count(size_of::<CoverageGap>()) + gap.heap();
        decoding.admission.try_charge(Component::Payloads, bytes)?;
        Ok(())
    };
    let mut observations = Vec::new();
    let (mut diagnostics, malformed_gaps) = source_diagnostics(&manifest, &source_table);
    let (losses, mut gaps) = super::snapshot_losses(&manifest, "Codex rollout", |entry| {
        let id = &entry.source.as_ref()?.id;
        Some(EvidenceRef::new(source_index(&source_table, Some(id)), 0, 0))
    });
    diagnostics.extend(losses);
    for gap in malformed_gaps {
        charge_gap(&gap)?;
        gaps.push(gap);
    }
    if !dangling_roots.is_empty() {
        let count = u64::try_from(dangling_roots.len()).unwrap_or(u64::MAX);
        let paths = super::format_offending_paths(dangling_roots.iter().map(PathBuf::as_path));
        let diag = Diagnostic::new(
            DiagnosticCode::SourceIncomplete,
            None,
            Vec::new(),
            format!(
                "{count} Codex session root(s) are dangling or unmounted symlinks and could not be read: {paths}"
            ),
        )
        .with_occurrences(count);
        charge_diag(&diag)?;
        diagnostics.push(diag);
        for _ in 0..count {
            let gap = CoverageGap::new(UnobservedReason::UnreadableSource, None, Vec::new());
            charge_gap(&gap)?;
            gaps.push(gap);
        }
    }
    if let Some(diag) = unreadable_diag {
        charge_diag(&diag)?;
        diagnostics.push(diag);
    }
    super::merge_source_incomplete(&mut diagnostics);
    for gap in unreadable_gaps {
        charge_gap(&gap)?;
        gaps.push(gap);
    }
    let (link_diag, link_gaps) = super::skipped_link_losses(&manifest.skipped_links, "Codex");
    if let Some(diag) = link_diag {
        charge_diag(&diag)?;
        diagnostics.push(diag);
    }
    for gap in link_gaps {
        charge_gap(&gap)?;
        gaps.push(gap);
    }
    let mut newer_versions: u64 = 0;
    let mut highest_version: Option<((u64, u64, u64), String)> = None;
    for version in source_versions.values() {
        if let Some(parsed) = super::parse_semver_prefix(version)
            && parsed > NEWEST_TESTED_CODEX_VERSION
        {
            newer_versions = newer_versions.saturating_add(1);
            if highest_version.as_ref().is_none_or(|(prev, _)| parsed > *prev) {
                highest_version = Some((parsed, version.clone()));
            }
        }
    }
    if let Some((_, highest)) = highest_version.as_ref()
        && let Some(diag) = super::format_drift_diagnostic(
            "Codex",
            NEWEST_TESTED_CODEX_LABEL,
            newer_versions,
            highest,
        )
    {
        charge_diag(&diag)?;
        diagnostics.push(diag);
    }
    for (thread, (meta, evidence)) in &meta_by_thread {
        if meta.parent().is_some_and(|parent| !thread_ids.contains_key(parent)) {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::ThreadOrphan,
                thread_ids.get(thread).cloned(),
                [*evidence],
                ORPHAN_DETAIL,
            ));
        }
    }
    let mut copied_regions = 0_u64;
    let mut limit_observations = Vec::new();
    let mut known_turns = KnownTurns::new();
    // Per discovered thread: whether any rollout is a root (`metas.root == Some(true)`),
    // and how many rollouts without `history_base` belong to it. Multi-file root threads
    // suppress initial-from-zero rollback windows so a continuation file starting at a
    // prior file's cumulative total never fabricates a `(0, prior_total]` window.
    let mut root_threads: HashMap<&str, (bool, u32)> = HashMap::new();
    for rollout in &rollouts {
        let (metas, file_thread, turns) = match rollout {
            DecodedRollout::Observed(observed) => {
                (&observed.metas, observed.file_thread.as_str(), &observed.turns)
            }
            DecodedRollout::Pending(source) => {
                (&source.metas, source.strings.resolve(source.file_thread), &source.turns)
            }
        };
        let entry = root_threads.entry(file_thread).or_insert((false, 0));
        entry.0 |= metas.root == Some(true);
        if !metas.own.as_deref().is_some_and(|(meta, _)| meta.history_base) {
            entry.1 = entry.1.saturating_add(1);
        }
        known_turns.entry(file_thread.to_owned()).or_default().extend(turns.iter().copied());
    }
    // A root decides a child's migrated prefix only when none of its rollouts holds
    // lineage: a parent link (top-level, or nested in an old-format subagent's `source`),
    // a boundary or another thread's header means its rollout may lack turns the child
    // copied.
    let mut lineage_threads: HashSet<&str> = HashSet::new();
    for rollout in &rollouts {
        let (thread, metas) = match rollout {
            DecodedRollout::Observed(observed) => (observed.file_thread.as_str(), &observed.metas),
            DecodedRollout::Pending(source) => {
                (source.strings.resolve(source.file_thread), &source.metas)
            }
        };
        if metas.lineage {
            lineage_threads.insert(thread);
        }
    }
    let complete: HashSet<String> = root_threads
        .iter()
        .filter(|&(thread, &(is_root, _))| is_root && !lineage_threads.contains(*thread))
        .map(|(thread, _)| (*thread).to_owned())
        .collect();
    // Collect complete roots whose cumulative totals and rollback windows are needed:
    // parents of migrated/unmarked forks deciding prefixes by turns, bounded-migrated
    // children discounting verified parent seeds (`uro-zq65`), counter-only native paginated
    // forks checking seeded first counters (`uro-p12c`), and foreign-header threads
    // referenced by legacy rollouts (`A2`, `uro-lk0l`, `uro-v65i`, `uro-eh0d`).
    let mut inferring_parents: HashSet<&str> = HashSet::new();
    for rollout in &rollouts {
        let DecodedRollout::Pending(source) = rollout else { continue };
        let own_meta = source.metas.own.as_deref().map(|(meta, _)| meta);
        let boundary = NativeBoundary::of_rollout(source, || false);
        if (infers_prefix_turns(source, boundary)
            || needs_seed_parent_totals(source)
            || (source.counter_scope != CounterScope::Direct
                && own_meta.is_some_and(|meta| meta.paginated && meta.parent().is_some())))
            && let Some(parent) = own_meta.and_then(SessionMeta::parent)
            && complete.contains(parent)
        {
            inferring_parents.insert(parent);
        }
        if source.counter_scope != CounterScope::Direct && source.metas.foreign {
            for record in &source.records {
                if let RecordKind::SessionMeta { id: Some(id), .. } = record.kind
                    && id != source.file_thread
                {
                    let foreign = source.strings.resolve(id);
                    if complete.contains(foreign) {
                        inferring_parents.insert(foreign);
                    }
                }
            }
        }
    }
    let mut parent_totals: HashMap<String, HashSet<TotalDigest>> = HashMap::new();
    let mut parent_rollbacks: HashMap<String, Vec<RollbackWindow>> = HashMap::new();
    for rollout in &rollouts {
        match rollout {
            DecodedRollout::Pending(source) => {
                let thread = source.strings.resolve(source.file_thread);
                if source.metas.root == Some(true) && inferring_parents.contains(thread) {
                    parent_totals
                        .entry(thread.to_owned())
                        .or_default()
                        .extend(counter_totals(source));
                    let allow_initial =
                        root_threads.get(thread).is_some_and(|&(_, non_base)| non_base == 1);
                    let mut windows = source
                        .rollback_windows
                        .iter()
                        .copied()
                        .filter(|window| allow_initial || window.low != [0; 5])
                        .peekable();
                    if windows.peek().is_some() {
                        parent_rollbacks.entry(thread.to_owned()).or_default().extend(windows);
                    }
                }
            }
            DecodedRollout::Observed(observed) => {
                let thread = observed.file_thread.as_str();
                if observed.metas.root == Some(true) && inferring_parents.contains(thread) {
                    parent_totals
                        .entry(thread.to_owned())
                        .or_default()
                        .extend(observed.counter_totals.iter().copied());
                    let allow_initial =
                        root_threads.get(thread).is_some_and(|&(_, non_base)| non_base == 1);
                    let mut windows = observed
                        .rollback_windows
                        .iter()
                        .copied()
                        .filter(|window| allow_initial || window.low != [0; 5])
                        .peekable();
                    if windows.peek().is_some() {
                        parent_rollbacks.entry(thread.to_owned()).or_default().extend(windows);
                    }
                }
            }
        }
    }
    drop((root_threads, lineage_threads, inferring_parents));
    let parents = ParentEvidence {
        turns: known_turns,
        totals: parent_totals,
        rollbacks: parent_rollbacks,
        complete,
    };
    for rollout in rollouts {
        match rollout {
            DecodedRollout::Observed(mut observed) => {
                let index = source_index(&source_table, observed.id.as_ref());
                stamp_refs(
                    &mut observed.observations,
                    &mut observed.limit_observations,
                    &mut observed.diagnostics,
                    &mut observed.gaps,
                    index,
                );
                copied_regions = copied_regions.saturating_add(observed.copied_regions);
                observations.reserve(observed.observations.len());
                observations.append(&mut observed.observations);
                limit_observations.append(&mut observed.limit_observations);
                diagnostics.append(&mut observed.diagnostics);
                gaps.append(&mut observed.gaps);
            }
            DecodedRollout::Pending(source) => {
                let index = source_index(&source_table, source.id.as_ref());
                let mut observed =
                    observe_parsed_source(&source, &thread_ids, &parents, decoding.admission)?;
                stamp_refs(
                    &mut observed.observations,
                    &mut observed.limit_observations,
                    &mut observed.diagnostics,
                    &mut observed.gaps,
                    index,
                );
                copied_regions = copied_regions.saturating_add(observed.copied_regions);
                observations.reserve(observed.observations.len());
                observations.append(&mut observed.observations);
                limit_observations.append(&mut observed.limit_observations);
                diagnostics.append(&mut observed.diagnostics);
                gaps.append(&mut observed.gaps);
            }
        }
    }
    observations.shrink_to_fit();
    // Only the input, the manifest and the dialect versions stay through reconciliation.
    drop((parents, meta_by_thread, thread_ids));

    // Reconciliation's checkpoints hold the manifest and the versions beside the input,
    // and the finalize checkpoint also the source rows built from them before the commit.
    let held = manifest.entries.heap() + source_versions.heap();
    let after = super::source_rows_after(&manifest.entries, &source_versions);
    let mut ledger = decoding.reconcile(
        Agent::Codex,
        ReconcileInput {
            threads: threads.into_values().collect(),
            relationships,
            requests: observations,
            limit_observations,
            gaps,
            diagnostics,
            source_table,
            ..ReconcileInput::default()
        },
        &LatestRevision,
        held,
        after,
    )?;
    ledger.coverage.copies = ledger.coverage.copies.saturating_add(copied_regions);
    ledger.diagnostics.retain(|diagnostic| diagnostic.code != DiagnosticCode::CopyWithoutOriginal);
    let threads = std::mem::take(&mut ledger.threads);
    let relationships = std::mem::take(&mut ledger.relationships);
    let limit_observations = std::mem::take(&mut ledger.limit_observations);
    let sources = manifest
        .entries
        .iter()
        .cloned()
        .map(|snapshot| SourceArtifact {
            dialect_version: snapshot
                .source
                .as_ref()
                .and_then(|source| source_versions.get(&source.id))
                .cloned()
                .map_or(Basis::Unknown, Basis::Observed),
            capability: SourceCapability::Supported,
            snapshot,
        })
        .collect();
    let ingested =
        Ingested { manifest, sources, threads, relationships, ledger, limit_observations };
    decoding.commit(Agent::Codex, &ingested)?;
    Ok(ingested)
}

/// Enclosing foreign-prefix state passed to [`unnamed_settings_stays_foreign_cached`].
#[derive(Clone, Copy)]
struct ForeignLookahead<'a> {
    active_thread: Sym,
    foreign_stack: &'a [Sym],
    parent_sym: Option<Sym>,
}

impl<'a> ForeignLookahead<'a> {
    fn threads(self, file_thread: Sym) -> impl Iterator<Item = Sym> + 'a {
        self.foreign_stack
            .iter()
            .copied()
            .chain(std::iter::once(self.active_thread))
            .chain(self.parent_sym)
            .filter(move |&thread| thread != file_thread)
    }
}

/// Cached lookahead result for [`unnamed_settings_stays_foreign_cached`].
#[derive(Clone, Copy)]
struct StaysForeignCache {
    active_thread: Sym,
    stack_len: usize,
    until_index: usize,
    result: bool,
}

/// Returns `true` when an unnamed `thread_settings_applied` event inside a foreign copied
/// prefix is followed (before the first unrecorded turn or this rollout's own named line)
/// by a turn, header, settings event, usage record, compacted record, or cumulative total
/// belonging to any enclosing foreign thread, proving the settings event itself was part
/// of the copied prefix (`uro-lk0l`, `uro-r8si`).
///
/// Memoizes the decisive index in `cache` keyed by `(active_thread, foreign_stack.len())`
/// so repeated unnamed settings events inside one foreign prefix scan the rollout in O(N)
/// total time rather than O(N^2) (`A5`).
fn unnamed_settings_stays_foreign_cached(
    source: &ParsedSource,
    start: usize,
    mut reader: CountReader<'_>,
    lookahead: ForeignLookahead<'_>,
    parents: &ParentEvidence,
    cache: &mut Option<StaysForeignCache>,
) -> bool {
    if let Some(cached) = *cache
        && cached.active_thread == lookahead.active_thread
        && cached.stack_len == lookahead.foreign_stack.len()
        && start <= cached.until_index
    {
        return cached.result;
    }
    let strings = &source.strings;
    let mut decisive_index = source.records.len();
    let mut result = false;
    for (offset, record) in source.records.iter().skip(start).enumerate() {
        let index = start.saturating_add(offset);
        let [first_usage, _] = reader.record(&record.kind);
        match &record.kind {
            RecordKind::SessionMeta { id: Some(id), .. }
            | RecordKind::ThreadSettingsApplied { thread_id: Some(id), .. } => {
                decisive_index = index;
                result = *id != source.file_thread;
                break;
            }
            RecordKind::UsageRecord(usage) | RecordKind::Compacted(Some(usage))
                if usage.thread_id.is_some() =>
            {
                decisive_index = index;
                result = usage.thread_id != Some(source.file_thread);
                break;
            }
            RecordKind::TurnContext { turn_id: Some(turn), .. } => {
                let digest = turn_digest(strings.resolve(*turn));
                let mut any_recorded = false;
                let mut any_discovered = false;
                let mut all_discovered = true;
                for thread in lookahead.threads(source.file_thread) {
                    match parents.turns.get(strings.resolve(thread)) {
                        Some(turns) => {
                            any_discovered = true;
                            if turns.contains(&digest) {
                                any_recorded = true;
                                break;
                            }
                        }
                        None => {
                            all_discovered = false;
                        }
                    }
                }
                if any_recorded {
                    decisive_index = index;
                    result = true;
                    break;
                }
                if any_discovered && all_discovered {
                    decisive_index = index;
                    result = false;
                    break;
                }
            }
            RecordKind::TokenCount { .. } => {
                if let Some(total) = first_usage.as_ref() {
                    let digest = total_digest(total);
                    if lookahead.threads(source.file_thread).any(|thread| {
                        parents
                            .totals
                            .get(strings.resolve(thread))
                            .is_some_and(|totals| totals.contains(&digest))
                    }) {
                        decisive_index = index;
                        result = true;
                        break;
                    }
                }
            }
            RecordKind::SessionMeta { id: None, .. }
            | RecordKind::TurnContext { turn_id: None, .. }
            | RecordKind::ThreadSettingsApplied { thread_id: None, .. }
            | RecordKind::UsageRecord(_)
            | RecordKind::Compacted(_) => {}
        }
    }
    *cache = Some(StaysForeignCache {
        active_thread: lookahead.active_thread,
        stack_len: lookahead.foreign_stack.len(),
        until_index: decisive_index,
        result,
    });
    result
}

fn legacy_copied_evidence(source: &ParsedSource, parents: &ParentEvidence) -> CopiedEvidence {
    let strings = &source.strings;
    let file_thread = source.file_thread;
    let parent_sym = source.metas.parent_sym.filter(|&parent| parent != file_thread);
    let mut active_thread = file_thread;
    let mut foreign_stack: Vec<Sym> = Vec::new();
    let mut evidence = Vec::new();
    let mut occurrences = 0_u64;
    let mut counts = CountReader::new(&source.counts);
    let mut stays_foreign_cache: Option<StaysForeignCache> = None;
    for (record_index, record) in source.records.iter().enumerate() {
        let _ = counts.record(&record.kind);
        if active_thread != file_thread {
            occurrences = occurrences.saturating_add(record.skipped_before);
        }
        match &record.kind {
            RecordKind::SessionMeta { id, .. } => {
                if let Some(thread_id) = *id {
                    active_thread = thread_id;
                    if active_thread == file_thread {
                        foreign_stack.clear();
                    } else if foreign_stack.last() != Some(&thread_id) {
                        foreign_stack.push(thread_id);
                    }
                }
            }
            RecordKind::TurnContext { turn_id: Some(turn), .. } if active_thread != file_thread => {
                match resolve_foreign_turn(
                    &mut foreign_stack,
                    active_thread,
                    parent_sym,
                    *turn,
                    strings,
                    &parents.turns,
                ) {
                    ForeignTurn::Own => {
                        active_thread = file_thread;
                        foreign_stack.clear();
                    }
                    ForeignTurn::Copied(owner) | ForeignTurn::Unknown(owner) => {
                        active_thread = owner;
                    }
                }
            }
            RecordKind::ThreadSettingsApplied { thread_id, .. } => {
                let stays_foreign = thread_id.is_none()
                    && active_thread != file_thread
                    && unnamed_settings_stays_foreign_cached(
                        source,
                        record_index.saturating_add(1),
                        counts.clone(),
                        ForeignLookahead {
                            active_thread,
                            foreign_stack: &foreign_stack,
                            parent_sym,
                        },
                        parents,
                        &mut stays_foreign_cache,
                    );
                if !stays_foreign {
                    active_thread = thread_id.unwrap_or(file_thread);
                    if active_thread == file_thread {
                        foreign_stack.clear();
                    } else if foreign_stack.last() != Some(&active_thread) {
                        foreign_stack.push(active_thread);
                    }
                }
            }
            RecordKind::TurnContext { .. }
            | RecordKind::UsageRecord(_)
            | RecordKind::Compacted(_)
            | RecordKind::TokenCount { .. } => {}
        }
        if active_thread != file_thread {
            occurrences = occurrences.saturating_add(1);
            evidence.push(record.evidence(0));
        }
    }
    if active_thread != file_thread {
        occurrences = occurrences.saturating_add(source.trailing_skipped);
    }
    CopiedEvidence { evidence, occurrences }
}

struct CopiedEvidence {
    evidence: Vec<EvidenceRef>,
    occurrences: u64,
}

#[derive(Clone, Copy)]
struct CounterObservation<'a> {
    role: ObservationRole,
    owner: Option<&'a str>,
    thread_ids: &'a BTreeMap<String, AnalyticalId>,
    context: Option<&'a TurnContext>,
    delta: Option<TokenMeasures>,
}

fn counter_observation(
    record: &RecordView,
    last: Option<&CodexUsage>,
    total: &CodexUsage,
    counter: CounterObservation<'_>,
) -> Result<RequestObservation, AdapterError> {
    let mut observation = RequestObservation::new(record.evidence);
    observation.role = counter.role;
    observation.owner = counter
        .owner
        .and_then(|owner| counter.thread_ids.get(owner))
        .cloned()
        .map_or(OwnerEvidence::None, OwnerEvidence::Proven);
    if let Some(thread_id) = counter.owner.and_then(|owner| counter.thread_ids.get(owner)) {
        observation.keys.push(
            COUNTER_KEY
                .key(vec![
                    KeyComponent::text(thread_id.to_string()),
                    KeyComponent::text(counter_signature(total)),
                ])?
                .derive()?,
        );
    }
    // A copy keeps its evidence even when its usage cannot be read.
    let usage = match counter.delta {
        Some(delta) => Some(delta),
        None => last.and_then(|last| codex_measures(last).ok()),
    };
    observation.usage = usage.map(Into::into);
    observation.timestamp = record.timestamp;
    if let Some(context) = counter.context {
        apply_context(&mut observation, context);
    }
    Ok(observation)
}

/// Emits one limit observation per reported window, skipping a snapshot identical to the
/// previous one in the same stream of this rollout: owner thread, limit and window.
/// The stream a limit observation collapses within: owner thread, limit name and window.
type LimitStream = (Option<AnalyticalId>, Option<String>, &'static str);

/// Charges a rollout's limit rows and limit streams where observation pushes them.
struct LimitCharges<'a> {
    admission: &'a MemoryAdmission,
    /// The rows decoding charged that no pushed row has used yet.
    rows: u64,
}

impl LimitCharges<'_> {
    /// Charges a new limit stream's entry and its key's copy of the limit name.
    fn stream(&self, limit_name: Option<&str>) -> Result<(), AdapterError> {
        let name = limit_name.map_or(0, |name| model::allocation(count(name.len())));
        Ok(self.admission.try_charge(Component::Payloads, STREAM_ENTRY + name)?)
    }

    /// Charges a limit row, unless decoding charged it with its snapshot.
    fn row(&mut self) -> Result<(), AdapterError> {
        if let Some(rows) = self.rows.checked_sub(1) {
            self.rows = rows;
            return Ok(());
        }
        Ok(self.admission.try_charge(Component::Limits, model::limit_row())?)
    }
}

fn append_limits(
    record: &RecordView,
    limits: &Arc<RateLimits>,
    owner: Option<&str>,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    previous: &mut BTreeMap<LimitStream, Arc<RateLimits>>,
    observations: &mut Vec<ProviderLimitObservation>,
    charges: &mut LimitCharges<'_>,
) -> Result<(), AdapterError> {
    let owner_thread = owner.and_then(|owner| thread_ids.get(owner)).cloned();
    for window in &limits.windows {
        let stream = (owner_thread.clone(), limits.limit_name.clone(), *window);
        let last = previous.get(&stream);
        let repeated = last.is_some_and(|last| last.native == limits.native);
        if last.is_none() {
            charges.stream(limits.limit_name.as_deref())?;
        }
        previous.insert(stream, Arc::clone(limits));
        if repeated {
            continue;
        }
        charges.row()?;
        observations.push(ProviderLimitObservation {
            limit_name: limits.limit_name.as_deref().map(Name::new),
            window: Some(Name::new(window)),
            observed_at: record
                .timestamp
                .map_or(Basis::Unknown, |time| Basis::Observed(time.get())),
            owner_thread: owner_thread.clone(),
            owner_request: None,
            native: Name::new(&limits.native),
            evidence: record.evidence,
        });
    }
    Ok(())
}

fn source_diagnostics(
    manifest: &SnapshotManifest,
    sources: &SourceTable,
) -> (Vec<Diagnostic>, Vec<CoverageGap>) {
    let mut diagnostics = Vec::new();
    let mut gaps = Vec::new();
    let mut locations: BTreeMap<&str, Vec<&crate::sources::manifest::ManifestEntry>> =
        BTreeMap::new();
    for entry in &manifest.entries {
        locations.entry(&entry.locator).or_default().push(entry);
        if let Some(evidence) = &entry.first_malformed {
            diagnostics.push(
                Diagnostic::new(DiagnosticCode::MalformedLine, None, [*evidence], MALFORMED_DETAIL)
                    .with_occurrences(entry.counters.malformed.max(1)),
            );
            gaps.push(
                CoverageGap::new(UnobservedReason::MalformedLine, None, vec![*evidence])
                    .with_excluded(entry.counters.malformed.max(1), TokenMeasures::default()),
            );
        }
        if let (Some(source), Some(tail)) = (&entry.source, entry.cutoff.pending_tail) {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::PendingTail,
                None,
                [EvidenceRef::new(
                    source_index(sources, Some(&source.id)),
                    tail.offset,
                    tail.length,
                )],
                PENDING_DETAIL,
            ));
        }
    }
    for entries in locations.values().filter(|entries| entries.len() > 1) {
        let evidence = entries.iter().filter_map(|entry| {
            entry
                .source
                .as_ref()
                .map(|source| EvidenceRef::new(source_index(sources, Some(&source.id)), 0, 0))
        });
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::CodexRolloutDuplicateLocation,
                None,
                evidence,
                DUPLICATE_DETAIL,
            )
            .with_occurrences(u64::try_from(entries.len()).unwrap_or(u64::MAX)),
        );
    }
    (diagnostics, gaps)
}

fn counter_signature(total: &CodexUsage) -> String {
    [
        total.input,
        total.cached_input,
        total.cache_write_input,
        total.output,
        total.reasoning_output,
        total.total,
    ]
    .map(|count| count.map_or_else(|| "?".to_owned(), |value| value.to_string()))
    .join(":")
}

/// A copy observation of the usage another thread's counter repeats in this rollout, keyed
/// by that thread's latest response when one is known.
fn copied_counter_observation(
    view: &RecordView,
    usage: &CodexUsage,
    owner: Option<&str>,
    response_id: Option<&str>,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    context: Option<&TurnContext>,
) -> Result<RequestObservation, AdapterError> {
    let mut observation = RequestObservation::new(view.evidence);
    observation.role = ObservationRole::Copy;
    observation.owner = owner
        .and_then(|owner| thread_ids.get(owner))
        .cloned()
        .map_or(OwnerEvidence::None, OwnerEvidence::Proven);
    // A copy keeps its evidence even when its usage cannot be read.
    observation.usage = codex_measures(usage).ok().map(Into::into);
    if let Some(response_id) = response_id.filter(|id| !id.is_empty()) {
        observation.keys.push(
            RESPONSE_KEY
                .key(vec![KeyComponent::text(PROVIDER_NAMESPACE), KeyComponent::text(response_id)])?
                .derive()?,
        );
    }
    observation.timestamp = view.timestamp;
    if let Some(context) = context {
        apply_context(&mut observation, context);
    }
    Ok(observation)
}

fn usage_observation(
    record: &RecordView,
    payload: &UsagePayload<'_>,
    default_role: ObservationRole,
    file_thread: &str,
    thread_ids: &BTreeMap<String, AnalyticalId>,
    turns: &Turns,
) -> Result<RequestObservation, AdapterError> {
    let owner = payload.thread_id;
    let mut observation = RequestObservation::new(record.evidence);
    observation.role = if default_role == ObservationRole::Copy || owner != Some(file_thread) {
        ObservationRole::Copy
    } else {
        ObservationRole::Original
    };
    observation.owner = owner
        .and_then(|owner| thread_ids.get(owner))
        .cloned()
        .map_or(OwnerEvidence::None, OwnerEvidence::Proven);
    if let Some(response_id) = payload.response_id.filter(|id| !id.is_empty()) {
        observation.keys.push(
            RESPONSE_KEY
                .key(vec![KeyComponent::text(PROVIDER_NAMESPACE), KeyComponent::text(response_id)])?
                .derive()?,
        );
    }
    if let Some(usage) = &payload.usage {
        // A usage object with no recognized token key counts as no usage (`uro-4z5o`) so
        // `requests_without_usage` accurately marks coverage partial.
        let measures = codex_usage(usage)?;
        if measures != TokenMeasures::default() {
            observation.usage = Some(measures.into());
        }
    }
    observation.timestamp = record.timestamp;
    if let Some(context) = payload.turn.and_then(|turn| turns.get(&turn)) {
        apply_context(&mut observation, context);
    }
    Ok(observation)
}

fn apply_context(observation: &mut RequestObservation, context: &TurnContext) {
    observation.model = context.model.map(|name| ModelName { name, basis: ModelBasis::Requested });
    observation.effort = context.effort;
    observation.pricing = context.pricing;
}

/// Normalizes a usage object; an input below its cache categories or an implausible count
/// above [`crate::ledger::tokens::MAX_PLAUSIBLE_TOKENS`] is the caller's to exclude as
/// inconsistent usage (`uro-3vde`).
fn codex_measures(usage: &CodexUsage) -> Result<TokenMeasures, CodexUsageError> {
    let mut measures = normalize_input(
        InputSemantics::IncludesCache,
        NativeInput {
            input: usage.input,
            cache_read: usage.cached_input,
            cache_write: usage.cache_write_input,
        },
    )
    .map_err(CodexUsageError::InputBelowCache)?;
    measures.output = usage.output;
    measures.reasoning = usage.reasoning_output;
    if !measures.is_plausible()
        || usage.total.is_some_and(|total| total > crate::ledger::tokens::MAX_PLAUSIBLE_TOKENS)
    {
        return Err(CodexUsageError::ImplausibleCount);
    }
    Ok(measures)
}

/// Normalizes a usage object that the record loop already found consistent.
fn codex_usage(usage: &CodexUsage) -> Result<TokenMeasures, AdapterError> {
    match codex_measures(usage) {
        Ok(measures) => Ok(measures),
        Err(CodexUsageError::InputBelowCache(error)) => Err(error.into()),
        Err(CodexUsageError::ImplausibleCount) => Ok(TokenMeasures::default()),
    }
}

/// `n` as a count of bytes or rows, saturating.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn thread_identity(native: &str) -> Result<StoredIdentity, AdapterError> {
    Ok(agent_thread_identity(Agent::Codex, native)?)
}

struct RolloutName {
    thread_id: String,
    rollout_id: String,
}

fn rollout_name(locator: &str) -> RolloutName {
    let name = PathBuf::from(locator)
        .file_name()
        .map_or_else(|| locator.to_owned(), |name| name.to_string_lossy().into_owned());
    let stem = Representation::ALL
        .into_iter()
        .find_map(|representation| name.strip_suffix(representation.suffix()))
        .unwrap_or(&name);
    if let Some((base, rollout)) = stem.rsplit_once('_') {
        let thread = base.get(base.len().saturating_sub(36)..).unwrap_or(base);
        return RolloutName { thread_id: thread.to_owned(), rollout_id: rollout.to_owned() };
    }
    let thread = stem.get(stem.len().saturating_sub(36)..).unwrap_or(stem).to_owned();
    RolloutName { rollout_id: thread.clone(), thread_id: thread }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use proptest::prelude::*;

    use super::{
        CodexUsage, CountReader, CounterRole, CounterScope, Interner, ParsedRecord, RateLimits,
        RecordKind, SourceDecoder, UsageMask, ingest_root, pack_usage,
    };
    use crate::ledger::diagnostics::DiagnosticCode;
    use crate::sources::evidence::EvidenceRef;
    use crate::sources::reader::{RawRecord, RecordDisposition};

    /// Decodes one line as the next line of `decoder`'s rollout.
    fn decode(decoder: &mut SourceDecoder, line: &str) -> RecordDisposition {
        let evidence = EvidenceRef::new(0, 0, u64::try_from(line.len()).unwrap());
        decoder.decode(&RawRecord { evidence: &evidence, bytes: line.as_bytes(), line: 1 })
    }

    /// `normalized_rows` sizes a thread row from its strings exactly as the built row's deep
    /// size, with and without session metadata and its optional strings.
    #[test]
    fn a_thread_row_is_sized_without_building_it() {
        use crate::ledger::admission::deep_size::DeepSize as _;
        let native = "019f0000-0000-7000-8000-000000000001";
        let evidence = EvidenceRef::new(3, 10, 20);
        let full = super::SessionMeta {
            source: Some("cli".to_owned()),
            thread_source: Some("subagent-review".to_owned()),
            project: Some("a-project-name-longer-than-sixteen".to_owned()),
            ..super::SessionMeta::default()
        };
        let empty = super::SessionMeta::default();
        for meta in [None, Some((empty, evidence)), Some((full, evidence))] {
            let identity = super::thread_identity(native).unwrap();
            let sized = super::thread_row_heap(native, &identity, meta.as_ref());
            let built = super::thread_row(native, identity, meta.as_ref()).heap();
            assert_eq!(sized, built, "{:?}", meta.as_ref().map(|(meta, _)| &meta.project));
        }
    }

    #[test]
    fn observations_stay_within_the_admission_key_bound() {
        use std::collections::{BTreeMap, HashMap};

        use super::{
            CounterObservation, RecordView, TurnContext, Turns, UsagePayload,
            copied_counter_observation, counter_observation, thread_identity, usage_observation,
        };
        use crate::ledger::admission::model::key_bound;
        use crate::ledger::names::Name;
        use crate::ledger::reconcile::{ObservationRole, RequestObservation};
        use crate::selection::Agent;

        let thread = "019f0000-0000-7000-8000-000000000001";
        let thread_ids = BTreeMap::from([(thread.to_owned(), thread_identity(thread).unwrap().id)]);
        let record = RecordView { evidence: EvidenceRef::new(0, 0, 1), timestamp: None };
        let context = TurnContext {
            model: Some(Name::new("gpt-test")),
            effort: Some(Name::new("high")),
            pricing: None,
        };
        let usage =
            CodexUsage { input: Some(3), output: Some(1), total: Some(4), ..CodexUsage::default() };
        let mut interner = Interner::default();
        let turn = interner.intern("turn");
        let turns: Turns = HashMap::from([(turn, context)]);
        let direct = |response_id| {
            let payload = UsagePayload {
                thread_id: Some(thread),
                response_id,
                usage: Some(usage),
                turn: Some(turn),
            };
            usage_observation(
                &record,
                &payload,
                ObservationRole::Original,
                thread,
                &thread_ids,
                &turns,
            )
            .unwrap()
        };
        let counter = |owner| {
            counter_observation(
                &record,
                Some(&usage),
                &usage,
                CounterObservation {
                    role: ObservationRole::Original,
                    owner,
                    thread_ids: &thread_ids,
                    context: Some(&context),
                    delta: None,
                },
            )
            .unwrap()
        };
        let copy = |owner, response_id| {
            copied_counter_observation(
                &record,
                &usage,
                owner,
                response_id,
                &thread_ids,
                Some(&context),
            )
            .unwrap()
        };
        // Each key is a key-graph node, as is the artifact-local key a keyless observation
        // gets; a revision-invariant field could split it and add one more. No Codex builder
        // sets an invariant, so a split never adds one.
        let nodes = |observation: &RequestObservation| {
            u64::try_from(
                observation.keys.len().max(1) + usize::from(!observation.invariants.is_empty()),
            )
            .unwrap()
        };
        // The maximal path of each builder: a direct usage record with its response ID, a
        // counter whose owner has a thread ID, and an inherited copy keyed by its owner's
        // latest response; each pushes one key and no invariant.
        for maximal in
            [direct(Some("resp")), counter(Some(thread)), copy(Some(thread), Some("resp"))]
        {
            assert_eq!(maximal.keys.len(), 1, "{maximal:?}");
            assert!(maximal.invariants.is_empty(), "{maximal:?}");
            assert_eq!(nodes(&maximal), key_bound(Agent::Codex), "{maximal:?}");
        }
        // The other paths push fewer keys and stay within the bound.
        for other in [direct(None), counter(None), copy(None, None), copy(Some(thread), None)] {
            assert!(other.keys.is_empty() && other.invariants.is_empty(), "{other:?}");
            assert!(nodes(&other) <= key_bound(Agent::Codex), "{other:?}");
        }
    }

    #[test]
    fn admission_does_not_charge_metadata_without_usage() {
        let budget = crate::ledger::admission::MemoryAdmission::unlimited()
            .with_row_ceiling(crate::ledger::capacity::ObservationCapacity::from_rows(0));
        let evidence = EvidenceRef::new(0, 0, 1);
        let mut decoder = SourceDecoder::new("one");
        for line in [
            r#"{"type":"compacted","payload":{}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{}}}"#,
        ] {
            let raw = RawRecord { evidence: &evidence, bytes: line.as_bytes(), line: 1 };
            assert_eq!(
                decoder.decode_with_admission(&raw, Some(&budget)),
                RecordDisposition::Decoded
            );
        }
        assert!(!budget.stopped());
    }

    #[test]
    fn admission_charges_pending_usage_and_stops_other_decoders() {
        for line in [
            r#"{"type":"token_usage_record","payload":{"usage":{"input_tokens":3}}}"#,
            r#"{"type":"compacted","payload":{"latest_token_usage_record":{"usage":{"input_tokens":3}}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":3}}}}"#,
        ] {
            let budget = crate::ledger::admission::MemoryAdmission::unlimited()
                .with_row_ceiling(crate::ledger::capacity::ObservationCapacity::from_rows(1));
            let evidence = EvidenceRef::new(0, 0, 1);
            let raw = RawRecord { evidence: &evidence, bytes: line.as_bytes(), line: 1 };
            let mut first = SourceDecoder::new("one");
            let mut second = SourceDecoder::new("two");
            assert_eq!(
                first.decode_with_admission(&raw, Some(&budget)),
                RecordDisposition::Decoded
            );
            assert_eq!(second.decode_with_admission(&raw, Some(&budget)), RecordDisposition::Stop);
            assert_eq!(first.records.len(), 1);
            assert!(second.records.is_empty());
            let skipped = RawRecord { evidence: &evidence, bytes: b"{}", line: 2 };
            assert_eq!(
                first.decode_with_admission(&skipped, Some(&budget)),
                RecordDisposition::Stop
            );
        }
    }

    #[test]
    fn a_decoded_record_is_compact() {
        assert_eq!(size_of::<ParsedRecord>(), 80);
        assert_eq!(size_of::<RecordKind>(), 24);
    }

    #[test]
    fn observation_slots_count_usage_bearing_records_only() {
        let mut decoder = SourceDecoder::new("thread");
        assert_eq!(
            decode(&mut decoder, r#"{"type":"session_meta","payload":{"id":"thread"}}"#),
            RecordDisposition::Decoded
        );
        assert_eq!(
            decode(&mut decoder, r#"{"type":"turn_context","payload":{"turn_id":"t1"}}"#),
            RecordDisposition::Decoded
        );
        assert_eq!(
            decode(
                &mut decoder,
                r#"{"type":"token_usage_record","payload":{"response_id":"r1","usage":{"input_tokens":1}}}"#
            ),
            RecordDisposition::Decoded
        );
        assert_eq!(
            decode(&mut decoder, r#"{"type":"event_msg","payload":{"type":"token_count"}}"#),
            RecordDisposition::Decoded
        );
        assert_eq!(decoder.records.len(), 4);
        assert_eq!(decoder.observation_slots, 2);

        let parsed = decoder.finish();
        assert_eq!(parsed.observation_slots, 2);
        assert_eq!(parsed.turns.len(), 1);
    }

    #[test]
    fn skipped_record_payloads_are_not_retained() {
        let payload = "x".repeat(2 * 1024 * 1024);
        let line = format!(r#"{{"type":"response_item","payload":{{"content":"{payload}"}}}}"#);
        let mut decoder = SourceDecoder::new("thread");

        assert_eq!(decode(&mut decoder, &line), RecordDisposition::Skipped);
        assert!(decoder.records.is_empty());
        assert_eq!(decoder.skipped, 1);
    }

    #[test]
    fn legacy_copied_history_counts_skipped_spans_without_retaining_their_evidence() {
        let home = tempfile::tempdir().unwrap();
        let sessions = home.path().join("sessions/2026/09/16");
        fs::create_dir_all(&sessions).unwrap();
        let parent = "00000000-0000-7000-8000-000000000001";
        let child = "00000000-0000-7000-8000-000000000002";
        let rollout = sessions.join(format!("rollout-2026-09-16T12-00-00-{child}.jsonl"));
        fs::write(
            rollout,
            format!(
                concat!(
                    "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{child}\",\"parent_thread_id\":\"{parent}\"}}}}\n",
                    "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{parent}\"}}}}\n",
                    "{{\"type\":\"response_item\",\"payload\":{{\"content\":\"inside copied history\"}}}}\n",
                    "{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\"}}}}\n",
                    "{{\"type\":\"response_item\",\"payload\":{{\"content\":\"trailing copied history\"}}}}\n"
                ),
                child = child,
                parent = parent,
            ),
        )
        .unwrap();

        let ingested = ingest_root(home.path()).unwrap();
        let copied = ingested
            .ledger
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagnosticCode::CodexCopiedHistoryInferred)
            .expect("legacy copied history emits a diagnostic");

        assert_eq!(copied.occurrences, 4);
        assert_eq!(copied.evidence.len(), 2, "only relevant copied records retain evidence");
        assert_eq!(ingested.manifest.entries[0].counters.skipped, 2);
    }

    #[test]
    fn codex_home_discovers_only_rollout_directories() {
        let home = tempfile::tempdir().unwrap();
        let sessions = home.path().join("sessions/2026/09/16");
        fs::create_dir_all(&sessions).unwrap();
        let thread = "00000000-0000-7000-8000-000000000001";
        let rollout = sessions.join(format!("rollout-2026-09-16T12-00-00-{thread}.jsonl"));
        fs::write(rollout, format!(r#"{{"type":"session_meta","payload":{{"id":"{thread}"}}}}"#))
            .unwrap();
        fs::write(
            home.path().join("unrelated.jsonl"),
            r#"{"type":"response_item","payload":{"content":"not a rollout"}}"#,
        )
        .unwrap();

        let ingested = ingest_root(home.path()).unwrap();

        assert_eq!(ingested.manifest.entries.len(), 1);
    }

    #[test]
    fn the_prefilter_skips_valid_content_and_still_reports_malformed_lines() {
        let decode = |line: &str| {
            let mut decoder = SourceDecoder::new("thread");
            let disposition = decode(&mut decoder, line);
            (disposition, decoder.records.len(), decoder.skipped)
        };

        assert_eq!(
            decode(r#"{"type":"response_item","payload":{"content":"text"}}"#),
            (RecordDisposition::Skipped, 0, 1)
        );
        assert_eq!(
            decode(r#"{"type":"response_item","payload":{"content":"#),
            (RecordDisposition::Malformed, 0, 0)
        );
        assert_eq!(
            decode(r#"{"type":"response_item","payload":{"content":"a \"token_count\" mention"}}"#),
            (RecordDisposition::Skipped, 0, 1)
        );
        assert_eq!(
            decode(r#"{"type":"turn_context","payload":{"turn_id":"t1"}}"#),
            (RecordDisposition::Decoded, 1, 0)
        );
        assert_eq!(
            decode(r#"{"type":"turn_context","payload":{"turn_id":"t1","x":"\ud800"}}"#),
            (RecordDisposition::Malformed, 0, 0)
        );
        assert_eq!(
            decode(r#"{"type":"response_item","payload":{"content":"\ud800"}}"#),
            (RecordDisposition::Malformed, 0, 0)
        );
        assert_eq!(
            decode(r#"{"type":"response_item","payload":{"size":1e400}}"#),
            (RecordDisposition::Malformed, 0, 0)
        );
    }

    #[test]
    fn relevant_records_keep_only_accounting_fields() {
        let payload = "x".repeat(2 * 1024 * 1024);
        let line = serde_json::json!({
            "type": "compacted",
            "timestamp": "2026-09-16T12:00:00Z",
            "payload": {
                "latest_token_usage_record": {
                    "response_id": "response-one",
                    "usage": {"input_tokens": 3, "output_tokens": 10}
                },
                "replacement_history": [{"content": payload}]
            }
        })
        .to_string();
        let mut decoder = SourceDecoder::new("thread");

        assert_eq!(decode(&mut decoder, &line), RecordDisposition::Decoded);
        let latest = match decoder.records.first().map(|record| &record.kind) {
            Some(RecordKind::Compacted(Some(latest))) => Some(*latest),
            _ => None,
        }
        .expect("a compacted record keeps its latest usage record");
        let strings = &decoder.interner.strings;
        assert_eq!(latest.response_id.map(|id| strings.resolve(id)), Some("response-one"));
        let [usage, none] = CountReader::new(&decoder.counts).record(&decoder.records[0].kind);
        assert_eq!(usage.and_then(|usage| usage.input), Some(3));
        assert_eq!(usage.and_then(|usage| usage.output), Some(10));
        assert_eq!(none, None);
        assert!(strings.text.len() < 64 && decoder.counts.len() < 8, "no content is kept");
    }

    #[test]
    fn identical_consecutive_rate_limits_share_one_snapshot() {
        let mut decoder = SourceDecoder::new("thread");
        let mut limits = |used: f64| -> Arc<RateLimits> {
            let line = serde_json::json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "rate_limits": {"limit_id": "codex", "primary": {"used_percent": used}}
                }
            })
            .to_string();
            assert_eq!(decode(&mut decoder, &line), RecordDisposition::Decoded);
            match decoder.records.last().map(|record| &record.kind) {
                Some(RecordKind::TokenCount { limits: Some(limits), .. }) => {
                    Some(Arc::clone(limits))
                }
                _ => None,
            }
            .expect("a token count with rate limits keeps them")
        };
        let first = limits(1.0);
        let repeat = limits(1.0);
        let changed = limits(2.0);

        assert!(Arc::ptr_eq(&first, &repeat));
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(first.windows, ["primary"]);
        assert_eq!(first.limit_name.as_deref(), Some("codex"));
    }

    #[test]
    fn interned_strings_share_symbols_exactly_when_their_text_matches() {
        let mut interner = Interner::default();
        let texts = ["thread", "", "turn-1", "thread", "", "turn-2", "turn-1", "t\u{e9}"];
        let symbols: Vec<_> = texts.iter().map(|text| interner.intern(text)).collect();
        let strings = interner.finish();
        for (left, left_text) in symbols.iter().zip(texts) {
            assert_eq!(strings.resolve(*left), left_text);
            for (right, right_text) in symbols.iter().zip(texts) {
                assert_eq!(left == right, left_text == right_text);
            }
        }
    }

    /// A Codex usage object with `total_tokens` set to input plus output, plus `extra`.
    fn usage_json(input: u64, output: u64, reasoning: u64, extra: u64) -> serde_json::Value {
        serde_json::json!({
            "input_tokens": input, "cached_input_tokens": 0, "cache_write_input_tokens": 0,
            "output_tokens": output, "reasoning_output_tokens": reasoning,
            "total_tokens": input + output + extra
        })
    }

    fn record_line(usage: &serde_json::Value) -> String {
        serde_json::json!({"type": "token_usage_record", "payload": {
            "thread_id": "thread", "response_id": "response", "usage": usage
        }})
        .to_string()
    }

    fn counter_line(total: &serde_json::Value, last: &serde_json::Value) -> String {
        serde_json::json!({"type": "event_msg", "payload": {"type": "token_count", "info": {
            "total_token_usage": total, "last_token_usage": last
        }}})
        .to_string()
    }

    const LIMITS_ONLY: &str =
        r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#;

    /// Decodes `lines` as the rollout of thread `thread`.
    fn parse(lines: &[String]) -> super::ParsedSource {
        let mut decoder = SourceDecoder::new("thread");
        for line in lines {
            assert_eq!(decode(&mut decoder, line), RecordDisposition::Decoded, "{line}");
        }
        decoder.finish()
    }

    /// The scope and the role of each `token_count`, in record order.
    fn roles(lines: &[String]) -> (CounterScope, Vec<CounterRole>) {
        let parsed = parse(lines);
        let roles = parsed
            .records
            .iter()
            .filter_map(|record| match record.kind {
                RecordKind::TokenCount { role, .. } => Some(role),
                RecordKind::SessionMeta { .. }
                | RecordKind::TurnContext { .. }
                | RecordKind::UsageRecord(_)
                | RecordKind::Compacted(_)
                | RecordKind::ThreadSettingsApplied { .. } => None,
            })
            .collect();
        (parsed.counter_scope, roles)
    }

    #[test]
    fn counter_roles_follow_adjacent_usage_events_with_exactly_equal_usage() {
        use CounterRole::{Counted, Covered, Twin};
        let one = usage_json(1_000, 100, 10, 0);
        let two = usage_json(3_000, 300, 30, 0);
        let both = usage_json(4_000, 400, 40, 0);
        let estimate = usage_json(0, 0, 0, 3_200);
        let record = record_line(&one);
        let twin = counter_line(&one, &one);
        let fork = r#"{"type":"session_meta","payload":{"id":"thread","forked_from_id":"parent"}}"#;
        let cases = [
            (
                "no usage record",
                vec![twin.clone(), counter_line(&two, &usage_json(2_000, 200, 20, 0))],
                (CounterScope::All, vec![Counted, Counted]),
            ),
            (
                "Codex's order",
                vec![record.clone(), twin.clone()],
                (CounterScope::Direct, vec![Twin]),
            ),
            (
                "the reverse order",
                vec![twin.clone(), record.clone()],
                (CounterScope::Direct, vec![Twin]),
            ),
            (
                "a record is the twin of the first counter to reach it",
                vec![
                    twin.clone(),
                    record.clone(),
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                ],
                (CounterScope::Mixed, vec![Twin, Counted]),
            ),
            (
                "no pair spans a turn_context",
                vec![
                    twin.clone(),
                    r#"{"type":"turn_context","payload":{"turn_id":"t2"}}"#.to_owned(),
                    record.clone(),
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                ],
                (CounterScope::Mixed, vec![Counted, Twin]),
            ),
            (
                "equal consecutive responses in the reverse order",
                vec![
                    twin.clone(),
                    record.clone(),
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                    record.clone(),
                ],
                (CounterScope::Direct, vec![Twin, Twin]),
            ),
            (
                "another reasoning count",
                vec![record.clone(), counter_line(&one, &usage_json(1_000, 100, 11, 0))],
                (CounterScope::Mixed, vec![Counted]),
            ),
            (
                "another total_tokens",
                vec![record.clone(), counter_line(&one, &usage_json(1_000, 100, 10, 1))],
                (CounterScope::Mixed, vec![Counted]),
            ),
            (
                "a refresh and a limits-only counter after a twin",
                vec![record.clone(), twin.clone(), twin.clone(), LIMITS_ONLY.to_owned()],
                (CounterScope::Direct, vec![Twin, Covered, Covered]),
            ),
            (
                "estimates follow the usage event before them",
                vec![
                    twin.clone(),
                    counter_line(&one, &estimate),
                    record_line(&two),
                    counter_line(&both, &two),
                    counter_line(&both, &estimate),
                ],
                (CounterScope::Mixed, vec![Counted, Counted, Twin, Covered]),
            ),
            (
                "a leading counter follows the first usage event",
                vec![LIMITS_ONLY.to_owned(), record.clone(), twin.clone()],
                (CounterScope::Direct, vec![Covered, Twin]),
            ),
            (
                "a non-root rollout also pairs same-thread twins (`uro-r8si`)",
                vec![
                    fork.to_owned(),
                    counter_line(&two, &two),
                    record.clone(),
                    counter_line(&both, &one),
                ],
                (CounterScope::Mixed, vec![Counted, Twin]),
            ),
            (
                "a foreign record never pairs with a different thread's counter",
                vec![
                    fork.to_owned(),
                    r#"{"type":"session_meta","payload":{"id":"parent"}}"#.to_owned(),
                    counter_line(&one, &one),
                    record.clone(),
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                ],
                (CounterScope::Mixed, vec![Counted, Twin]),
            ),
            (
                "record-free compacted breaks twin pairing in Codex order",
                vec![
                    record.clone(),
                    r#"{"type":"compacted","payload":{}}"#.to_owned(),
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                ],
                (CounterScope::Mixed, vec![Counted]),
            ),
            (
                "record-free compacted breaks twin pairing in reverse order",
                vec![
                    twin.clone(),
                    r#"{"type":"compacted","payload":{}}"#.to_owned(),
                    record.clone(),
                ],
                (CounterScope::Mixed, vec![Counted]),
            ),
            (
                "turn_context preserves foreign owner so a foreign counter never steals an own record",
                vec![
                    fork.to_owned(),
                    r#"{"type":"session_meta","payload":{"id":"parent"}}"#.to_owned(),
                    r#"{"type":"turn_context","payload":{"turn_id":"p1"}}"#.to_owned(),
                    counter_line(&one, &one),
                    record,
                    counter_line(&usage_json(2_000, 200, 20, 0), &one),
                ],
                (CounterScope::Mixed, vec![Counted, Twin]),
            ),
        ];
        for (name, lines, expected) in cases {
            assert_eq!(roles(&lines), expected, "{name}");
        }
    }

    #[test]
    fn a_root_rollout_names_no_other_thread_parent_fork_or_history_boundary() {
        let meta = |fields: &str| format!(r#"{{"type":"session_meta","payload":{{{fields}}}}}"#);
        let settings = |thread: &str| {
            format!(
                r#"{{"type":"event_msg","payload":{{"type":"thread_settings_applied","thread_id":"{thread}"}}}}"#
            )
        };
        let record = |thread: &str| {
            format!(
                r#"{{"type":"token_usage_record","payload":{{"thread_id":"{thread}","usage":{{"input_tokens":1}}}}}}"#
            )
        };
        let cases = [
            ("no session_meta", vec![record("thread")], true),
            (
                "its own session_meta and settings",
                vec![meta(r#""id":"thread""#), settings("thread")],
                true,
            ),
            (
                "a session_meta of another thread",
                vec![meta(r#""id":"thread""#), meta(r#""id":"other""#)],
                false,
            ),
            ("a session_meta without an ID", vec![meta(r#""cwd":"/work""#)], false),
            ("a parent", vec![meta(r#""id":"thread","parent_thread_id":"other""#)], false),
            (
                "a nested thread_spawn parent",
                vec![meta(
                    r#""id":"thread","source":{"subagent":{"thread_spawn":{"parent_thread_id":"other","depth":1}}}"#,
                )],
                false,
            ),
            ("a fork origin", vec![meta(r#""id":"thread","forked_from_id":"other""#)], false),
            (
                "a history boundary on a later session_meta",
                vec![
                    meta(r#""id":"thread""#),
                    meta(r#""id":"thread","subagent_history_start_ordinal":0"#),
                ],
                false,
            ),
            (
                "settings naming another thread",
                vec![meta(r#""id":"thread""#), settings("other")],
                false,
            ),
            ("a usage record of another thread", vec![record("other")], false),
        ];
        for (name, lines, root) in cases {
            let parsed = parse(&lines);
            assert_eq!(
                super::is_root_rollout(&parsed.metas, &parsed.records, parsed.file_thread),
                root,
                "{name}"
            );
        }
    }

    #[test]
    fn only_rollouts_needing_parent_evidence_wait_for_normalization() {
        // Root rollouts with usage records observe on their decoding worker; counter-only
        // rollouts, non-root mixed rollouts (`uro-r8si`), and bounded-migrated children
        // with self-naming `compacted` records (`uro-zq65`) wait for normalization.
        let one = usage_json(1_000, 100, 0, 0);
        let two = usage_json(3_000, 300, 0, 0);
        let own_meta =
            r#"{"type":"session_meta","payload":{"id":"thread","parent_thread_id":"parent"}}"#;
        let parent_meta = r#"{"type":"session_meta","payload":{"id":"parent"}}"#;
        let parent_turn = r#"{"type":"turn_context","payload":{"turn_id":"p1"}}"#;
        let legacy = counter_line(&one, &one);
        let recorded = [
            record_line(&usage_json(2_000, 200, 0, 0)),
            counter_line(&two, &usage_json(2_000, 200, 0, 0)),
        ];
        let lines = |prefix: &[&str], counters: &[String]| -> Vec<String> {
            prefix.iter().map(|line| (*line).to_owned()).chain(counters.iter().cloned()).collect()
        };
        let spawn_meta = r#"{"type":"session_meta","payload":{"id":"thread","source":{"subagent":{"thread_spawn":{"parent_thread_id":"parent","depth":1}}}}}"#;
        let cases = [
            ("counter-only", lines(&[], std::slice::from_ref(&legacy)), CounterScope::All, true),
            ("every counter a twin", lines(&[], &recorded), CounterScope::Direct, false),
            (
                "a resumed root session",
                lines(&[], &[[legacy.clone()].as_slice(), &recorded].concat()),
                CounterScope::Mixed,
                false,
            ),
            (
                "a resumed legacy subagent",
                lines(
                    &[own_meta, parent_meta, parent_turn],
                    &[[legacy.clone()].as_slice(), &recorded].concat(),
                ),
                CounterScope::Mixed,
                true,
            ),
            (
                "a mixed old-format thread_spawn subagent without boundary or foreign header",
                lines(&[spawn_meta], &[[legacy].as_slice(), &recorded].concat()),
                CounterScope::Mixed,
                true,
            ),
        ];
        for (name, lines, scope, waits) in cases {
            let parsed = parse(&lines);
            assert_eq!(parsed.counter_scope, scope, "{name}");
            assert_eq!(super::needs_parent_evidence(&parsed), waits, "{name}");
        }
    }

    #[test]
    fn resolve_foreign_turn_handles_missing_parent_and_nested_stack_unwinding() {
        use std::collections::{HashMap, HashSet};

        use super::{ForeignTurn, KnownTurns, resolve_foreign_turn, turn_digest};

        let mut interner = Interner::default();
        let grandparent = interner.intern("grandparent");
        let parent = interner.intern("parent");
        let g1 = interner.intern("g1");
        let p1 = interner.intern("p1");
        let c1 = interner.intern("c1");
        let strings = interner.finish();

        // Missing direct parent not on foreign_stack: must return Unknown(parent), never Own.
        let mut known_missing: KnownTurns = HashMap::new();
        known_missing.insert("grandparent".to_owned(), HashSet::from([turn_digest("g1")]));
        let mut stack = vec![grandparent];
        assert!(matches!(
            resolve_foreign_turn(&mut stack, grandparent, Some(parent), g1, &strings, &known_missing),
            ForeignTurn::Copied(sym) if sym == grandparent
        ));
        assert!(matches!(
            resolve_foreign_turn(&mut stack, grandparent, Some(parent), p1, &strings, &known_missing),
            ForeignTurn::Unknown(sym) if sym == parent
        ));
        assert_eq!(stack, vec![parent]);
        assert!(matches!(
            resolve_foreign_turn(&mut stack, parent, Some(parent), c1, &strings, &known_missing),
            ForeignTurn::Unknown(sym) if sym == parent
        ));

        // Present direct parent not on foreign_stack: pushes and returns parent (not grandparent),
        // then unwinds cleanly to Own on c1.
        let mut known_present = known_missing;
        known_present.insert("parent".to_owned(), HashSet::from([turn_digest("p1")]));
        let mut stack = vec![grandparent];
        assert!(matches!(
            resolve_foreign_turn(&mut stack, grandparent, Some(parent), p1, &strings, &known_present),
            ForeignTurn::Copied(sym) if sym == parent
        ));
        assert_eq!(stack, vec![parent]);
        assert!(matches!(
            resolve_foreign_turn(&mut stack, parent, Some(parent), c1, &strings, &known_present),
            ForeignTurn::Own
        ));
        assert!(stack.is_empty());

        // Nested stack [parent, grandparent]: unwinds grandparent -> parent -> Own.
        let mut stack = vec![parent, grandparent];
        assert!(matches!(
            resolve_foreign_turn(&mut stack, grandparent, Some(parent), g1, &strings, &known_present),
            ForeignTurn::Copied(sym) if sym == grandparent
        ));
        assert!(matches!(
            resolve_foreign_turn(&mut stack, grandparent, Some(parent), p1, &strings, &known_present),
            ForeignTurn::Copied(sym) if sym == parent
        ));
        assert_eq!(stack, vec![parent]);
        assert!(matches!(
            resolve_foreign_turn(&mut stack, parent, Some(parent), c1, &strings, &known_present),
            ForeignTurn::Own
        ));
        assert!(stack.is_empty());
    }

    fn usage() -> impl Strategy<Value = Option<CodexUsage>> {
        let count = prop_oneof![
            Just(None),
            Just(Some(0)),
            Just(Some(u64::MAX)),
            (0_u64..1 << 40).prop_map(Some),
            any::<u64>().prop_map(Some),
        ];
        prop::option::of(prop::array::uniform6(count).prop_map(CodexUsage::from_counts))
    }

    proptest! {
        #[test]
        fn packed_counts_read_back_in_record_order(
            records in prop::collection::vec((usage(), usage(), any::<bool>()), 0..20),
        ) {
            let mut counts = Vec::new();
            let kinds: Vec<RecordKind> = records
                .iter()
                .map(|(first, second, token_count)| {
                    let mut mask = UsageMask::default();
                    pack_usage(&mut counts, &mut mask, 0, *first);
                    if *token_count {
                        pack_usage(&mut counts, &mut mask, 1, *second);
                        RecordKind::TokenCount { usage: mask, limits: None, role: CounterRole::Counted }
                    } else {
                        RecordKind::UsageRecord(super::UsageRecord {
                            thread_id: None,
                            response_id: None,
                            turn: None,
                            usage: mask,
                        })
                    }
                })
                .collect();
            let mut reader = CountReader::new(&counts);
            for ((first, second, token_count), kind) in records.iter().zip(&kinds) {
                let expected = [*first, if *token_count { *second } else { None }];
                prop_assert_eq!(reader.record(kind), expected);
            }
            prop_assert_eq!(reader.at, counts.len());
        }
    }
}
