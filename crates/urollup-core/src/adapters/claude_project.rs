//! Claude Code project transcript adapter (`claude-project`).
//!
//! Decoding keeps memory proportional to usage records, not to log bytes:
//!
//! - Each line is first read by `LineHead`, which builds no JSON document. A usage-bearing
//!   line is read again as a typed usage body, which keeps accounting fields and never
//!   a parent `serde_json::Value`.
//! - A decoded `ParsedRecord` is a compact row: repeated strings are interned per
//!   ingestion, native IDs that only join records are 128-bit digests, and rare fields
//!   are boxed.
//! - Owner maps run over the decoded records; each source's records are observed and
//!   dropped before the next source's payload is kept beside the observation vector.

mod line;

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use serde_json::Value;

use self::line::{HeadWant, LineHead, LineType, RecordFields, SubagentMetadata, UsageBody};
use super::{AdapterError, Decoding, Ingested};
use crate::ledger::admission::deep_size::DeepSize;
use crate::ledger::admission::{Component, MemoryAdmission, model};
use crate::ledger::capacity::ObservationCapacity;
use crate::ledger::coverage::{CoverageGap, UnobservedReason};
use crate::ledger::diagnostics::{Diagnostic, DiagnosticCode};
use crate::ledger::entities::{
    Basis, Confidence, ModelBasis, ModelName, ModelUsage, Pricing, PricingContext,
    ProviderLimitObservation, Relationship, RelationshipKind, ServiceTier, SourceArtifact,
    SourceCapability, Thread, TierBasis,
};
use crate::ledger::identity::{AnalyticalId, IdPrefix, KeyComponent, StoredIdentity, sha256_128};
use crate::ledger::names::Name;
use crate::ledger::reconcile::{
    NativeSequence, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
    RevisionChoice, RevisionSelector,
};
use crate::ledger::scope::{
    ComponentRole, ComponentSlot, IdScope, IdentityBasis, KeySpec, ScopedKey,
};
use crate::ledger::tokens::TokenMeasures;
use crate::selection::{Agent, agent_thread_identity};
use crate::sources::decode::parse_timestamp;
use crate::sources::evidence::{EvidenceRef, SourceTable};
use crate::sources::manifest::{
    Fingerprint, ManifestEntry, Representation, SkippedLink, SnapshotManifest,
};
use crate::sources::parallel::{default_workers, source_weight, try_read_in_parallel};
use crate::sources::reader::{RawRecord, ReadOptions, RecordDisposition, SourceSpec, read_source};
use crate::sources::roots::{DiscoveredSource, Discovery, discover};

const DIALECT: &str = "claude-project";
const AGENT_NAMESPACE: &str = "claude";
const PROVIDER_NAMESPACE: &str = "anthropic";
// Sidecars contain only launch metadata, so this hard ceiling bounds the allocation for a
// damaged or unexpected sidecar.
const MAX_SUBAGENT_META_BYTES: u64 = 1024 * 1024;

const REQUEST_SLOTS: &[ComponentSlot] = &[
    ComponentSlot::required("provider", ComponentRole::Namespace),
    ComponentSlot::required("native_id", ComponentRole::NativeId),
];

const RESPONSE_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "provider-response",
    precedence: 0,
    basis: IdentityBasis::Native,
    scope: IdScope::Provider,
    slots: REQUEST_SLOTS,
};

const REQUEST_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "provider-request",
    precedence: 1,
    basis: IdentityBasis::Native,
    scope: IdScope::Provider,
    slots: REQUEST_SLOTS,
};

const AMBIGUOUS_RESPONSE_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "agent-response",
    precedence: 0,
    basis: IdentityBasis::Native,
    scope: IdScope::Agent,
    slots: REQUEST_SLOTS,
};

const INLINE_THREAD_SLOTS: &[ComponentSlot] = &[
    ComponentSlot::required("agent", ComponentRole::Namespace),
    ComponentSlot::required("first_record_digest", ComponentRole::Digest),
];

const INLINE_THREAD_KEY: KeySpec = KeySpec {
    prefix: IdPrefix::Thread,
    kind: "inline-sidechain-digest",
    precedence: 1,
    basis: IdentityBasis::Fallback,
    scope: IdScope::Agent,
    slots: INLINE_THREAD_SLOTS,
};

/// The largest a decoded record may be.
///
/// One record is held for every usage line of a whole history until its observation is
/// built, so this size bounds that phase: at this budget the 381,000 records of a 2.8 GB
/// corpus take at most 73 MiB inline. A record holds its evidence position, thread,
/// interned symbols, message ID with its digest, request ID, timestamp, counts with a
/// presence mask, optional uuid digest and flags, plus pointers to its rare fields and to
/// its shared pricing context; `a_decoded_record_is_compact` pins its size.
const _: () =
    assert!(size_of::<ParsedRecord>() <= 200, "a decoded Claude record outgrew its size budget");

/// The bytes of one decoded record, which admission charges until its chunk is consumed by
/// `reconcile_input` (`ledger::admission::model::decoded_record`).
pub(crate) const DECODED_RECORD_BYTES: u64 = size_of::<ParsedRecord>() as u64;

/// The owner, ambiguity, and shared-requestId state `reconcile_input` builds per decoded
/// record, part of the Claude construction charge in κ: the message and uuid owner maps,
/// the list of owner-eligible records (3 ×, as it grows), the per-message model map, the
/// ambiguous set, and the shared-`requestId` map and set, each map entry at the hash-table
/// rate.
pub(crate) const OWNER_STATE_PER_RECORD: u64 = {
    use crate::ledger::admission::model::hash_entry;
    2 * hash_entry(size_of::<(Digest, NativeThread)>() as u64)
        + 3 * size_of::<(&AnalyticalId, &ParsedRecord)>() as u64
        + hash_entry(size_of::<(Digest, Option<Sym>)>() as u64)
        + hash_entry(size_of::<Digest>() as u64)
        + hash_entry(size_of::<(Sym, Option<Digest>)>() as u64)
        + hash_entry(size_of::<Sym>() as u64)
};

/// One entry of the owner-eligible record list, which `Owners::new` stable-sorts, so its
/// scratch adds one entry per record to the Claude construction charge in κ.
pub(crate) const ELIGIBLE_ENTRY_BYTES: u64 = size_of::<(&AnalyticalId, &ParsedRecord)>() as u64;

/// The revision-invariant field a Claude observation carries: the served model, on which a
/// group whose members disagree splits (`ledger::admission::model::group_lists`).
pub(crate) const MODEL_INVARIANT: &str = "model";

/// The disagreement Claude's block selector reports when revisions differ in input or cache
/// fields (`ledger::admission::model::group_revisions`).
pub(crate) const BLOCK_DISAGREEMENT: &str =
    "input or cache fields differ across Claude block records";

/// The `(index, result)` pair a worker of the parallel join holds per transcript.
pub(crate) const JOIN_PAIR_BYTES: u64 =
    size_of::<(usize, Option<Result<DecodedSource, AdapterError>>)>() as u64;

/// What decoding a transcript charges beside its records and κ, by the costing rule
/// (scalable-ingestion plan, "Reservation Model"): the one-time bases of the structures a
/// transcript grows, charged at its first push into each, and the per-entry shares of the
/// structures it and the merge push into.
mod charges {
    use std::mem::size_of;
    use std::sync::Arc;

    use super::{Digest, NativeThread, ParsedRecord, Sym};
    use crate::ledger::admission::model::{
        allocation, btree_entry, grown_vec, grown_vec_base, hash_base, hash_entry, sizes,
    };
    use crate::ledger::entities::{Relationship, RelationshipKind};
    use crate::ledger::identity::AnalyticalId;
    use crate::sources::evidence::EvidenceRef;

    const fn size<T>() -> u64 {
        size_of::<T>() as u64
    }

    /// Per new string beside its shared text: its slot and its entry in the transcript's
    /// table, which grow by doubling, the same in the table the merge builds, and its place
    /// in the merge's remapping.
    pub(super) const SYMBOL: u64 =
        2 * (3 * size::<Arc<str>>() + hash_entry(size::<(Arc<str>, Sym)>())) + size::<Sym>();

    /// A transcript's string table before its first string, and its remapping's allocation.
    pub(super) const STRING_TABLE: u64 =
        grown_vec_base(size::<Arc<str>>()) + hash_base(size::<(Arc<str>, Sym)>()) + 32;

    /// A transcript's record vector before its first record.
    pub(super) const RECORDS: u64 = grown_vec_base(size::<ParsedRecord>());

    /// Per tool use a record reports, in a vector that grows by doubling.
    pub(super) const TOOL_USE: u64 = 3 * size::<(Digest, usize)>();

    /// A transcript's tool uses before the first.
    pub(super) const TOOL_USES: u64 = grown_vec_base(size::<(Digest, usize)>());

    /// A run of sidechain records, as its transcript's facts list it.
    type Run = (NativeThread, EvidenceRef, Option<EvidenceRef>);

    /// Per run of sidechain records, in a vector that grows by doubling.
    pub(super) const INLINE_RUN: u64 = 3 * size::<Run>();

    /// A transcript's runs before the first.
    pub(super) const INLINE_RUNS: u64 = grown_vec_base(size::<Run>());

    /// A record's evidence in its thread's row, collected into a vector that grows by
    /// doubling before it is sorted and shrunk.
    pub(super) const THREAD_EVIDENCE: u64 = 3 * size::<EvidenceRef>();

    /// A relationship `thread_graph` builds: its native tuple and its row, each in a vector
    /// that grows by doubling, its evidence, and its copy in the session index at 4 × its row
    /// with its evidence.
    pub(super) const RELATIONSHIP: u64 =
        3 * size::<(RelationshipKind, NativeThread, NativeThread, EvidenceRef)>()
            + 7 * size::<Relationship>()
            + 2 * allocation(size::<EvidenceRef>());

    /// Per native thread, what `thread_graph` builds beside its row's heap: its entries in
    /// the native-thread set, the sorted thread list with its sort's scratch, the evidence,
    /// project, cwd, parent-link, and ID maps, the inherited-project list and the thread
    /// map, its slot in the reconciliation input and its evidence vector's base; and its
    /// session's entry in the session index. The row's heap is charged apart, twice: the
    /// row and the index's copy.
    pub(super) const THREAD_ENTRIES: u64 = hash_entry(size::<NativeThread>())
        + 2 * size::<NativeThread>()
        + hash_entry(size::<(NativeThread, Vec<EvidenceRef>)>())
        + 2 * hash_entry(size::<(NativeThread, Sym)>())
        + hash_entry(size::<(NativeThread, NativeThread)>())
        + 3 * size::<(NativeThread, Sym)>()
        + hash_entry(size::<(NativeThread, AnalyticalId)>())
        + btree_entry(sizes::ID, sizes::THREAD)
        + allocation(sizes::THREAD)
        + grown_vec_base(size::<EvidenceRef>())
        + btree_entry(sizes::ID, size::<crate::selection::IndexedSession>());

    /// Per subagent thread whose spawn relationship `thread_graph` may resolve through its
    /// unspawned-subagent fallback (`unspawned` vector, `wanted` set, and `first_evidence`
    /// map).
    pub(super) const UNSPAWNED_SUBAGENT: u64 = 3 * size::<NativeThread>()
        + hash_entry(size::<NativeThread>())
        + hash_entry(size::<(NativeThread, EvidenceRef)>());

    /// Per subagent sidecar: its metadata moved into `corpus.subagent_meta` (doubling vector),
    /// its sort scratch and entries in `thread_graph`'s sorted list, purpose map, sidecar map
    /// with its list's base and spawned set, and its tool use in the merge's set of spawning
    /// tool uses.
    pub(super) const SIDECAR: u64 = 3 * size::<super::SubagentMeta>()
        + 2 * size::<usize>()
        + hash_entry(size::<(NativeThread, &str)>())
        + hash_entry(size::<(NativeThread, Vec<usize>)>())
        + grown_vec(1, size::<usize>())
        + hash_entry(size::<NativeThread>())
        + hash_entry(size::<Digest>());

    /// What construction builds before its first entry, beside the rows decoding charged:
    /// the merged string table, the set of spawning tool uses and the map of their records,
    /// the subagent metadata list; `thread_graph`'s sets, maps and lists and its thread
    /// map's first node; the version map's first node; the source table's collected vector
    /// and its sort's minimum scratch; the ambiguity diagnostics' map; the observation,
    /// limit, diagnostic and gap vectors; and the loss summary's map, its cited evidence and
    /// its detail's first buffer.
    pub(super) const CONSTRUCTION_BASES: u64 = {
        use crate::ledger::admission::model::{btree_node, sized_vec};
        grown_vec_base(size::<Arc<str>>())
            + hash_base(size::<(Arc<str>, Sym)>())
            + hash_base(size::<Digest>())
            + hash_base(size::<(Digest, Vec<(usize, usize)>)>())
            + hash_base(size::<(Sym, Option<Digest>)>())
            + hash_base(size::<Sym>())
            + grown_vec_base(size::<super::SubagentMeta>())
            + 4 * hash_base(size::<NativeThread>())
            + 2 * hash_base(size::<(NativeThread, Vec<EvidenceRef>)>())
            + 3 * hash_base(size::<(NativeThread, AnalyticalId)>())
            + hash_base(size::<(NativeThread, Sym)>())
            + hash_base(size::<(NativeThread, NativeThread)>())
            + grown_vec_base(size::<(NativeThread, Sym)>())
            + grown_vec_base(size::<(RelationshipKind, NativeThread, NativeThread, EvidenceRef)>())
            + grown_vec_base(size::<Relationship>())
            + 3 * grown_vec_base(size::<usize>())
            + btree_node(sizes::ID, sizes::THREAD)
            + btree_node(sizes::ID, size::<String>())
            + grown_vec_base(sizes::ID)
            + sized_vec(48, sizes::ID)
            + btree_node(sizes::STR, size::<Vec<EvidenceRef>>())
            + grown_vec_base(sizes::OBSERVATION)
            + grown_vec_base(size::<crate::ledger::entities::ProviderLimitObservation>())
            + grown_vec_base(size::<crate::ledger::diagnostics::Diagnostic>())
            + grown_vec_base(size::<crate::ledger::coverage::CoverageGap>())
            + btree_node(sizes::STR, size::<u64>())
            + grown_vec_base(size::<EvidenceRef>())
            + allocation(super::LOSS_DETAIL)
    };
}

/// A 128-bit SHA-256 digest of a native ID that only joins records, never appears in
/// output, and so need not be kept as text.
type Digest = [u8; 16];

fn digest(text: &str) -> Digest {
    sha256_128(text.as_bytes())
}

/// An interned string: its position in a string table, plus one.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Sym(NonZeroU32);

impl Sym {
    fn index(self) -> usize {
        usize::try_from(self.0.get()).map_or(usize::MAX, |position| position.saturating_sub(1))
    }
}

/// Strings interned per source while it decodes, then merged into one table per ingestion
/// in discovery order, so symbols never depend on the worker count.
///
/// Symbols from one table compare equal exactly when their strings do.
#[derive(Debug, Default)]
struct Strings {
    symbols: HashMap<Arc<str>, Sym>,
    strings: Vec<Arc<str>>,
}

impl Strings {
    fn intern(&mut self, text: &str) -> Sym {
        match self.symbols.get(text) {
            Some(sym) => *sym,
            None => self.insert(Arc::from(text)),
        }
    }

    /// Adds a string that is not in the table.
    fn insert(&mut self, text: Arc<str>) -> Sym {
        let sym = u32::try_from(self.strings.len().saturating_add(1))
            .ok()
            .and_then(NonZeroU32::new)
            .map(Sym)
            .expect("an ingestion has fewer than 2^32 distinct strings");
        self.strings.push(Arc::clone(&text));
        self.symbols.insert(text, sym);
        sym
    }

    fn resolve(&self, sym: Sym) -> &str {
        &self.strings[sym.index()]
    }

    /// Drops the intern map after a source has finished decoding. [`Self::absorb`] only
    /// needs the string vector, and the map would otherwise wait on the join with every
    /// other source.
    fn freeze(&mut self) {
        self.symbols = HashMap::new();
        self.strings.shrink_to_fit();
    }

    /// Merges another table into this one, returning where each of its symbols went.
    fn absorb(&mut self, other: Self) -> Remap {
        Remap(
            other
                .strings
                .into_iter()
                .map(|text| match self.symbols.get(&text) {
                    Some(sym) => *sym,
                    None => self.insert(text),
                })
                .collect(),
        )
    }
}

/// Where each symbol of a merged table went.
struct Remap(Vec<Sym>);

impl Remap {
    fn sym(&self, sym: Sym) -> Sym {
        self.0[sym.index()]
    }

    fn thread(&self, thread: NativeThread) -> NativeThread {
        NativeThread {
            session: self.sym(thread.session),
            agent: thread.agent.map(|agent| self.sym(agent)),
            inline_digest: thread.inline_digest.map(|digest| self.sym(digest)),
        }
    }
}

/// A timestamp as seconds and biased nanoseconds, whose niche keeps an optional one at
/// 16 bytes instead of 24.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RecordTime {
    second: i64,
    /// Sub-second nanoseconds plus one billion, which is never zero.
    biased_nanosecond: NonZeroU32,
}

impl RecordTime {
    const BIAS: i32 = 1_000_000_000;

    fn new(timestamp: Timestamp) -> Self {
        let biased = timestamp.subsec_nanosecond().saturating_add(Self::BIAS);
        Self {
            second: timestamp.as_second(),
            biased_nanosecond: u32::try_from(biased)
                .ok()
                .and_then(NonZeroU32::new)
                .expect("sub-second nanoseconds lie strictly within one second"),
        }
    }

    fn get(self) -> Timestamp {
        let nanosecond = i32::try_from(self.biased_nanosecond.get())
            .map_or(0, |biased| biased.saturating_sub(Self::BIAS));
        Timestamp::new(self.second, nanosecond).expect("a decomposed timestamp recomposes")
    }
}

/// A number a request record reports; each may be absent.
#[derive(Clone, Copy, Debug)]
enum Count {
    Input,
    CacheRead,
    CacheWrite,
    CacheWrite5m,
    CacheWrite1h,
    Output,
    Reasoning,
    /// `apiBlockIndex`, the position of a block record within its response.
    BlockIndex,
}

const COUNTS: usize = 8;

/// One decoded request-bearing record.
///
/// Its evidence source is the source ID of the chunk that holds it.
struct ParsedRecord {
    offset: u64,
    length: u64,
    thread: NativeThread,
    session: Option<Sym>,
    project: Option<Sym>,
    model: Option<Sym>,
    effort: Option<Sym>,
    pricing: Option<Pricing>,
    forced_copy: bool,
    request_record: bool,
    /// The digest of `uuid`, which only joins replays to originals.
    uuid: Option<Digest>,
    message: Option<MessageId>,
    request_id: Option<Sym>,
    timestamp: Option<RecordTime>,
    /// Values by [`Count`]; a value is present when its bit in `counted` is set.
    counts: [u64; COUNTS],
    counted: u8,
    extras: Option<Box<RecordExtras>>,
}

/// A provider message ID and its digest, which keys ownership and ambiguity.
#[derive(Clone, Copy)]
struct MessageId {
    digest: Digest,
    text: Sym,
}

/// The fields few records have, boxed so that other records do not pay for them.
struct RecordExtras {
    advisors: Vec<AdvisorUsage>,
    quota: Option<QuotaLimits>,
    limit_text: Option<Box<str>>,
}

/// A record's `quotaLimits` object, already in the form a limit observation keeps.
struct QuotaLimits {
    limit_name: Option<Box<str>>,
    native: Box<str>,
}

