//! The admission cost model: what each unit of retained state is charged, from type
//! sizes and one costing rule (scalable-ingestion plan, "Reservation Model").
//!
//! Every function returns an upper bound of the heap bytes urollup requests for its
//! component, under the costing rule:
//!
//! - an allocation of `n` bytes costs `round_up(n, 16) + 16` ([`allocation`]);
//! - a vector that grows by doubling costs 3 × its elements, counting at least the
//!   standard minimum capacity, plus both buffers' allocation costs, because the old and
//!   new buffers are both live while it doubles or shrinks to fit ([`grown_vec`]); a vector
//!   sized once costs its exact allocation ([`sized_vec`]);
//! - a hash map or set costs its hashbrown table plus the half-size table that is live
//!   while it resizes ([`hash_table`]); a push site charges [`hash_entry`] per entry and
//!   [`hash_base`] once per map;
//! - a B-tree costs one node per five entries plus the root, because every non-root node
//!   of the standard B-tree holds at least five ([`btree_map`]); a push site charges
//!   [`btree_entry`] per entry and one node per map;
//! - a stable sort allocates scratch for up to all of its elements ([`sort_scratch`]).
//!
//! Each map and B-tree term states the precondition under which it bounds the standard
//! structure; the model-bound harness checks every primitive against a counting allocator
//! at every count up to a few thousand. Totals are monotone in their counts, so a push site
//! can charge the difference between the total after and before it.

use std::mem::size_of;

use super::Component;
use crate::ledger::diagnostics::Diagnostic;
use crate::ledger::entities::{
    PricingContext, ProviderLimitObservation, Request, ServiceTier, Thread,
};
use crate::ledger::identity::{AnalyticalId, IdentityKey};
use crate::ledger::names::Name;
use crate::ledger::reconcile::{LineageLink, RequestObservation};
use crate::ledger::scope::{DerivedKey, IdentityBasis};
use crate::selection::Agent;
use crate::sources::evidence::EvidenceRef;
use crate::sources::reader::ReadOptions;

/// The process baseline `F`: 1.25 × the larger of the macOS and the Linux baseline of a
/// release `report`, rounded up to a KiB (7,175 KiB).
///
/// - Linux: the CI `Synthetic scale (ubuntu-24.04)` job of run 38084742044 (merge
///   `26a33e1` of `b610fa4` into `57cdc3d`, Rust 1.98.0, `x86_64-unknown-linux-gnu`) fits
///   the `/usr/bin/time -v` maximum RSS of `scripts/check-scale.py`'s generated corpora as
///   5.60 MiB plus 1,562 B per usage record. That intercept, at most 5.605 MiB, stands in
///   for the smallest fixture's maximum RSS, which was not measured directly.
/// - macOS: `/usr/bin/time -l urollup report --all --no-default-sources --source
///   crates/urollup-core/tests/fixtures/claude-project/missing-request-id --timezone UTC`
///   with a release build of `380233e` (Rust 1.98.0, `aarch64-apple-darwin`) peaked at a
///   1,409,336-byte physical footprint (3,375,104-byte maximum RSS); the CI macOS scale
///   job fits a 1.98 MiB footprint intercept.
///
/// Per-allocator calibration (slice 8) replaces it.
pub const BASELINE_BYTES: u64 = 7_175 << 10;

const _: () = assert!(BASELINE_BYTES * 4 >= 5 * (5_605 << 20) / 1_000);

const ALIGN: u64 = 16;
const OVERHEAD: u64 = 16;
/// The most one allocation adds to its requested bytes: rounding and overhead.
const ALLOCATION_COST: u64 = ALIGN + OVERHEAD;

/// The cost of one allocation of `bytes`: `round_up(bytes, 16) + 16`, or nothing for none.
pub const fn allocation(bytes: u64) -> u64 {
    if bytes == 0 {
        return 0;
    }
    bytes.div_ceil(ALIGN).saturating_mul(ALIGN).saturating_add(OVERHEAD)
}

/// An `Arc<str>` or `Arc<[u8]>` of `len` bytes: one allocation of its strong and weak
/// counts and its data.
pub const fn arc(len: u64) -> u64 {
    allocation(len.saturating_add(2 * size_of::<usize>() as u64))
}

/// The smallest non-zero capacity the standard vector allocates for elements of
/// `element` bytes.
const fn minimum_capacity(element: u64) -> u64 {
    if element == 1 {
        8
    } else if element <= 1024 {
        4
    } else {
        1
    }
}

const fn max(left: u64, right: u64) -> u64 {
    if left > right { left } else { right }
}

const fn min(left: u64, right: u64) -> u64 {
    if left < right { left } else { right }
}

/// A vector of `len` elements of `element` bytes that grew by doubling or will shrink to
/// fit: 3 × its elements, at least the minimum capacity, and both buffers' allocation
/// costs.
pub const fn grown_vec(len: u64, element: u64) -> u64 {
    if len == 0 || element == 0 {
        return 0;
    }
    let slots = max(len, minimum_capacity(element));
    slots.saturating_mul(element).saturating_mul(3).saturating_add(2 * ALLOCATION_COST)
}

/// The part of [`grown_vec`] that does not grow with the elements, charged once per
/// vector at its first push: its minimum capacity beyond one element and both buffers'
/// allocation costs. With 3 × `element` per element pushed, it bounds `grown_vec` at every
/// length from one.
pub const fn grown_vec_base(element: u64) -> u64 {
    grown_vec(1, element).saturating_sub(element.saturating_mul(3))
}

/// A vector allocated once with exactly `capacity` elements of `element` bytes.
pub const fn sized_vec(capacity: u64, element: u64) -> u64 {
    allocation(capacity.saturating_mul(element))
}

/// The heap a stable sort (`sort`, `sort_by`, `sort_by_key`) of `len` elements of
/// `element` bytes allocates while it runs: the standard driftsort's scratch of at most
/// `max(len, 48)` elements. Scratch of 4 KiB or less stays on the stack, so this is an
/// upper bound. `sort_unstable` allocates nothing.
pub const fn sort_scratch(len: u64, element: u64) -> u64 {
    if len < 2 {
        return 0;
    }
    sized_vec(max(len, 48), element)
}

/// The buckets a hash table holding `entries` of `entry` bytes allocates, as hashbrown
/// 0.17 computes them with 16-byte control groups: tables below 15 entries take 4, 8 or 16
/// buckets, with a larger minimum for entries of 1 to 3 bytes, and larger tables the next
/// power of two at or above 8/7 × the entries.
const fn buckets(entries: u64, entry: u64) -> u64 {
    if entries < 15 {
        let minimum = if entry <= 1 {
            14
        } else if entry <= 3 {
            7
        } else {
            3
        };
        let capacity = max(entries, minimum);
        if capacity < 4 {
            4
        } else if capacity < 8 {
            8
        } else {
            16
        }
    } else {
        (entries.saturating_mul(8) / 7).next_power_of_two()
    }
}

/// One hash table of `buckets` buckets of `entry` bytes: the buckets, padded to the
/// 16-byte control alignment, then one control byte per bucket and a 16-byte group.
const fn table(buckets: u64, entry: u64) -> u64 {
    let data = buckets.saturating_mul(entry).div_ceil(ALIGN).saturating_mul(ALIGN);
    allocation(data.saturating_add(buckets).saturating_add(16))
}

/// A hash map or set holding `entries` of `entry` bytes (key and value together): its
/// table and the half-size table that is live while it resizes.
///
/// Precondition: the map is built by inserts only, and `entries` counts every insert. A
/// map built with `with_capacity` or `reserve` costs [`hash_with_capacity`], and one whose
/// entries are also removed costs [`hash_churned`].
pub const fn hash_table(entries: u64, entry: u64) -> u64 {
    if entries == 0 {
        return 0;
    }
    let buckets = buckets(entries, entry);
    let previous = if buckets > 4 { table(buckets / 2, entry) } else { 0 };
    table(buckets, entry).saturating_add(previous)
}

/// A hash map or set presized with `with_capacity(capacity)` or `reserve`, holding
/// `entries` inserted entries: its table is allocated at the capacity before the first
/// insert.
pub const fn hash_with_capacity(capacity: u64, entries: u64, entry: u64) -> u64 {
    hash_table(max(capacity, entries), entry)
}

/// A hash map or set that holds at most `live` entries at once while entries are also
/// removed. Removal leaves tombstones, and hashbrown then grows rather than rehashing in
/// place once more than half its capacity is used, so the table can reach the size for
/// twice the live entries.
pub const fn hash_churned(live: u64, entry: u64) -> u64 {
    hash_table(live.saturating_mul(2), entry)
}

/// The design's per-entry hash charge for push sites, 3.5 × (entry + 1), rounded up.
/// With [`hash_base`] once per map it bounds [`hash_table`] for every count, under the
/// same insert-only precondition.
pub const fn hash_entry(entry: u64) -> u64 {
    entry.saturating_add(1).saturating_mul(7).div_ceil(2)
}

/// The once-per-map remainder of [`hash_entry`]: the smallest tables are less than 7/8
/// full, and the minimum bucket counts for entries of 1 to 3 bytes.
pub const fn hash_base(entry: u64) -> u64 {
    entry.saturating_add(1).saturating_mul(16).saturating_add(128)
}

/// One standard B-tree node for `key` and `value` sizes, as an internal node: eleven
/// keys and values, twelve child pointers, the parent link and lengths, and padding.
pub const fn btree_node(key: u64, value: u64) -> u64 {
    allocation(key.saturating_add(value).saturating_mul(11).saturating_add(12 + 3 * 8 + 12 * 8))
}

/// A `BTreeMap` (or set, with `value` 0) of `entries`: at most one node per five entries
/// plus the root.
///
/// Precondition: the tree is built by inserts. A tree built by `collect()`, `from` or
/// `extend` from an unsorted iterator costs [`btree_collected`].
pub const fn btree_map(entries: u64, key: u64, value: u64) -> u64 {
    if entries == 0 {
        return 0;
    }
    (entries / 5).saturating_add(1).saturating_mul(btree_node(key, value))
}

/// The per-entry B-tree charge for push sites: the larger of the design's 2.5 × entry and
/// a fifth of a node, which is larger for entries under about 110 bytes. With one node per
/// map it bounds [`btree_map`].
pub const fn btree_entry(key: u64, value: u64) -> u64 {
    let entry = key.saturating_add(value);
    max(entry.saturating_mul(5).div_ceil(2), btree_node(key, value).div_ceil(5))
}

/// The nodes of a B-tree of `entries` built in bulk from sorted entries, as `collect()`
/// builds one: every node is full except along the right border, so one node for up to
/// eleven entries, and otherwise at most one per ten entries plus four for the border.
pub const fn btree_bulk(entries: u64, key: u64, value: u64) -> u64 {
    if entries == 0 {
        return 0;
    }
    let nodes = if entries <= 11 { 1 } else { (entries / 10).saturating_add(4) };
    nodes.saturating_mul(btree_node(key, value))
}

/// A `BTreeMap` or `BTreeSet` of `entries` built by `collect()` from an iterator, at its
/// peak: the standard library collects the entries into a vector, which may grow by
/// doubling, then stable-sorts it, then builds the tree in bulk beside it. The vector holds
/// at most twice the entries once grown.
pub const fn btree_collected(entries: u64, key: u64, value: u64) -> u64 {
    if entries == 0 {
        return 0;
    }
    let pair = key.saturating_add(value);
    let collected = sized_vec(max(entries.saturating_mul(2), minimum_capacity(pair)), pair);
    max(
        grown_vec(entries, pair),
        collected.saturating_add(max(sort_scratch(entries, pair), btree_bulk(entries, key, value))),
    )
}

/// The type sizes the model charges per unit.
pub mod sizes {
    use super::{
        AnalyticalId, DerivedKey, Diagnostic, EvidenceRef, IdentityBasis, IdentityKey, LineageLink,
        Name, PricingContext, ProviderLimitObservation, Request, RequestObservation, Thread,
        size_of,
    };

    /// A request observation row.
    pub const OBSERVATION: u64 = size_of::<RequestObservation>() as u64;
    /// A logical request row.
    pub const REQUEST: u64 = size_of::<Request>() as u64;
    /// A provider limit observation row.
    pub const LIMIT_ROW: u64 = size_of::<ProviderLimitObservation>() as u64;
    /// A diagnostic row.
    pub const DIAGNOSTIC: u64 = size_of::<Diagnostic>() as u64;
    /// An evidence reference.
    pub const EVIDENCE: u64 = size_of::<EvidenceRef>() as u64;
    /// An analytical ID.
    pub const ID: u64 = size_of::<AnalyticalId>() as u64;
    /// A derived key, as a split part's artifact-local key list holds it.
    pub const DERIVED_KEY: u64 = size_of::<DerivedKey>() as u64;
    /// A thread row.
    pub const THREAD: u64 = size_of::<Thread>() as u64;
    /// An identity key, as the identity registry clones it.
    pub const IDENTITY_KEY: u64 = size_of::<IdentityKey>() as u64;
    /// A lineage link.
    pub const LINK: u64 = size_of::<LineageLink>() as u64;
    /// A pointer, as the per-group member lists hold them.
    pub const POINTER: u64 = size_of::<usize>() as u64;
    /// A key's rank in the set that resolves a linked set's canonical ID.
    pub const KEY_RANK: u64 = size_of::<(u8, IdentityBasis, &AnalyticalId)>() as u64;
    /// One key-graph node across its three vectors: ID, check bits and parent index.
    pub const KEY_NODE: u64 = ID + size_of::<Option<[u8; 8]>>() as u64 + size_of::<u32>() as u64;
    /// One key-graph slot, a node index.
    pub const KEY_SLOT: u64 = size_of::<u32>() as u64;
    /// The key graph's open-addressed slots per node: at most four, since the table is the
    /// next power of two at or above twice the nodes.
    pub const KEY_SLOTS: u64 = 4 * KEY_SLOT;
    /// The first key of each observation, kept while the graph is built.
    pub const FIRST_KEY: u64 = size_of::<u32>() as u64;
    /// The grouping order per observation: its `(root, index)`.
    pub const ORDER: u64 = size_of::<(u32, u32)>() as u64;
    /// The permutation `Requests::from_unsorted` sorts, per request.
    pub const PERMUTATION: u64 = size_of::<usize>() as u64;
    /// An interned name, as rows and per-thread caches hold it.
    pub const NAME: u64 = size_of::<Name>() as u64;
    /// An interned pricing context, as its table leaks it.
    pub const PRICING_CONTEXT: u64 = size_of::<PricingContext>() as u64;
    /// A `BTreeSet` or `Vec` header, as a candidate-set list holds it.
    pub const SET_HEADER: u64 = size_of::<std::collections::BTreeSet<AnalyticalId>>() as u64;
    /// A string slice, as the sets of served models and field values hold them.
    pub const STR: u64 = size_of::<&str>() as u64;
    /// A `String`, as a listed detail's item strings are held.
    pub const STRING: u64 = size_of::<String>() as u64;
    /// A `Vec`, as a group's parts are held.
    pub const LIST: u64 = size_of::<Vec<usize>>() as u64;
    /// A source's snapshot manifest entry, as the manifest holds it.
    pub const MANIFEST_ENTRY: u64 = size_of::<crate::sources::manifest::ManifestEntry>() as u64;
    /// A source entity row, with the copy of its manifest entry it holds inline.
    pub const SOURCE_ARTIFACT: u64 = size_of::<crate::ledger::entities::SourceArtifact>() as u64;
}

/// The most key-graph nodes one observation of `agent` can add, including the
/// artifact-local key of a split part. Codex observations carry at most one key and no
/// revision-invariant field, so they never split; Claude observations carry at most a
/// response and a request key and the model invariant, so a split adds one artifact-local
/// key. Unit tests on each adapter's observation builders assert both.
pub const fn key_bound(agent: Agent) -> u64 {
    match agent {
        Agent::Codex | Agent::Antigravity => 1,
        Agent::Claude => 3,
        Agent::Pi => 0,
    }
}

/// A decoded record of `agent`, retained until its source is observed: 3 × its size.
pub const fn decoded_record(agent: Agent) -> u64 {
    let size = match agent {
        Agent::Codex => crate::adapters::codex_rollout::DECODED_RECORD_BYTES,
        Agent::Claude => crate::adapters::claude_project::DECODED_RECORD_BYTES,
        Agent::Antigravity => crate::adapters::antigravity::DECODED_RECORD_BYTES,
        Agent::Pi => 0,
    };
    3 * size
}

/// Codex's construction state for one decoded `turn_context` record, charged with it as a
/// payload: its digest in the root turns `normalize` collects and its entry in its
/// rollout's turn map.
pub const CODEX_TURN_STATE: u64 = crate::adapters::codex_rollout::TURN_STATE_PER_CONTEXT;

/// The forward charge of one decoded request-bearing record of `agent`, before its
/// payloads: the decoded record and κ.
pub const fn decoded_request(agent: Agent) -> u64 {
    decoded_record(agent).saturating_add(kappa(agent))
}

/// A Codex rollout's own observation vector, sized to its observation slots, and the tail
/// a contradicted inference splits off it: built on the decoding worker for a rollout with
/// usage records, or in `normalize` for one without, where it is a high-water term.
pub const fn source_observations(slots: u64) -> u64 {
    2 * sized_vec(slots, sizes::OBSERVATION)
}

/// The query reserve per request in a retained ledger: at most one selected-request item
/// and one request-size value per counted request, which a query may collect (`report`
/// collects both), each 8 B at 3 ×.
pub const QUERY_RESERVE: u64 = 2 * 3 * sizes::POINTER;

/// The per-record structure one request-bearing record of a dialect needs in each phase
/// after decode, excluding owned payloads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestStructure {
    /// Building observations: the observation vector as it is appended (3 ×) and the
    /// dialect's per-record construction state: for Codex, a parent-totals digest or an
    /// own-response entry; for Claude, owner and ambiguity state and the eligibility
    /// vector's stable-sort scratch.
    pub construction: u64,
    /// Grouping: the observation, the key graph and one alias to the dialect's key bound,
    /// the first key and grouping order, the request vector as presized (33/32 of a request
    /// per linked set), and one evidence reference. Requests that conflicting keys split
    /// past the presized capacity are charged before they are pushed ([`split_growth`]).
    pub grouping: u64,
    /// Finalize: the request vector at 3 × (vector, sorted copy and shrink), its
    /// permutation, and the canonical-ID map's entry for each alias.
    pub finalize: u64,
    /// Retained and query: the retained request and its references, plus the query
    /// reserve.
    pub retained: u64,
}

impl RequestStructure {
    /// κ: the largest phase total, which a decode charge covers for every later phase.
    pub const fn kappa(&self) -> u64 {
        max(max(self.construction, self.grouping), max(self.finalize, self.retained))
    }
}

/// One request's references per observation: an evidence reference with half an
/// allocation's cost, and one alias with its share of an allocation per key.
pub const fn request_references(keys: u64) -> u64 {
    (sizes::EVIDENCE + ALLOCATION_COST / 2)
        .saturating_add(keys.saturating_mul(sizes::ID + ALLOCATION_COST))
}

/// The key graph per node: three vectors at 3 × and the slots at 1.5 ×, old and new
/// tables during a rehash.
pub const KEY_GRAPH_PER_NODE: u64 = 3 * sizes::KEY_NODE + sizes::KEY_SLOTS * 3 / 2;

/// The request vector `reconcile` presizes, per linked set: one request and 1/32 more for
/// parts split from conflicting keys.
pub const PRESIZED_REQUEST: u64 = (sizes::REQUEST * 33).div_ceil(32);

/// The canonical-ID map's entry for one request alias, built during finalize.
pub const ALIAS_ENTRY: u64 = btree_entry(sizes::ID, sizes::ID);