#[derive(Clone, Debug)]
struct AdvisorUsage {
    model: Option<String>,
    input: Option<u64>,
    cache_read: Option<u64>,
    cache_write: Option<u64>,
    output: Option<u64>,
    reasoning: Option<u64>,
}

impl ParsedRecord {
    fn count(&self, count: Count) -> Option<u64> {
        let bit = 1_u8 << (count as u8);
        (self.counted & bit != 0).then(|| self.counts[count as usize])
    }

    fn evidence(&self, source: u32) -> EvidenceRef {
        EvidenceRef::new(source, self.offset, self.length)
    }

    fn advisors(&self) -> &[AdvisorUsage] {
        self.extras.as_ref().map_or(&[], |extras| &extras.advisors)
    }

    /// The session the record names, or its file's session when it names none.
    fn recorded_session(&self) -> Sym {
        self.session.unwrap_or(self.thread.session)
    }

    /// Whether a main-session record names another session, as a resumed session's
    /// replay does.
    fn is_foreign_session(&self) -> bool {
        !self.thread.is_child() && self.recorded_session() != self.thread.session
    }

    /// Whether the record may own its message and uuid: a request record that is neither a
    /// nested copy nor a replay recorded under another session.
    fn is_original_eligible(&self) -> bool {
        self.request_record && !self.forced_copy && !self.is_foreign_session()
    }

    /// The thread that recorded the request natively: the inline sidechain itself, or the
    /// recorded session with the file's agent.
    fn native_owner(&self) -> NativeThread {
        if self.thread.inline_digest.is_some() {
            self.thread
        } else {
            NativeThread {
                session: self.recorded_session(),
                agent: self.thread.agent,
                inline_digest: None,
            }
        }
    }

    fn is_replayed(&self, owners: &Owners) -> bool {
        if self.forced_copy || self.is_foreign_session() {
            return true;
        }
        let message_replayed = self
            .message
            .as_ref()
            .and_then(|message| owners.messages.get(&message.digest))
            .is_some_and(|owner| self.thread.is_child() && *owner != self.thread);
        let uuid_replayed = self
            .uuid
            .and_then(|uuid| owners.uuids.get(&uuid))
            .is_some_and(|owner| *owner != self.thread);
        message_replayed || uuid_replayed
    }

    fn remap(&mut self, remap: &Remap) {
        self.thread = remap.thread(self.thread);
        for sym in [
            &mut self.session,
            &mut self.project,
            &mut self.model,
            &mut self.effort,
            &mut self.request_id,
        ] {
            *sym = sym.map(|sym| remap.sym(sym));
        }
        if let Some(message) = &mut self.message {
            message.text = remap.sym(message.text);
        }
    }
}

struct SourceFacts {
    /// The thread the file belongs to: its main session, or for a subagent transcript the
    /// subagent of the first session its lines name, wherever the file lies.
    thread: NativeThread,
    /// The snapshot `src-` ID, set after the reader fingerprints the first record.
    source_id: Option<AnalyticalId>,
    evidence: Option<EvidenceRef>,
    version: Option<String>,
    project: Option<Sym>,
    cwd: Option<Sym>,
    last_main_evidence: Option<EvidenceRef>,
    active_inline: Option<NativeThread>,
    inline_threads: Vec<(NativeThread, EvidenceRef, Option<EvidenceRef>)>,
    /// True when this source is a single subagent file named directly by `--source`, so
    /// normalization should not synthesize a 0-request phantom parent main session row.
    single_file_subagent: bool,
}

impl SourceFacts {
    fn remap(&mut self, remap: &Remap) {
        self.thread = remap.thread(self.thread);
        self.project = self.project.map(|project| remap.sym(project));
        self.cwd = self.cwd.map(|cwd| remap.sym(cwd));
        self.active_inline = self.active_inline.map(|inline| remap.thread(inline));
        for (child, _, _) in &mut self.inline_threads {
            *child = remap.thread(*child);
        }
    }
}

struct SubagentMeta {
    child: NativeThread,
    tool_use: Option<Digest>,
    agent_type: Option<String>,
    source_id: AnalyticalId,
    evidence: EvidenceRef,
}

/// A thread by its native strings, interned.
///
/// Symbols stand in for strings in equality and hashing; ordering compares the strings,
/// through [`NativeThread::text_order`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct NativeThread {
    session: Sym,
    agent: Option<Sym>,
    inline_digest: Option<Sym>,
}

impl NativeThread {
    fn main(session: Sym) -> Self {
        Self { session, agent: None, inline_digest: None }
    }

    fn inline(session: Sym, first_record: &[u8], strings: &mut Strings) -> Self {
        Self {
            session,
            agent: None,
            inline_digest: Some(strings.intern(&Fingerprint::of(first_record).to_base32())),
        }
    }

    fn is_child(self) -> bool {
        self.agent.is_some() || self.inline_digest.is_some()
    }

    /// The order of the threads' strings: session, then agent, then inline digest, with
    /// an absent part first.
    fn text_order(self, other: Self, strings: &Strings) -> Ordering {
        let parts = |thread: Self| {
            (
                strings.resolve(thread.session),
                thread.agent.map(|agent| strings.resolve(agent)),
                thread.inline_digest.map(|digest| strings.resolve(digest)),
            )
        };
        parts(self).cmp(&parts(other))
    }

    fn native_id(self, strings: &Strings) -> String {
        let session = strings.resolve(self.session);
        match self.agent {
            Some(agent) => format!("{session}/{}", strings.resolve(agent)),
            None => session.to_owned(),
        }
    }

    fn identity(self, strings: &Strings) -> Result<StoredIdentity, AdapterError> {
        let key = match self.inline_digest {
            Some(digest) => {
                INLINE_THREAD_KEY
                    .key(vec![
                        KeyComponent::text(AGENT_NAMESPACE),
                        KeyComponent::text(strings.resolve(digest)),
                    ])?
                    .key
            }
            None => return Ok(agent_thread_identity(Agent::Claude, &self.native_id(strings))?),
        };
        Ok(StoredIdentity::derive(key)?)
    }

    fn basis(self) -> IdentityBasis {
        if self.inline_digest.is_some() { IdentityBasis::Fallback } else { IdentityBasis::Native }
    }
}

/// Reads one Claude Code configuration root, including `projects/` and subagents.
pub fn ingest_root(root: &Path) -> Result<Ingested, AdapterError> {
    ingest_roots(&[root.to_owned()], true)
}

/// Reads Claude Code transcript roots selected by discovery.
///
/// Missing variable- or flag-selected roots are errors; missing conventional defaults
/// are skipped.
pub fn ingest_roots(roots: &[PathBuf], missing_is_error: bool) -> Result<Ingested, AdapterError> {
    let discovery = discover(roots);
    ingest_discovery(discovery, missing_is_error)
}

/// Reads a previously discovered set of Claude Code transcripts.
///
/// Callers that need exact session selection can filter `discovery.sources` before
/// invoking this function, avoiding a second walk and full ingestion of unrelated
/// transcripts while preserving paired plain/compressed representations. Sources decode
/// on the [default worker bound](default_workers).
pub fn ingest_discovery(
    discovery: Discovery,
    missing_is_error: bool,
) -> Result<Ingested, AdapterError> {
    ingest_discovery_with_workers(discovery, missing_is_error, default_workers())
}

/// Reads discovered Claude Code transcripts on at most `workers` threads.
///
/// Each source decodes independently, and the results merge in discovery order before
/// normalization, so the result is the same for every worker count. A failure returns
/// the error of the first failing source in discovery order, as a sequential read does.
/// Exhausting the shared admission budget instead aborts the invocation with a capacity
/// error; it takes precedence over errors from sources interrupted by that refusal.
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

/// Reads discovered Claude Code transcripts with an explicit observation ceiling, under an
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

/// Reads discovered Claude Code transcripts under the invocation's admission ledger.
///
/// The decode checkpoint charges the worker slots and releases the coordinating slot;
/// transcripts then decode on `min(workers, slots)` threads, each read under the ledger.
/// Each line is charged what it retains before its record is pushed: the record, κ for a
/// request record, its extras, tool uses and limit rows, its evidence in its thread's row,
/// the strings it interned, and a `quotaLimits` object node by node, past the slot's
/// allowance under the large-record permit. Each transcript's source rows and the rows of
/// the threads it names are charged before its worker returns it, and new process interns
/// are charged on every thread that decodes or normalizes. The construction checkpoint
/// then replaces decode's charges with an estimate from exact counts, the merge and
/// observation building charge what they push, reconciliation checkpoints before the key
/// graph, at `Order` and once observations are released, and the commit holds what the
/// ledger retains ([`super::Retained`]).
///
/// A refusal returns [`AdapterError::Capacity`], or, for the row ceiling,
/// [`crate::ledger::reconcile::ReconcileError::CapacityExceeded`].
pub fn ingest_discovery_with_admission(
    discovery: Discovery,
    missing_is_error: bool,
    decoding: &Decoding<'_>,
) -> Result<Ingested, AdapterError> {
    if let (true, Some(root)) = (missing_is_error, discovery.missing_roots.first()) {
        return Err(AdapterError::MissingRoot(root.clone()));
    }
    let (unreadable_diag, unreadable_gaps) =
        super::unreadable_path_losses(&discovery.unreadable, "Claude Code");

    let active_decoding =
        if discovery.sources.is_empty() { decoding.without_progress() } else { *decoding };
    let decoding = &active_decoding;
    let threads = decoding.begin(Agent::Claude, discovery.sources.len())?;
    let decoded = try_read_in_parallel(
        &discovery.sources,
        threads,
        |source| source_weight(&source.files),
        |source| -> Result<DecodedSource, AdapterError> {
            let result = decode_source(source, decoding)?;
            decoding.record_decoded(&result.entry);
            Ok(result)
        },
    );
    if let Some(refusal) = decoding.admission.refusal() {
        return Err(refusal.into());
    }
    let decoded = decoded?;
    let sidecar_failures: Vec<PathBuf> =
        decoded.iter().filter_map(|source| source.sidecar_failure.clone()).collect();
    decoding.charge_shared_versions(
        decoded
            .iter()
            .map(|source| (source.facts.source_id.as_ref(), source.facts.version.as_deref())),
    )?;
    decoding.construct(Agent::Claude, construction_estimate(&decoded))?;
    // The coordinating thread interns as it builds observations and reconciles.
    let skipped_links = discovery.skipped_links;
    decoding.admission.scope(|| {
        let (corpus, manifest) = Corpus::merge(decoded, skipped_links, decoding.admission)?;
        normalize(corpus, manifest, decoding, unreadable_diag, unreadable_gaps, &sidecar_failures)
    })
}

/// Everything one transcript contributes before normalization.
struct DecodedSource {
    entry: ManifestEntry,
    facts: SourceFacts,
    subagent_meta: Option<SubagentMeta>,
    sidecar_failure: Option<PathBuf>,
    records: Vec<ParsedRecord>,
    /// Tool-use IDs in record order, each with the index of the record that reports it.
    tool_uses: Vec<(Digest, usize)>,
    /// The table that this source's symbols index.
    strings: Strings,
    /// The source and thread rows decoding charged for this transcript: its runs, its
    /// records' evidence and fork relationships, and the rows of the threads it names
    /// ([`transcript_rows`]), which construction holds.
    rows: u64,
    /// Distinct child threads (subagents and inline sidechains) named in this transcript,
    /// used at construction to upper-bound inherited `Thread::project` string growth.
    child_threads: u64,
    /// Per-thread `Thread::project` allocation already charged in `rows`.
    project_cost: u64,
}

/// Reads one transcript and its subagent sidecar, independently of every other source,
/// with its worker's new process interns charged to the invocation's ledger; charges its
/// source rows and the rows its threads add to later phases.
fn decode_source(
    source: &DiscoveredSource,
    decoding: &Decoding<'_>,
) -> Result<DecodedSource, AdapterError> {
    decoding.admission.scope(|| decode_scoped(source, decoding))
}

fn decode_scoped(
    source: &DiscoveredSource,
    decoding: &Decoding<'_>,
) -> Result<DecodedSource, AdapterError> {
    let admission = decoding.admission;
    let path = source
        .files
        .primary()
        .map_or_else(|| source.root.join(&source.locator), |(path, _)| path.to_owned());
    let mut decoder = SourceDecoder::new_for_source(&source.locator, &path, source.root.is_file());
    let spec = SourceSpec {
        environment: "local",
        dialect: DIALECT,
        locator: &source.locator,
        stable_locator: false,
    };
    // The string table, with the strings of the file's thread.
    let table = decoder.strings.strings.iter().fold(charges::STRING_TABLE, |total, text| {
        total + model::arc(count(text.len())) + charges::SYMBOL
    });
    decoding.charge(Component::Payloads, table, &path)?;
    let entry = read_source(&spec, &source.files, &ReadOptions::default(), admission, |raw| {
        decoder.decode_with_admission(raw, Some(admission))
    })
    .map_err(|source| AdapterError::Read { path: path.clone(), source })?;
    let SourceDecoder {
        mut strings,
        mut facts,
        mut records,
        mut tool_uses,
        rows,
        stem_seen,
        last_session,
        ..
    } = decoder;
    if let Some(identity) = &entry.source {
        facts.source_id = Some(identity.id.clone());
    }
    // A renamed main transcript (non-UUID filename that does not match any line's
    // `sessionId`) adopts the last non-progress session ID it recorded (`uro-2teg`), so
    // single-session exports count their requests and renamed resumed transcripts keep
    // the older prefix as foreign copies while counting the resumed session's turns.
    // Normal UUID-named transcripts keep their filename identity even when all lines so
    // far are replayed from a parent session.
    if facts.thread.agent.is_none()
        && !stem_seen
        && let Some(session) = last_session
    {
        facts.thread.session = session;
        if let Some(inline) = &mut facts.active_inline {
            inline.session = session;
        }
        for (child, _, _) in &mut facts.inline_threads {
            child.session = session;
        }
        for record in &mut records {
            if record.thread.agent.is_none() {
                record.thread.session = session;
            }
        }
    }
    // Decoding grows the vectors by doubling; release the unused tails and the intern
    // map before the source waits for the other workers.
    records.shrink_to_fit();
    tool_uses.shrink_to_fit();
    strings.freeze();
    let mut subagent_meta = None;
    let mut sidecar_failure = None;
    if facts.thread.agent.is_some()
        && let Some(identity) = entry.source.as_ref()
    {
        match read_subagent_meta(&path) {
            Ok(Some(meta)) => {
                let agent_type = meta.agent_type.as_ref();
                let kept =
                    agent_type.map_or(0, |agent_type| model::allocation(count(agent_type.len())));
                decoding.charge(Component::Payloads, kept, &path)?;
                subagent_meta = Some(SubagentMeta {
                    child: facts.thread,
                    tool_use: meta.tool_use_id.as_deref().map(digest),
                    agent_type: meta.agent_type,
                    source_id: identity.id.clone(),
                    evidence: EvidenceRef::new(0, 0, 0),
                });
            }
            Ok(None) => {}
            // An unreadable, truncated, or oversized sidecar loses only subagent linkage
            // (`uro-7zb0`, `uro-svyd`); the transcript itself still counts.
            Err(_) => {
                sidecar_failure = Some(sidecar_path(&path));
            }
        }
    }
    // A forked subagent transcript replays its parent's prefix up to and including its
    // own spawning `tool_use_id`. Claude streams multiple `tool_use` content blocks of
    // one assistant turn across consecutive assistant lines sharing `message.id` (or
    // `requestId`), so extend the cutoff across contiguous non-`forced_copy` records of
    // that spawning turn before dropping prefix tool uses; otherwise sibling forks can
    // fabricate false spawn edges when the parent transcript is deleted (`uro-x146`).
    // Ignore `forced_copy` (`progress`) records and stop at the first record of a new
    // turn so a later nested-subagent progress replay of the grandparent's spawning
    // message never drags the cutoff past this fork's own nested spawns.
    if let Some(own_tool) = subagent_meta.as_ref().and_then(|meta| meta.tool_use)
        && let Some(mut cutoff) =
            tool_uses.iter().filter(|&&(tool, _)| tool == own_tool).map(|&(_, index)| index).max()
    {
        if let Some(spawn_record) = records.get(cutoff) {
            let spawn_message = spawn_record.message.map(|message| message.digest);
            let spawn_request = spawn_record.request_id;
            let same_turn = |record: &ParsedRecord| match (spawn_message, record.message) {
                (Some(msg), Some(other)) => other.digest == msg,
                _ => spawn_request.is_some_and(|req| record.request_id == Some(req)),
            };
            for (index, record) in records.iter().enumerate().skip(cutoff + 1) {
                if record.forced_copy {
                    continue;
                }
                if same_turn(record) {
                    cutoff = index;
                } else {
                    break;
                }
            }
        }
        tool_uses.retain(|&(_, index)| index > cutoff);
        tool_uses.shrink_to_fit();
    }
    decoding.charge_source_rows(&entry, facts.version.as_deref(), &path)?;
    let threads = transcript_rows(&facts, &records, &strings, subagent_meta.as_ref(), &entry)?;
    decoding.charge(Component::Sources, threads.bytes, &path)?;
    Ok(DecodedSource {
        entry,
        facts,
        subagent_meta,
        sidecar_failure,
        records,
        tool_uses,
        strings,
        rows: rows + threads.bytes,
        child_threads: threads.child_threads,
        project_cost: threads.project_cost,
    })
}

/// Summary of the thread and row charges one transcript contributes.
struct TranscriptRows {
    bytes: u64,
    child_threads: u64,
    project_cost: u64,
}

/// The rows one transcript adds to normalization and every later phase through the
/// session index, beside its source rows and the shares its lines charged (scalable-
/// ingestion plan, "Reservation Model", source and thread rows), charged before its
/// worker returns it.
///
/// - **Threads:** each native thread it names, its own, each record's and the main thread
///   of each session its records name, and each inline thread: the row `thread_graph`
///   builds (now `native_thread_row`, built here to size it, with this transcript's
///   project) and the session index's copy, the entries `thread_graph` and the index hold
///   for it ([`charges::THREAD_ENTRIES`]), and this transcript's paths as the session's,
///   twice, for its own and its evidence's match.
/// - **Relationships:** two for each run of sidechain records and the spawn of a subagent
///   transcript, and its sidecar's entries ([`charges::SIDECAR`]).
/// - **Per-source state:** its evidence in its thread's row and each run's, its dialect
///   version in the version map, its share of the source table, and the gap and loss summary
///   its snapshot can raise.
///
/// A thread several transcripts name is charged once per transcript, an upper bound.
fn transcript_rows(
    facts: &SourceFacts,
    records: &[ParsedRecord],
    strings: &Strings,
    meta: Option<&SubagentMeta>,
    entry: &ManifestEntry,
) -> Result<TranscriptRows, AdapterError> {
    use model::{allocation, btree_entry, diagnostic, grown_vec, sizes};
    let mut threads: HashSet<NativeThread> = HashSet::new();
    threads.insert(facts.thread);
    for record in records {
        threads.insert(record.thread);
        threads.insert(NativeThread::main(record.recorded_session()));
    }
    threads.extend(facts.inline_threads.iter().map(|(inline, _, _)| *inline));
    let paths = std::iter::once(&entry.file).chain(&entry.twins).fold(0, |total, file| {
        total
            + grown_vec(1, count(size_of::<PathBuf>()))
            + allocation(count(file.path.as_os_str().len()))
    });
    // A thread takes the project of the first transcript or record naming one; this
    // transcript's longest stands in for it.
    let project = std::iter::once(facts.project)
        .chain(records.iter().map(|record| record.project))
        .flatten()
        .max_by_key(|project| strings.resolve(*project).len());
    let project_cost = project.map_or(0, |sym| allocation(count(strings.resolve(sym).len())));
    let mut rows = 0;
    let mut subagent_threads: u64 = 0;
    let mut child_threads: u64 = 0;
    for native in threads {
        let purpose =
            meta.filter(|meta| meta.child == native).and_then(|meta| meta.agent_type.as_deref());
        let row = native_thread_row(
            native,
            native.identity(strings)?,
            strings,
            purpose,
            project,
            Vec::new(),
        );
        rows += charges::THREAD_ENTRIES + 2 * row.heap() + 2 * paths;
        if native.is_child() {
            child_threads += 1;
        }
        if native.agent.is_some() && native.inline_digest.is_none() {
            subagent_threads += 1;
        }
    }
    let runs = count(facts.inline_threads.len());
    rows += 2 * runs * charges::RELATIONSHIP
        + subagent_threads * (charges::RELATIONSHIP + charges::UNSPAWNED_SUBAGENT)
        + if meta.is_some() { charges::SIDECAR } else { 0 };
    let losses = count(entry.failures.len() + entry.changes.len());
    rows += (1 + runs) * charges::THREAD_EVIDENCE
        + 2 * count(size_of::<usize>())
        + facts.version.as_ref().map_or(0, |version| {
            btree_entry(sizes::ID, count(size_of::<String>())) + allocation(count(version.len()))
        })
        + 9 * sizes::ID
        + if losses > 0 {
            3 * count(size_of::<CoverageGap>())
                + allocation(count(size_of::<EvidenceRef>()))
                + losses * btree_entry(sizes::STR, count(size_of::<u64>()))
                + diagnostic(
                    LOSS_DETAIL + losses * LOSS_ITEM + super::snapshot_loss_path_bytes(entry),
                    1,
                )
        } else {
            0
        };
    Ok(TranscriptRows { bytes: rows, child_threads, project_cost })
}