/// [`RequestStructure`] for `agent`.
pub const fn request_structure(agent: Agent) -> RequestStructure {
    let keys = key_bound(agent);
    let construction_state = match agent {
        Agent::Codex => crate::adapters::codex_rollout::CONSTRUCTION_STATE_PER_RECORD,
        Agent::Claude => {
            crate::adapters::claude_project::OWNER_STATE_PER_RECORD
                + crate::adapters::claude_project::ELIGIBLE_ENTRY_BYTES
        }
        Agent::Antigravity | Agent::Pi => 0,
    };
    RequestStructure {
        construction: 3 * sizes::OBSERVATION + construction_state,
        grouping: sizes::OBSERVATION
            + keys * KEY_GRAPH_PER_NODE
            + sizes::FIRST_KEY
            + sizes::ORDER
            + PRESIZED_REQUEST
            + request_references(keys),
        finalize: FINALIZE_PER_REQUEST + keys.saturating_sub(1) * ALIAS_ENTRY,
        retained: sizes::REQUEST + request_references(keys) + QUERY_RESERVE,
    }
}

/// The request vector once split parts push it past its presized capacity: all of it at
/// the doubling rate. Reconciliation reports the growth before each such part is pushed,
/// so the charge precedes any reallocation.
pub const fn split_growth(requests: u64) -> u64 {
    grown_vec(requests, sizes::REQUEST)
}

/// The structures a key whose observations conflict leaves beside its `parts` split
/// requests, charged where the split is made: the candidate graph's entry for each part,
/// the candidate set the ledger retains, and its components map while it is resolved.
pub const fn conflicting_key(parts: u64) -> u64 {
    parts
        .saturating_mul(btree_entry(sizes::ID, sizes::ID))
        .saturating_add(2 * btree_map(parts, sizes::ID, 0))
        .saturating_add(btree_entry(sizes::ID, sizes::SET_HEADER))
        .saturating_add(3 * sizes::SET_HEADER)
}

/// The candidate threads an ambiguous request keeps in its ownership, charged where its
/// `ConflictingOwners` diagnostic is pushed.
pub const fn ambiguous_owners(candidates: u64) -> u64 {
    btree_map(candidates, sizes::ID, 0)
}

/// Finalize per request: the request vector, which may have grown to twice the requests,
/// its shrunk copy, and the sort permutation.
pub const FINALIZE_PER_REQUEST: u64 = 3 * sizes::REQUEST + sizes::PERMUTATION;

/// κ for `agent`.
pub const fn kappa(agent: Agent) -> u64 {
    request_structure(agent).kappa()
}

/// One provider limit observation: 3 × its row as built, or during limit reconciliation
/// the input row, its sort-cache entry and the output row, whichever is larger.
pub const fn limit_row() -> u64 {
    max(
        3 * sizes::LIMIT_ROW,
        2 * sizes::LIMIT_ROW + crate::ledger::reconcile::LIMIT_SORT_CACHE_BYTES,
    )
}

/// A diagnostic's row at 5 ×: compaction iterates the input vector, of up to twice the
/// rows, while it pushes into a doubling vector, and its sorts fit within that.
pub const DIAGNOSTIC_ROW: u64 = 5 * sizes::DIAGNOSTIC;

/// A diagnostic's detail text of `capacity` bytes: a `format!` detail's capacity, not its
/// length.
pub const fn diagnostic_detail(capacity: u64) -> u64 {
    allocation(capacity)
}

/// A diagnostic's `evidence` references, collected into a vector that may grow by doubling
/// and then stable-sorted, whose scratch the vector's 3 × covers.
pub const fn diagnostic_evidence(evidence: u64) -> u64 {
    grown_vec(evidence, sizes::EVIDENCE)
}

/// One diagnostic whose detail text has `detail_capacity` bytes of capacity and which
/// cites `evidence` references: its row ([`DIAGNOSTIC_ROW`]), its text
/// ([`diagnostic_detail`]) and its evidence ([`diagnostic_evidence`]).
pub const fn diagnostic(detail_capacity: u64, evidence: u64) -> u64 {
    DIAGNOSTIC_ROW
        .saturating_add(diagnostic_detail(detail_capacity))
        .saturating_add(diagnostic_evidence(evidence))
}

/// [`diagnostic`] for a diagnostic already built, where it is pushed: its detail's
/// capacity and its evidence.
pub fn diagnostic_of(built: &Diagnostic) -> u64 {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    diagnostic(count(built.detail.capacity()), count(built.evidence.len()))
}

/// A new process-interned [`Name`] of `text` bytes: the text, its leaked reference and
/// its entry in the name table.
pub const fn name_intern(text: u64) -> u64 {
    allocation(text)
        .saturating_add(allocation(sizes::STR))
        .saturating_add(btree_entry(sizes::STR, sizes::NAME))
}

/// The name table's one-time base, charged with the first name: its first B-tree node.
pub const NAME_TABLE_BASE: u64 = btree_node(size_of::<&str>() as u64, sizes::NAME);

/// A new process-interned [`PricingContext`]: its leaked allocation and its entry in the
/// pricing table, a set of references. Its names are interned and charged on their own.
pub const fn pricing_intern() -> u64 {
    allocation(sizes::PRICING_CONTEXT).saturating_add(btree_entry(sizes::POINTER, 0))
}

/// The pricing table's one-time base, charged with the first context: its first B-tree
/// node.
pub const PRICING_TABLE_BASE: u64 = btree_node(sizes::POINTER, 0);

/// A new interned overflow [`Measures`](crate::ledger::tokens::Measures) pattern: its row
/// in a doubling vector and its hash-map entry.
pub const fn overflow_intern() -> u64 {
    3 * crate::ledger::tokens::OVERFLOW_ROW_BYTES
        + hash_entry(crate::ledger::tokens::OVERFLOW_ENTRY_BYTES)
}

/// The overflow tables' one-time base, charged with the first pattern: the row vector's
/// minimum capacity and allocation costs beyond the per-row charge, and the hash map's
/// base.
pub const OVERFLOW_TABLE_BASE: u64 = grown_vec(1, crate::ledger::tokens::OVERFLOW_ROW_BYTES)
    - 3 * crate::ledger::tokens::OVERFLOW_ROW_BYTES
    + hash_base(crate::ledger::tokens::OVERFLOW_ENTRY_BYTES);

/// A thread's cache of recently interned names (`Name::new`'s `RECENT`), up to eight
/// names in a doubling vector, and the registration of its destructor, which std keeps in
/// a per-thread vector where the platform does not run thread-local destructors itself.
pub const NAME_CACHE: u64 = grown_vec(crate::ledger::names::RECENT_CAPACITY as u64, sizes::NAME)
    + grown_vec(1, 2 * sizes::POINTER);

/// A thread's cache of recently interned pricing contexts (`Pricing::new`'s
/// `RECENT_PRICING`), up to eight references in a doubling vector. Its destructor's
/// registration shares the vector [`NAME_CACHE`] charges, which holds four entries before it
/// grows.
pub const PRICING_CACHE: u64 = grown_vec(
    crate::ledger::entities::RECENT_PRICING_CAPACITY as u64,
    size_of::<crate::ledger::entities::Pricing>() as u64,
);

/// The coordinating thread's name and pricing caches, which the discovery checkpoint
/// charges until exit when it releases the coordinating slot: that thread still interns
/// after workers join, as Codex observes its rollouts and reconciliation merges pricing
/// contexts, and its caches live until the process exits.
pub const COORDINATING_CACHES: u64 = NAME_CACHE + PRICING_CACHE;

/// Line-buffer capacity up to this decodes inside a worker slot; a larger line buffer
/// needs the large-record permit.
pub const SLOT_LINE_CAPACITY: u64 = 4 << 20;

/// The need of a line buffer of capacity `capacity`, `4 × C′`: growing to it holds the old
/// buffer and the new one (`C + C′`, at most `1.5 × C′`), and parsing holds the buffer
/// plus `serde_json`'s scratch for escaped strings, within `4 × C′`.
pub const fn line_need(capacity: u64) -> u64 {
    capacity.saturating_mul(4)
}

/// The capacity a line buffer of capacity `capacity` doubles to, `C′ = min(2 × C,
/// max_record_bytes)`. One doubling always suffices: a read appends at most one 128 KiB
/// read-buffer chunk, and capacity starts at the 256 KiB retained capacity.
pub const fn next_line_capacity(capacity: u64, max_record_bytes: u64) -> u64 {
    let doubled = capacity.saturating_mul(2);
    if doubled < max_record_bytes { doubled } else { max_record_bytes }
}

/// The heap a line buffer holds while it grows from `capacity`: the old and new buffers,
/// `C + C′`, which [`line_need`] of the new capacity covers.
pub const fn line_growth(capacity: u64, max_record_bytes: u64) -> u64 {
    capacity.saturating_add(next_line_capacity(capacity, max_record_bytes))
}

/// zstd windows up to this size decode inside a worker slot.
pub const SLOT_ZSTD_WINDOW: u64 = 8 << 20;

/// zstd's largest block, `ZSTD_BLOCKSIZE_MAX`.
const ZSTD_BLOCK: u64 = 128 << 10;

/// The input buffer of the reader's zstd frame loop, `ZSTD_DStreamInSize()`: one block and
/// its 3-byte header.
pub const ZSTD_INPUT_BUFFER: u64 = ZSTD_BLOCK + 3;

/// `sizeof(ZSTD_DCtx)` rounded up to a KiB: `ZSTD_sizeof_DCtx` reports 95,968 bytes before
/// any frame on aarch64 macOS and Windows and 95,976 on Linux (zstd 1.5.7). The model
/// harness re-measures it on every platform.
pub const ZSTD_CONTEXT: u64 = 96 << 10;