/// The detail `snapshot_losses` writes, beside the loss kinds it lists: at most its
/// literal text and a count, and per loss kind its token and count.
const LOSS_DETAIL: u64 = 64;
const LOSS_ITEM: u64 = 48;

fn sidecar_path(transcript: &Path) -> PathBuf {
    // `agent-x.jsonl.zst` and `agent-x.jsonl.gz` share `agent-x.meta.json` with
    // `agent-x.jsonl`; sidecars stay uncompressed.
    let transcript = match Representation::of_path(transcript) {
        Some(Representation::Zstd | Representation::Gzip) => transcript.with_extension(""),
        Some(Representation::Plain) | None => transcript.to_owned(),
    };
    transcript.with_extension("meta.json")
}

fn read_subagent_meta(transcript: &Path) -> Result<Option<SubagentMetadata>, AdapterError> {
    read_subagent_meta_with_limit(transcript, MAX_SUBAGENT_META_BYTES)
}

fn read_subagent_meta_with_limit(
    transcript: &Path,
    max_sidecar_bytes: u64,
) -> Result<Option<SubagentMetadata>, AdapterError> {
    let path = sidecar_path(transcript);
    // Distinguish absent sidecar (`NotFound` -> `Ok(None)`) from non-regular/symlink
    // sidecars (`Err` -> `source-incomplete` diagnostic without blocking on FIFOs, `uro-zd3m`, `uro-7zb0`).
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => {
            return Err(AdapterError::MetadataRead {
                path,
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "subagent metadata sidecar is not a regular file",
                ),
            });
        }
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(AdapterError::MetadataRead { path, source }),
    }
    let file = match crate::sources::reader::open_regular_file(&path) {
        Ok(Some(file)) => file,
        Ok(None) => {
            return Err(AdapterError::MetadataRead {
                path,
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "subagent metadata sidecar changed or is not a regular file",
                ),
            });
        }
        Err(crate::sources::reader::SourceReadError::Open { source, .. }) => {
            return Err(AdapterError::MetadataRead { path, source });
        }
        Err(source) => return Err(AdapterError::Read { path, source }),
    };
    let mut bytes = Vec::new();
    file.take(max_sidecar_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| AdapterError::MetadataRead { path: path.clone(), source })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_sidecar_bytes {
        return Err(AdapterError::MetadataTooLarge { path, maximum: max_sidecar_bytes });
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|source| AdapterError::MetadataParse { path, source })
}

/// The state of one transcript while its lines decode.
struct SourceDecoder {
    /// The thread the file's location implies.
    thread: NativeThread,
    /// Whether a line of this subagent transcript has named its session yet.
    session_named: bool,
    /// For main transcripts, whether any line's `sessionId` matched the file stem (`uro-2teg`).
    stem_seen: bool,
    /// For main transcripts, the last non-progress `sessionId` seen before `stem_seen` (`uro-2teg`).
    last_session: Option<Sym>,
    /// Whether a standalone single-file source (without a `subagents/` parent directory)
    /// may still be identified as a subagent from its first sidechain record.
    detect_standalone_subagent: bool,
    /// File stem stripped of any `agent-` prefix for standalone single-file fallback.
    standalone_agent_fallback: Option<String>,
    /// Session ID observed on a leading metadata or early sidechain line while
    /// `detect_standalone_subagent` is still active.
    pending_standalone_session: Option<Sym>,
    strings: Strings,
    facts: SourceFacts,
    records: Vec<ParsedRecord>,
    tool_uses: Vec<(Digest, usize)>,
    /// The source and thread rows its lines charged so far.
    rows: u64,
}

/// What a transcript's decoder held before a line, so the line is charged what it added.
struct Footprint {
    symbols: usize,
    version: bool,
    inline_threads: usize,
}

impl SourceDecoder {
    #[cfg(test)]
    fn new(locator: &str) -> Self {
        Self::new_for_source(locator, Path::new(locator), false)
    }

    fn new_for_source(locator: &str, primary_path: &Path, is_single_file_root: bool) -> Self {
        let mut strings = Strings::default();
        let (session, agent) = {
            let from_locator = location_ids(Path::new(locator));
            if from_locator.1.is_some() || !is_single_file_root {
                from_locator
            } else {
                let from_path = location_ids(primary_path);
                if from_path.1.is_some() { from_path } else { from_locator }
            }
        };
        let single_file_subagent = is_single_file_root && agent.is_some();
        let detect_standalone_subagent = is_single_file_root && agent.is_none();
        let standalone_agent_fallback = if detect_standalone_subagent {
            session.strip_prefix("agent-").filter(|s| !s.is_empty()).map(str::to_owned)
        } else {
            None
        };
        let thread = NativeThread {
            session: strings.intern(&session),
            agent: agent.map(|agent| strings.intern(&agent)),
            inline_digest: None,
        };
        // Normal UUID-named main transcripts keep their filename session identity even
        // when they contain only a foreign resumed prefix; only non-UUID renamed files
        // may adopt `last_session` (`uro-2teg`).
        let stem_seen =
            thread.agent.is_none() && super::looks_like_uuid(strings.resolve(thread.session));
        Self {
            thread,
            session_named: false,
            stem_seen,
            last_session: None,
            detect_standalone_subagent,
            standalone_agent_fallback,
            pending_standalone_session: None,
            strings,
            facts: SourceFacts {
                thread,
                source_id: None,
                evidence: None,
                version: None,
                project: None,
                cwd: None,
                last_main_evidence: None,
                active_inline: None,
                inline_threads: Vec::new(),
                single_file_subagent,
            },
            records: Vec::new(),
            tool_uses: Vec::new(),
            rows: 0,
        }
    }

    #[cfg(test)]
    fn decode(&mut self, raw: &RawRecord<'_>) -> RecordDisposition {
        self.decode_with_admission(raw, None)
    }

    fn footprint(&self) -> Footprint {
        Footprint {
            symbols: self.strings.strings.len(),
            version: self.facts.version.is_some(),
            inline_threads: self.facts.inline_threads.len(),
        }
    }

    /// What the line read since `before` added to the transcript's string table, version
    /// and sidechain runs, which exist once the line is read and so are charged just after,
    /// within the line's own need: each new string's shared text and its slots in this
    /// table and the merged one, the version's copy, and each run's entry. Payloads come
    /// first, then the runs as source rows; an inline thread's own rows are charged with its
    /// transcript's.
    fn line_growth(&self, before: &Footprint) -> (u64, u64) {
        let symbols = self.strings.strings.get(before.symbols..).unwrap_or_default();
        let mut payloads = symbols
            .iter()
            .fold(0, |total: u64, text| total + model::arc(count(text.len())) + charges::SYMBOL);
        if !before.version {
            payloads += self
                .facts
                .version
                .as_ref()
                .map_or(0, |version| model::allocation(count(version.len())));
        }
        let runs = self.facts.inline_threads.len().saturating_sub(before.inline_threads);
        if runs > 0 && before.inline_threads == 0 {
            payloads += charges::INLINE_RUNS;
        }
        let rows = count(runs) * charges::INLINE_RUN;
        (payloads, rows)
    }

    fn decode_with_admission(
        &mut self,
        raw: &RawRecord<'_>,
        admission: Option<&MemoryAdmission>,
    ) -> RecordDisposition {
        if admission.is_some_and(MemoryAdmission::stopped) {
            return RecordDisposition::Stop;
        }
        let before = self.footprint();
        let facts = &mut self.facts;
        if facts.evidence.is_none() {
            facts.evidence = Some(*raw.evidence);
        }
        let mut subagent = self.thread.agent.is_some();
        let probing_standalone = self.detect_standalone_subagent;
        let want_session = (subagent && !self.session_named)
            || probing_standalone
            || (!subagent && !self.stem_seen);
        let want = HeadWant::default()
            .with(HeadWant::VERSION, facts.version.is_none())
            .with(HeadWant::CWD, facts.project.is_none())
            .with(HeadWant::SESSION, want_session)
            .with(HeadWant::AGENT, probing_standalone);
        let Ok(head) = LineHead::read_masked(raw.bytes, want) else {
            return RecordDisposition::Malformed;
        };
        if probing_standalone {
            if let Some(session) = head.session.as_deref().filter(|s| !s.is_empty()) {
                self.pending_standalone_session = Some(self.strings.intern(session));
            }
            if head.sidechain {
                let session_sym = head
                    .session
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|s| self.strings.intern(s))
                    .or(self.pending_standalone_session);
                let agent_name = head
                    .agent_id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or(self.standalone_agent_fallback.as_deref());
                if let (Some(session_sym), Some(agent_name)) = (session_sym, agent_name) {
                    let thread = NativeThread {
                        session: session_sym,
                        agent: Some(self.strings.intern(agent_name)),
                        inline_digest: None,
                    };
                    self.thread = thread;
                    facts.thread = thread;
                    facts.single_file_subagent = true;
                    self.session_named = true;
                    self.stem_seen = true;
                    self.detect_standalone_subagent = false;
                    subagent = true;
                } else if head.bears_usage() {
                    // A usage-bearing sidechain record without `agentId` or an `agent-`
                    // filename stem cannot resolve as a named subagent; treat as inline.
                    self.detect_standalone_subagent = false;
                }
            } else if head.bears_usage()
                || matches!(head.line_type, LineType::Assistant | LineType::User)
            {
                // A normal main-session turn or usage record appeared before any sidechain,
                // so this file is a main transcript (any later sidechains are inline).
                self.detect_standalone_subagent = false;
                if let Some(session) = head.session.as_deref().filter(|s| !s.is_empty()) {
                    if session == self.strings.resolve(self.thread.session) {
                        self.stem_seen = true;
                    } else if head.line_type != LineType::Progress {
                        self.last_session = Some(self.strings.intern(session));
                    }
                }
            } else if let Some(session) = head.session.as_deref().filter(|s| !s.is_empty()) {
                // Leading non-usage metadata line (e.g. `file-history-snapshot`,
                // `queue-operation`, `custom-title`): keep `detect_standalone_subagent`
                // active while preserving session fallback if this is a renamed main log.
                if session == self.strings.resolve(self.thread.session) {
                    self.stem_seen = true;
                } else if head.line_type != LineType::Progress {
                    self.last_session = Some(self.strings.intern(session));
                }
            }
        } else if let Some(session) = head.session.as_deref() {
            if subagent {
                // A copy of a subagent transcript under another session's directory still names
                // the session that ran it, so it is that session's subagent (design §3.4).
                facts.thread.session = self.strings.intern(session);
                self.session_named = true;
            } else if !session.is_empty() {
                if session == self.strings.resolve(self.thread.session) {
                    self.stem_seen = true;
                } else if head.line_type != LineType::Progress {
                    self.last_session = Some(self.strings.intern(session));
                }
            }
        }
        if facts.version.is_none() {
            facts.version = head.version.as_deref().map(str::to_owned);
        }
        if facts.project.is_none()
            && let Some((cwd, name)) =
                head.cwd.as_deref().and_then(|cwd| project_name(cwd).map(|name| (cwd, name)))
        {
            facts.cwd = Some(self.strings.intern(cwd));
            facts.project = Some(self.strings.intern(&name));
        }
        // While still probing a standalone single-file source on an early non-usage
        // sidechain line lacking `agentId` (or `sessionId`), wait for a later line to
        // resolve the subagent identity instead of synthesizing a phantom inline thread.
        if self.detect_standalone_subagent && head.sidechain && !head.bears_usage() {
            return self.skip_line(admission, &before);
        }
        let record_thread = if self.thread.is_child() || !head.sidechain {
            facts.active_inline = None;
            facts.last_main_evidence = Some(*raw.evidence);
            self.thread
        } else if let Some(inline) = facts.active_inline {
            inline
        } else {
            // The first record of a run of sidechain records starts an inline thread.
            let child = NativeThread::inline(self.thread.session, raw.bytes, &mut self.strings);
            facts.inline_threads.push((child, *raw.evidence, facts.last_main_evidence));
            facts.active_inline = Some(child);
            child
        };
        if !head.bears_usage() {
            return self.skip_line(admission, &before);
        }
        // The head's copies of escaped strings go before the body pass parses the line
        // again, so the two passes never hold them beside the body's scratch, and a line
        // stays within its admission need (`4 × C′`).
        let line_type = head.line_type;
        drop(head);
        // The head proved the line is a valid document that bears usage. The body pass
        // keeps accounting fields and never builds a parent document; a `quotaLimits`
        // object it builds is charged node by node.
        let quota = line::QuotaCost::new(admission);
        let body = match UsageBody::read_counted(raw.bytes, &quota) {
            Ok(body) => body,
            Err(_) if admission.is_some_and(MemoryAdmission::stopped) => {
                return RecordDisposition::Stop;
            }
            Err(_) => {
                return if self.charge_line(admission, &before) {
                    RecordDisposition::Malformed
                } else {
                    RecordDisposition::Stop
                };
            }
        };
        let (fields, session, forced_copy, request_record) = match line_type {
            LineType::Assistant => {
                let synthetic_error = body.top.message.model.as_deref() == Some("<synthetic>")
                    && body.top.request_id.is_none();
                (&body.top, body.top.session.as_deref(), false, !synthetic_error)
            }
            LineType::Progress => {
                let Some(nested) = &body.nested else {
                    return self.skip_line(admission, &before);
                };
                // A nested record takes the session of the progress record that carries it.
                let session = body.top.session.as_deref().or(nested.session.as_deref());
                (nested, session, true, true)
            }
            LineType::User | LineType::Other => return self.skip_line(admission, &before),
        };
        if request_record && admission.is_some_and(|budget| !budget.reserve_row(Agent::Claude)) {
            return RecordDisposition::Stop;
        }
        // A subagent record belongs to the subagent of the session it names, or, when it
        // names none, of the first session an earlier line named, else the directory's, so
        // the records of a copied transcript are the original subagent's.
        let record_thread = if subagent {
            let session =
                session.map_or(self.facts.thread.session, |session| self.strings.intern(session));
            NativeThread { session, ..self.facts.thread }
        } else {
            record_thread
        };
        let foreign = !record_thread.is_child()
            && session
                .is_some_and(|session| session != self.strings.resolve(record_thread.session));
        let charges = self.record_charges(fields, request_record, foreign);
        if !self.charge(admission, &charges) {
            return RecordDisposition::Stop;
        }
        let record =
            self.record(raw.evidence, record_thread, fields, session, forced_copy, request_record);
        if !self.charge_line(admission, &before) {
            return RecordDisposition::Stop;
        }
        self.records.push(record);
        RecordDisposition::Decoded
    }

    /// Charges `charges`, keeping the source and thread rows among them; `false` at the
    /// first refusal. Without a ledger nothing is charged.
    fn charge(
        &mut self,
        admission: Option<&MemoryAdmission>,
        charges: &[(Component, u64)],
    ) -> bool {
        let Some(admission) = admission else { return true };
        if !charge_all(admission, charges) {
            return false;
        }
        for (component, bytes) in charges {
            if *component == Component::Sources {
                self.rows += bytes;
            }
        }
        true
    }

    /// Charges what the line added since `before` ([`Self::line_growth`]).
    fn charge_line(&mut self, admission: Option<&MemoryAdmission>, before: &Footprint) -> bool {
        let (payloads, rows) = self.line_growth(before);
        self.charge(admission, &[(Component::Payloads, payloads), (Component::Sources, rows)])
    }

    /// Ends a line that retains no record, once what it added is charged.
    fn skip_line(
        &mut self,
        admission: Option<&MemoryAdmission>,
        before: &Footprint,
    ) -> RecordDisposition {
        if self.charge_line(admission, before) {
            RecordDisposition::Skipped
        } else {
            RecordDisposition::Stop
        }
    }

    /// What a request-bearing record is charged before it is built (scalable-ingestion
    /// plan, "Phases and Checkpoints"): the decoded record and, for a request record, κ;
    /// its extras and tool uses; its evidence in its thread's row, and for a replay
    /// recorded under another session, that session's fork relationship; and a limit row
    /// for each limit it reports. The strings it interns are charged with the line's.
    fn record_charges(
        &self,
        fields: &RecordFields<'_>,
        request_record: bool,
        foreign: bool,
    ) -> [(Component, u64); 5] {
        let records = model::decoded_record(Agent::Claude)
            + if self.records.is_empty() { charges::RECORDS } else { 0 };
        let kappa = if request_record { model::kappa(Agent::Claude) } else { 0 };
        let tools = count(fields.message.tool_use_ids.len());
        let mut payloads = extras_cost(fields) + tools * charges::TOOL_USE;
        if tools > 0 && self.tool_uses.is_empty() {
            payloads += charges::TOOL_USES;
        }
        let rows = charges::THREAD_EVIDENCE + if foreign { charges::RELATIONSHIP } else { 0 };
        let limits =
            u64::from(fields.quota.is_some()) + u64::from(usage_limit_text(fields).is_some());
        [
            (Component::Records, records),
            (Component::Kappa, kappa),
            (Component::Payloads, payloads),
            (Component::Sources, rows),
            (Component::Limits, limits * model::limit_row()),
        ]
    }

    /// The accounting fields of a request-bearing record.
    fn record(
        &mut self,
        evidence: &EvidenceRef,
        thread: NativeThread,
        fields: &RecordFields<'_>,
        session: Option<&str>,
        forced_copy: bool,
        request_record: bool,
    ) -> ParsedRecord {
        let strings = &mut self.strings;
        let mut counts = [0; COUNTS];
        let mut counted = 0_u8;
        let mut set = |count: Count, value: Option<u64>| {
            if let Some(number) = value {
                counts[count as usize] = number;
                counted |= 1 << (count as u8);
            }
        };
        set(Count::Input, fields.message.usage.input);
        set(Count::CacheRead, fields.message.usage.cache_read);
        set(Count::CacheWrite, fields.message.usage.cache_write);
        set(Count::CacheWrite5m, fields.message.usage.cache_write_5m);
        set(Count::CacheWrite1h, fields.message.usage.cache_write_1h);
        set(Count::Output, fields.message.usage.output);
        set(Count::Reasoning, fields.message.usage.reasoning);
        set(Count::BlockIndex, fields.api_block_index);
        let record = ParsedRecord {
            offset: evidence.offset,
            length: u64::from(evidence.length),
            thread,
            session: session.map(|session| strings.intern(session)),
            project: fields
                .cwd
                .as_deref()
                .and_then(project_name)
                .map(|project| strings.intern(&project)),
            model: fields.message.model.as_deref().map(|model| strings.intern(model)),
            effort: fields.effort.as_deref().map(|effort| strings.intern(effort)),
            pricing: pricing_context(&fields.message.pricing),
            forced_copy,
            request_record,
            uuid: fields.uuid.as_deref().filter(|id| !id.is_empty()).map(digest),
            message: fields
                .message
                .id
                .as_deref()
                .filter(|id| !id.is_empty())
                .map(|id| MessageId { digest: digest(id), text: strings.intern(id) }),
            request_id: fields
                .request_id
                .as_deref()
                .filter(|id| !id.is_empty())
                .map(|id| strings.intern(id)),
            timestamp: fields
                .timestamp
                .as_deref()
                .and_then(|timestamp| parse_timestamp(timestamp).ok())
                .map(RecordTime::new),
            counts,
            counted,
            extras: record_extras(fields),
        };
        // A tool use is issued by the thread that recorded it natively (`thread_graph`
        // chooses among the records that report it). A nested copy issued none: the nested
        // agent's own transcript reports them, and without it the spawn falls back to its
        // session.
        if !forced_copy {
            let index = self.records.len();
            self.tool_uses.extend(fields.message.tool_use_ids.iter().map(|id| (digest(id), index)));
        }
        record
    }
}