/// zstd's streaming decoder for frames of `window` bytes, by zstd 1.5.7's
/// `ZSTD_estimateDStreamSize` formula, computed in Rust because zstd-sys exposes that
/// function only behind its `experimental` feature: the decoder context, an input buffer
/// of one block, and an output buffer of the window plus two blocks and twice the 32-byte
/// wildcopy slack. A block is the window or 128 KiB, whichever is smaller.
pub const fn zstd_stream(window: u64) -> u64 {
    let block = if window < ZSTD_BLOCK { window } else { ZSTD_BLOCK };
    ZSTD_CONTEXT.saturating_add(window).saturating_add(3 * block).saturating_add(2 * 32)
}

/// The slot's zstd decoder: the stream for an 8 MiB window and the frame loop's input
/// buffer, about 8.6 MiB.
pub const ZSTD_DECODER: u64 = zstd_stream(SLOT_ZSTD_WINDOW) + allocation(ZSTD_INPUT_BUFFER);

/// flate2's longest gzip header field, `MAX_HEADER_BUF`.
const GZIP_HEADER_FIELD: u64 = 65_535;

/// The gzip decoder's state and buffers: 80 KiB for flate2's 32 KiB input buffer and
/// `miniz_oxide`'s `InflateState`, of which the model harness measures 76,368 bytes with an
/// encoder's default header, plus the header fields flate2 keeps per member: `extra`,
/// sized exactly, and `filename` and `comment`, pushed byte by byte, each up to 65,535
/// bytes.
pub const GZIP_DECODER: u64 =
    (80 << 10) + allocation(GZIP_HEADER_FIELD) + 2 * grown_vec(GZIP_HEADER_FIELD, 1);

/// The read buffer `sources::reader::decode` wraps each source in.
pub const READ_BUFFER: u64 = crate::sources::reader::READ_BUFFER_BYTES as u64;

/// The boxed reader `sources::reader::decode` returns and the decoder struct it wraps, its
/// zstd frame loop included.
pub const READER_STATE: u64 = 512;

/// The default thread stack of a decoding worker.
pub const WORKER_STACK: u64 = 2 << 20;

/// `quotaLimits` documents built from up to this much text decode inside a worker slot.
pub const QUOTA_DOCUMENT_TEXT: u64 = 4 << 10;

/// The slot's allowance for one `quotaLimits` document.
pub const QUOTA_DOCUMENT_ALLOWANCE: u64 = 640 << 10;

/// The most a `quotaLimits` document built from flat/nested objects or flat arrays costs
/// per byte of its text: the allowance over the text it holds, 160, above one-entry
/// objects nested in each other (one B-tree node per 5 bytes of text). Pathological
/// nested single-element arrays can exceed this ratio and safely take the large-record
/// permit earlier.
pub const QUOTA_COST_PER_TEXT_BYTE: u64 = QUOTA_DOCUMENT_ALLOWANCE / QUOTA_DOCUMENT_TEXT;

const _: () = assert!(
    QUOTA_COST_PER_TEXT_BYTE * 5
        >= btree_node(size_of::<String>() as u64, size_of::<serde_json::Value>() as u64)
);

/// The running cost of a `quotaLimits` document built from `text` bytes.
pub const fn quota_document(text: u64) -> u64 {
    text.saturating_mul(QUOTA_COST_PER_TEXT_BYTE)
}

/// The largest `(index, result)` pair of the two adapters' parallel joins.
pub const JOIN_PAIR: u64 = max(
    crate::adapters::codex_rollout::JOIN_PAIR_BYTES,
    crate::adapters::claude_project::JOIN_PAIR_BYTES,
);

/// A worker's `done` vector in the parallel join, at its minimum capacity: 12 × the pair
/// plus two allocations. A source's share of the join's later copies is charged with its
/// result ([`join_copies`]).
pub const JOIN_DONE: u64 = grown_vec(1, JOIN_PAIR);

/// The work order of a parallel read of `sources` sources, which `run_in_parallel` builds
/// before any worker starts and keeps while they run: each source's weight and its place in
/// the heaviest-first order, each vector sized once, and the stable sort of the order
/// beside them. The decode checkpoint charges it whatever the thread count.
pub const fn work_order(sources: u64) -> u64 {
    let weights = sized_vec(sources, size_of::<u64>() as u64);
    let order = sized_vec(sources, sizes::POINTER);
    weights.saturating_add(order).saturating_add(sort_scratch(sources, sizes::POINTER))
}

/// The copies the join makes of one source's result pair: the worker's doubling `done`
/// vector, then the finished `done` vectors, at most twice their pairs, beside `results`,
/// which the join allocates only once every worker has finished, then `results` beside
/// `values`, then `values` beside the unzipped vectors.
pub const fn join_copies() -> u64 {
    3 * JOIN_PAIR
}

/// One source's rows apart from its threads, charged before the worker returns the
/// source's result: its manifest entry, whose heap is `entry_heap`, in the manifest; its
/// source entity row, which holds a copy of the entry and, as `version` bytes, the
/// dialect version its records declared; and the join's copies of its result pair. A
/// source row that copies a longer version from an earlier source with the same source ID
/// is charged the difference after the join (`adapters::Decoding`).
///
/// A vector of `n` rows sized once costs at most `n` single-row allocations, so each row
/// is charged one. A cloned entry's strings and vectors are sized to their length, so the
/// copy's heap is at most `entry_heap`.
pub const fn source_rows(entry_heap: u64, version: Option<u64>) -> u64 {
    let version = match version {
        Some(bytes) => allocation(bytes),
        None => 0,
    };
    allocation(sizes::MANIFEST_ENTRY)
        .saturating_add(allocation(sizes::SOURCE_ARTIFACT))
        .saturating_add(entry_heap.saturating_mul(2))
        .saturating_add(version)
        .saturating_add(join_copies())
}

/// One worker slot `b`: the read buffer and boxed reader, the retained line, the line need
/// at the slot's 4 MiB capacity (16 MiB, which also covers a Claude subagent's sidecar,
/// read up to 1 MiB and parsed after the scan drops its line buffer), the `quotaLimits`
/// allowance, the thread stack, the join's `done` vector, the thread's name and pricing
/// caches, and the zstd or gzip decoder when discovery found such a source.
pub const fn worker_slot(zstd: bool, gzip: bool) -> u64 {
    let mut slot = allocation(READ_BUFFER)
        + allocation(READER_STATE)
        + allocation(ReadOptions::RETAINED_LINE_CAPACITY as u64)
        + line_need(SLOT_LINE_CAPACITY)
        + QUOTA_DOCUMENT_ALLOWANCE
        + WORKER_STACK
        + JOIN_DONE
        + NAME_CACHE
        + PRICING_CACHE;
    if zstd {
        slot += ZSTD_DECODER;
    }
    if gzip {
        slot += GZIP_DECODER;
    }
    slot
}

/// The large-record permit's need for what its holder holds at once: a line buffer of
/// capacity `line_capacity` past the slot's 4 MiB (`4 × C′`), the decoder for a zstd
/// window past the slot's 8 MiB, and a `quotaLimits` document built from `quota_text`
/// bytes past the slot's allowance.
pub const fn large_record(line_capacity: u64, zstd_window: u64, quota_text: u64) -> u64 {
    let line = if line_capacity > SLOT_LINE_CAPACITY { line_need(line_capacity) } else { 0 };
    let window = if zstd_window > SLOT_ZSTD_WINDOW { zstd_stream(zstd_window) } else { 0 };
    let document = quota_document(quota_text);
    let document = if document > QUOTA_DOCUMENT_ALLOWANCE { document } else { 0 };
    line.saturating_add(window).saturating_add(document)
}

/// zstd's default window limit, `ZSTD_WINDOWLOG_LIMIT_DEFAULT` (2^27).
pub const ZSTD_DEFAULT_WINDOW_LIMIT: u64 = 1 << 27;

/// The largest line and window need at the default limits: a 64 MiB line buffer (256 MiB)
/// and the decoder for zstd's default 128 MiB window limit (about 128.5 MiB). A
/// `quotaLimits` document adds its own running cost.
pub const LARGEST_LARGE_RECORD: u64 =
    large_record(ReadOptions::DEFAULT_MAX_RECORD_BYTES as u64, ZSTD_DEFAULT_WINDOW_LIMIT, 0);

/// Query: one session, day or group row while it is accumulated and collected. A *guess*:
/// the model harness's sessions document of 201 rows holds about 650 bytes per row beyond
/// its per-request lists, its fixed part included; slice 7 calibrates it with the query
/// checkpoint.
pub const QUERY_PER_ROW: u64 = 1024;

/// Query: the document's fixed part, its metadata, summaries and maps. A *guess*, like
/// [`QUERY_PER_ROW`]; the model harness's empty report document holds under 1 KiB.
pub const QUERY_FIXED: u64 = 64 << 10;

/// One-time process-static built-in list-price table initialized on the first priced query
/// (including the interned built-in model/provider names).
pub const BUILTIN_PRICE_TABLE: u64 = 1024 << 10;

/// A phase's modeled heap, broken down by the ledger's charge components, as slice 7's
/// statistics line prints it. [`PhaseEstimate::total`] is what a checkpoint compares.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PhaseEstimate {
    /// Decoded records.
    pub records: u64,
    /// Request structure: observations, the key graph, requests and their working sets.
    pub kappa: u64,
    /// Record and observation payloads and diagnostics.
    pub payloads: u64,
    /// Provider limit rows.
    pub limits: u64,
    /// Process interns.
    pub interns: u64,
    /// Source and thread rows and their reconciliation.
    pub sources: u64,
    /// The query and session-index reserves, and the query's working set.
    pub reserves: u64,
    /// Worker slots and the large-record permit.
    pub slots: u64,
}

impl PhaseEstimate {
    /// The sum of every component.
    pub const fn total(&self) -> u64 {
        self.records
            .saturating_add(self.kappa)
            .saturating_add(self.payloads)
            .saturating_add(self.limits)
            .saturating_add(self.interns)
            .saturating_add(self.sources)
            .saturating_add(self.reserves)
            .saturating_add(self.slots)
    }

    /// One component.
    pub const fn get(&self, component: Component) -> u64 {
        match component {
            Component::Records => self.records,
            Component::Kappa => self.kappa,
            Component::Payloads => self.payloads,
            Component::Limits => self.limits,
            Component::Interns => self.interns,
            Component::Sources => self.sources,
            Component::Reserves => self.reserves,
            Component::Slots => self.slots,
        }
    }
}

/// A query document over `requests` counted requests with `rows` rows: the per-request
/// lists, the rows and the fixed part.
pub const fn query_document(requests: u64, rows: u64) -> u64 {
    requests
        .saturating_mul(QUERY_RESERVE)
        .saturating_add(rows.saturating_mul(QUERY_PER_ROW))
        .saturating_add(QUERY_FIXED)
}

/// Rendering `rendered` bytes: the output buffer at 3 ×, as it grows by doubling.
pub const fn render(rendered: u64) -> u64 {
    rendered.saturating_mul(3)
}

/// The query's working set over `requests` counted requests that yields `rows` rows and
/// renders `rendered` bytes: the process-static price table intern, the document, and its
/// rendering.
pub const fn query(requests: u64, rows: u64, rendered: u64) -> PhaseEstimate {
    PhaseEstimate {
        interns: BUILTIN_PRICE_TABLE,
        reserves: query_document(requests, rows).saturating_add(render(rendered)),
        ..PhaseEstimate::ZERO
    }
}

impl PhaseEstimate {
    /// An estimate of nothing.
    pub const ZERO: Self = Self {
        records: 0,
        kappa: 0,
        payloads: 0,
        limits: 0,
        interns: 0,
        sources: 0,
        reserves: 0,
        slots: 0,
    };
}

/// Exact counts at a construction checkpoint, before observations are built.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ConstructionCounts {
    /// Decoded records still held.
    pub decoded_records: u64,
    /// Request-bearing records, each of which becomes at most one observation.
    pub request_records: u64,
    /// Codex `turn_context` records, whose turn state construction builds.
    pub turn_contexts: u64,
    /// The observation slots of the largest Codex rollout observed during construction.
    pub largest_source_slots: u64,
    /// Payloads the decoded records and their sources own, by the costing rule.
    pub decoded_payload: u64,
    /// Observations already built by decoding workers, with their vectors and payloads.
    pub built_observations: u64,
    /// Provider limit observations.
    pub limit_rows: u64,
    /// The deep size of threads, relationships, diagnostics, gaps and the source table.
    pub metadata: u64,
}

/// The modeled heap while `agent`'s observations are built: the decoded records and
/// their payloads, which each observation may copy once, the construction share of κ per
/// request-bearing record, the eligibility sort's minimum scratch and the maps' bases,
/// Codex turn state and its largest rollout's own observation vectors, worker-built
/// observations, limit rows and metadata. An adapter adds what these counts do not cover,
/// such as the rows it charged per source at decode, and the model-bound harness checks the
/// sum against live heap through construction.
pub const fn construction_estimate(agent: Agent, counts: &ConstructionCounts) -> PhaseEstimate {
    let structure = request_structure(agent);
    let mut kappa = counts
        .request_records
        .saturating_mul(structure.construction)
        .saturating_add(counts.built_observations)
        // The base cost of the owner, uuid, model and ambiguity maps and the thread map,
        // the vectors' allocation costs, and the eligibility sort's 48-element minimum.
        .saturating_add(5 * hash_base(32))
        .saturating_add(4 * ALLOCATION_COST)
        .saturating_add(sort_scratch(48, 2 * sizes::POINTER));
    let mut payloads = counts.decoded_payload.saturating_mul(2);
    if let Agent::Codex = agent {
        kappa = kappa.saturating_add(source_observations(counts.largest_source_slots));
        payloads = payloads.saturating_add(counts.turn_contexts.saturating_mul(CODEX_TURN_STATE));
    }
    PhaseEstimate {
        records: counts.decoded_records.saturating_mul(decoded_record(agent)),
        kappa,
        payloads,
        limits: counts.limit_rows.saturating_mul(limit_row()),
        sources: counts.metadata.saturating_mul(3),
        ..PhaseEstimate::ZERO
    }
}

/// Exact counts at a reconciliation checkpoint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReconcileCounts {
    /// Request observations.
    pub observations: u64,
    /// The capacity of the observation vector.
    pub observation_capacity: u64,
    /// The key-graph nodes the observations can add: each observation's keys, or its
    /// artifact-local key when it has none, plus one for each observation with a
    /// revision-invariant field, whose split part registers its artifact-local key, plus
    /// two per lineage link.
    pub key_nodes: u64,
    /// The observations' owned payloads by the costing rule: spilled keys and
    /// invariants and per-model usage.
    pub observation_payload: u64,
    /// The observations in the largest linked set, which bounds one group's scratch. It is
    /// known from [`ReconcileStage::Order`](crate::ledger::reconcile::ReconcileStage) on; a
    /// checkpoint before it passes 0, since no group is built before then.
    pub largest_group: u64,
    /// The text of the distinct served-model names the observations carry, which bounds
    /// the names one conflicting-models detail lists. The interned names' bytes bound it.
    pub model_text: u64,
    /// The text of the distinct names the observations' pricing contexts record, counted
    /// once per dimension that records them, which bounds the values one
    /// conflicting-pricing detail lists.
    pub pricing_text: u64,
    /// Provider limit observations.
    pub limit_rows: u64,
    /// Thread observations, which reconciliation sorts, registers, groups and merges.
    pub threads: u64,
    /// The heap the thread observations own, by the costing rule.
    pub thread_heap: u64,
    /// The most evidence references one thread observation holds, which its merge
    /// collects and sorts.
    pub largest_thread_evidence: u64,
    /// Lineage links, which reconciliation sorts.
    pub links: u64,
    /// The deep size of everything else the input holds: relationships, tool actions,
    /// links, gaps, diagnostics, the source table and the thread vector itself.
    pub metadata: u64,
}

impl ReconcileCounts {
    /// The counts a grouping checkpoint before
    /// [`ReconcileStage::Order`](crate::ledger::reconcile::ReconcileStage) sees in `input`:
    /// no group is built yet, so the largest linked set is 0, and the `Order` checkpoint
    /// sets it.
    pub fn of(input: &crate::ledger::reconcile::ReconcileInput) -> Self {
        use std::collections::BTreeSet;

        use super::deep_size::DeepSize;
        use crate::ledger::entities::ModelBasis;

        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let key_nodes = input
            .requests
            .iter()
            .map(|observation| {
                count(observation.keys.len().max(1))
                    .saturating_add(u64::from(!observation.invariants.is_empty()))
            })
            .fold(0, u64::saturating_add)
            .saturating_add(count(input.links.len()).saturating_mul(2));
        let models: BTreeSet<&str> = input
            .requests
            .iter()
            .filter_map(|observation| observation.model.as_ref())
            .filter(|model| model.basis == ModelBasis::Served)
            .map(|model| model.name.as_str())
            .collect();
        // Each dimension's distinct names, as its conflict lists them.
        let mut pricing: [BTreeSet<&str>; 5] = Default::default();
        for context in input.requests.iter().filter_map(|observation| observation.pricing) {
            let names = [
                context.provider,
                context.billing_channel,
                context.service_tier.map(|tier| tier.name),
                context.speed,
                context.inference_geo,
            ];
            for (dimension, name) in pricing.iter_mut().zip(names) {
                dimension.extend(name.map(Name::as_str));
            }
        }
        let text = |names: &BTreeSet<&str>| {
            names.iter().fold(0, |total: u64, name| total.saturating_add(count(name.len())))
        };
        Self {
            observations: count(input.requests.len()),
            observation_capacity: count(input.requests.capacity()),
            key_nodes,
            observation_payload: input
                .requests
                .iter()
                .map(DeepSize::heap)
                .fold(0, u64::saturating_add),
            largest_group: 0,
            model_text: text(&models),
            pricing_text: pricing.iter().map(text).fold(0, u64::saturating_add),
            limit_rows: count(input.limit_observations.len()),
            threads: count(input.threads.len()),
            thread_heap: input.threads.iter().map(DeepSize::heap).fold(0, u64::saturating_add),
            largest_thread_evidence: input
                .threads
                .iter()
                .map(|thread| count(thread.evidence.len()))
                .max()
                .unwrap_or(0),
            links: count(input.links.len()),
            metadata: [
                sized_vec(count(input.threads.capacity()), sizes::THREAD),
                input.relationships.heap(),
                input.tool_actions.heap(),
                input.links.heap(),
                input.gaps.heap(),
                input.diagnostics.heap(),
                input.source_table.heap(),
            ]
            .into_iter()
            .fold(0, u64::saturating_add),
        }
    }
}

/// Whether `agent`'s observations carry a revision-invariant field, so that a group whose
/// members disagree on it splits into one request per member. Only Claude's do: the served
/// model.
pub const fn splits(agent: Agent) -> bool {
    matches!(agent, Agent::Claude)
}

/// The text an [`AnalyticalId`] displays as: its three-letter prefix, `-v1-` and 26
/// digits.
pub const ID_TEXT: u64 = 33;

/// The first buffer `format!` allocates for a listed detail: twice the detail's literal
/// text, under 32 bytes for every detail grouping writes.
const FORMAT_BUFFER: u64 = 64;

/// The transient heap of a diagnostic detail that lists `items` items of `text` bytes in
/// all, joined by `, `: the vector of item strings and the strings, the first buffer of
/// the item being written, the joined text, and `format!`'s first buffer, which the detail
/// outgrows. The detail itself is charged with its diagnostic ([`diagnostic_detail`]).
pub const fn listed_detail(items: u64, text: u64) -> u64 {
    if items == 0 {
        return 0;
    }
    sized_vec(items, sizes::STRING)
        .saturating_add(text.saturating_add(items.saturating_mul(ALLOCATION_COST)))
        .saturating_add(allocation(8))
        .saturating_add(allocation(text.saturating_add(items.saturating_mul(2))))
        .saturating_add(allocation(FORMAT_BUFFER))
}