/// Charges each of `charges` in turn; `false` at the first refusal.
fn charge_all(admission: &MemoryAdmission, charges: &[(Component, u64)]) -> bool {
    charges.iter().all(|(component, bytes)| *bytes == 0 || admission.charge(*component, *bytes))
}

/// A request's recorded pricing context, interned so identical contexts share storage.
/// A field the record omits stays unknown; it never comes from an earlier request.
fn pricing_context(fields: &line::PricingFields<'_>) -> Option<Pricing> {
    let context = PricingContext {
        speed: fields.speed.as_deref().map(Name::new),
        service_tier: fields
            .service_tier
            .as_deref()
            .map(|tier| ServiceTier { name: Name::new(tier), basis: TierBasis::Request }),
        inference_geo: fields.inference_geo.as_deref().map(Name::new),
        ..PricingContext::default()
    };
    (context != PricingContext::default()).then(|| Pricing::new(context))
}

/// The logical project name a working directory implies, collapsing nested git worktrees
/// to their repository basename (`uro-f5ss`).
fn project_name(cwd: &str) -> Option<Cow<'_, str>> {
    super::project_name_from_cwd(cwd).map(Cow::Borrowed)
}

fn record_extras(fields: &RecordFields<'_>) -> Option<Box<RecordExtras>> {
    let extras = RecordExtras {
        advisors: advisor_usage(fields),
        quota: quota_limits(fields),
        limit_text: usage_limit_text(fields).map(Box::from),
    };
    (!extras.advisors.is_empty() || extras.quota.is_some() || extras.limit_text.is_some())
        .then(|| Box::new(extras))
}

/// What a record's extras cost by the costing rule, before they are built: their box, the
/// advisors and their model names, a `quotaLimits` object's sorted view and native text
/// with its limit name, and a usage-limit message. `quota_limits` writes the native text
/// once into a buffer of the length a counting serializer reports.
fn extras_cost(fields: &RecordFields<'_>) -> u64 {
    let advisors = &fields.message.advisors;
    let limit_text = usage_limit_text(fields);
    if advisors.is_empty() && fields.quota.is_none() && limit_text.is_none() {
        return 0;
    }
    let text = |text: &str| model::allocation(count(text.len()));
    let advisors = model::sized_vec(count(advisors.len()), count(size_of::<AdvisorUsage>()))
        + advisors.iter().filter_map(|advisor| advisor.model.as_deref()).map(text).sum::<u64>();
    let quota = fields.quota.as_ref().map_or(0, |quota| {
        let entry = count(size_of::<&String>());
        model::btree_collected(count(quota.len()), entry, count(size_of::<&Value>()))
            + model::allocation(native_length(quota))
            + quota.get("rateLimitType").and_then(Value::as_str).map_or(0, text)
    });
    model::allocation(count(size_of::<RecordExtras>()))
        + advisors
        + quota
        + limit_text.map_or(0, text)
}

fn advisor_usage(fields: &RecordFields<'_>) -> Vec<AdvisorUsage> {
    fields
        .message
        .advisors
        .iter()
        .map(|advisor| AdvisorUsage {
            model: advisor.model.as_deref().map(str::to_owned),
            input: advisor.input,
            cache_read: advisor.cache_read,
            cache_write: advisor.cache_write,
            output: advisor.output,
            reasoning: advisor.reasoning,
        })
        .collect()
}

/// Counts the bytes written to it.
struct Counter(u64);

impl std::io::Write for Counter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(count(bytes.len()));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The length of a `quotaLimits` object's native text: its entries, sorted by key, as
/// compact JSON. The object's own order is its keys', so it serializes as its view does.
fn native_length(quota: &serde_json::Map<String, Value>) -> u64 {
    let mut counter = Counter(0);
    if serde_json::to_writer(&mut counter, quota).is_err() {
        return 0;
    }
    counter.0
}

fn quota_limits(fields: &RecordFields<'_>) -> Option<QuotaLimits> {
    let quota = fields.quota.as_ref()?;
    let sorted: BTreeMap<&String, &Value> = quota.iter().collect();
    // Written once into a buffer of exactly its length, so it never grows or shrinks.
    let mut native = Vec::with_capacity(usize::try_from(native_length(quota)).unwrap_or(0));
    let native = match serde_json::to_writer(&mut native, &sorted) {
        Ok(()) => String::from_utf8(native).unwrap_or_default(),
        Err(_) => String::new(),
    };
    Some(QuotaLimits {
        limit_name: quota.get("rateLimitType").and_then(Value::as_str).map(Box::from),
        native: native.into_boxed_str(),
    })
}

fn usage_limit_text<'a>(fields: &'a RecordFields<'_>) -> Option<&'a str> {
    fields
        .is_api_error
        .then_some(fields.message.first_text.as_deref())
        .flatten()
        .filter(|message| message.starts_with("Claude AI usage limit reached"))
}

/// One source's records and the source ID they share: a reader assigns one ID to every
/// record of a scan.
struct RecordChunk {
    source: AnalyticalId,
    records: Vec<ParsedRecord>,
}

/// Every decoded source merged in discovery order under one string table, with records
/// left in their per-source chunks so they are never copied into one vector.
struct Corpus {
    strings: Strings,
    chunks: Vec<RecordChunk>,
    facts: Vec<SourceFacts>,
    subagent_meta: Vec<SubagentMeta>,
    /// The records that report each tool use a subagent sidecar names, by chunk and
    /// record index.
    tool_records: HashMap<Digest, Vec<(usize, usize)>>,
}

impl Corpus {
    fn merge(
        decoded: Vec<DecodedSource>,
        skipped_links: Vec<SkippedLink>,
        admission: &MemoryAdmission,
    ) -> Result<(Self, SnapshotManifest), AdapterError> {
        let spawning_tool_uses: HashSet<Digest> =
            decoded.iter().filter_map(|source| source.subagent_meta.as_ref()?.tool_use).collect();
        let mut corpus = Self {
            strings: Strings::default(),
            chunks: Vec::with_capacity(decoded.len()),
            facts: Vec::with_capacity(decoded.len()),
            subagent_meta: Vec::new(),
            tool_records: HashMap::new(),
        };
        let mut manifest =
            SnapshotManifest { entries: Vec::with_capacity(decoded.len()), skipped_links };
        for source in decoded {
            let DecodedSource {
                entry,
                mut facts,
                subagent_meta,
                mut records,
                tool_uses,
                strings,
                rows: _,
                sidecar_failure: _,
                child_threads: _,
                project_cost: _,
            } = source;
            let remap = corpus.strings.absorb(strings);
            facts.remap(&remap);
            for record in &mut records {
                record.remap(&remap);
            }
            if let (Some(id), false) = (&facts.source_id, records.is_empty()) {
                let chunk = corpus.chunks.len();
                corpus.chunks.push(RecordChunk { source: id.clone(), records });
                for (tool_use, record) in tool_uses {
                    if spawning_tool_uses.contains(&tool_use) {
                        // Each record that reports a spawning tool use, charged where it is
                        // pushed: the tool use's entry and list base once, then its slot.
                        let reported = corpus.tool_records.get(&tool_use).map_or(0, Vec::len);
                        let mut charge = 3 * count(size_of::<(usize, usize)>());
                        if reported == 0 {
                            charge +=
                                model::hash_entry(
                                    count(size_of::<(Digest, Vec<(usize, usize)>)>()),
                                ) + model::grown_vec_base(count(size_of::<(usize, usize)>()));
                        }
                        admission.try_charge(Component::Sources, charge)?;
                        corpus.tool_records.entry(tool_use).or_default().push((chunk, record));
                    }
                }
            }
            corpus.subagent_meta.extend(
                subagent_meta.map(|meta| SubagentMeta { child: remap.thread(meta.child), ..meta }),
            );
            manifest.entries.push(entry);
            corpus.facts.push(facts);
        }
        Ok((corpus, manifest))
    }

    fn records(&self) -> impl Iterator<Item = (&AnalyticalId, &ParsedRecord)> {
        self.chunks
            .iter()
            .flat_map(|chunk| chunk.records.iter().map(move |record| (&chunk.source, record)))
    }
}

impl DeepSize for Strings {
    fn heap(&self) -> u64 {
        let Self { symbols, strings } = self;
        let texts = strings
            .iter()
            .fold(0, |total: u64, text| total.saturating_add(model::arc(count(text.len()))));
        // The frozen table's map is empty, so its entries are charged by their count.
        model::sized_vec(count(strings.capacity()), count(size_of::<Arc<str>>()))
            .saturating_add(texts)
            .saturating_add(model::hash_table(
                count(symbols.len()),
                count(size_of::<(Arc<str>, Sym)>()),
            ))
    }
}

impl DeepSize for AdvisorUsage {
    fn heap(&self) -> u64 {
        let Self { model, input: _, cache_read: _, cache_write: _, output: _, reasoning: _ } = self;
        model.heap()
    }
}

impl DeepSize for RecordExtras {
    fn heap(&self) -> u64 {
        let Self { advisors, quota, limit_text } = self;
        let quota = quota.as_ref().map_or(0, |QuotaLimits { limit_name, native }| {
            limit_name.heap().saturating_add(native.heap())
        });
        advisors.heap().saturating_add(quota).saturating_add(limit_text.heap())
    }
}

impl DeepSize for SourceFacts {
    fn heap(&self) -> u64 {
        let Self {
            thread: _,
            source_id: _,
            evidence: _,
            version,
            project: _,
            cwd: _,
            last_main_evidence: _,
            active_inline: _,
            inline_threads,
            single_file_subagent: _,
        } = self;
        let runs = model::sized_vec(
            count(inline_threads.capacity()),
            count(size_of::<(NativeThread, EvidenceRef, Option<EvidenceRef>)>()),
        );
        version.heap().saturating_add(runs)
    }
}

/// The modeled heap of building the transcripts' observations (scalable-ingestion plan,
/// "Phases and Checkpoints"), from exact counts once every worker has joined: the
/// construction estimate of the model ([`model::construction_estimate`]) over the decoded
/// records, the request records among them, their limit rows and the payloads the
/// transcripts own (string tables, tool uses, facts, extras and sidecars); plus, held once,
/// the rows decoding charged for each transcript ([`DecodedSource::rows`]), each advisor
/// record's per-model usage list, the merge's vectors and the largest transcript's
/// remapping, the bases of what construction builds ([`charges::CONSTRUCTION_BASES`]), one
/// observation's key derivation, and the manifest entries.
fn construction_estimate(decoded: &[DecodedSource]) -> u64 {
    let mut counts = model::ConstructionCounts::default();
    let sources = count(decoded.len());
    let mut held = model::sized_vec(sources, count(size_of::<DecodedSource>()))
        + model::sized_vec(sources, count(size_of::<RecordChunk>()))
        + model::sized_vec(sources, count(size_of::<SourceFacts>()))
        + model::sized_vec(sources, model::sizes::MANIFEST_ENTRY)
        + charges::CONSTRUCTION_BASES
        + model::KEY_DERIVATION;
    let max_project_cost = decoded.iter().map(|source| source.project_cost).max().unwrap_or(0);
    let mut largest_remap = 0;
    for source in decoded {
        let inherited_project_extra = source
            .child_threads
            .saturating_mul(max_project_cost.saturating_sub(source.project_cost));
        held += source.rows + source.entry.heap() + 2 * inherited_project_extra;
        largest_remap = largest_remap.max(model::sized_vec(count(source.strings.strings.len()), 4));
        counts.decoded_records += count(source.records.len());
        let mut payload = source.strings.heap()
            + source.tool_uses.heap()
            + source.facts.heap()
            + source.subagent_meta.as_ref().map_or(0, |meta| meta.agent_type.heap());
        for record in &source.records {
            counts.request_records += u64::from(record.request_record);
            let Some(extras) = &record.extras else { continue };
            payload += model::allocation(count(size_of::<RecordExtras>())) + extras.heap();
            counts.limit_rows +=
                u64::from(extras.quota.is_some()) + u64::from(extras.limit_text.is_some());
            if !extras.advisors.is_empty() {
                held += model::allocation(count(size_of::<Vec<ModelUsage>>()))
                    + model::grown_vec(
                        count(extras.advisors.len() + 1),
                        count(size_of::<ModelUsage>()),
                    );
            }
        }
        counts.decoded_payload += payload;
    }
    model::construction_estimate(Agent::Claude, &counts).total() + held + largest_remap
}

/// Which thread first recorded each message and uuid, by digest.
struct Owners {
    messages: HashMap<Digest, NativeThread>,
    uuids: HashMap<Digest, NativeThread>,
}

impl Owners {
    /// Owners come only from records that can be originals, in an order that does not
    /// depend on file names: a resumed session's replay never claims the original's IDs.
    fn new(corpus: &Corpus) -> Self {
        let mut candidates: Vec<(&AnalyticalId, &ParsedRecord)> =
            corpus.records().filter(|(_, row)| row.is_original_eligible()).collect();
        candidates.sort_by(compare_owner_precedence);
        let mut owners = Self { messages: HashMap::new(), uuids: HashMap::new() };
        for (_, row) in candidates {
            if let Some(message) = &row.message {
                owners.messages.entry(message.digest).or_insert(row.thread);
            }
            if let Some(uuid) = row.uuid {
                owners.uuids.entry(uuid).or_insert(row.thread);
            }
        }
        owners
    }
}

/// The order in which eligible records claim message and uuid ownership: main-session
/// records before subagent records, then the earliest timestamp, then evidence position.
fn compare_owner_precedence(
    (left_source, left): &(&AnalyticalId, &ParsedRecord),
    (right_source, right): &(&AnalyticalId, &ParsedRecord),
) -> Ordering {
    left.thread
        .is_child()
        .cmp(&right.thread.is_child())
        .then_with(|| left.timestamp.is_none().cmp(&right.timestamp.is_none()))
        .then_with(|| {
            left.timestamp.map(RecordTime::get).cmp(&right.timestamp.map(RecordTime::get))
        })
        .then_with(|| left_source.cmp(right_source))
        .then_with(|| left.offset.cmp(&right.offset))
        .then_with(|| left.length.cmp(&right.length))
}

/// Digests of the message IDs that non-replayed request records report with more than one
/// model.
fn ambiguous_messages(corpus: &Corpus, owners: &Owners) -> HashSet<Digest> {
    // The first model seen for each message, or `None` once a second one appears.
    let mut models: HashMap<Digest, Option<Sym>> = HashMap::new();
    for (_, row) in corpus.records() {
        if !row.request_record || row.is_replayed(owners) {
            continue;
        }
        if let (Some(message), Some(model)) = (&row.message, row.model) {
            models
                .entry(message.digest)
                .and_modify(|first| {
                    if *first != Some(model) {
                        *first = None;
                    }
                })
                .or_insert(Some(model));
        }
    }
    models.into_iter().filter_map(|(message, first)| first.is_none().then_some(message)).collect()
}

/// Builds the transcripts' observations and threads, reconciles them and commits the
/// ledger, each phase under its admission checkpoint.
/// Newest tested Claude Code version for format-drift warnings (`uro-4z5o`, `uro-83sv`).
const NEWEST_TESTED_CLAUDE_VERSION: (u64, u64, u64) = (2, 1, 335);
const NEWEST_TESTED_CLAUDE_LABEL: &str = "2.1.335";