/// A vector filtered from `entries` items by `collect()`, once grown: at most twice the
/// entries, and at least the minimum capacity.
const fn filtered_vec(entries: u64, element: u64) -> u64 {
    sized_vec(max(entries.saturating_mul(2), minimum_capacity(element)), element)
}

/// The names of the fields a group's members disagree on, for a dialect that splits: one
/// node and Claude's one field name.
const FIELD_NAMES: u64 = btree_node(sizes::STRING, 0)
    .saturating_add(allocation(crate::adapters::claude_project::MODEL_INVARIANT.len() as u64));

/// One group's lists, live while its requests are built: its members and the one part
/// they form, the part's ID, and the originals and revisions each request filters from its
/// part. A dialect that splits ([`splits`]) instead holds one single-member list per part,
/// every part's ID, each part's artifact-local key and its derivation, and the names of
/// the fields that split them.
pub const fn group_lists(agent: Agent, members: u64) -> u64 {
    if members == 0 {
        return 0;
    }
    let pointer = sizes::POINTER;
    let lists = sized_vec(members, pointer).saturating_add(2 * filtered_vec(members, pointer));
    if splits(agent) {
        lists
            .saturating_add(sized_vec(members, sizes::LIST))
            .saturating_add(members.saturating_mul(sized_vec(1, pointer)))
            .saturating_add(filtered_vec(members, sizes::ID))
            .saturating_add(sized_vec(1, sizes::DERIVED_KEY))
            .saturating_add(KEY_DERIVATION)
            .saturating_add(FIELD_NAMES)
    } else {
        lists.saturating_add(sized_vec(1, sizes::LIST)).saturating_add(filtered_vec(1, sizes::ID))
    }
}

/// Resolving a group's canonical ID from `keys` keys, at the larger of its two steps: the
/// ranked set collected from the keys, then the aliases vector, sorted and shrunk beside
/// the set.
pub const fn group_keys(keys: u64) -> u64 {
    max(
        btree_collected(keys, sizes::KEY_RANK, 0),
        btree_bulk(keys, sizes::KEY_RANK, 0).saturating_add(grown_vec(keys, sizes::ID)),
    )
}

/// Selecting a request's revision among at most `members`: the latest-revision rule's
/// sequences, which grow as they are collected, and a block disagreement, its copy and the
/// detail that lists it.
pub const fn group_revisions(members: u64) -> u64 {
    let text = max(
        crate::adapters::claude_project::BLOCK_DISAGREEMENT.len() as u64,
        crate::ledger::reconcile::LATEST_REVISION_DISAGREEMENT.len() as u64,
    );
    grown_vec(members, size_of::<u64>() as u64)
        .saturating_add(2 * (sized_vec(1, sizes::STRING) + allocation(text)))
        .saturating_add(listed_detail(1, text))
}

/// A group's proven owners, at most one per member: the set they are inserted into and,
/// when there are several, the detail that lists their IDs.
pub const fn group_owners(members: u64) -> u64 {
    btree_map(members, sizes::ID, 0)
        .saturating_add(listed_detail(members, members.saturating_mul(ID_TEXT)))
}

/// A group's served models, at most one per member, whose distinct names hold at most
/// `model_text` bytes, at the larger of its two steps: the set collected from them, then,
/// when they differ, the detail that lists them beside the set.
pub const fn group_models(members: u64, model_text: u64) -> u64 {
    max(
        btree_collected(members, sizes::STR, 0),
        btree_bulk(members, sizes::STR, 0).saturating_add(listed_detail(members, model_text)),
    )
}

/// A request's record list, which grows by doubling before it shrinks to its records.
pub const fn group_records(members: u64) -> u64 {
    grown_vec(members, sizes::EVIDENCE)
}

/// Finding the fields a group's members disagree on, for a dialect that splits: the map
/// of Claude's one field to the set of its distinct values, at most one per member, and the
/// detail that names the field.
pub const fn group_fields(agent: Agent, members: u64) -> u64 {
    if !splits(agent) || members == 0 {
        return 0;
    }
    let text = crate::adapters::claude_project::MODEL_INVARIANT.len() as u64;
    btree_map(1, sizes::STR, sizes::SET_HEADER)
        .saturating_add(btree_map(members, sizes::STR, 0))
        .saturating_add(listed_detail(1, text))
}

/// The text a pricing conflict detail adds around the values it lists, in all: each
/// dimension's name, the ` (` and `)` around its values, and the `; ` that joins it to the
/// conflict before it.
const PRICING_DIMENSION_TEXT: u64 = {
    let dimensions = &crate::ledger::reconcile::PRICING_DIMENSIONS;
    let mut text = 0;
    let mut index = 0;
    while index < dimensions.len() {
        text += dimensions[index].len() as u64 + 5;
        index += 1;
    }
    text
};

/// The most the buffer `format!` outgrows last while it writes the conflicting-pricing
/// detail holds beyond the text the detail lists: its first buffer is twice the detail's
/// 64 bytes of literal text, and the next twice that or, when larger, the text written so
/// far.
const PRICING_DETAIL_BUFFER: u64 = 256;

/// Merging a request's pricing contexts from at most `members` originals, whose names
/// hold at most `pricing_text` bytes ([`ReconcileCounts::pricing_text`]): the originals
/// that carry a context and their contexts, filtered into two vectors that grow by
/// doubling; the dimension being merged, its set of values and, when they differ, the set
/// of their names and then their vector; and the conflicts' text.
///
/// Each conflict names its dimension and lists its distinct names two bytes apart: at most
/// one per member, and at most one more than the dimension's text, since only one can be
/// empty. `format!` doubles a conflict's string to at most twice its text while that
/// dimension's joined names are live. The detail joins the conflicts beside them, and the
/// buffer `format!` outgrows last while it writes the detail holds at most that text and
/// 256 bytes; the detail itself is charged with its diagnostic ([`diagnostic_detail`]).
pub const fn group_pricing(members: u64, pricing_text: u64) -> u64 {
    if members == 0 {
        return 0;
    }
    let dimensions = crate::ledger::reconcile::PRICING_DIMENSIONS.len() as u64;
    let names = min(dimensions.saturating_mul(members), pricing_text.saturating_add(dimensions));
    let listed =
        PRICING_DIMENSION_TEXT.saturating_add(pricing_text).saturating_add(names.saturating_mul(2));
    let conflicts = sized_vec(dimensions, sizes::STRING)
        .saturating_add(listed.saturating_mul(2))
        .saturating_add(dimensions.saturating_mul(ALLOCATION_COST));
    grown_vec(members, sizes::POINTER)
        .saturating_mul(2)
        .saturating_add(btree_collected(members, size_of::<ServiceTier>() as u64, 0))
        .saturating_add(btree_collected(members, sizes::STR, 0))
        .saturating_add(conflicts)
        .saturating_add(allocation(listed))
        .saturating_add(allocation(listed.saturating_add(PRICING_DETAIL_BUFFER)))
}

/// The scratch one group of `members` observations allocates while its requests are built:
/// its lists ([`group_lists`]) and the largest of the steps that run one after another,
/// each freeing what it allocated: resolving its keys, selecting revisions, collecting its
/// owners and its models, merging pricing contexts, gathering records, and finding the
/// fields its members disagree on. `model_text` bounds the served-model names a detail can
/// list, and `pricing_text` the pricing names.
pub const fn group_scratch(agent: Agent, members: u64, model_text: u64, pricing_text: u64) -> u64 {
    if members == 0 {
        return 0;
    }
    let keys = members.saturating_mul(key_bound(agent));
    let identity = max(group_keys(keys), group_revisions(members));
    let sets = max(
        max(group_owners(members), group_models(members, model_text)),
        group_pricing(members, pricing_text),
    );
    let rest = max(group_records(members), group_fields(agent, members));
    group_lists(agent, members).saturating_add(max(identity, max(sets, rest)))
}

/// Thread reconciliation's stable sort of `threads` thread rows.
pub const fn thread_sort(threads: u64) -> u64 {
    sort_scratch(threads, sizes::THREAD)
}

/// The maps thread reconciliation inserts `threads` thread observations into: the
/// identity registry, the link graph, the groups and the reconciled threads; and the
/// canonical-ID map collected from the reconciled threads.
pub const fn thread_maps(threads: u64) -> u64 {
    btree_map(threads, sizes::ID, sizes::IDENTITY_KEY)
        .saturating_add(btree_map(threads, sizes::ID, sizes::ID))
        .saturating_add(btree_map(threads, sizes::ID, sizes::LIST))
        .saturating_add(btree_map(threads, sizes::ID, sizes::THREAD))
        .saturating_add(btree_collected(threads, sizes::ID, sizes::ID))
}

/// The vectors that group `threads` thread rows: a group of `k` rows holds at most
/// `max(minimum capacity, 3) × k` rows' capacity, even while it doubles, and one
/// allocation each, plus the new one while one doubles.
pub const fn thread_groups(threads: u64) -> u64 {
    let per_row = max(minimum_capacity(sizes::THREAD), 3)
        .saturating_mul(sizes::THREAD)
        .saturating_add(ALLOCATION_COST);
    threads.saturating_mul(per_row).saturating_add(ALLOCATION_COST)
}

/// The copies thread reconciliation makes of `thread_heap` bytes of thread observations:
/// the merged threads' identities, keys, values and evidence, and the identity registry's
/// key clones, each at most the observations' heap.
pub const fn thread_clones(thread_heap: u64) -> u64 {
    thread_heap.saturating_mul(2)
}