fn normalize(
    corpus: Corpus,
    mut manifest: SnapshotManifest,
    decoding: &Decoding<'_>,
    unreadable_diag: Option<Diagnostic>,
    unreadable_gaps: Vec<CoverageGap>,
    sidecar_failures: &[PathBuf],
) -> Result<Ingested, AdapterError> {
    let mut source_versions: BTreeMap<AnalyticalId, String> = BTreeMap::new();
    for facts in &corpus.facts {
        if let (Some(id), Some(version)) = (&facts.source_id, &facts.version) {
            source_versions.entry(id.clone()).or_insert_with(|| version.clone());
        }
    }
    // Building the input consumes the corpus and drops every map it needed, so only the
    // input is alive while reconciliation reaches its peak.
    let mut input = reconcile_input(corpus, decoding.admission)?;
    let charge_diag = |diag: &Diagnostic| -> Result<(), AdapterError> {
        decoding.admission.try_charge(Component::Payloads, model::diagnostic_of(diag))?;
        Ok(())
    };
    let charge_gap = |gap: &CoverageGap| -> Result<(), AdapterError> {
        let bytes = 3 * count(size_of::<CoverageGap>()) + gap.heap();
        decoding.admission.try_charge(Component::Payloads, bytes)?;
        Ok(())
    };
    let mut newer_versions: u64 = 0;
    let mut highest_version: Option<((u64, u64, u64), String)> = None;
    for version in source_versions.values() {
        if let Some(parsed) = super::parse_semver_prefix(version)
            && parsed > NEWEST_TESTED_CLAUDE_VERSION
        {
            newer_versions = newer_versions.saturating_add(1);
            if highest_version.as_ref().is_none_or(|(prev, _)| parsed > *prev) {
                highest_version = Some((parsed, version.clone()));
            }
        }
    }
    if let Some((_, highest)) = highest_version.as_ref()
        && let Some(diag) = super::format_drift_diagnostic(
            "Claude Code",
            NEWEST_TESTED_CLAUDE_LABEL,
            newer_versions,
            highest,
        )
    {
        charge_diag(&diag)?;
        input.diagnostics.push(diag);
    }
    if !sidecar_failures.is_empty() {
        let count = u64::try_from(sidecar_failures.len()).unwrap_or(u64::MAX);
        let paths = super::format_offending_paths(sidecar_failures.iter().map(PathBuf::as_path));
        let diag = Diagnostic::new(
            DiagnosticCode::SourceIncomplete,
            None,
            Vec::new(),
            format!(
                "{count} Claude subagent metadata sidecar(s) could not be read; subagent linkage was omitted while transcripts were still counted: {paths}"
            ),
        )
        .with_occurrences(count);
        charge_diag(&diag)?;
        input.diagnostics.push(diag);
    }
    for entry in &mut manifest.entries {
        if let (Some(source), Some(evidence)) = (&entry.source, &mut entry.first_malformed) {
            *evidence = stamp_ref(&input.source_table, &source.id, *evidence);
        }
        if entry.counters.malformed > 0 {
            let evidence: Vec<EvidenceRef> = entry.first_malformed.into_iter().collect();
            let diag = Diagnostic::new(
                DiagnosticCode::MalformedLine,
                None,
                evidence.iter().copied(),
                "malformed Claude Code transcript line was skipped",
            )
            .with_occurrences(entry.counters.malformed);
            charge_diag(&diag)?;
            input.diagnostics.push(diag);
            let gap = CoverageGap::new(UnobservedReason::MalformedLine, None, evidence)
                .with_excluded(entry.counters.malformed, TokenMeasures::default());
            charge_gap(&gap)?;
            input.gaps.push(gap);
        }
        if let (Some(source), Some(tail)) = (&entry.source, entry.cutoff.pending_tail) {
            let diag = Diagnostic::new(
                DiagnosticCode::PendingTail,
                None,
                [EvidenceRef::new(
                    source_index(&input.source_table, &source.id),
                    tail.offset,
                    tail.length,
                )],
                "unterminated trailing record in Claude Code transcript was deferred",
            );
            charge_diag(&diag)?;
            input.diagnostics.push(diag);
        }
    }
    let (losses, gaps) = super::snapshot_losses(&manifest, "Claude Code transcript", |entry| {
        let id = &entry.source.as_ref()?.id;
        Some(stamp_ref(&input.source_table, id, EvidenceRef::new(0, 0, 0)))
    });
    input.diagnostics.extend(losses);
    input.gaps.extend(gaps);
    if let Some(diag) = unreadable_diag {
        charge_diag(&diag)?;
        input.diagnostics.push(diag);
    }
    super::merge_source_incomplete(&mut input.diagnostics);
    for gap in unreadable_gaps {
        charge_gap(&gap)?;
        input.gaps.push(gap);
    }
    let (link_diag, link_gaps) = super::skipped_link_losses(&manifest.skipped_links, "Claude Code");
    if let Some(diag) = link_diag {
        charge_diag(&diag)?;
        input.diagnostics.push(diag);
    }
    for gap in link_gaps {
        charge_gap(&gap)?;
        input.gaps.push(gap);
    }
    // Reconciliation's checkpoints hold the manifest and the versions beside the input,
    // and the finalize checkpoint also the source rows built from them before the commit.
    let held = manifest.entries.heap() + source_versions.heap();
    let after = super::source_rows_after(&manifest.entries, &source_versions);
    let mut ledger = decoding.reconcile(Agent::Claude, input, &ClaudeBlockSelector, held, after)?;
    for diagnostic in &mut ledger.diagnostics {
        diagnostic.code = match diagnostic.code {
            DiagnosticCode::RevisionDisagreement => DiagnosticCode::ClaudeBlockUsageConflict,
            DiagnosticCode::CopyWithoutOriginal => DiagnosticCode::ClaudeNestedCopyWithoutOriginal,
            DiagnosticCode::ConflictingSharedKey => DiagnosticCode::IdentityKeyConflict,
            code @ (DiagnosticCode::ConflictingReread
            | DiagnosticCode::ConflictingOwners
            | DiagnosticCode::ConflictingAccounts
            | DiagnosticCode::ConflictingModels
            | DiagnosticCode::ConflictingPricingContext
            | DiagnosticCode::UnresolvedCandidate
            | DiagnosticCode::UsageInconsistency
            | DiagnosticCode::CounterReset
            | DiagnosticCode::CounterGap
            | DiagnosticCode::ClaudeBlockUsageConflict
            | DiagnosticCode::ClaudeCacheCreationBreakdownMismatch
            | DiagnosticCode::ClaudeNestedCopyWithoutOriginal
            | DiagnosticCode::IdentityKeyConflict
            | DiagnosticCode::CodexCopiedHistoryInferred
            | DiagnosticCode::CodexCounterEpochReset
            | DiagnosticCode::CodexEstimateCompaction
            | DiagnosticCode::CodexEstimateContextWindowFill
            | DiagnosticCode::CodexHistoryBoundaryUnverified
            | DiagnosticCode::CodexInclusiveInputUnderflow
            | DiagnosticCode::CodexRolloutDuplicateLocation
            | DiagnosticCode::MalformedLine
            | DiagnosticCode::PendingTail
            | DiagnosticCode::SourceIncomplete
            | DiagnosticCode::SkippedLink
            | DiagnosticCode::FormatDrift
            | DiagnosticCode::ThreadOrphan) => code,
        };
    }
    // The sort's scratch, charged before it is allocated.
    let scratch = model::sort_scratch(
        count(ledger.diagnostics.len()),
        count(size_of::<crate::ledger::diagnostics::Diagnostic>()),
    );
    decoding.admission.try_charge(Component::Payloads, scratch)?;
    ledger.diagnostics.sort();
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
    decoding.commit(Agent::Claude, &ingested)?;
    Ok(ingested)
}

fn source_index(table: &SourceTable, source: &AnalyticalId) -> u32 {
    table.index_of(source).expect("every cited source was interned")
}

fn stamp_ref(table: &SourceTable, id: &AnalyticalId, evidence: EvidenceRef) -> EvidenceRef {
    evidence.with_source(source_index(table, id))
}

/// Builds the reconciliation input, consuming the corpus chunk by chunk.
///
/// What construction pushes that its counts cannot predict is charged to `admission` where
/// it is pushed: each diagnostic, and the evidence the ambiguity diagnostics collect. The
/// observation vector is shrunk before grouping, as the model's grouping share assumes.
fn reconcile_input(
    mut corpus: Corpus,
    admission: &MemoryAdmission,
) -> Result<ReconcileInput, AdapterError> {
    let source_table = SourceTable::from_ids(
        corpus
            .chunks
            .iter()
            .map(|chunk| chunk.source.clone())
            .chain(corpus.facts.iter().filter_map(|facts| facts.source_id.clone()))
            .chain(corpus.subagent_meta.iter().map(|meta| meta.source_id.clone())),
    );
    for facts in &mut corpus.facts {
        let Some(id) = facts.source_id.as_ref() else { continue };
        if let Some(evidence) = facts.evidence {
            facts.evidence = Some(stamp_ref(&source_table, id, evidence));
        }
        if let Some(evidence) = facts.last_main_evidence {
            facts.last_main_evidence = Some(stamp_ref(&source_table, id, evidence));
        }
        for (_, evidence, parent) in &mut facts.inline_threads {
            *evidence = stamp_ref(&source_table, id, *evidence);
            if let Some(parent) = parent {
                *parent = stamp_ref(&source_table, id, *parent);
            }
        }
    }
    for meta in &mut corpus.subagent_meta {
        meta.evidence = stamp_ref(&source_table, &meta.source_id, meta.evidence);
    }
    let owners = Owners::new(&corpus);
    let ambiguous = ambiguous_messages(&corpus, &owners);
    let mut diagnostics =
        ambiguity_diagnostics(&corpus, &ambiguous, &owners, &source_table, admission)?;
    let (threads, relationships, ids) = thread_graph(&corpus, &source_table)?;
    let Corpus { strings, chunks, facts, subagent_meta, tool_records } = corpus;
    drop((facts, subagent_meta, tool_records));

    // Reserve per chunk after earlier record vectors have dropped. A single reserve for
    // every record would allocate the observation table (~232 B each) while the corpus
    // is still fully resident beside the Codex ledger.
    // Detect `requestId` values shared across distinct `message.id` values (`uro-pw9i`) so
    // distinct Claude responses (e.g., `/btw` or gateway replays) never merge through a
    // shared `requestId`. Built in one map matching `ambiguous_messages`; the temporary map
    // drops before observations grow, and `shared_request_ids` stays empty when none match.
    let shared_request_ids = shared_request_ids(&chunks);
    let mut observations = Vec::new();
    let mut limit_observations = Vec::new();
    let mut gaps = Vec::new();
    for RecordChunk { source, records } in chunks {
        observations.reserve(records.iter().filter(|record| record.request_record).count());
        for record in records {
            let evidence = record.evidence(source_index(&source_table, &source));
            append_limits(&record, &evidence, &strings, &ids, &ambiguous, &mut limit_observations)?;
            if !record.request_record {
                continue;
            }
            if let Some((flat, breakdown)) = cache_breakdown_mismatch(&record) {
                let diagnostic = Diagnostic::new(
                    DiagnosticCode::ClaudeCacheCreationBreakdownMismatch,
                    None,
                    [evidence],
                    format!(
                        "Claude cache creation total {flat} differs from its lifetime breakdown {breakdown}"
                    ),
                );
                admission.try_charge(Component::Payloads, model::diagnostic_of(&diagnostic))?;
                diagnostics.push(diagnostic);
            }
            // Check raw record and advisor token counts (including cumulative sums across
            // advisor iterations) against MAX_PLAUSIBLE_TOKENS before `observe` calls
            // `claude_usage` (`checked_add`), so implausible original counts degrade cleanly
            // to a coverage gap instead of aborting (`uro-3vde`). Copies never invoke
            // `claude_usage` and must not emit spurious coverage gaps.
            let is_copy =
                record.forced_copy || record.is_replayed(&owners) || record.is_foreign_session();
            if !is_copy && !record_counts_plausible(&record) {
                let thread = ids.get(&record.native_owner()).cloned();
                let diagnostic = Diagnostic::new(
                    DiagnosticCode::UsageInconsistency,
                    thread.clone(),
                    [evidence],
                    "Claude token count exceeds plausibility bound and was excluded as a coverage gap",
                );
                admission.try_charge(Component::Payloads, model::diagnostic_of(&diagnostic))?;
                diagnostics.push(diagnostic);
                let gap =
                    CoverageGap::new(UnobservedReason::InconsistentUsage, thread, vec![evidence])
                        .with_excluded(1, TokenMeasures::default());
                admission.try_charge(
                    Component::Payloads,
                    3 * count(size_of::<CoverageGap>()) + gap.heap(),
                )?;
                gaps.push(gap);
                continue;
            }
            let observation = observe(
                &record,
                evidence,
                &strings,
                &owners,
                &ambiguous,
                &shared_request_ids,
                &ids,
            )?;
            if observation.usage.is_some_and(|usage| !TokenMeasures::from(usage).is_plausible()) {
                let thread = match &observation.owner {
                    OwnerEvidence::Proven(thread) => Some(thread.clone()),
                    OwnerEvidence::None => None,
                };
                let diagnostic = Diagnostic::new(
                    DiagnosticCode::UsageInconsistency,
                    thread.clone(),
                    [evidence],
                    "Claude token count exceeds plausibility bound and was excluded as a coverage gap",
                );
                admission.try_charge(Component::Payloads, model::diagnostic_of(&diagnostic))?;
                diagnostics.push(diagnostic);
                let gap =
                    CoverageGap::new(UnobservedReason::InconsistentUsage, thread, vec![evidence])
                        .with_excluded(1, TokenMeasures::default());
                admission.try_charge(
                    Component::Payloads,
                    3 * count(size_of::<CoverageGap>()) + gap.heap(),
                )?;
                gaps.push(gap);
                continue;
            }
            observations.push(observation);
        }
    }
    observations.shrink_to_fit();

    Ok(ReconcileInput {
        threads,
        relationships,
        requests: observations,
        limit_observations,
        diagnostics,
        gaps,
        source_table,
        ..ReconcileInput::default()
    })
}

/// Request IDs that appear with at least two distinct `message.id` digests (`uro-pw9i`).
fn shared_request_ids(chunks: &[RecordChunk]) -> HashSet<Sym> {
    let mut seen: HashMap<Sym, Option<Digest>> = HashMap::new();
    for chunk in chunks {
        for record in &chunk.records {
            if !record.request_record {
                continue;
            }
            if let (Some(req), Some(msg)) = (record.request_id, &record.message) {
                match seen.entry(req) {
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(Some(msg.digest));
                    }
                    std::collections::hash_map::Entry::Occupied(mut entry) => {
                        if *entry.get() != Some(msg.digest) {
                            entry.insert(None);
                        }
                    }
                }
            }
        }
    }
    seen.into_iter().filter_map(|(req, digest)| digest.is_none().then_some(req)).collect()
}

/// One conflicting-key diagnostic per ambiguous message, in message ID order, citing its
/// non-replayed records; each evidence reference and diagnostic is charged to `admission`
/// where it is pushed.
fn ambiguity_diagnostics(
    corpus: &Corpus,
    ambiguous: &HashSet<Digest>,
    owners: &Owners,
    sources: &SourceTable,
    admission: &MemoryAdmission,
) -> Result<Vec<Diagnostic>, AdapterError> {
    if ambiguous.is_empty() {
        return Ok(Vec::new());
    }
    let evidence = count(size_of::<EvidenceRef>());
    let list = count(size_of::<Vec<EvidenceRef>>());
    let mut evidence_by_message: BTreeMap<&str, Vec<EvidenceRef>> = BTreeMap::new();
    for (source, record) in corpus.records() {
        let Some(message) = &record.message else { continue };
        if ambiguous.contains(&message.digest) && !record.is_replayed(owners) {
            let text = corpus.strings.resolve(message.text);
            let mut charge = 3 * evidence;
            if !evidence_by_message.contains_key(text) {
                charge += model::btree_entry(model::sizes::STR, list)
                    + model::grown_vec_base(evidence)
                    + if evidence_by_message.is_empty() {
                        model::btree_node(model::sizes::STR, list)
                    } else {
                        0
                    };
            }
            admission.try_charge(Component::Payloads, charge)?;
            evidence_by_message
                .entry(text)
                .or_default()
                .push(record.evidence(source_index(sources, source)));
        }
    }
    let mut diagnostics = Vec::with_capacity(evidence_by_message.len());
    for (message_id, evidence) in evidence_by_message {
        let diagnostic = Diagnostic::new(
            DiagnosticCode::ConflictingSharedKey,
            None,
            evidence,
            format!("Claude message ID {message_id} is reused by conflicting responses"),
        );
        // Its evidence was charged as it was collected.
        let detail = model::diagnostic_detail(count(diagnostic.detail.capacity()));
        admission.try_charge(Component::Payloads, model::DIAGNOSTIC_ROW + detail)?;
        diagnostics.push(diagnostic);
    }
    Ok(diagnostics)
}

type ThreadGraph = (Vec<Thread>, Vec<Relationship>, HashMap<NativeThread, AnalyticalId>);

/// Threads, their relationships, and the analytical ID of every native thread.
fn thread_graph(corpus: &Corpus, sources: &SourceTable) -> Result<ThreadGraph, AdapterError> {
    let strings = &corpus.strings;
    let single_file_subagent_sources: HashSet<&AnalyticalId> = corpus
        .facts
        .iter()
        .filter(|facts| facts.single_file_subagent)
        .filter_map(|facts| facts.source_id.as_ref())
        .collect();
    let mut native_threads: HashSet<NativeThread> =
        corpus.facts.iter().map(|facts| facts.thread).collect();
    let mut relationships = Vec::new();
    for (source, record) in corpus.records() {
        native_threads.insert(record.thread);
        if !single_file_subagent_sources.contains(source) {
            let recorded_session = NativeThread::main(record.recorded_session());
            native_threads.insert(recorded_session);
            if record.is_foreign_session() {
                relationships.push((
                    RelationshipKind::Fork,
                    recorded_session,
                    record.thread,
                    record.evidence(source_index(sources, source)),
                ));
            }
        }
    }
    for facts in &corpus.facts {
        for (child, evidence, parent_evidence) in &facts.inline_threads {
            native_threads.insert(*child);
            if let Some(parent_evidence) = parent_evidence {
                relationships.push((
                    RelationshipKind::InlineSidechain,
                    facts.thread,
                    *child,
                    *parent_evidence,
                ));
            }
            relationships.push((
                RelationshipKind::InlineSidechain,
                facts.thread,
                *child,
                *evidence,
            ));
        }
    }
    let mut native_threads: Vec<NativeThread> = native_threads.into_iter().collect();
    native_threads.sort_by(|left, right| left.text_order(*right, strings));

    // Several files can describe one thread, as a copied subagent transcript and its
    // original do: the file with the lowest `src-` ID gives its purpose and project, so
    // discovery order never decides them.
    let mut metas: Vec<&SubagentMeta> = corpus.subagent_meta.iter().collect();
    metas.sort_by(|left, right| left.source_id.cmp(&right.source_id));
    let mut purpose_by_thread: HashMap<NativeThread, &str> = HashMap::new();
    for meta in &metas {
        if let Some(purpose) = meta.agent_type.as_deref() {
            purpose_by_thread.entry(meta.child).or_insert(purpose);
        }
    }
    // A spawning tool use is issued by the native owner of the first record that reports
    // it in owner precedence, so a main-session record of it comes before a fork's replay
    // of that record, whichever file discovery reads first. A thread never spawns itself.
    let issuer = |meta: &SubagentMeta| {
        corpus
            .tool_records
            .get(&meta.tool_use?)?
            .iter()
            .map(|&(chunk, record)| {
                let chunk = &corpus.chunks[chunk];
                (&chunk.source, &chunk.records[record])
            })
            .filter(|(_, record)| record.native_owner() != meta.child)
            .min_by(compare_owner_precedence)
            .map(|(_, record)| record.native_owner())
    };
    // One spawn edge per child, by the same rule: the lowest-`src-` sidecar whose tool use
    // has an issuer names the parent, else the child's session does. It cites every sidecar
    // that names the same parent, so a copied sidecar never gives a child a second parent.
    let mut sidecars: HashMap<NativeThread, Vec<&SubagentMeta>> = HashMap::new();
    for meta in &metas {
        sidecars.entry(meta.child).or_default().push(meta);
    }
    let resolved_parent: HashMap<NativeThread, NativeThread> = sidecars
        .iter()
        .map(|(&child, list)| {
            let session = NativeThread::main(child.session);
            let parent = list.iter().find_map(|meta| issuer(meta)).unwrap_or(session);
            (child, parent)
        })
        .collect();
    // Break any cycle in sidecar spawn edges by re-parenting cycle members to their
    // session's main thread (`uro-x146`).
    let mut in_cycle: HashSet<NativeThread> = HashSet::new();
    if resolved_parent.len() >= 2 {
        let mut state: HashMap<NativeThread, u8> = HashMap::with_capacity(resolved_parent.len());
        let mut path = Vec::new();
        for &start in resolved_parent.keys() {
            if state.contains_key(&start) {
                continue;
            }
            path.clear();
            let mut current = start;
            loop {
                match state.get(&current).copied() {
                    Some(2) => break,
                    Some(1) => {
                        if let Some(pos) = path.iter().position(|&node| node == current) {
                            in_cycle.extend(&path[pos..]);
                        }
                        break;
                    }
                    _ => {
                        state.insert(current, 1);
                        path.push(current);
                        match resolved_parent.get(&current).copied() {
                            Some(next) => current = next,
                            None => break,
                        }
                    }
                }
            }
            for &node in &path {
                state.insert(node, 2);
            }
        }
    }
    let mut spawned = HashSet::new();
    for (child, sidecars) in sidecars {
        let session = NativeThread::main(child.session);
        let cyclic = in_cycle.contains(&child);
        let parent = if cyclic { session } else { resolved_parent[&child] };
        spawned.insert(child);
        for meta in sidecars {
            if cyclic || issuer(meta).unwrap_or(session) == parent {
                relationships.push((RelationshipKind::Spawn, parent, child, meta.evidence));
            }
        }
    }
    // A subagent without a sidecar is spawned by its session, cited by its first record.
    let unspawned: Vec<NativeThread> = native_threads
        .iter()
        .copied()
        .filter(|thread| thread.agent.is_some() && !spawned.contains(thread))
        .collect();
    if !unspawned.is_empty() {
        let wanted: HashSet<NativeThread> = unspawned.iter().copied().collect();
        let mut first_evidence: HashMap<NativeThread, EvidenceRef> = HashMap::new();
        for (source, record) in corpus.records() {
            if wanted.contains(&record.thread) {
                first_evidence
                    .entry(record.thread)
                    .or_insert_with(|| record.evidence(source_index(sources, source)));
            }
        }
        for child in unspawned {
            if let Some(evidence) = first_evidence.remove(&child) {
                relationships.push((
                    RelationshipKind::Spawn,
                    NativeThread::main(child.session),
                    child,
                    evidence,
                ));
            }
        }
    }

    let mut thread_evidence: HashMap<NativeThread, Vec<EvidenceRef>> = HashMap::new();
    let mut project_by_thread: HashMap<NativeThread, Sym> = HashMap::new();
    let mut cwd_by_thread: HashMap<NativeThread, Sym> = HashMap::new();
    let mut facts_by_source: Vec<&SourceFacts> = corpus.facts.iter().collect();
    facts_by_source.sort_by(|left, right| left.source_id.cmp(&right.source_id));
    for facts in facts_by_source {
        if let Some(evidence) = &facts.evidence {
            thread_evidence.entry(facts.thread).or_default().push(*evidence);
        }
        if let Some(cwd) = facts.cwd {
            cwd_by_thread.entry(facts.thread).or_insert(cwd);
            for (inline, _, _) in &facts.inline_threads {
                cwd_by_thread.entry(*inline).or_insert(cwd);
            }
        }
        if let Some(project) = facts.project {
            project_by_thread.entry(facts.thread).or_insert(project);
            for (inline, _, _) in &facts.inline_threads {
                project_by_thread.entry(*inline).or_insert(project);
            }
        }
        for (inline, evidence, _) in &facts.inline_threads {
            thread_evidence.entry(*inline).or_default().push(*evidence);
        }
    }
    for (source, record) in corpus.records() {
        thread_evidence
            .entry(record.thread)
            .or_default()
            .push(record.evidence(source_index(sources, source)));
        if let Some(project) = record.project {
            project_by_thread.entry(record.thread).or_insert(project);
        }
    }
    // A spawned Claude subagent running inside a subdirectory of its parent's working
    // directory (or without a cwd/project of its own) inherits its ancestor's project.
    let mut parent_by_child: HashMap<NativeThread, NativeThread> = HashMap::new();
    for &(ref kind, from, to, _) in &relationships {
        if matches!(kind, RelationshipKind::Spawn | RelationshipKind::InlineSidechain) && from != to
        {
            parent_by_child.entry(to).or_insert(from);
        }
    }
    let inherited_projects: Vec<(NativeThread, Sym)> = native_threads
        .iter()
        .copied()
        .filter(|native| native.is_child())
        .filter_map(|child| {
            let mut effective_project = project_by_thread.get(&child).copied();
            let mut effective_cwd = cwd_by_thread.get(&child).map(|sym| strings.resolve(*sym));
            let mut visited = [child; super::MAX_PROJECT_INHERITANCE_DEPTH + 1];
            let mut visited_len = 1;
            let mut current = child;
            let mut inherited = None;
            for _ in 0..super::MAX_PROJECT_INHERITANCE_DEPTH {
                let parent = parent_by_child.get(&current).copied().or_else(|| {
                    let main = NativeThread::main(current.session);
                    (main != current).then_some(main)
                });
                let Some(parent) = parent else { break };
                if visited.get(..visited_len).is_none_or(|seen| seen.contains(&parent)) {
                    break;
                }
                if let Some(slot) = visited.get_mut(visited_len) {
                    *slot = parent;
                    visited_len += 1;
                } else {
                    break;
                }
                if let Some(&ancestor_project) = project_by_thread.get(&parent) {
                    if effective_project.is_none() {
                        effective_project = Some(ancestor_project);
                        effective_cwd = cwd_by_thread.get(&parent).map(|sym| strings.resolve(*sym));
                        inherited = Some(ancestor_project);
                    } else if let (Some(child_cwd), Some(&ancestor_cwd)) =
                        (effective_cwd, cwd_by_thread.get(&parent))
                        && super::path_is_descendant(child_cwd, strings.resolve(ancestor_cwd))
                    {
                        effective_project = Some(ancestor_project);
                        effective_cwd = Some(strings.resolve(ancestor_cwd));
                        inherited = Some(ancestor_project);
                    }
                }
                current = parent;
            }
            inherited.map(|project| (child, project))
        })
        .collect();
    for (child, project) in inherited_projects {
        project_by_thread.insert(child, project);
    }
    drop(cwd_by_thread);
    drop(parent_by_child);
    for evidence in thread_evidence.values_mut() {
        evidence.sort();
        evidence.dedup();
        evidence.shrink_to_fit();
    }

    let mut ids = HashMap::with_capacity(native_threads.len());
    let mut threads = BTreeMap::new();
    for native in native_threads {
        let identity = native.identity(strings)?;
        ids.insert(native, identity.id.clone());
        let thread = native_thread_row(
            native,
            identity,
            strings,
            purpose_by_thread.get(&native).copied(),
            project_by_thread.get(&native).copied(),
            thread_evidence.remove(&native).unwrap_or_default(),
        );
        threads.insert(thread.identity.id.clone(), thread);
    }

    let relationships = relationships
        .into_iter()
        .filter_map(|(kind, from, to, evidence)| {
            Some(Relationship {
                confidence: if kind == RelationshipKind::InlineSidechain {
                    Confidence::Inferred
                } else {
                    Confidence::Proven
                },
                kind,
                from: ids.get(&from)?.clone(),
                to: ids.get(&to)?.clone(),
                evidence: vec![evidence],
            })
        })
        .collect();
    Ok((threads.into_values().collect(), relationships, ids))
}

/// The thread row `thread_graph` builds for `native`, with the purpose its sidecar
/// records, the project its files or records name, and the evidence that cites it.
fn native_thread_row(
    native: NativeThread,
    identity: StoredIdentity,
    strings: &Strings,
    purpose: Option<&str>,
    project: Option<Sym>,
    evidence: Vec<EvidenceRef>,
) -> Thread {
    let mut native_key = BTreeMap::new();
    if native.inline_digest.is_none() {
        native_key.insert("session_id".to_owned(), strings.resolve(native.session).to_owned());
        if let Some(agent) = native.agent {
            native_key.insert("agent_id".to_owned(), strings.resolve(agent).to_owned());
        }
    }
    Thread {
        identity,
        basis: native.basis(),
        aliases: Vec::new(),
        native_key,
        source: Basis::Observed(
            if native.inline_digest.is_some() {
                "inline-sidechain"
            } else if native.agent.is_some() {
                "subagent"
            } else {
                "cli"
            }
            .to_owned(),
        ),
        initiator: Basis::Unknown,
        purpose: purpose.map_or(Basis::Unknown, |purpose| Basis::Observed(purpose.to_owned())),
        execution_environment: Basis::Observed("local".to_owned()),
        project: project
            .map_or(Basis::Unknown, |project| Basis::Observed(strings.resolve(project).to_owned())),
        account: Basis::Unknown,
        evidence,
    }
}

/// The request observation of one request record.
fn observe(
    record: &ParsedRecord,
    evidence: EvidenceRef,
    strings: &Strings,
    owners: &Owners,
    ambiguous: &HashSet<Digest>,
    shared_request_ids: &HashSet<Sym>,
    ids: &HashMap<NativeThread, AnalyticalId>,
) -> Result<RequestObservation, AdapterError> {
    let mut observation = RequestObservation::new(evidence);
    let recorded_session = record.recorded_session();
    let replay_owner = record
        .message
        .as_ref()
        .and_then(|message| owners.messages.get(&message.digest))
        .filter(|owner| {
            record.forced_copy || (record.thread.is_child() && **owner != record.thread)
        })
        .or_else(|| {
            record
                .uuid
                .and_then(|uuid| owners.uuids.get(&uuid))
                .filter(|owner| **owner != record.thread)
        })
        .or_else(|| {
            // A resumed replay whose session's own record is gone, as after Claude Code
            // deletes that session's transcript, takes the thread of that session that now
            // owns the message, such as a side question repeating it, so it never names a
            // second owner.
            record
                .message
                .as_ref()
                .and_then(|message| owners.messages.get(&message.digest))
                .filter(|owner| record.is_foreign_session() && owner.session == recorded_session)
        });
    let owner = replay_owner
        .and_then(|owner| ids.get(owner))
        .or_else(|| ids.get(&record.native_owner()))
        .or_else(|| ids.get(&NativeThread::main(recorded_session)));
    observation.owner = owner.cloned().map_or(OwnerEvidence::None, OwnerEvidence::Proven);
    observation.role =
        if record.forced_copy || replay_owner.is_some() || record.is_foreign_session() {
            ObservationRole::Copy
        } else {
            ObservationRole::Original
        };
    if let Some(message) = &record.message {
        observation
            .keys
            .push(response_key(message, recorded_session, strings, ambiguous)?.derive()?);
    }
    // Never let a copy's `requestId` join distinct originals, and never merge originals with
    // distinct `message.id` values that share one `requestId` (`uro-pw9i`).
    if let Some(request_id) = record.request_id
        && !shared_request_ids.contains(&request_id)
        && (observation.role == ObservationRole::Original || record.message.is_none())
    {
        observation.keys.push(
            REQUEST_KEY
                .key(vec![
                    KeyComponent::text(PROVIDER_NAMESPACE),
                    KeyComponent::text(strings.resolve(request_id)),
                ])?
                .derive()?,
        );
    }
    if observation.role == ObservationRole::Original {
        let (usage, model_usage) = claude_usage(record, strings)?;
        observation.usage = Some(usage.into());
        observation.model_usage = model_usage.into();
        observation.sequence = record.count(Count::BlockIndex).map(NativeSequence::new);
        observation.model = record.model.map(|model| ModelName {
            name: strings.resolve(model).into(),
            basis: ModelBasis::Served,
        });
        observation.effort = record.effort.map(|effort| strings.resolve(effort).into());
        observation.pricing = record.pricing;
        observation.timestamp = record.timestamp.map(|time| time.get().into());
        if let Some(model) = observation.model.as_ref() {
            observation.invariants.push((MODEL_INVARIANT, model.name));
        }
    }
    Ok(observation)
}

/// A message's response key: provider-scoped, or scoped to the recorded session when
/// conflicting responses share the message ID.
fn response_key(
    message: &MessageId,
    session: Sym,
    strings: &Strings,
    ambiguous: &HashSet<Digest>,
) -> Result<ScopedKey, AdapterError> {
    Ok(if ambiguous.contains(&message.digest) {
        AMBIGUOUS_RESPONSE_KEY.key(vec![
            KeyComponent::text(AGENT_NAMESPACE),
            KeyComponent::text(format!(
                "{}/{}",
                strings.resolve(session),
                strings.resolve(message.text)
            )),
        ])?
    } else {
        RESPONSE_KEY.key(vec![
            KeyComponent::text(PROVIDER_NAMESPACE),
            KeyComponent::text(strings.resolve(message.text)),
        ])?
    })
}

fn append_limits(
    record: &ParsedRecord,
    evidence: &EvidenceRef,
    strings: &Strings,
    known_threads: &HashMap<NativeThread, AnalyticalId>,
    ambiguous: &HashSet<Digest>,
    limits: &mut Vec<ProviderLimitObservation>,
) -> Result<(), AdapterError> {
    let Some(extras) = &record.extras else { return Ok(()) };
    if extras.quota.is_none() && extras.limit_text.is_none() {
        return Ok(());
    }
    let owner_thread = known_threads.get(&record.native_owner()).cloned();
    let observed_at = record.timestamp.map(RecordTime::get).map_or(Basis::Unknown, Basis::Observed);
    if let Some(quota) = &extras.quota {
        let owner_request = record
            .message
            .as_ref()
            .map(|message| response_key(message, record.recorded_session(), strings, ambiguous))
            .transpose()?
            .map(|key| key.key.derive_id())
            .transpose()?;
        limits.push(ProviderLimitObservation {
            limit_name: quota.limit_name.as_deref().map(Name::new),
            window: None,
            observed_at: observed_at.clone(),
            owner_thread: owner_thread.clone(),
            owner_request,
            native: Name::new(&quota.native),
            evidence: *evidence,
        });
    }
    if let Some(message) = &extras.limit_text {
        limits.push(ProviderLimitObservation {
            limit_name: None,
            window: None,
            observed_at,
            owner_thread,
            owner_request: None,
            native: Name::new(&serde_json::json!({ "text": &**message }).to_string()),
            evidence: *evidence,
        });
    }
    Ok(())
}

fn cache_breakdown_mismatch(record: &ParsedRecord) -> Option<(u64, u64)> {
    let flat = record.count(Count::CacheWrite)?;
    let five = record.count(Count::CacheWrite5m);
    let hour = record.count(Count::CacheWrite1h);
    if five.is_none() && hour.is_none() {
        return None;
    }
    let breakdown = five.unwrap_or(0).checked_add(hour.unwrap_or(0))?;
    (flat != breakdown).then_some((flat, breakdown))
}

/// A record's total usage and, when advisor iterations add other models, its per-model
/// components. A single-model record has no components: its usage belongs to its model.
fn claude_usage(
    record: &ParsedRecord,
    strings: &Strings,
) -> Result<(TokenMeasures, Vec<ModelUsage>), AdapterError> {
    let input = record.count(Count::Input);
    let cache_read = record.count(Count::CacheRead);
    let flat_write = record.count(Count::CacheWrite);
    let five_minute_write = record.count(Count::CacheWrite5m);
    let one_hour_write = record.count(Count::CacheWrite1h);
    let output = record.count(Count::Output);
    let reasoning = record.count(Count::Reasoning);
    let has_breakdown = five_minute_write.is_some() || one_hour_write.is_some();
    let breakdown_total = five_minute_write.unwrap_or(0).checked_add(one_hour_write.unwrap_or(0));
    let breakdown_matches = match (flat_write, breakdown_total) {
        (Some(flat), Some(breakdown)) => flat == breakdown,
        (None, Some(_)) => true,
        (Some(_) | None, None) => false,
    };
    let primary = TokenMeasures {
        uncached_input: input,
        cache_read,
        cache_write_5m: (has_breakdown && breakdown_matches).then_some(five_minute_write).flatten(),
        cache_write_1h: (has_breakdown && breakdown_matches).then_some(one_hour_write).flatten(),
        cache_write_unspecified: (!has_breakdown || !breakdown_matches)
            .then_some(flat_write)
            .flatten(),
        output,
        reasoning,
        provider_only: None,
    };
    let advisors = record.advisors();
    if advisors.is_empty() {
        return Ok((primary, Vec::new()));
    }
    let mut usage = primary;
    let mut model_usage = vec![ModelUsage {
        model: record.model.map(|model| ModelName {
            name: strings.resolve(model).into(),
            basis: ModelBasis::Served,
        }),
        usage: primary.into(),
        source: "message.usage",
    }];
    for iteration in advisors {
        let advisor = TokenMeasures {
            uncached_input: iteration.input,
            cache_read: iteration.cache_read,
            cache_write_unspecified: iteration.cache_write,
            output: iteration.output,
            reasoning: iteration.reasoning,
            ..TokenMeasures::default()
        };
        usage = usage.checked_add(&advisor)?;
        model_usage.push(ModelUsage {
            model: iteration
                .model
                .as_ref()
                .map(|name| ModelName { name: name.as_str().into(), basis: ModelBasis::Served }),
            usage: advisor.into(),
            source: "advisor_message",
        });
    }
    Ok((usage, model_usage))
}

fn record_counts_plausible(record: &ParsedRecord) -> bool {
    use crate::ledger::tokens::MAX_PLAUSIBLE_TOKENS;
    let raw_counts = [
        record.count(Count::Input),
        record.count(Count::CacheRead),
        record.count(Count::CacheWrite),
        record.count(Count::CacheWrite5m),
        record.count(Count::CacheWrite1h),
        record.count(Count::Output),
        record.count(Count::Reasoning),
    ];
    if raw_counts.into_iter().flatten().any(|v| v > MAX_PLAUSIBLE_TOKENS) {
        return false;
    }
    let mut sum_input = record.count(Count::Input).unwrap_or(0);
    let mut sum_cache_read = record.count(Count::CacheRead).unwrap_or(0);
    let mut sum_cache_write = record.count(Count::CacheWrite).unwrap_or(0);
    let mut sum_output = record.count(Count::Output).unwrap_or(0);
    let mut sum_reasoning = record.count(Count::Reasoning).unwrap_or(0);
    for iteration in record.advisors() {
        let advisor_counts = [
            iteration.input,
            iteration.cache_read,
            iteration.cache_write,
            iteration.output,
            iteration.reasoning,
        ];
        if advisor_counts.into_iter().flatten().any(|v| v > MAX_PLAUSIBLE_TOKENS) {
            return false;
        }
        let add_checked = |acc: &mut u64, add: Option<u64>| -> bool {
            let Some(next) = acc.checked_add(add.unwrap_or(0)) else {
                return false;
            };
            *acc = next;
            next <= MAX_PLAUSIBLE_TOKENS
        };
        if !add_checked(&mut sum_input, iteration.input)
            || !add_checked(&mut sum_cache_read, iteration.cache_read)
            || !add_checked(&mut sum_cache_write, iteration.cache_write)
            || !add_checked(&mut sum_output, iteration.output)
            || !add_checked(&mut sum_reasoning, iteration.reasoning)
        {
            return false;
        }
    }
    true
}

struct ClaudeBlockSelector;

impl RevisionSelector for ClaudeBlockSelector {
    fn rule(&self) -> &'static str {
        "claude-largest-output"
    }

    fn select(&self, revisions: &[&RequestObservation]) -> RevisionChoice {
        let selected = revisions
            .iter()
            .enumerate()
            .max_by(|(_, left), (_, right)| compare_claude_revision(left, right))
            .map_or(0, |(index, _)| index);
        let selected_usage = revisions[selected].usage.map(TokenMeasures::from);
        let disagreements = selected_usage.map_or_else(Vec::new, |selected| {
            revisions
                .iter()
                .filter_map(|revision| revision.usage.map(TokenMeasures::from))
                .any(|usage| input_measures(&usage) != input_measures(&selected))
                .then(|| BLOCK_DISAGREEMENT.to_owned())
                .into_iter()
                .collect()
        });
        RevisionChoice {
            selected,
            status: crate::ledger::entities::RevisionStatus::Selected,
            disagreements,
        }
    }
}

fn input_measures(measures: &TokenMeasures) -> [Option<u64>; 6] {
    [
        measures.uncached_input,
        measures.cache_read,
        measures.cache_write_5m,
        measures.cache_write_1h,
        measures.cache_write_unspecified,
        measures.provider_only,
    ]
}