/// Merging one thread whose observation holds `evidence` references: its evidence
/// collected into a set and sorted, then copied out beside the set; and, one field at a
/// time, the values collected from it and their distinct set, or the native keys' map of
/// up to eleven fields to their values.
pub const fn thread_merge(evidence: u64) -> u64 {
    let evidence = max(
        btree_collected(evidence, sizes::EVIDENCE, 0),
        btree_bulk(evidence, sizes::EVIDENCE, 0)
            .saturating_add(sized_vec(evidence, sizes::EVIDENCE)),
    );
    let field = max(
        filtered_vec(1, sizes::POINTER).saturating_add(btree_collected(1, sizes::STR, 0)),
        btree_node(sizes::STR, sizes::SET_HEADER).saturating_add(11 * btree_node(sizes::STR, 0)),
    );
    evidence.saturating_add(field)
}

/// The structures thread reconciliation builds for `threads` thread observations that own
/// `thread_heap` bytes, the largest holding `largest_evidence` references: the sort's
/// scratch, the maps, the group vectors, the copies, and one thread's merge.
///
/// Precondition: each thread identity appears once and carries no aliases, as both
/// adapters emit them, so every group is one observation. Merging several would also
/// collect their aliases and fields, which this does not charge.
pub const fn thread_reconcile(threads: u64, thread_heap: u64, largest_evidence: u64) -> u64 {
    if threads == 0 {
        return 0;
    }
    thread_sort(threads)
        .saturating_add(thread_maps(threads))
        .saturating_add(thread_groups(threads))
        .saturating_add(thread_clones(thread_heap))
        .saturating_add(thread_merge(largest_evidence))
}

/// The transient scratch of deriving one key's ID: the key's kind and components, the
/// canonical JSON array they become, and its text. A 4 KiB allowance, which the model
/// harness checks against an artifact-local key's derivation.
pub const KEY_DERIVATION: u64 = 4 << 10;

/// The key graph for `nodes` nodes over `observations` observations: its three vectors at
/// 3 × and its slots at 1.5 × with the eight-slot minimum before and after the first
/// rehash, and the first-key vector.
pub const fn key_graph(nodes: u64, observations: u64) -> u64 {
    nodes
        .saturating_mul(KEY_GRAPH_PER_NODE)
        .saturating_add(KEY_DERIVATION)
        .saturating_add(3 * 2 * ALLOCATION_COST)
        .saturating_add(2 * sized_vec(8, sizes::KEY_SLOT))
        .saturating_add(sized_vec(observations, sizes::FIRST_KEY))
}

/// What `Requests::from_unsorted` allocates for `requests` requests: the permutation it
/// sorts and, when the vector has more than 1/16 spare capacity, its shrunk copy. The
/// request rows themselves are already held, within [`FINALIZE_PER_REQUEST`].
pub const fn request_sort(requests: u64) -> u64 {
    sized_vec(requests, sizes::PERMUTATION).saturating_add(sized_vec(requests, sizes::REQUEST))
}

/// The canonical-ID map finalize builds from `aliases` request aliases.
pub const fn alias_map(aliases: u64) -> u64 {
    if aliases == 0 {
        return 0;
    }
    aliases.saturating_mul(ALIAS_ENTRY).saturating_add(btree_node(sizes::ID, sizes::ID))
}

/// The grouping order: one `(root, index)` per observation, sized once.
pub const fn grouping_order(observations: u64) -> u64 {
    sized_vec(observations, sizes::ORDER)
}

/// The request vector presized for `sets` linked sets, and each observation's evidence
/// reference and up to `keys` aliases.
pub const fn request_vector(sets: u64, observations: u64, keys: u64) -> u64 {
    sets.saturating_mul(PRESIZED_REQUEST)
        .saturating_add(ALLOCATION_COST)
        .saturating_add(observations.saturating_mul(request_references(keys)))
}

/// The part of the grouping and finalize estimates' request structure that does not grow
/// with the observations: the key derivation's allowance, the key graph's minimum slots and
/// its vectors' allocation costs, and those of the observation, first-key, order and
/// request vectors. κ × observations plus this covers both estimates' request structure
/// before [`ReconcileStage::Order`](crate::ledger::reconcile::ReconcileStage).
pub const RECONCILE_RESERVE: u64 = KEY_DERIVATION
    + 3 * 2 * ALLOCATION_COST
    + 2 * sized_vec(8, sizes::KEY_SLOT)
    + 4 * ALLOCATION_COST;

/// The modeled heap while `agent`'s observations group into requests: the observation
/// vector, the key graph, the grouping order and the presized request vector with its
/// references, each per observation within κ's grouping share, and the thread structures.
/// Linked sets are bounded by the observations. From
/// [`ReconcileStage::Order`](crate::ledger::reconcile::ReconcileStage) on, `counts`
/// carries the largest linked set, whose scratch is added once, since each group frees
/// its scratch before the next; before it, the largest set is 0. Split growth, the
/// structures conflicting keys leave and the diagnostics grouping pushes are charged where
/// they are pushed.
pub const fn grouping_estimate(agent: Agent, counts: &ReconcileCounts) -> PhaseEstimate {
    let observations = counts.observations;
    PhaseEstimate {
        kappa: sized_vec(counts.observation_capacity, sizes::OBSERVATION)
            .saturating_add(key_graph(counts.key_nodes, observations))
            .saturating_add(grouping_order(observations))
            .saturating_add(request_vector(observations, observations, key_bound(agent)))
            .saturating_add(group_scratch(
                agent,
                counts.largest_group,
                counts.model_text,
                counts.pricing_text,
            )),
        payloads: counts.observation_payload.saturating_mul(2),
        limits: counts.limit_rows.saturating_mul(limit_row()),
        sources: counts
            .metadata
            .saturating_mul(3)
            .saturating_add(thread_reconcile(
                counts.threads,
                counts.thread_heap,
                counts.largest_thread_evidence,
            ))
            .saturating_add(sort_scratch(counts.links, sizes::LINK)),
        ..PhaseEstimate::ZERO
    }
}