fn compare_claude_revision(left: &RequestObservation, right: &RequestObservation) -> Ordering {
    let output = |observation: &RequestObservation| {
        observation.usage.and_then(|usage| TokenMeasures::from(usage).output).unwrap_or(0)
    };
    output(left)
        .cmp(&output(right))
        .then_with(|| left.sequence.cmp(&right.sequence))
        .then_with(|| left.evidence.offset.cmp(&right.evidence.offset))
        .then_with(|| right.evidence.source.cmp(&left.evidence.source))
}

/// `n` as a count of bytes or rows, saturating.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The session and agent ID a discovered Claude source's location implies, inspecting
/// the primary path when the declared root is a single file so `--source .../subagents/agent-x.jsonl`
/// retains its `<session>/<agent>` identity.
pub fn source_location_ids(source: &DiscoveredSource) -> (String, Option<String>) {
    let from_locator = location_ids(Path::new(&source.locator));
    if from_locator.1.is_some() || !source.root.is_file() {
        return from_locator;
    }
    if let Some((path, _)) = source.files.primary() {
        let from_path = location_ids(path);
        if from_path.1.is_some() {
            return from_path;
        }
    }
    from_locator
}

/// Classification of one Claude transcript line when probing whether a standalone
/// single-file `--source` is a subagent transcript.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StandaloneLineProbe {
    /// Sidechain record (`isSidechain: true`), with optional `sessionId` and `agentId`.
    Sidechain {
        /// The line's `sessionId`, when present and non-empty.
        session: Option<String>,
        /// The line's `agentId`, when present and non-empty.
        agent_id: Option<String>,
    },
    /// Non-sidechain main turn (`assistant`/`user`) or usage-bearing record: proves the file
    /// is a main transcript rather than a standalone subagent.
    MainRecord,
    /// Non-usage metadata line (e.g. `file-history-snapshot`, `queue-operation`,
    /// `custom-title`), with optional `sessionId`.
    Metadata {
        /// The line's `sessionId`, when present and non-empty.
        session: Option<String>,
    },
}

/// Probes one Claude transcript line for standalone single-file subagent detection,
/// matching the decoder's rules.
pub fn probe_standalone_line(line: &[u8]) -> Option<StandaloneLineProbe> {
    let want = HeadWant::default().with(HeadWant::SESSION, true).with(HeadWant::AGENT, true);
    let head = LineHead::read_masked(line, want).ok()?;
    let session = head.session.as_deref().filter(|s| !s.is_empty()).map(str::to_owned);
    if head.sidechain {
        let agent_id = head.agent_id.as_deref().filter(|s| !s.is_empty()).map(str::to_owned);
        return Some(StandaloneLineProbe::Sidechain { session, agent_id });
    }
    if head.bears_usage() || matches!(head.line_type, LineType::Assistant | LineType::User) {
        return Some(StandaloneLineProbe::MainRecord);
    }
    Some(StandaloneLineProbe::Metadata { session })
}

/// If a Claude transcript line is a sidechain record (`isSidechain: true`) naming a
/// `sessionId`, returns `(sessionId, agentId)` so standalone single-file subagent logs
/// can be identified during catalog narrowing.
pub fn line_sidechain_identity(line: &[u8]) -> Option<(String, Option<String>)> {
    match probe_standalone_line(line)? {
        StandaloneLineProbe::Sidechain { session: Some(session), agent_id } => {
            Some((session, agent_id))
        }
        StandaloneLineProbe::Sidechain { session: None, .. }
        | StandaloneLineProbe::MainRecord
        | StandaloneLineProbe::Metadata { .. } => None,
    }
}

/// The session and agent ID a transcript path's location implies, without any
/// compression suffix.
///
/// The path may be absolute, as a selector is, so the session is the component before the
/// last `subagents` component: a directory above the root that is named `subagents` is
/// never a session's.
fn location_ids(path: &Path) -> (String, Option<String>) {
    let path = match Representation::of_path(path) {
        Some(Representation::Zstd | Representation::Gzip) => path.with_extension(""),
        Some(Representation::Plain) | None => path.to_owned(),
    };
    let components: Vec<Cow<'_, str>> =
        path.components().map(|component| component.as_os_str().to_string_lossy()).collect();
    let stem = path.file_stem().map(|stem| stem.to_string_lossy());
    match components.iter().rposition(|component| component == "subagents") {
        Some(index) if index > 0 => (
            components[index.saturating_sub(1)].clone().into_owned(),
            stem.map(|stem| stem.strip_prefix("agent-").unwrap_or(&stem).to_owned()),
        ),
        _ => (stem.unwrap_or_else(|| path.as_os_str().to_string_lossy()).into_owned(), None),
    }
}

/// The native thread ID a Claude transcript's location implies: `session`, or
/// `session/agent` for a file under `subagents/`.
///
/// A file can hold records of more than one thread, as a copied subagent transcript
/// continued under the session that holds it does; its path then names this thread, the
/// one a hook's transcript path means.
pub(crate) fn located_native_id(path: &Path) -> String {
    match location_ids(path) {
        (session, Some(agent)) => format!("{session}/{agent}"),
        (session, None) => session,
    }
}

/// Reads one transcript line's fields as decoding does: its head, keeping the version,
/// working directory and session, and, once the head is dropped, the body of a line that
/// can bear a request. Builds no document; `false` when the line is not a valid JSON
/// document.
///
/// Decoding does more with the fields; this is the parse alone, whose heap beside a long
/// line the admission model-bound harness measures. It is not part of the supported API.
#[doc(hidden)]
pub fn read_line_fields(line: &[u8]) -> bool {
    let Ok(head) = LineHead::read(line, true, true, true) else { return false };
    let bears_usage = head.bears_usage();
    drop(head);
    !bears_usage || UsageBody::read_counted(line, &line::QuotaCost::new(None)).is_ok()
}

/// Reads a usage-bearing line's body as decoding does, without a ledger, and returns what
/// the `quotaLimits` documents it builds cost by the costing rule, or `None` when the line
/// is not a valid document. The admission model-bound harness measures the documents' heap
/// against it.
#[doc(hidden)]
pub fn read_quota_cost(line: &[u8]) -> Option<u64> {
    let quota = line::QuotaCost::new(None);
    drop(UsageBody::read_counted(line, &quota).ok()?);
    Some(quota.cost())
}

/// Reads and parses the `.meta.json` sidecar beside the subagent transcript `transcript`
/// as decoding does; `true` when there is one and it parses. The admission model-bound
/// harness measures its heap. It is not part of the supported API.
#[doc(hidden)]
pub fn read_sidecar(transcript: &Path) -> bool {
    matches!(read_subagent_meta(transcript), Ok(Some(_)))
}

/// The session a Claude transcript line names: its `sessionId` string, read by the rule
/// decoding applies to every line, without building a JSON document.
///
/// A line that is not a valid JSON document, or whose `sessionId` is missing or not a
/// string, names none, and a repeated key keeps its last value.
pub fn line_session(line: &[u8]) -> Option<String> {
    LineHead::read(line, false, false, true).ok()?.session.map(Cow::into_owned)
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::fs;

    use serde_json::Value;

    use super::{
        ClaudeBlockSelector, Count, NativeThread, RecordTime, SourceDecoder, Strings, claude_usage,
        digest, line_session, read_subagent_meta_with_limit,
    };
    use crate::adapters::AdapterError;
    use crate::ledger::reconcile::{NativeSequence, RequestObservation, RevisionSelector};
    use crate::ledger::tokens::TokenMeasures;
    use crate::sources::evidence::EvidenceRef;
    use crate::sources::reader::{RawRecord, RecordDisposition};

    #[test]
    fn admission_is_shared_and_refuses_before_retaining_request_rows() {
        let budget = crate::ledger::admission::MemoryAdmission::unlimited()
            .with_row_ceiling(crate::ledger::capacity::ObservationCapacity::from_rows(1));
        let bytes =
            br#"{"type":"assistant","message":{"usage":{"input_tokens":3,"output_tokens":1}}}"#;
        let evidence = source_evidence(0);
        let raw = RawRecord { evidence: &evidence, bytes, line: 1 };
        let mut first = SourceDecoder::new("project/one.jsonl");
        let mut second = SourceDecoder::new("project/two.jsonl");
        assert_eq!(first.decode_with_admission(&raw, Some(&budget)), RecordDisposition::Decoded);
        assert_eq!(second.decode_with_admission(&raw, Some(&budget)), RecordDisposition::Stop);
        assert_eq!(first.records.len(), 1);
        assert!(second.records.is_empty());
        // Once any worker exhausts the budget, even content-only records cancel.
        let skipped = RawRecord { evidence: &evidence, bytes: b"{}", line: 2 };
        assert_eq!(first.decode_with_admission(&skipped, Some(&budget)), RecordDisposition::Stop);
    }

    #[test]
    fn observations_stay_within_the_admission_key_bound() {
        use std::collections::{HashMap, HashSet};

        use super::{Owners, digest, observe};
        use crate::ledger::admission::model::key_bound;
        use crate::ledger::reconcile::{ObservationRole, RequestObservation};
        use crate::selection::Agent;

        let observe_line = |line: &str, ambiguous: &HashSet<[u8; 16]>| {
            let evidence = source_evidence(0);
            let mut decoder = SourceDecoder::new("project/s1.jsonl");
            let raw = RawRecord { evidence: &evidence, bytes: line.as_bytes(), line: 1 };
            assert_eq!(decoder.decode(&raw), RecordDisposition::Decoded, "{line}");
            let owners = Owners { messages: HashMap::new(), uuids: HashMap::new() };
            observe(
                &decoder.records[0],
                evidence,
                &decoder.strings,
                &owners,
                ambiguous,
                &HashSet::new(),
                &HashMap::new(),
            )
            .unwrap()
        };
        // Each key is a key-graph node, as is the artifact-local key a keyless observation
        // gets; the model invariant can split the observation into an artifact-local part,
        // one more node.
        let nodes = |observation: &RequestObservation| {
            u64::try_from(
                observation.keys.len().max(1) + usize::from(!observation.invariants.is_empty()),
            )
            .unwrap()
        };
        let full = r#"{"type":"assistant","sessionId":"s1","uuid":"u1","requestId":"req_1","message":{"id":"msg_1","model":"claude-test","usage":{"input_tokens":3,"output_tokens":1}}}"#;
        // The maximal path: an original with a message ID, a request ID and a model has two
        // keys and the model invariant, whether its message key is provider-scoped or, for a
        // message reused by conflicting responses, scoped to its session.
        let ambiguous = HashSet::from([digest("msg_1")]);
        for maximal in [observe_line(full, &HashSet::new()), observe_line(full, &ambiguous)] {
            assert_eq!((maximal.keys.len(), maximal.invariants.len()), (2, 1), "{maximal:?}");
            assert_eq!(nodes(&maximal), key_bound(Agent::Claude), "{maximal:?}");
        }
        // A nested copy keeps both keys but no invariant; a record without IDs gets an
        // artifact-local key and may still split on its model.
        let copy = observe_line(
            r#"{"type":"progress","sessionId":"s1","data":{"message":{"type":"assistant","sessionId":"s1","uuid":"u2","requestId":"req_2","message":{"id":"msg_2","model":"claude-test","usage":{"output_tokens":4}}}}}"#,
            &HashSet::new(),
        );
        assert_eq!(copy.role, ObservationRole::Copy);
        let keyless = observe_line(
            r#"{"type":"assistant","sessionId":"s1","uuid":"u3","message":{"model":"claude-test","usage":{"output_tokens":4}}}"#,
            &HashSet::new(),
        );
        let unmodeled = observe_line(
            r#"{"type":"assistant","sessionId":"s1","uuid":"u4","message":{"id":"msg_4","usage":{"output_tokens":4}}}"#,
            &HashSet::new(),
        );
        for other in [copy, keyless, unmodeled] {
            assert!(other.keys.len() <= 2 && other.invariants.len() <= 1, "{other:?}");
            assert!(nodes(&other) < key_bound(Agent::Claude), "{other:?}");
        }
    }

    #[test]
    fn subagent_sidecars_preserve_lenient_fields_and_validate_ignored_values() {
        let root = tempfile::tempdir().unwrap();
        let transcript = root.path().join("agent-example.jsonl");
        let path = transcript.with_extension("meta.json");
        assert!(read_subagent_meta_with_limit(&transcript, 4096).unwrap().is_none());
        let cases: &[&[u8]] = &[
            br#"{"toolUseId":"tool-1","agentType":"worker","ignored":{"content":[null,1]}}"#,
            br#"{"toolUseId":"first","toolUseId":"last","agentType":"worker","agentType":false}"#,
            br#"{"toolUseId":{},"agentType":[],"toolUseId":"last"}"#,
            br#"{"toolUseId":null,"agentType":42}"#,
            br#"{"toolUse\u0049d":"escaped\tvalue","agentType":"wo\u0072ker"}"#,
            b"null",
            b"[]",
            b"42",
            br#""text""#,
            br#"{"ignored":"\ud800"}"#,
            br#"{"ignored":1e400}"#,
            br#"{"toolUseId":"valid"} false"#,
            b"{",
            &[0xff],
        ];
        for bytes in cases {
            fs::write(&path, bytes).unwrap();
            let expected = serde_json::from_slice::<Value>(bytes).map(|value| {
                (
                    crate::sources::decode::text(&value, &["toolUseId"]).map(str::to_owned),
                    crate::sources::decode::text(&value, &["agentType"]).map(str::to_owned),
                )
            });
            let maximum = u64::try_from(bytes.len()).unwrap();
            let actual = read_subagent_meta_with_limit(&transcript, maximum).map(|value| {
                let value = value.unwrap();
                (value.tool_use_id, value.agent_type)
            });
            assert_eq!(actual.is_ok(), expected.is_ok(), "{bytes:?}");
            if let (Ok(actual), Ok(expected)) = (actual, expected) {
                assert_eq!(actual, expected, "{bytes:?}");
            }
        }
    }

    #[test]
    fn oversized_subagent_metadata_is_rejected_before_json_decode() {
        let root = tempfile::tempdir().unwrap();
        let transcript = root.path().join("agent-example.jsonl");
        fs::write(transcript.with_extension("meta.json"), vec![b' '; 33]).unwrap();

        let error = read_subagent_meta_with_limit(&transcript, 32).unwrap_err();

        assert!(matches!(error, AdapterError::MetadataTooLarge { maximum: 32, .. }));
    }

    fn source_evidence(offset: u64) -> EvidenceRef {
        EvidenceRef::new(0, offset, 1)
    }

    fn observation(offset: u64, block: u64) -> RequestObservation {
        let mut observation = RequestObservation::new(source_evidence(offset));
        observation.sequence = Some(NativeSequence::new(block));
        observation.usage =
            Some(TokenMeasures { output: Some(10), ..TokenMeasures::default() }.into());
        observation
    }

    /// Decodes lines as one main-session transcript.
    fn decode(lines: &[Value]) -> (SourceDecoder, Vec<RecordDisposition>) {
        let mut decoder = SourceDecoder::new("project/session-one.jsonl");
        let mut offset = 0;
        let dispositions = lines
            .iter()
            .map(|line| {
                let bytes = serde_json::to_vec(line).unwrap();
                let evidence = source_evidence(offset);
                offset += 1;
                decoder.decode(&RawRecord { evidence: &evidence, bytes: &bytes, line: 1 })
            })
            .collect();
        (decoder, dispositions)
    }

    fn decode_one(line: &Value) -> SourceDecoder {
        let (decoder, dispositions) = decode(std::slice::from_ref(line));
        assert_eq!(dispositions, [RecordDisposition::Decoded]);
        decoder
    }

    #[test]
    fn block_index_breaks_equal_output_ties_before_file_position() {
        let later_offset = observation(20, 0);
        let later_block = observation(10, 1);
        let choice = ClaudeBlockSelector.select(&[&later_offset, &later_block]);
        assert_eq!(choice.selected, 1);
    }

    #[test]
    fn message_iterations_repeat_top_level_usage_without_adding_it() {
        let value = serde_json::json!({
            "type": "assistant",
            "message": {
                "model": "claude-test",
                "usage": {
                    "input_tokens": 3,
                    "output_tokens": 10,
                    "iterations": [{
                        "type": "message",
                        "input_tokens": 3,
                        "output_tokens": 10
                    }]
                }
            }
        });
        let decoder = decode_one(&value);
        let (usage, model_usage) = claude_usage(&decoder.records[0], &decoder.strings).unwrap();
        assert_eq!(usage.uncached_input, Some(3));
        assert_eq!(usage.output, Some(10));
        assert!(model_usage.is_empty());
    }

    #[test]
    fn advisor_iterations_add_usage_and_split_it_by_model() {
        let value = serde_json::json!({
            "type": "assistant",
            "message": {
                "model": "claude-test",
                "usage": {
                    "input_tokens": 3,
                    "output_tokens": 10,
                    "iterations": [
                        {
                            "type": "message",
                            "input_tokens": 3,
                            "output_tokens": 10
                        },
                        {
                            "type": "advisor_message",
                            "model": "claude-advisor",
                            "input_tokens": 5,
                            "output_tokens": 7
                        }
                    ]
                }
            }
        });
        let decoder = decode_one(&value);
        let (usage, model_usage) = claude_usage(&decoder.records[0], &decoder.strings).unwrap();

        assert_eq!(usage.uncached_input, Some(8));
        assert_eq!(usage.output, Some(17));
        assert_eq!(model_usage.len(), 2);
        assert_eq!(model_usage[0].model.as_ref().unwrap().name, "claude-test");
        assert_eq!(TokenMeasures::from(model_usage[0].usage).uncached_input, Some(3));
        assert_eq!(model_usage[1].model.as_ref().unwrap().name, "claude-advisor");
        assert_eq!(TokenMeasures::from(model_usage[1].usage).uncached_input, Some(5));
        assert_eq!(TokenMeasures::from(model_usage[1].usage).output, Some(7));
    }

    #[test]
    fn a_line_names_the_session_its_head_reads() {
        assert_eq!(line_session(b"{\"sessionId\":\"s-1\"}\n").as_deref(), Some("s-1"));
        let repeated = br#"{"sessionId":"s-1","type":"user","sessionId":"s-2"}"#;
        assert_eq!(line_session(repeated).as_deref(), Some("s-2"));
        assert_eq!(line_session(br#"{"sessionId":7}"#), None);
        assert_eq!(line_session(br#"{"sessionId":null}"#), None);
        assert_eq!(line_session(br#"{"data":{"sessionId":"s-1"}}"#), None);
        assert_eq!(line_session(br#"{"sessionId":"s-1""#), None, "an unfinished document");
        assert_eq!(line_session(br#"{"sessionId":"s-1"} x"#), None, "trailing characters");
    }

    #[test]
    fn typed_records_drop_content_but_keep_tool_ownership_and_usage() {
        let payload = "x".repeat(2 * 1024 * 1024);
        let value = serde_json::json!({
            "type": "assistant",
            "uuid": "record-one",
            "message": {
                "id": "message-one",
                "model": "claude-test",
                "usage": {"input_tokens": 3, "output_tokens": 10},
                "content": [
                    {"type": "text", "text": payload},
                    {"type": "tool_use", "id": "tool-one", "input": {"prompt": payload}}
                ]
            }
        });

        let decoder = decode_one(&value);
        let record = &decoder.records[0];

        assert_eq!(
            record.message.as_ref().map(|message| decoder.strings.resolve(message.text)),
            Some("message-one")
        );
        assert_eq!(record.uuid, Some(digest("record-one")));
        assert_eq!(decoder.tool_uses, [(digest("tool-one"), 0)]);
        assert_eq!(record.native_owner(), decoder.thread);
        assert_eq!(record.count(Count::Input), Some(3));
        assert_eq!(record.count(Count::Output), Some(10));
        assert_eq!(record.count(Count::CacheRead), None);
        assert!(record.extras.is_none());
    }

    #[test]
    fn only_usage_lines_become_records_and_every_line_feeds_source_facts() {
        let (decoder, dispositions) = decode(&[
            serde_json::json!({"type": "user", "cwd": "/work/app", "version": "2.1.0"}),
            serde_json::json!({"type": "assistant", "message": {"usage": {"input_tokens": 1}}}),
            serde_json::json!({"type": "progress", "data": {"message": {"type": "assistant"}}}),
            serde_json::json!({
                "type": "progress",
                "sessionId": "outer",
                "data": {"message": {
                    "sessionId": "inner",
                    "message": {"usage": {"output_tokens": 2}}
                }}
            }),
            serde_json::json!({"type": "user", "isSidechain": true}),
        ]);
        let decoder_output = &decoder.records;

        assert_eq!(
            dispositions,
            [
                RecordDisposition::Skipped,
                RecordDisposition::Skipped,
                RecordDisposition::Skipped,
                RecordDisposition::Decoded,
                RecordDisposition::Skipped,
            ]
        );
        assert_eq!(decoder.facts.version.as_deref(), Some("2.1.0"));
        assert_eq!(
            decoder.facts.project.map(|project| decoder.strings.resolve(project)),
            Some("app")
        );
        assert_eq!(decoder_output.len(), 1);
        let nested = &decoder_output[0];
        assert!(nested.forced_copy && nested.request_record);
        assert_eq!(nested.session.map(|session| decoder.strings.resolve(session)), Some("outer"));
        assert_eq!(decoder.facts.inline_threads.len(), 1);
        assert_eq!(
            decoder.facts.last_main_evidence.as_ref().map(|evidence| evidence.offset),
            Some(3)
        );
    }

    #[test]
    fn a_malformed_line_is_malformed_and_still_starts_the_source() {
        let mut decoder = SourceDecoder::new("project/session-one.jsonl");
        let evidence = source_evidence(0);
        let disposition = decoder.decode(&RawRecord {
            evidence: &evidence,
            bytes: b"{\"type\":\"assistant\",\"n\":1e400}",
            line: 1,
        });
        assert_eq!(disposition, RecordDisposition::Malformed);
        assert_eq!(decoder.facts.evidence, Some(evidence));
    }

    #[test]
    fn record_times_round_trip_every_sub_second_sign() {
        for (second, nanosecond) in
            [(0, 0), (1_700_000_000, 999_999_999), (-1, -1), (-86_400, -500_000_000), (5, 1)]
        {
            let timestamp = jiff::Timestamp::new(second, nanosecond).unwrap();
            assert_eq!(RecordTime::new(timestamp).get(), timestamp);
        }
        for timestamp in [jiff::Timestamp::MIN, jiff::Timestamp::MAX] {
            assert_eq!(RecordTime::new(timestamp).get(), timestamp);
        }
        assert_eq!(size_of::<Option<RecordTime>>(), 16);
    }

    #[test]
    fn a_decoded_record_is_compact() {
        assert_eq!(size_of::<super::ParsedRecord>(), 184);
    }

    #[test]
    fn merged_symbols_follow_discovery_order_and_compare_as_strings() {
        let mut first = Strings::default();
        let a = NativeThread { session: first.intern("b"), agent: None, inline_digest: None };
        let mut second = Strings::default();
        let b = NativeThread {
            session: second.intern("a"),
            agent: Some(second.intern("b")),
            inline_digest: None,
        };

        first.freeze();
        second.freeze();
        let mut merged = Strings::default();
        let a = merged.absorb(first).thread(a);
        let b = merged.absorb(second).thread(b);

        assert_eq!(a.session, b.agent.unwrap(), "one string, one symbol");
        assert_eq!(merged.resolve(a.session), "b");
        assert_eq!(a.text_order(b, &merged), Ordering::Greater, "\"b\" sorts after \"a\"");
        let main_a = NativeThread::main(b.session);
        assert_eq!(main_a.text_order(b, &merged), Ordering::Less, "no agent sorts first");
    }

    #[test]
    fn subagents_in_parent_subdirectories_or_without_cwd_inherit_parent_project() {
        use crate::ledger::entities::Basis;
        let root = tempfile::tempdir().expect("tempdir");
        let project_dir = root.path().join("-Users-dev-wrk-squares");
        let subagents_dir = project_dir.join("sess-1").join("subagents");
        std::fs::create_dir_all(&subagents_dir).expect("dirs");

        let line = |uuid: &str, msg: &str, cwd: Option<&str>| {
            let cwd_field = cwd.map(|value| format!(r#""cwd":"{value}","#)).unwrap_or_default();
            format!(
                r#"{{"type":"assistant","uuid":"{uuid}","sessionId":"sess-1",{cwd_field}"timestamp":"2026-10-23T10:00:00Z","message":{{"id":"{msg}","model":"claude-opus-5-5","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
            )
        };
        std::fs::write(
            project_dir.join("sess-1.jsonl"),
            format!("{}\n", line("u-main", "msg-main", Some("/Users/dev/wrk/squares"))),
        )
        .expect("write main");
        // Subagent running in a subdirectory of parent's repo -> inherits `squares`.
        std::fs::write(
            subagents_dir.join("agent-sub-packing.jsonl"),
            format!("{}\n", line("u-sub1", "msg-sub1", Some("/Users/dev/wrk/squares/packing"))),
        )
        .expect("write sub-packing");
        // Subagent running in `.claude/worktrees` inside parent's repo -> inherits `squares`.
        std::fs::write(
            subagents_dir.join("agent-sub-wt.jsonl"),
            format!(
                "{}\n",
                line("u-sub2", "msg-sub2", Some("/Users/dev/wrk/squares/.claude/worktrees"))
            ),
        )
        .expect("write sub-wt");
        // Subagent without cwd -> inherits `squares`.
        std::fs::write(
            subagents_dir.join("agent-sub-nocwd.jsonl"),
            format!("{}\n", line("u-sub3", "msg-sub3", None)),
        )
        .expect("write sub-nocwd");
        // Subagent intentionally pointed at a sibling repo -> keeps `fdu`.
        std::fs::write(
            subagents_dir.join("agent-sub-other.jsonl"),
            format!("{}\n", line("u-sub4", "msg-sub4", Some("/Users/dev/wrk/fdu"))),
        )
        .expect("write sub-other");

        // Parent started in home directory must NOT overwrite a subagent's real repository project.
        let home_dir = root.path().join("-Users-dev");
        let home_sub = home_dir.join("sess-home").join("subagents");
        std::fs::create_dir_all(&home_sub).expect("home dirs");
        std::fs::write(
            home_dir.join("sess-home.jsonl"),
            r#"{"type":"assistant","uuid":"u-hmain","sessionId":"sess-home","cwd":"/Users/dev","timestamp":"2026-10-23T10:00:00Z","message":{"id":"msg-hmain","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write home main");
        std::fs::write(
            home_sub.join("agent-hsub.jsonl"),
            r#"{"type":"assistant","uuid":"u-hsub","sessionId":"sess-home","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"msg-hsub","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write home sub");

        let ingested = super::ingest_root(root.path()).expect("ingests");
        let project_of = |session: &str, agent: Option<&str>| {
            ingested
                .threads
                .values()
                .find(|thread| {
                    thread.native_key.get("session_id").map(String::as_str) == Some(session)
                        && thread.native_key.get("agent_id").map(String::as_str) == agent
                })
                .map(|thread| thread.project.clone())
        };
        assert_eq!(project_of("sess-1", None), Some(Basis::Observed("squares".to_owned())));
        assert_eq!(
            project_of("sess-1", Some("sub-packing")),
            Some(Basis::Observed("squares".to_owned()))
        );
        assert_eq!(
            project_of("sess-1", Some("sub-wt")),
            Some(Basis::Observed("squares".to_owned()))
        );
        assert_eq!(
            project_of("sess-1", Some("sub-nocwd")),
            Some(Basis::Observed("squares".to_owned()))
        );
        assert_eq!(
            project_of("sess-1", Some("sub-other")),
            Some(Basis::Observed("fdu".to_owned()))
        );
        assert_eq!(project_of("sess-home", None), Some(Basis::Observed("dev".to_owned())));
        assert_eq!(
            project_of("sess-home", Some("hsub")),
            Some(Basis::Observed("squares".to_owned()))
        );
    }

    #[test]
    fn multi_hop_subagent_inheritance_and_root_cwd_skip_resolve_ancestor_project() {
        use crate::ledger::entities::Basis;
        let root = tempfile::tempdir().expect("tempdir");
        let project_dir = root.path().join("-Users-dev-wrk-squares");
        let subagents_dir = project_dir.join("sess-multi").join("subagents");
        std::fs::create_dir_all(&subagents_dir).expect("dirs");

        // Main session has an earlier root-only cwd ("/") on line 1 followed by the real repo
        // cwd on line 2; line 1 must not poison `SourceFacts.cwd` (A6).
        std::fs::write(
            project_dir.join("sess-multi.jsonl"),
            concat!(
                r#"{"type":"user","uuid":"u-init","sessionId":"sess-multi","cwd":"/","timestamp":"2026-10-23T09:59:59Z"}"#,
                "\n",
                r#"{"type":"assistant","uuid":"u-main","sessionId":"sess-multi","cwd":"/Users/dev/wrk/squares","timestamp":"2026-10-23T10:00:00Z","message":{"id":"msg-main","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}"#,
                "\n"
            ),
        )
        .expect("write main");

        // Child subagent runs in a subdirectory and spawns a cwd-less grandchild via tool_use.
        std::fs::write(
            subagents_dir.join("agent-sub1.jsonl"),
            r#"{"type":"assistant","uuid":"u-sub1","sessionId":"sess-multi","cwd":"/Users/dev/wrk/squares/packing","timestamp":"2026-10-23T10:01:00Z","message":{"id":"msg-sub1","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_sub1_spawn"}],"usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write sub1");
        std::fs::write(
            subagents_dir.join("agent-sub2.jsonl"),
            r#"{"type":"assistant","uuid":"u-sub2","sessionId":"sess-multi","timestamp":"2026-10-23T10:02:00Z","message":{"id":"msg-sub2","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write sub2");
        std::fs::write(
            subagents_dir.join("agent-sub2.meta.json"),
            r#"{"agentType":"worker","toolUseId":"toolu_sub1_spawn"}"#,
        )
        .expect("write sub2 sidecar");

        // Sibling-repo child spawns a cwd-less grandchild -> grandchild inherits sibling `fdu`,
        // not outer `squares`.
        std::fs::write(
            subagents_dir.join("agent-sub-fdu.jsonl"),
            r#"{"type":"assistant","uuid":"u-sub-fdu","sessionId":"sess-multi","cwd":"/Users/dev/wrk/fdu","timestamp":"2026-10-23T10:03:00Z","message":{"id":"msg-sub-fdu","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_fdu_spawn"}],"usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write sub-fdu");
        std::fs::write(
            subagents_dir.join("agent-sub-fdu-child.jsonl"),
            r#"{"type":"assistant","uuid":"u-sub-fdu-child","sessionId":"sess-multi","timestamp":"2026-10-23T10:04:00Z","message":{"id":"msg-sub-fdu-child","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}
"#,
        )
        .expect("write sub-fdu-child");
        std::fs::write(
            subagents_dir.join("agent-sub-fdu-child.meta.json"),
            r#"{"agentType":"worker","toolUseId":"toolu_fdu_spawn"}"#,
        )
        .expect("write sub-fdu-child sidecar");

        let ingested = super::ingest_root(root.path()).expect("ingests");
        let project_of = |agent: Option<&str>| {
            ingested
                .threads
                .values()
                .find(|thread| {
                    thread.native_key.get("session_id").map(String::as_str) == Some("sess-multi")
                        && thread.native_key.get("agent_id").map(String::as_str) == agent
                })
                .map(|thread| thread.project.clone())
        };
        assert_eq!(project_of(None), Some(Basis::Observed("squares".to_owned())));
        assert_eq!(project_of(Some("sub1")), Some(Basis::Observed("squares".to_owned())));
        assert_eq!(
            project_of(Some("sub2")),
            Some(Basis::Observed("squares".to_owned())),
            "cwd-less grandchild of subdir subagent must inherit outer resolved project `squares`, not `packing`"
        );
        assert_eq!(project_of(Some("sub-fdu")), Some(Basis::Observed("fdu".to_owned())));
        assert_eq!(
            project_of(Some("sub-fdu-child")),
            Some(Basis::Observed("fdu".to_owned())),
            "cwd-less grandchild of sibling-repo subagent must keep `fdu`"
        );
    }

    #[test]
    fn single_subagent_file_preserves_normal_identity_without_phantom_rows() {
        let root = tempfile::tempdir().expect("tempdir");
        let project = root.path().join("projects/-Users-dev-proj");
        let subagents = project.join("sess-single/subagents");
        fs::create_dir_all(&subagents).expect("subagents dir");

        let main_line = concat!(
            r#"{"type":"assistant","uuid":"u-main","sessionId":"sess-single","requestId":"r-main","cwd":"/Users/dev/proj","timestamp":"2026-10-23T10:00:00Z","message":{"id":"msg-main","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":5}}}"#,
            "\n"
        );
        let sub_line = concat!(
            r#"{"type":"assistant","isSidechain":true,"agentId":"abc123","uuid":"u-sub","sessionId":"sess-single","requestId":"r-sub","cwd":"/Users/dev/proj","timestamp":"2026-10-23T10:01:00Z","message":{"id":"msg-sub","model":"claude-opus-5-5","usage":{"input_tokens":20,"output_tokens":7}}}"#,
            "\n"
        );
        fs::write(project.join("sess-single.jsonl"), main_line).expect("write main");
        let sub_file = subagents.join("agent-abc123.jsonl");
        fs::write(&sub_file, sub_line).expect("write subagent");

        // Ingesting the parent project root produces `sess-single` and `sess-single/abc123`.
        let from_root = super::ingest_root(&project).expect("root ingests");
        let expected_id = crate::selection::derive_agent_thread_id(
            crate::selection::Agent::Claude,
            "sess-single/abc123",
        )
        .expect("derive id");
        assert!(from_root.threads.contains_key(&expected_id));

        // Ingesting the single subagent file directly yields ONLY `sess-single/abc123` (no phantom rows).
        let from_file = super::ingest_root(&sub_file).expect("single subagent file ingests");
        assert_eq!(from_file.threads.len(), 1, "no phantom parent or inline-sidechain rows");
        let (id, thread) = from_file.threads.iter().next().expect("one thread");
        assert_eq!(id, &expected_id);
        assert_eq!(thread.native_key.get("session_id").map(String::as_str), Some("sess-single"));
        assert_eq!(thread.native_key.get("agent_id").map(String::as_str), Some("abc123"));
        assert_eq!(from_file.ledger.requests.len(), 1);

        // Even when copied standalone outside `subagents/`, sidechain record fields preserve identity.
        let standalone = root.path().join("agent-abc123.jsonl");
        fs::write(&standalone, sub_line).expect("write standalone");
        let from_standalone = super::ingest_root(&standalone).expect("standalone ingests");
        assert_eq!(from_standalone.threads.len(), 1);
        assert!(from_standalone.threads.contains_key(&expected_id));
        assert_eq!(from_standalone.ledger.requests.len(), 1);
    }

    #[test]
    fn standalone_subagent_handles_paired_source_leading_metadata_and_missing_agent_id() {
        let root = tempfile::tempdir().expect("tempdir");

        // 1. Standalone subagent paired with a second `--source` (unrelated main session):
        //    must suppress the subagent's phantom parent while preserving the second source.
        let sub_file = root.path().join("agent-sub77.jsonl");
        fs::write(
            &sub_file,
            concat!(
                r#"{"type":"file-history-snapshot","sessionId":"sess-parent","messageId":"h1","snapshot":{}}"#,
                "\n",
                r#"{"type":"user","isSidechain":true,"sessionId":"sess-parent","timestamp":"2026-10-23T10:00:30Z","message":{"role":"user","content":"work"}}"#,
                "\n",
                r#"{"type":"assistant","isSidechain":true,"uuid":"u-sub77","sessionId":"sess-parent","requestId":"r-sub77","cwd":"/Users/dev/proj","timestamp":"2026-10-23T10:01:00Z","message":{"id":"m-sub77","model":"claude-opus-5-5","usage":{"input_tokens":30,"output_tokens":10}}}"#,
                "\n"
            ),
        )
        .expect("write standalone subagent with leading metadata and no agentId");

        let other_main = root.path().join("sess-other.jsonl");
        fs::write(
            &other_main,
            concat!(
                r#"{"type":"assistant","uuid":"u-oth","sessionId":"sess-other","requestId":"r-oth","cwd":"/Users/dev/proj","timestamp":"2026-10-23T10:02:00Z","message":{"id":"m-oth","model":"claude-opus-5-5","usage":{"input_tokens":50,"output_tokens":15}}}"#,
                "\n"
            ),
        )
        .expect("write other main session");

        let paired = super::ingest_roots(&[sub_file, other_main], true).expect("paired ingests");
        let sub_id = crate::selection::derive_agent_thread_id(
            crate::selection::Agent::Claude,
            "sess-parent/sub77",
        )
        .expect("derive sub id");
        let other_id =
            crate::selection::derive_agent_thread_id(crate::selection::Agent::Claude, "sess-other")
                .expect("derive other id");
        let phantom_parent_id = crate::selection::derive_agent_thread_id(
            crate::selection::Agent::Claude,
            "sess-parent",
        )
        .expect("derive phantom parent id");
        assert_eq!(
            paired.threads.len(),
            2,
            "expected only subagent + other main, got {:?}",
            paired.threads.keys()
        );
        assert!(paired.threads.contains_key(&sub_id));
        assert!(paired.threads.contains_key(&other_id));
        assert!(
            !paired.threads.contains_key(&phantom_parent_id),
            "must not synthesize phantom parent row for single-file subagent paired with another source"
        );

        // 2. Standalone file WITHOUT `agent-` filename stem where an early non-usage
        //    sidechain line lacks `agentId`, followed by a sidechain line carrying `agentId`:
        //    must NOT synthesize a phantom inline-sidechain thread.
        let custom_named = root.path().join("custom-log.jsonl");
        fs::write(
            &custom_named,
            concat!(
                r#"{"type":"queue-operation","sessionId":"sess-late","operation":"enqueue"}"#,
                "\n",
                r#"{"type":"user","isSidechain":true,"sessionId":"sess-late","timestamp":"2026-10-23T11:00:00Z","message":{"role":"user","content":"hi"}}"#,
                "\n",
                r#"{"type":"assistant","isSidechain":true,"agentId":"late99","uuid":"u-late","sessionId":"sess-late","requestId":"r-late","cwd":"/Users/dev/proj","timestamp":"2026-10-23T11:00:05Z","message":{"id":"m-late","model":"claude-opus-5-5","usage":{"input_tokens":25,"output_tokens":5}}}"#,
                "\n"
            ),
        )
        .expect("write custom named subagent");
        let from_custom = super::ingest_root(&custom_named).expect("custom ingests");
        let late_id = crate::selection::derive_agent_thread_id(
            crate::selection::Agent::Claude,
            "sess-late/late99",
        )
        .expect("derive late id");
        assert_eq!(
            from_custom.threads.len(),
            1,
            "must not synthesize phantom inline sidechain thread: {:?}",
            from_custom.threads
        );
        assert!(from_custom.threads.contains_key(&late_id));
        assert_eq!(from_custom.ledger.requests.len(), 1);
    }
}