/// The modeled heap while `agent`'s requests are sorted and limits and diagnostics are
/// finalized; observations and the key graph are freed by then.
pub const fn finalize_estimate(agent: Agent, counts: &ReconcileCounts) -> PhaseEstimate {
    let aliases = counts.observations.saturating_mul(key_bound(agent).saturating_sub(1));
    PhaseEstimate {
        kappa: counts
            .observations
            .saturating_mul(FINALIZE_PER_REQUEST)
            .saturating_add(aliases.saturating_mul(ALIAS_ENTRY))
            .saturating_add(btree_node(sizes::ID, sizes::ID))
            .saturating_add(4 * ALLOCATION_COST),
        payloads: counts.observation_payload.saturating_mul(2),
        limits: counts.limit_rows.saturating_mul(limit_row()),
        sources: counts.metadata.saturating_mul(3).saturating_add(thread_reconcile(
            counts.threads,
            counts.thread_heap,
            counts.largest_thread_evidence,
        )),
        ..PhaseEstimate::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocations_round_to_sixteen_and_add_sixteen() {
        assert_eq!(allocation(0), 0);
        assert_eq!(allocation(1), 32);
        assert_eq!(allocation(16), 32);
        assert_eq!(allocation(17), 48);
        assert_eq!(arc(5), 48);
    }

    #[test]
    fn vectors_cost_three_times_their_elements_and_at_least_the_minimum_capacity() {
        assert_eq!(grown_vec(0, 8), 0);
        assert_eq!(grown_vec(1, 8), 3 * 4 * 8 + 64);
        assert_eq!(grown_vec(100, 8), 3 * 800 + 64);
        assert_eq!(grown_vec(1, 1), 3 * 8 + 64);
        assert_eq!(sized_vec(10, 16), 176);
        assert_eq!(sort_scratch(1, 16), 0);
        assert_eq!(sort_scratch(10, 16), sized_vec(48, 16));
        assert_eq!(sort_scratch(1_000, 16), sized_vec(1_000, 16));
    }

    /// A push site that charges a vector's base at its first push and 3 × each element
    /// covers the vector at every length.
    #[test]
    fn a_vectors_base_and_three_times_its_elements_bound_it() {
        for element in [1, 2, 4, 8, 16, 80, 232, 1024, 1025, 4096] {
            for len in 1..3000 {
                assert!(
                    grown_vec(len, element) <= 3 * len * element + grown_vec_base(element),
                    "{len} × {element}"
                );
            }
            assert_eq!(grown_vec(1, element), 3 * element + grown_vec_base(element));
        }
    }

    #[test]
    fn hash_tables_follow_hashbrown_and_the_per_entry_rule_bounds_them() {
        assert_eq!(buckets(1, 16), 4);
        assert_eq!(buckets(1, 1), 16);
        assert_eq!(buckets(1, 2), 8);
        assert_eq!(buckets(7, 16), 8);
        assert_eq!(buckets(8, 16), 16);
        assert_eq!(buckets(15, 16), 32);
        for entry in [1, 2, 4, 16, 28, 76, 80] {
            let mut previous = 0;
            for entries in 1..5000 {
                let total = hash_table(entries, entry);
                assert!(total >= previous, "monotone at {entries} × {entry}");
                assert!(
                    total <= entries * hash_entry(entry) + hash_base(entry),
                    "{entries} × {entry}: {total}"
                );
                previous = total;
            }
        }
        assert_eq!(hash_with_capacity(1_000, 3, 16), hash_table(1_000, 16));
        assert_eq!(hash_churned(1_000, 16), hash_table(2_000, 16));
    }

    #[test]
    fn btree_entries_bound_the_tree_for_every_size() {
        for (key, value) in [(16, 8), (17, 17), (24, 400), (16, 0)] {
            for entries in 1..2000 {
                assert!(
                    btree_map(entries, key, value)
                        <= entries * btree_entry(key, value) + btree_node(key, value),
                    "{entries} × ({key} + {value})"
                );
                assert!(btree_collected(entries, key, value) >= grown_vec(entries, key + value));
                assert!(
                    btree_bulk(entries, key, value)
                        <= btree_map(entries, key, value) + 3 * btree_node(key, value)
                );
            }
        }
    }

    /// κ is pinned to the current row sizes, so a change to any of these types fails here,
    /// printing every pinned value at once, and has to update the plan's κ table with it.
    #[test]
    fn kappa_is_pinned_to_the_row_sizes() {
        let phases = |structure: RequestStructure| {
            (structure.construction, structure.grouping, structure.finalize, structure.retained)
        };
        let codex = request_structure(Agent::Codex);
        let claude = request_structure(Agent::Claude);
        assert_eq!(
            (
                (sizes::OBSERVATION, sizes::REQUEST, sizes::ID, sizes::KEY_NODE, sizes::EVIDENCE),
                (decoded_record(Agent::Codex), decoded_record(Agent::Claude)),
                phases(codex),
                phases(claude),
                (kappa(Agent::Codex), kappa(Agent::Claude)),
            ),
            (
                (232, 224, 17, 30, 16),
                (240, 552),
                (816, 670, 680, 353),
                (1204, 996, 892, 451),
                (816, 1204)
            )
        );
        for structure in [codex, claude] {
            assert_eq!(
                structure.kappa(),
                structure
                    .construction
                    .max(structure.grouping)
                    .max(structure.finalize)
                    .max(structure.retained)
            );
        }
    }

    /// κ × observations plus [`RECONCILE_RESERVE`] covers the request structure grouping
    /// and finalize charge at their checkpoints before `Order`, and each phase's share of κ
    /// is exactly what that estimate charges per observation, so κ's composition is checked
    /// against the estimates the model harness measures. From `Order`, the largest linked
    /// set's scratch is added: beyond one member's, κ's headroom over grouping covers it
    /// while that set holds up to a fifth of the observations, and the `Order` checkpoint
    /// charges any more. The parts proportional to model and pricing text are not per
    /// record, so κ does not cover them: the checks run with no text, and only `Order`
    /// charges them.
    #[test]
    fn kappa_covers_the_grouping_and_finalize_estimates() {
        for agent in [Agent::Codex, Agent::Claude] {
            let structure = request_structure(agent);
            let kappa = structure.kappa();
            for observations in (0..3_000).chain([1 << 16, 1 << 20, 1 << 30]) {
                let counts = ReconcileCounts {
                    observations,
                    observation_capacity: observations,
                    key_nodes: observations * key_bound(agent),
                    ..ReconcileCounts::default()
                };
                let grouping = grouping_estimate(agent, &counts).kappa;
                let finalize = finalize_estimate(agent, &counts).kappa;
                let case = format!("{agent:?} × {observations}");
                assert!(grouping <= kappa * observations + RECONCILE_RESERVE, "{case}");
                assert!(finalize <= kappa * observations + RECONCILE_RESERVE, "{case}");
                assert!(grouping >= structure.grouping * observations, "{case}");
                assert!(
                    grouping <= structure.grouping * observations + RECONCILE_RESERVE,
                    "{case}"
                );
                assert!(finalize >= structure.finalize * observations, "{case}");
                assert!(
                    finalize <= structure.finalize * observations + RECONCILE_RESERVE,
                    "{case}"
                );
                // Beyond one member's scratch, which the `Order` checkpoint charges.
                let one = group_scratch(agent, 1, 0, 0);
                let order = ReconcileCounts { largest_group: observations / 5, ..counts };
                let grouping = grouping_estimate(agent, &order).kappa;
                assert!(
                    grouping <= kappa * observations + RECONCILE_RESERVE + one,
                    "{case} at Order"
                );
            }
        }
    }

    /// Group scratch is its lists and the largest of its steps, and each part is pinned per
    /// member at 1,000 members: the model harness's one-group inputs bound the whole term,
    /// and its pricing group makes the pricing step necessary, but no realistic input makes
    /// another single step necessary there, because the B-tree and vector rules around it
    /// leave more slack than the step itself.
    #[test]
    fn group_scratch_is_its_lists_and_largest_step() {
        let members = 1_000;
        let per_member = |bytes: u64| bytes / members;
        let parts = |agent: Agent| {
            (
                per_member(group_lists(agent, members)),
                per_member(group_keys(members * key_bound(agent))),
                per_member(group_revisions(members)),
                per_member(group_owners(members)),
                per_member(group_models(members, 0)),
                per_member(group_pricing(members, 0)),
                per_member(group_records(members)),
                per_member(group_fields(agent, members)),
            )
        };
        assert_eq!(
            (parts(Agent::Codex), parts(Agent::Claude)),
            ((40, 86, 24, 191, 93, 183, 48, 0), (134, 255, 24, 191, 93, 183, 48, 68))
        );
        for agent in [Agent::Codex, Agent::Claude] {
            for members in [0, 1, 2, 7, 100, 1_000, 100_000] {
                for text in [0, 10 * members, 1 << 20] {
                    let steps = [
                        group_keys(members * key_bound(agent)),
                        group_revisions(members),
                        group_owners(members),
                        group_models(members, text),
                        group_pricing(members, text),
                        group_records(members),
                        group_fields(agent, members),
                    ];
                    let largest = steps.into_iter().max().unwrap_or(0);
                    let expected =
                        if members == 0 { 0 } else { group_lists(agent, members) + largest };
                    assert_eq!(group_scratch(agent, members, text, text), expected);
                }
            }
        }
    }

    /// Thread reconciliation is the sum of its parts, each pinned at 1,000 threads holding
    /// 1 MiB with at most 64 evidence references each.
    #[test]
    fn thread_reconcile_is_its_parts() {
        let (threads, heap, evidence) = (1_000, 1 << 20, 64);
        let parts = (
            thread_sort(threads),
            thread_maps(threads),
            thread_groups(threads),
            thread_clones(heap),
            thread_merge(evidence),
        );
        assert_eq!(parts, (352_016, 1_390_032, 1_440_032, 2_097_152, 9_712));
        assert_eq!(
            thread_reconcile(threads, heap, evidence),
            parts.0 + parts.1 + parts.2 + parts.3 + parts.4
        );
        assert_eq!(thread_reconcile(0, heap, evidence), 0);
    }

    /// A diagnostic is its row, its detail and its evidence.
    #[test]
    fn diagnostics_are_their_row_detail_and_evidence() {
        assert_eq!(DIAGNOSTIC_ROW, 5 * 80);
        assert_eq!(diagnostic(130, 4), DIAGNOSTIC_ROW + allocation(130) + grown_vec(4, 16));
    }

    /// Every analytical ID displays as [`ID_TEXT`] bytes.
    #[test]
    fn ids_display_as_id_text() {
        for prefix in crate::ledger::identity::IdPrefix::ALL {
            let id =
                IdentityKey::new(prefix, "test", Vec::new()).derive_id().expect("an ID derives");
            assert_eq!(id.to_string().len() as u64, ID_TEXT, "{prefix:?}");
        }
    }

    #[test]
    fn worker_slots_and_the_permit_follow_the_design_terms() {
        assert_eq!(line_need(SLOT_LINE_CAPACITY), 16 << 20);
        // Growth holds the old and new buffers, within the new capacity's need, which
        // also covers the earlier `C + 2 × C′` rule.
        let max_record = ReadOptions::DEFAULT_MAX_RECORD_BYTES as u64;
        let mut capacity = ReadOptions::RETAINED_LINE_CAPACITY as u64;
        while capacity < max_record {
            let next = next_line_capacity(capacity, max_record);
            assert!(line_growth(capacity, max_record) <= line_need(next));
            assert!(capacity + 2 * next <= line_need(next));
            capacity = next;
        }
        assert_eq!(capacity, max_record);
        assert_eq!(QUOTA_COST_PER_TEXT_BYTE, 160);
        assert_eq!(quota_document(QUOTA_DOCUMENT_TEXT), QUOTA_DOCUMENT_ALLOWANCE);
        let plain = worker_slot(false, false);
        let expected_plain = allocation(READ_BUFFER)
            + allocation(READER_STATE)
            + allocation(256 << 10)
            + (16 << 20)
            + (640 << 10)
            + (2 << 20)
            + JOIN_DONE
            + NAME_CACHE
            + PRICING_CACHE;
        assert_eq!(plain, expected_plain);
        assert!((19 << 20..20 << 20).contains(&plain), "{plain}");
        let zstd = worker_slot(true, false) - plain;
        assert_eq!(zstd, ZSTD_DECODER);
        assert!((8 << 20..9 << 20).contains(&zstd), "{zstd}");
        assert_eq!(large_record(4 << 20, 8 << 20, 4 << 10), 0);
        assert_eq!(large_record(8 << 20, 0, 0), 32 << 20);
        assert_eq!(large_record(0, 16 << 20, 0), zstd_stream(16 << 20));
        assert_eq!(large_record(0, 0, 5 << 10), 800 << 10);
        assert_eq!(zstd_stream(1 << 27), (1 << 27) + 3 * (128 << 10) + 64 + ZSTD_CONTEXT);
        assert_eq!(LARGEST_LARGE_RECORD, (256 << 20) + zstd_stream(1 << 27));
    }

    #[test]
    fn phase_estimates_total_their_components() {
        let counts = ReconcileCounts {
            observations: 1_000,
            observation_capacity: 1_000,
            key_nodes: 2_000,
            observation_payload: 4_000,
            largest_group: 3,
            model_text: 30,
            pricing_text: 40,
            limit_rows: 10,
            threads: 4,
            thread_heap: 400,
            largest_thread_evidence: 2,
            links: 0,
            metadata: 2_000,
        };
        for agent in [Agent::Codex, Agent::Claude] {
            for estimate in [grouping_estimate(agent, &counts), finalize_estimate(agent, &counts)] {
                let sum: u64 =
                    Component::ALL.iter().map(|component| estimate.get(*component)).sum();
                assert_eq!(estimate.total(), sum);
            }
        }
        let saturated = ReconcileCounts { observations: u64::MAX, ..counts };
        assert_eq!(grouping_estimate(Agent::Claude, &saturated).total(), u64::MAX);
        assert_eq!(
            query(10, 2, 100).total(),
            BUILTIN_PRICE_TABLE + 10 * 48 + 2 * 1024 + 300 + (64 << 10)
        );
    }
}
