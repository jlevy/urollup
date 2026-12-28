//! The admission model-bound harness (scalable-ingestion plan, "Admission Tests"): a
//! counting global allocator measures live Rust heap and compares it with the cost model
//! of `ledger::admission::model`, and with the ledger of an ingest that charges it.
//!
//! It checks every term against the structure it models:
//!
//! - **Primitives:** vectors, hash maps (inserted, presized and churned), B-trees
//!   (inserted and collected), stable sorts and `Arc` text, at every count up to a few
//!   thousand, growing one structure and checking the running peak, so each check is O(N).
//! - **Structures:** diagnostic compaction, without evidence so the rows and details are
//!   tight and with 64 references so the evidence is, the structures a conflicting key
//!   leaves, an ambiguous request's owners, the request sort, a key derivation, the name
//!   and pricing tables' first nodes, a thread's name and pricing caches, and cold name,
//!   overflow and pricing-context interning.
//! - **Reconciliation:** tight synthetic inputs, one per term, measured between the
//!   [`ReconcileStage`]s where the adapters' checkpoints run, and the whole run against the
//!   larger phase estimate by component. Live heap is tracked at every allocation against
//!   each checkpoint's `E`: grouping without a group's scratch from the start, with the
//!   largest linked set's from `Order`, then finalize; and the pushes reconciliation
//!   reports cover what it pushed.
//! - **Ingests:** each adapter ingests every fixture and generated corpora, and both agents
//!   ingest generated corpora one after the other, at one and eight workers, under a ledger
//!   whose `E` the allocator compares with live heap at every allocation, from before
//!   discovery to the commit: live heap must stay within `E`, plus the Rust heap of the
//!   slots in use while workers decode (read buffers, retained lines, join vectors, caches
//!   and decoder state; thread stacks, zstd's C state and the unused line allowance are left
//!   out). The largest generated corpora make `E` at least ten times that slot term on one
//!   worker.
//! - **`quotaLimits` documents:** Claude's counting visitor's cost covers the heap of each
//!   document it builds, and the densest document of 4 KiB of text fits the slot's
//!   allowance.
//! - **Retained state:** each ingest's ledger, discovery and the session index against
//!   their deep sizes, and the caches a fresh thread that coordinates the ingest keeps
//!   afterwards.
//! - **Query and slots:** query documents and their rendering, each decoder's heap, a long
//!   line's scan, and zstd's context and stream.
//! - **Readers:** lines of 3.9 MiB and 63 MiB parsed by `validate_record` and both
//!   adapters' line parsers, with and without a kept copy, against the line need of
//!   their buffer; a Claude sidecar against the line allowance; and eight workers reading
//!   5 MiB lines, of which the large-record permit lets one buffer past 4 MiB live at once.
//!
//! Each check names its terms. A check fails when measured heap exceeds their sum, and the
//! harness fails unless every term is necessary somewhere: dropping it would make some
//! check fail.
//!
//! It runs without the libtest harness, single-threaded apart from the workers it starts,
//! so no other test's allocations reach the counters; it honors `--list`, name filters,
//! `--exact`, `--skip` and `--ignored`. Its `unsafe` is the allocator below and stays in
//! this binary.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead as _, Write as _};
use std::mem::discriminant;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde_json::json;
use urollup_core::adapters::{Decoding, Ingested, claude_project, codex_rollout};
use urollup_core::ledger::admission::deep_size::DeepSize;
use urollup_core::ledger::admission::model::{
    self, PhaseEstimate, ReconcileCounts, allocation, btree_collected, btree_entry, btree_map,
    btree_node, grown_vec, hash_base, hash_churned, hash_entry, hash_table, hash_with_capacity,
    sort_scratch,
};
use urollup_core::ledger::admission::{HeapMirror, Hold, MemoryAdmission};
use urollup_core::ledger::capacity::ObservationCapacity;
use urollup_core::ledger::diagnostics::{Diagnostic, DiagnosticCode, compact};
use urollup_core::ledger::entities::{
    self as entities, Basis, Counting as RequestCounting, ModelBasis, ModelName, ModelUsage,
    Ownership, Pricing, PricingContext, ProviderLimitObservation, RecordRefs, Request, Requests,
    ServiceTier, Thread, TierBasis,
};
use urollup_core::ledger::identity::{
    AnalyticalId, IdPrefix, IdentityKey, KeyComponent, StoredIdentity,
};
use urollup_core::ledger::linking::LinkGraph;
use urollup_core::ledger::names::{self, Name};
use urollup_core::ledger::reconcile::{
    LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, ReconcileStage,
    RequestObservation, reconcile_with_stages,
};
use urollup_core::ledger::scope::{
    ComponentRole, ComponentSlot, DerivedKey, IdScope, IdentityBasis, KeySpec, artifact_local_key,
};
use urollup_core::ledger::tokens::{self, Measures, TokenMeasures};
use urollup_core::query::{self, QueryMetadata, QuerySource, ResolvedTimeZone};
use urollup_core::selection::{Agent, Scope, SessionIndex};
use urollup_core::sources::evidence::{EvidenceRef, SourceTable};
use urollup_core::sources::manifest::Representation;
use urollup_core::sources::reader::{
    LogicalSource, ReadOptions, RecordDisposition, SourceSpec, decode, read_source,
};
use urollup_core::sources::roots::{Discovery, discover};

/// Live heap by the costing rule, and its peak since the last reset.
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
/// Live heap as requested, without the costing rule, for the report.
static REQUESTED: AtomicU64 = AtomicU64::new(0);
/// The current `E` as a live-heap level, and the most live heap has passed it at any
/// allocation since the last reset.
static LIMIT: AtomicU64 = AtomicU64::new(u64::MAX);
static EXCESS: AtomicU64 = AtomicU64::new(0);
/// Live allocations larger than a worker slot's 4 MiB line buffer, and their most at once
/// since the last reset: what the large-record permit allows one thread at a time.
static LARGE_LIVE: AtomicU64 = AtomicU64::new(0);
static LARGE_PEAK: AtomicU64 = AtomicU64::new(0);

/// Whether an allocation of `size` bytes is larger than a worker slot's line buffer.
fn large(size: usize) -> bool {
    size as u64 > model::SLOT_LINE_CAPACITY
}

/// The costing rule's charge for one allocation of `size` bytes.
fn cost(size: usize) -> u64 {
    allocation(size as u64)
}

/// The ledger of the ingest being tracked, mirrored at every change of `E`.
static MIRROR: HeapMirror = HeapMirror::new();
/// Whether an ingest is tracked: live heap above `LEDGER_BASE` is compared with the
/// mirrored `E`, plus `SLOT_TERM` while its workers decode, at every allocation, and the
/// most it passes them by is kept, apart for decode and for the phases after it.
static TRACKING: AtomicBool = AtomicBool::new(false);
static LEDGER_BASE: AtomicU64 = AtomicU64::new(0);
static SLOT_TERM: AtomicU64 = AtomicU64::new(0);
static DECODE_EXCESS: AtomicU64 = AtomicU64::new(0);
static LATER_EXCESS: AtomicU64 = AtomicU64::new(0);
/// The least that `E` exceeded live heap by at any allocation of a tracked ingest, per
/// phase the mirror reports (`HeapMirror::PHASES`): how much a charge that phase holds
/// must exceed for dropping it to fail the bound.
static PHASE_MARGIN: [AtomicU64; 8] = [const { AtomicU64::new(u64::MAX) }; 8];

fn grow(size: usize) {
    REQUESTED.fetch_add(size as u64, Ordering::Relaxed);
    let live = LIVE.fetch_add(cost(size), Ordering::Relaxed) + cost(size);
    PEAK.fetch_max(live, Ordering::Relaxed);
    let limit = LIMIT.load(Ordering::Relaxed);
    if live > limit {
        EXCESS.fetch_max(live - limit, Ordering::Relaxed);
    }
    if TRACKING.load(Ordering::Relaxed) {
        let decoding = MIRROR.decoding();
        let slots = if decoding { SLOT_TERM.load(Ordering::Relaxed) } else { 0 };
        let limit = LEDGER_BASE.load(Ordering::Relaxed) + MIRROR.heap() + slots;
        if live > limit {
            let excess = if decoding { &DECODE_EXCESS } else { &LATER_EXCESS };
            excess.fetch_max(live - limit, Ordering::Relaxed);
        } else if let Some(margin) = PHASE_MARGIN.get(MIRROR.phase()) {
            margin.fetch_min(limit - live, Ordering::Relaxed);
        }
    }
    if large(size) {
        let large = LARGE_LIVE.fetch_add(1, Ordering::Relaxed) + 1;
        LARGE_PEAK.fetch_max(large, Ordering::Relaxed);
    }
}

fn shrink(size: usize) {
    REQUESTED.fetch_sub(size as u64, Ordering::Relaxed);
    LIVE.fetch_sub(cost(size), Ordering::Relaxed);
    if large(size) {
        LARGE_LIVE.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The system allocator, counting every live allocation.
struct Counting;

// SAFETY: every method forwards its arguments unchanged to `System`, which upholds the
// `GlobalAlloc` contract; the counters are atomics that never touch the allocation.
#[expect(unsafe_code, reason = "a counting allocator for the model-bound harness")]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout contract passes through unchanged.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            grow(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout contract passes through unchanged.
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            grow(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` was allocated by this allocator, so by `System`, with `layout`.
        unsafe { System.dealloc(pointer, layout) };
        shrink(layout.size());
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // Every reallocation, moved or not, counts the new block before the old one is
        // released, as the doubling rule charges it.
        grow(new_size);
        // SAFETY: the caller's contract for `pointer`, `layout` and `new_size` passes
        // through unchanged.
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if moved.is_null() {
            shrink(new_size);
        } else {
            shrink(layout.size());
        }
        moved
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn live() -> u64 {
    LIVE.load(Ordering::Relaxed)
}

/// Heap measured around one operation, above the live heap before it started.
#[derive(Clone, Copy, Debug)]
struct Measured {
    /// The peak while it ran, by the costing rule.
    peak: u64,
    /// What it left allocated, by the costing rule.
    retained: u64,
    /// What it left allocated, as requested.
    retained_requested: u64,
}

fn measure<T>(operation: impl FnOnce() -> T) -> (T, Measured) {
    let start = live();
    let start_requested = REQUESTED.load(Ordering::Relaxed);
    PEAK.store(start, Ordering::Relaxed);
    let value = operation();
    let measured = Measured {
        peak: PEAK.load(Ordering::Relaxed).saturating_sub(start),
        retained: live().saturating_sub(start),
        retained_requested: REQUESTED.load(Ordering::Relaxed).saturating_sub(start_requested),
    };
    (value, measured)
}

/// A named model term and its bytes in one check.
type Term = (&'static str, u64);

/// Comparisons of measured heap with the model, the failures among them, and whether
/// each term is necessary somewhere.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    violations: Vec<String>,
    necessary: BTreeMap<&'static str, bool>,
}

impl Report {
    /// Records a bound: `measured` must not exceed the sum of `terms`. A term is
    /// necessary in this check when `measured` exceeds the sum without it.
    fn bound(&mut self, check: &str, case: &str, measured: u64, terms: &[Term]) {
        self.bound_beside(check, case, measured, terms, 0);
    }

    /// Records a bound on an aggregate, such as a deep size or a phase total, whose parts
    /// are model terms checked by other checks, so it names no term of its own.
    fn bound_total(&mut self, check: &str, case: &str, measured: u64, estimate: u64) {
        self.bound_beside(check, case, measured, &[], estimate);
    }

    /// [`Report::bound`], with `beside` bytes that are not a model term, such as an exact
    /// deep size, held beside the terms.
    fn bound_beside(
        &mut self,
        check: &str,
        case: &str,
        measured: u64,
        terms: &[Term],
        beside: u64,
    ) {
        let total = terms.iter().fold(beside, |total, (_, bytes)| total.saturating_add(*bytes));
        let verdict = if measured <= total { "ok" } else { "VIOLATION" };
        let necessary: Vec<&str> = terms
            .iter()
            .filter(|(_, bytes)| measured > total.saturating_sub(*bytes))
            .map(|(name, _)| *name)
            .collect();
        for (name, _) in terms {
            let entry = self.necessary.entry(name).or_insert(false);
            *entry |= necessary.contains(name);
        }
        self.lines.push(format!(
            "{verdict:9} {check:20} {case:40} measured {measured:>11} estimate {total:>11} ({}) needs {}",
            ratio(measured, total),
            if necessary.is_empty() { "-".to_owned() } else { necessary.join(" ") },
        ));
        if measured > total {
            self.violations.push(format!("{check} {case}: {measured} > {total}"));
        }
    }

    /// Records a measurement the model does not bound yet.
    fn note(&mut self, check: &str, case: &str, text: impl AsRef<str>) {
        self.lines.push(format!("{:9} {check:20} {case:40} {}", "report", text.as_ref()));
    }

    /// Fails each term no check needs: dropping it would go undetected.
    fn require_necessary_terms(&mut self) {
        let unneeded: Vec<&str> =
            self.necessary.iter().filter(|(_, needed)| !**needed).map(|(name, _)| *name).collect();
        for name in unneeded {
            self.violations.push(format!("dropping the {name} term fails no check"));
        }
    }
}

fn ratio(measured: u64, estimate: u64) -> String {
    if estimate == 0 {
        return "no estimate".to_owned();
    }
    let percent = u128::from(measured) * 100 / u128::from(estimate);
    format!("{percent}%")
}

/// Whether the arguments cargo passes select this binary's one test, `memory_model`, as
/// libtest would; `--list` prints it and runs nothing.
fn selected(arguments: &[String]) -> bool {
    const NAME: &str = "memory_model";
    let mut filters = Vec::new();
    let mut skips = Vec::new();
    let (mut exact, mut list, mut ignored) = (false, false, false);
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--list" => list = true,
            "--exact" => exact = true,
            "--ignored" => ignored = true,
            "--skip" => skips.extend(arguments.next()),
            "--test-threads" | "--format" | "--color" | "--logfile" | "-Z" => {
                arguments.next();
            }
            flag if flag.starts_with('-') => {}
            filter => filters.push(filter),
        }
    }
    let matches = |filter: &str| if exact { filter == NAME } else { NAME.contains(filter) };
    let chosen = !ignored
        && (filters.is_empty() || filters.iter().any(|filter| matches(filter)))
        && !skips.iter().any(|skip| matches(skip));
    if list {
        if chosen {
            println!("{NAME}: test");
        }
        return false;
    }
    chosen
}

fn fixtures(dialect: &str) -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(dialect);
    let mut cases: Vec<PathBuf> = fs::read_dir(root)
        .expect("the fixture directory is readable")
        .map(|entry| entry.expect("the fixture entry is readable").path())
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    cases
}

fn workers(count: usize) -> NonZeroUsize {
    NonZeroUsize::new(count).expect("worker counts are positive")
}

fn roots(agent: Agent, root: &Path) -> Vec<PathBuf> {
    match agent {
        Agent::Codex => codex_rollout::rollout_roots(&[root.to_owned()]),
        Agent::Antigravity => {
            urollup_core::adapters::antigravity::transcript_roots(&[root.to_owned()])
        }
        Agent::Claude | Agent::Pi => vec![root.to_owned()],
    }
}

fn ingest(agent: Agent, root: &Path, count: usize) -> Ingested {
    let discovery = discover(&roots(agent, root));
    match agent {
        Agent::Claude => {
            claude_project::ingest_discovery_with_workers(discovery, true, workers(count))
        }
        Agent::Codex => {
            codex_rollout::ingest_discovery_with_workers(discovery, true, workers(count))
        }
        Agent::Antigravity => {
            let discovery = urollup_core::adapters::antigravity::filter_discovery(discovery);
            let admission = MemoryAdmission::unlimited();
            let slot = urollup_core::adapters::worker_slot(&[&discovery]);
            urollup_core::adapters::antigravity::ingest_discovery_with_admission(
                discovery,
                &[root.to_owned()],
                true,
                &Decoding::new(&admission, workers(count), slot),
            )
        }
        Agent::Pi => unreachable!("Pi has no adapter"),
    }
    .expect("the corpus ingests")
}

/// An ingest under a ledger the allocator tracks, and the most live heap passed `E`.
struct Tracked {
    ingested: Ingested,
    /// While workers decode, above `E` plus the slots' Rust heap.
    decode_excess: u64,
    /// From the construction checkpoint to the commit, above `E`.
    later_excess: u64,
    /// The least `E` exceeded live heap by in each phase, by name.
    margins: Vec<(&'static str, u64)>,
    /// The largest `E`.
    largest: u64,
    /// The slots' Rust heap.
    slot_term: u64,
}

/// The Rust heap of one worker slot (scalable-ingestion plan, "Admission Tests"): its
/// read buffer and boxed reader, its retained line, its join `done` vector, its name and
/// pricing caches, and gzip's state or zstd's input buffer when discovery found such a
/// source. Thread stacks, zstd's C state and the unused line allowance are left out.
fn slot_heap(discovery: &Discovery) -> u64 {
    let has = |representation: Representation| {
        discovery
            .sources
            .iter()
            .any(|source| source.files.files().any(|(_, held)| held == representation))
    };
    allocation(model::READ_BUFFER)
        + allocation(model::READER_STATE)
        + allocation(ReadOptions::RETAINED_LINE_CAPACITY as u64)
        + model::JOIN_DONE
        + model::NAME_CACHE
        + model::PRICING_CACHE
        + if has(Representation::Gzip) { model::GZIP_DECODER } else { 0 }
        + if has(Representation::Zstd) { allocation(model::ZSTD_INPUT_BUFFER) } else { 0 }
}

/// The ledger's own copy of its holds, which each transition makes: one B-tree node,
/// part of the baseline rather than of `E`.
const LEDGER_HOLDS: u64 = 1024;

/// Discovers and ingests `roots` on `count` workers under a ledger whose `E` the
/// allocator compares with live heap above the level before discovery, at every
/// allocation: the discovery is held as its metadata, and while workers decode the
/// slots' Rust heap is added. Slots charge nothing to this ledger (`b` is 0), so `E` is
/// the modeled heap alone.
fn ingest_tracked(agent: Agent, roots: &[PathBuf], count: usize) -> Tracked {
    let start = live();
    let raw = discover(roots);
    let discovery = match agent {
        Agent::Antigravity => urollup_core::adapters::antigravity::filter_discovery(raw),
        Agent::Codex | Agent::Claude | Agent::Pi => raw,
    };
    let hold = match agent {
        Agent::Codex => codex_rollout::discovery_heap(&discovery),
        Agent::Claude | Agent::Antigravity | Agent::Pi => discovery.heap(),
    };
    let slot_term = slot_heap(&discovery) * count.min(discovery.sources.len()).max(1) as u64;
    let admission = MemoryAdmission::unlimited().with_heap_mirror(&MIRROR);
    admission.hold(&[(Hold::Discovery(agent), hold)]).expect("an unlimited ledger holds");
    LEDGER_BASE.store(start + LEDGER_HOLDS, Ordering::Relaxed);
    SLOT_TERM.store(slot_term, Ordering::Relaxed);
    DECODE_EXCESS.store(0, Ordering::Relaxed);
    LATER_EXCESS.store(0, Ordering::Relaxed);
    for margin in &PHASE_MARGIN {
        margin.store(u64::MAX, Ordering::Relaxed);
    }
    TRACKING.store(true, Ordering::Relaxed);
    let decoding = Decoding::new(&admission, workers(count), 0);
    let ingested = match agent {
        Agent::Claude => {
            claude_project::ingest_discovery_with_admission(discovery, true, &decoding)
        }
        Agent::Codex => codex_rollout::ingest_discovery_with_admission(discovery, true, &decoding),
        Agent::Antigravity => urollup_core::adapters::antigravity::ingest_discovery_with_admission(
            discovery, roots, true, &decoding,
        ),
        Agent::Pi => unreachable!("Pi has no adapter"),
    }
    .expect("the corpus ingests");
    TRACKING.store(false, Ordering::Relaxed);
    Tracked {
        ingested,
        decode_excess: DECODE_EXCESS.load(Ordering::Relaxed),
        later_excess: LATER_EXCESS.load(Ordering::Relaxed),
        margins: phase_margins(),
        largest: admission.largest(),
        slot_term,
    }
}

/// The closest approach of live heap to `E` in each phase a tracked ingest reached.
fn phase_margins() -> Vec<(&'static str, u64)> {
    HeapMirror::PHASES
        .iter()
        .zip(&PHASE_MARGIN)
        .map(|(name, margin)| (*name, margin.load(Ordering::Relaxed)))
        .filter(|(_, margin)| *margin != u64::MAX)
        .collect()
}

/// The model's charge for every process intern so far: names, overflow patterns and
/// pricing contexts.
fn interns() -> u64 {
    names::interned_bytes() + tokens::overflow_interned_bytes() + entities::interned_pricing_bytes()
}

/// Interns names, overflow patterns and pricing contexts that no earlier code interned, so
/// the table bases and this thread's caches are charged where they are allocated. It must
/// run first.
fn check_cold_interns(report: &mut Report) {
    let texts: Vec<String> = (0..1_000).map(|index| format!("cold-name-{index:05}")).collect();
    let charged_before = names::interned_bytes();
    let ((), first) = measure(|| {
        Name::new(&texts[0]);
    });
    let first_charge = names::interned_bytes() - charged_before;
    report.bound(
        "intern cold",
        "first name",
        first.retained,
        &[("name_intern", first_charge), ("NAME_CACHE", model::NAME_CACHE)],
    );
    let charged_before = names::interned_bytes();
    let ((), rest) = measure(|| {
        for text in &texts[1..] {
            Name::new(text);
        }
    });
    report.bound(
        "intern cold",
        "999 more names",
        rest.retained,
        &[("name_intern", names::interned_bytes() - charged_before)],
    );
    let overflow = |index: u64| TokenMeasures {
        uncached_input: Some(u64::from(u32::MAX) + 1 + index),
        ..TokenMeasures::default()
    };
    let charged_before = tokens::overflow_interned_bytes();
    let ((), first) = measure(|| {
        // Converting a counter past `u32::MAX` interns its pattern.
        let _interned = Measures::from(overflow(0));
    });
    report.bound(
        "intern cold",
        "first overflow pattern",
        first.retained,
        &[
            ("overflow_intern", model::overflow_intern()),
            (
                "OVERFLOW_TABLE_BASE",
                tokens::overflow_interned_bytes() - charged_before - model::overflow_intern(),
            ),
        ],
    );
    let charged_before = tokens::overflow_interned_bytes();
    let ((), rest) = measure(|| {
        for index in 1..1_000 {
            let _interned = Measures::from(overflow(index));
        }
    });
    report.bound(
        "intern cold",
        "999 more patterns",
        rest.retained,
        &[("overflow_intern", tokens::overflow_interned_bytes() - charged_before)],
    );
    // Contexts whose names are interned before any measured window.
    let contexts: Vec<PricingContext> = (0..1_000)
        .map(|index| PricingContext {
            provider: Some(Name::new(&format!("cold-provider-{index:05}"))),
            ..PricingContext::default()
        })
        .collect();
    let charged_before = entities::interned_pricing_bytes();
    let ((), first) = measure(|| {
        Pricing::new(contexts[0].clone());
    });
    report.bound(
        "intern cold",
        "first pricing context",
        first.retained,
        &[
            ("pricing_intern", model::pricing_intern()),
            (
                "PRICING_TABLE_BASE",
                entities::interned_pricing_bytes() - charged_before - model::pricing_intern(),
            ),
            ("PRICING_CACHE", model::PRICING_CACHE),
        ],
    );
    let charged_before = entities::interned_pricing_bytes();
    let ((), rest) = measure(|| {
        for context in &contexts[1..] {
            Pricing::new(context.clone());
        }
    });
    report.bound(
        "intern cold",
        "999 more pricing contexts",
        rest.retained,
        &[("pricing_intern", entities::interned_pricing_bytes() - charged_before)],
    );
}

/// The name and pricing tables' first nodes, and a fresh thread's name and pricing caches.
fn check_name_structures(report: &mut Report) {
    let name = Name::new("cold-name-00000");
    let (map, measured) = measure(|| {
        let mut map: BTreeMap<&'static str, Name> = BTreeMap::new();
        map.insert("text", name);
        map
    });
    drop(map);
    report.bound(
        "name table",
        "first node",
        measured.peak,
        &[("NAME_TABLE_BASE", model::NAME_TABLE_BASE)],
    );
    // Inside a fresh thread, interning an existing name allocates only the thread's cache
    // and its destructor's registration.
    let cache = std::thread::spawn(move || {
        let before = live();
        Name::new("cold-name-00001");
        live().saturating_sub(before)
    })
    .join()
    .expect("the thread runs");
    report.bound("name cache", "fresh thread", cache, &[("NAME_CACHE", model::NAME_CACHE)]);
    let context = Pricing::new(PricingContext {
        provider: Some(Name::new("cold-provider-00000")),
        ..PricingContext::default()
    });
    let (set, measured) = measure(|| {
        let mut set: BTreeSet<&'static PricingContext> = BTreeSet::new();
        set.insert(context.context());
        set
    });
    drop(set);
    report.bound(
        "pricing table",
        "first node",
        measured.peak,
        &[("PRICING_TABLE_BASE", model::PRICING_TABLE_BASE)],
    );
    // Inside a fresh thread whose name cache exists, interning an existing context
    // allocates only the thread's pricing cache.
    let cache = std::thread::spawn(move || {
        Name::new("cold-name-00001");
        let before = live();
        Pricing::new(context.context().clone());
        live().saturating_sub(before)
    })
    .join()
    .expect("the thread runs");
    report.bound(
        "pricing cache",
        "fresh thread",
        cache,
        &[("PRICING_CACHE", model::PRICING_CACHE)],
    );
}

/// The running peak above `start`, after each step of a growing structure.
fn running_peak(start: u64) -> u64 {
    PEAK.load(Ordering::Relaxed).saturating_sub(start)
}

/// A distinct `S`-byte value for `index`.
fn bytes<const S: usize>(index: usize) -> [u8; S] {
    let mut value = [0_u8; S];
    for (slot, byte) in value.iter_mut().zip(index.to_le_bytes()) {
        *slot = byte;
    }
    value
}

/// The largest of each check's measured over estimate, across every count, as one line.
struct Worst {
    measured: u64,
    estimate: u64,
}

impl Worst {
    fn new() -> Self {
        Self { measured: 0, estimate: 1 }
    }

    /// Keeps the count whose measured bytes come closest to, or pass, the estimate.
    fn keep(&mut self, measured: u64, estimate: u64) {
        if u128::from(measured) * u128::from(self.estimate)
            > u128::from(self.measured) * u128::from(estimate)
        {
            *self = Self { measured, estimate };
        }
    }
}

fn check_vec<const S: usize>(report: &mut Report, count: usize) {
    let mut grown = Worst::new();
    let start = live();
    PEAK.store(start, Ordering::Relaxed);
    let mut items: Vec<[u8; S]> = Vec::new();
    for length in 1..=count {
        items.push(bytes::<S>(length));
        grown.keep(running_peak(start), grown_vec(length as u64, S as u64));
    }
    drop(items);
    let mut shrunk = Worst::new();
    for length in (1..=count).filter(|length| length.is_power_of_two() || length % 97 == 0) {
        let start = live();
        PEAK.store(start, Ordering::Relaxed);
        let mut items: Vec<[u8; S]> = Vec::new();
        for index in 0..=length {
            items.push(bytes::<S>(index));
        }
        items.pop();
        items.shrink_to_fit();
        shrunk.keep(running_peak(start), grown_vec(length as u64, S as u64));
    }
    let case = format!("{S} B × 1..{count}");
    report.bound("vec push", &case, grown.measured, &[("grown_vec", grown.estimate)]);
    report.bound("vec shrink", &case, shrunk.measured, &[("grown_vec", shrunk.estimate)]);
}

fn check_hash<const S: usize>(report: &mut Report, count: usize) {
    let entry = S as u64;
    let mut table = Worst::new();
    let mut rule = Worst::new();
    let start = live();
    PEAK.store(start, Ordering::Relaxed);
    let mut set: HashSet<[u8; S]> = HashSet::new();
    for index in 0..count {
        if !set.insert(bytes::<S>(index)) {
            break;
        }
        let entries = set.len() as u64;
        table.keep(running_peak(start), hash_table(entries, entry));
        rule.keep(running_peak(start), entries * hash_entry(entry) + hash_base(entry));
    }
    drop(set);
    let case = format!("{S} B × 1..{count}");
    report.bound("hash insert", &case, table.measured, &[("hash_table", table.estimate)]);
    report.bound("hash rule", &case, rule.measured, &[("hash_entry+hash_base", rule.estimate)]);
    let capacity = count.min(1 << (8 * S.min(3)));
    let (set, presized) = measure(|| HashSet::<[u8; S]>::with_capacity(capacity));
    drop(set);
    report.bound(
        "hash presized",
        &format!("{S} B, capacity {capacity}"),
        presized.peak,
        &[("hash_with_capacity", hash_with_capacity(capacity as u64, 0, entry))],
    );
}

fn check_hash_churn<const S: usize>(report: &mut Report, live_entries: usize, churn: usize) {
    let ((), measured) = measure(|| {
        let mut set: HashSet<[u8; S]> = (0..live_entries).map(bytes::<S>).collect();
        for index in 0..churn {
            set.remove(&bytes::<S>(index));
            set.insert(bytes::<S>(live_entries + index));
        }
    });
    report.bound(
        "hash churn",
        &format!("{S} B, {live_entries} live, {churn} churned"),
        measured.peak,
        &[("hash_churned", hash_churned(live_entries as u64, S as u64))],
    );
}

/// A deterministic shuffle of `0..count`.
fn shuffled(count: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).collect();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for index in (1..count).rev() {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let other = usize::try_from(state >> 33).expect("fits") % (index + 1);
        order.swap(index, other);
    }
    order
}

fn check_btree<const K: usize>(report: &mut Report, count: usize) {
    let (key, value) = (K as u64, size_of::<u64>() as u64);
    let order = shuffled(count);
    let mut inserted = Worst::new();
    let mut rule = Worst::new();
    let start = live();
    PEAK.store(start, Ordering::Relaxed);
    let mut map: BTreeMap<[u8; K], u64> = BTreeMap::new();
    for (entries, index) in order.iter().enumerate() {
        map.insert(bytes::<K>(*index), 0);
        let entries = entries as u64 + 1;
        inserted.keep(running_peak(start), btree_map(entries, key, value));
        rule.keep(running_peak(start), entries * btree_entry(key, value) + btree_node(key, value));
    }
    drop(map);
    let case = format!("{K} B keys × 1..{count}");
    report.bound("btree insert", &case, inserted.measured, &[("btree_map", inserted.estimate)]);
    report.bound("btree rule", &case, rule.measured, &[("btree_entry", rule.estimate)]);
    let mut collected = Worst::new();
    for entries in (1..=count).filter(|entries| *entries < 64 || entries.is_power_of_two()) {
        let keys: Vec<[u8; K]> = shuffled(entries).into_iter().map(bytes::<K>).collect();
        let (set, measured) =
            measure(|| keys.iter().copied().filter(|_| true).collect::<BTreeSet<[u8; K]>>());
        drop(set);
        collected.keep(measured.peak, btree_collected(entries as u64, key, 0));
    }
    report.bound(
        "btree collect",
        &case,
        collected.measured,
        &[("btree_collected", collected.estimate)],
    );
}

#[expect(clippy::stable_sort_primitive, reason = "the check measures the stable sort's scratch")]
fn check_sort<const S: usize>(report: &mut Report, count: usize) {
    let mut sorted = Worst::new();
    for length in
        (2..=count).filter(|length| *length < 100 || length.is_power_of_two() || length % 1000 == 0)
    {
        let mut items: Vec<[u8; S]> = shuffled(length).into_iter().map(bytes::<S>).collect();
        let ((), measured) = measure(|| items.sort());
        sorted.keep(measured.peak, sort_scratch(length as u64, S as u64));
    }
    report.bound(
        "stable sort",
        &format!("{S} B × 2..{count}"),
        sorted.measured,
        &[("sort_scratch", sorted.estimate)],
    );
}

fn check_primitives(report: &mut Report) {
    check_vec::<1>(report, 3_000);
    check_vec::<8>(report, 3_000);
    check_vec::<16>(report, 3_000);
    check_vec::<24>(report, 3_000);
    check_vec::<216>(report, 3_000);
    check_vec::<1_024>(report, 1_000);
    check_vec::<1_025>(report, 1_000);
    check_hash::<1>(report, 256);
    check_hash::<2>(report, 3_000);
    check_hash::<4>(report, 3_000);
    check_hash::<16>(report, 3_000);
    check_hash::<28>(report, 3_000);
    check_hash::<80>(report, 3_000);
    check_hash_churn::<16>(report, 1_000, 20_000);
    check_hash_churn::<80>(report, 1_000, 20_000);
    check_btree::<16>(report, 2_000);
    check_btree::<17>(report, 2_000);
    check_btree::<24>(report, 2_000);
    check_sort::<16>(report, 8_000);
    check_sort::<80>(report, 8_000);
    check_sort::<400>(report, 4_000);
    let text = "x".repeat(1_000);
    let (arc, measured) = measure(|| Arc::<str>::from(text.as_str()));
    drop(arc);
    report.bound("arc text", "1,000 bytes", measured.peak, &[("arc", model::arc(1_000))]);
}

fn id(prefix: IdPrefix, kind: &str, index: usize) -> AnalyticalId {
    IdentityKey::new(prefix, kind, vec![KeyComponent::Integer(i64::try_from(index).expect("fits"))])
        .derive_id()
        .expect("an ID derives")
}

/// Composite terms, each against the real structure it models.
fn check_structures(report: &mut Report) {
    // Diagnostic compaction: distinct subjects, so nothing merges, from a vector of twice
    // the rows, its worst case. Without evidence the rows and details are each tight; with
    // 64 references each, the evidence is.
    let count = 1_025;
    let subjects: Vec<AnalyticalId> =
        (0..count).map(|index| id(IdPrefix::Request, "diag", index)).collect();
    for (case, references) in [("1,025 compacted", 0), ("1,025 compacted, 64 references", 64)] {
        let ((details, evidence), measured) = measure(|| {
            let mut diagnostics = Vec::with_capacity(2 * count);
            let (mut details, mut evidence) = (0, 0);
            for (index, subject) in subjects.iter().enumerate() {
                let detail = format!("observations sharing a key disagree on {index}");
                let cited = (0..references)
                    .map(|offset| EvidenceRef::new(0, offset * 1_000 + index as u64, 10));
                let diagnostic = Diagnostic::new(
                    DiagnosticCode::ConflictingSharedKey,
                    Some(subject.clone()),
                    cited,
                    detail,
                );
                details += model::diagnostic_detail(diagnostic.detail.capacity() as u64);
                evidence += model::diagnostic_evidence(diagnostic.evidence.len() as u64);
                diagnostics.push(diagnostic);
            }
            drop(compact(diagnostics));
            (details, evidence)
        });
        report.bound(
            "diagnostics",
            case,
            measured.peak,
            &[
                ("DIAGNOSTIC_ROW", count as u64 * model::DIAGNOSTIC_ROW),
                ("diagnostic_detail", details),
                ("diagnostic_evidence", evidence),
            ],
        );
    }

    // A conflicting key's candidate graph, candidate sets and components, for 500 keys of
    // 2 to 4 parts.
    let (parts, measured) = measure(|| {
        let mut graph = LinkGraph::new();
        let mut parts = 0;
        let mut charge = 0;
        for key in 0..500 {
            let width = 2 + key % 3;
            let ids: Vec<AnalyticalId> =
                (0..width).map(|part| id(IdPrefix::Request, "part", key * 8 + part)).collect();
            for pair in ids.windows(2) {
                graph.link(&pair[0], &pair[1]);
            }
            parts += width;
            charge += model::conflicting_key(width as u64);
        }
        let sets: Vec<BTreeSet<AnalyticalId>> = graph.components().into_values().collect();
        drop(sets);
        drop(graph);
        (parts, charge)
    });
    report.bound(
        "conflicting keys",
        &format!("500 keys, {} parts", parts.0),
        measured.peak,
        &[("conflicting_key", parts.1)],
    );

    // An ambiguous request's candidate owners.
    let owners: Vec<AnalyticalId> =
        (0..64).map(|index| id(IdPrefix::Thread, "owner", index)).collect();
    let ((), inserted) = measure(|| {
        let mut set = BTreeSet::new();
        for owner in &owners {
            set.insert(owner.clone());
        }
    });
    report.bound(
        "ambiguous owners",
        "64 candidates",
        inserted.peak,
        &[("ambiguous_owners", model::ambiguous_owners(64))],
    );

    // The request sort: requests as reconcile presizes them, in reverse ID order.
    let count = 8_000;
    let mut rows = Vec::with_capacity(count + count / 32);
    for index in (0..count).rev() {
        rows.push(Request {
            id: id(IdPrefix::Request, "sort", index),
            basis: IdentityBasis::Native,
            aliases: Box::new([]),
            ownership: Ownership::Unknown,
            first_seen: None,
            last_seen: None,
            model: None,
            effort: None,
            pricing: None,
            usage: None,
            records: RecordRefs::Empty,
            originals: 0,
            counting: RequestCounting::Counted,
        });
    }
    let mut spare = Vec::with_capacity(2 * count);
    spare.extend(rows.iter().cloned());
    let (requests, measured) = measure(|| Requests::from_unsorted(rows));
    drop(requests);
    report.bound(
        "request sort",
        "8,000 requests, presized",
        measured.peak,
        &[("request_sort", model::request_sort(count as u64))],
    );
    // With more than 1/16 spare capacity, the sort also shrinks the vector.
    let (requests, measured) = measure(|| Requests::from_unsorted(spare));
    drop(requests);
    report.bound(
        "request sort",
        "8,000 requests, shrunk",
        measured.peak,
        &[("request_sort", model::request_sort(count as u64))],
    );

    // One artifact-local key's derivation.
    let source = id(IdPrefix::Source, "source", 7);
    let (_key, measured) = measure(|| {
        artifact_local_key(IdPrefix::Request, &source, 123_456)
            .expect("a small offset")
            .derive()
            .expect("the key derives")
    });
    report.bound(
        "key derivation",
        "artifact-local",
        measured.peak,
        &[("KEY_DERIVATION", model::KEY_DERIVATION)],
    );
}

const SYNTHETIC_RESPONSE: KeySpec = KeySpec {
    prefix: IdPrefix::Request,
    kind: "provider-response",
    precedence: 0,
    basis: IdentityBasis::Native,
    scope: IdScope::Provider,
    slots: &[
        ComponentSlot::required("provider", ComponentRole::Namespace),
        ComponentSlot::required("native_id", ComponentRole::NativeId),
    ],
};

const SYNTHETIC_REQUEST: KeySpec =
    KeySpec { kind: "provider-request", precedence: 1, ..SYNTHETIC_RESPONSE };

fn key(spec: &KeySpec, id: &str) -> DerivedKey {
    spec.key(vec![KeyComponent::text("synthetic"), KeyComponent::text(id)])
        .expect("a synthetic key is valid")
        .derive()
        .expect("a synthetic key derives")
}

fn stored_thread(name: &str) -> StoredIdentity {
    StoredIdentity::derive(IdentityKey::new(
        IdPrefix::Thread,
        "test-thread",
        vec![KeyComponent::text(name)],
    ))
    .expect("a thread identity derives")
}

/// A synthetic reconciliation input, each shaped so that one term dominates.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// One distinct key each: the request vector dominates grouping.
    CodexSingles,
    /// Pairs share a key: requests hold two records each.
    CodexPairs,
    /// No keys: each observation gets its artifact-local key.
    CodexKeyless,
    /// Every observation shares one key: one group, whose scratch dominates.
    OneGroup,
    /// One group whose members each have their own proven owner and served model, so its
    /// owner and model sets fill and their details list every member.
    OneGroupConflicts,
    /// One group whose originals each record their own provider, service tier, speed and
    /// geography, so the pricing merge's sets fill and its conflicts list every member's.
    OneGroupPricing,
    /// Two distinct keys and the model invariant each: two key-graph nodes and an alias.
    ClaudeSingles,
    /// Pairs share both keys and disagree on the model: every pair splits.
    ClaudeSplits,
    /// Block records of three, a seventh of them splitting, with per-model usage and copies.
    ClaudeBlocks,
    /// Eight per-model usage components each: payloads dominate.
    PayloadHeavy,
    /// One thread per observation: thread reconciliation dominates.
    ManyThreads,
    /// One thread per observation, each citing 256 records as a Claude session thread
    /// does: the threads' heap and its copies dominate.
    HeavyThreads,
    /// Two limit observations per observation.
    Limits,
}

impl Shape {
    const ALL: [Self; 13] = [
        Self::CodexSingles,
        Self::CodexPairs,
        Self::CodexKeyless,
        Self::OneGroup,
        Self::OneGroupConflicts,
        Self::OneGroupPricing,
        Self::ClaudeSingles,
        Self::ClaudeSplits,
        Self::ClaudeBlocks,
        Self::PayloadHeavy,
        Self::ManyThreads,
        Self::HeavyThreads,
        Self::Limits,
    ];

    fn agent(self) -> Agent {
        match self {
            Self::ClaudeSingles | Self::ClaudeSplits | Self::ClaudeBlocks | Self::PayloadHeavy => {
                Agent::Claude
            }
            Self::CodexSingles
            | Self::CodexPairs
            | Self::CodexKeyless
            | Self::OneGroup
            | Self::OneGroupConflicts
            | Self::OneGroupPricing
            | Self::ManyThreads
            | Self::HeavyThreads
            | Self::Limits => Agent::Codex,
        }
    }
}

fn synthetic_thread(index: usize, evidence: usize) -> Thread {
    Thread {
        identity: stored_thread(&format!("thread-{index}")),
        basis: IdentityBasis::Native,
        aliases: Vec::new(),
        native_key: [("session_id".to_owned(), format!("thread-{index}"))].into_iter().collect(),
        source: Basis::Observed("cli".to_owned()),
        initiator: Basis::Unknown,
        purpose: Basis::Unknown,
        execution_environment: Basis::Observed("local".to_owned()),
        project: Basis::Inferred("project".to_owned()),
        account: Basis::Unknown,
        evidence: (0..evidence.max(1))
            .map(|record| {
                EvidenceRef::new(u32::try_from(index % 8).expect("fits"), record as u64 * 100, 10)
            })
            .collect(),
    }
}

fn synthetic_input(shape: Shape, observations: usize) -> ReconcileInput {
    let sources: Vec<AnalyticalId> =
        (0..8).map(|index| id(IdPrefix::Source, "test-source", index)).collect();
    let thread_count =
        if matches!(shape, Shape::ManyThreads | Shape::HeavyThreads) { observations } else { 4 };
    let evidence = if matches!(shape, Shape::HeavyThreads) { 256 } else { 1 };
    let threads: Vec<Thread> =
        (0..thread_count).map(|index| synthetic_thread(index, evidence)).collect();
    let models = [Name::new("model-a"), Name::new("model-b")];
    let mut requests = Vec::with_capacity(observations);
    let mut limit_observations = Vec::new();
    for index in 0..observations {
        let source = u32::try_from(index % 8).expect("eight sources");
        let evidence = EvidenceRef::new(source, index as u64 * 100, 50);
        let mut observation = RequestObservation::new(evidence);
        let thread = &threads[index % thread_count].identity.id;
        observation.owner = OwnerEvidence::Proven(thread.clone());
        let usage = TokenMeasures {
            uncached_input: Some(index as u64),
            output: Some(7),
            ..TokenMeasures::default()
        };
        observation.usage = Some(usage.into());
        observation.timestamp = Some(
            jiff::Timestamp::from_second(1_780_000_000 + i64::try_from(index).expect("small"))
                .expect("time")
                .into(),
        );
        let served = |model: Name| Some(ModelName { name: model, basis: ModelBasis::Served });
        match shape {
            Shape::CodexSingles | Shape::ManyThreads | Shape::HeavyThreads | Shape::Limits => {
                observation.keys.push(key(&SYNTHETIC_RESPONSE, &format!("resp-{index}")));
            }
            Shape::CodexPairs => {
                observation.keys.push(key(&SYNTHETIC_RESPONSE, &format!("resp-{}", index / 2)));
            }
            Shape::CodexKeyless => {}
            Shape::OneGroup => {
                // Without owners or disagreeing usage, the group pushes no diagnostic, so
                // its scratch stands alone.
                observation.owner = OwnerEvidence::None;
                observation.usage = Some(
                    TokenMeasures {
                        uncached_input: Some(100),
                        output: Some(7),
                        ..TokenMeasures::default()
                    }
                    .into(),
                );
                observation.keys.push(key(&SYNTHETIC_RESPONSE, "resp-all"));
            }
            Shape::OneGroupConflicts => {
                observation.owner = OwnerEvidence::Proven(id(IdPrefix::Thread, "owner", index));
                observation.model = served(Name::new(&format!("model-{index}")));
                observation.keys.push(key(&SYNTHETIC_RESPONSE, "resp-all"));
            }
            Shape::OneGroupPricing => {
                // Without owners, as in `OneGroup`, so the pricing merge's scratch is the
                // largest step.
                observation.owner = OwnerEvidence::None;
                observation.keys.push(key(&SYNTHETIC_RESPONSE, "resp-all"));
                let name = |dimension: &str| Name::new(&format!("{dimension}-{index:024}"));
                observation.pricing = Some(Pricing::new(PricingContext {
                    provider: Some(name("provider")),
                    billing_channel: Some(name("channel")),
                    service_tier: Some(ServiceTier {
                        name: name("tier"),
                        basis: TierBasis::Request,
                    }),
                    speed: Some(name("speed")),
                    inference_geo: Some(name("geo")),
                    conflicted: false,
                }));
            }
            Shape::ClaudeSingles | Shape::PayloadHeavy => {
                observation.keys.push(key(&SYNTHETIC_RESPONSE, &format!("msg-{index}")));
                observation.keys.push(key(&SYNTHETIC_REQUEST, &format!("req-{index}")));
                observation.model = served(models[0]);
                observation.invariants.push(("model", models[0]));
                if matches!(shape, Shape::PayloadHeavy) {
                    observation.model_usage = (0..8)
                        .map(|component| ModelUsage {
                            model: served(models[component % 2]),
                            usage: usage.into(),
                            source: "advisor_message",
                        })
                        .collect::<Vec<_>>()
                        .into();
                }
            }
            Shape::ClaudeSplits => {
                observation.keys.push(key(&SYNTHETIC_RESPONSE, &format!("msg-{}", index / 2)));
                observation.keys.push(key(&SYNTHETIC_REQUEST, &format!("req-{}", index / 2)));
                observation.model = served(models[index % 2]);
                observation.invariants.push(("model", models[index % 2]));
            }
            Shape::ClaudeBlocks => {
                let block = index / 3;
                observation.keys.push(key(&SYNTHETIC_RESPONSE, &format!("msg-{block}")));
                observation.keys.push(key(&SYNTHETIC_REQUEST, &format!("req-{block}")));
                let model = models[usize::from(block % 7 == 0 && index % 3 == 2)];
                observation.model = served(model);
                observation.invariants.push(("model", model));
                if index % 13 == 0 {
                    observation.model_usage = vec![
                        ModelUsage {
                            model: served(model),
                            usage: usage.into(),
                            source: "message.usage",
                        },
                        ModelUsage { model: None, usage: usage.into(), source: "advisor_message" },
                    ]
                    .into();
                }
                if index % 17 == 0 {
                    observation.role = ObservationRole::Copy;
                }
            }
        }
        if matches!(shape, Shape::Limits) {
            for window in ["primary", "secondary"] {
                limit_observations.push(ProviderLimitObservation {
                    limit_name: Some(Name::new("codex")),
                    window: Some(Name::new(window)),
                    observed_at: Basis::Observed(
                        jiff::Timestamp::from_second(1_780_000_000).expect("time"),
                    ),
                    owner_thread: Some(thread.clone()),
                    owner_request: None,
                    native: Name::new(if index % 2 == 0 { "{\"used\":1}" } else { "{\"used\":2}" }),
                    evidence,
                });
            }
        }
        requests.push(observation);
    }
    ReconcileInput {
        threads,
        requests,
        limit_observations,
        source_table: SourceTable::from_ordered(sources),
        ..ReconcileInput::default()
    }
}

/// The live heap and the peak since the previous stage, at each stage.
struct Stages {
    entries: Vec<(ReconcileStage, u64, u64)>,
}

impl Stages {
    /// The peak between `stage` and the stage before it, above the live heap at the earlier.
    fn delta(&self, stage: ReconcileStage) -> u64 {
        let same = |seen: &ReconcileStage| discriminant(seen) == discriminant(&stage);
        let index = self.entries.iter().position(|(seen, _, _)| same(seen)).expect("stage seen");
        let (_, _, peak) = self.entries[index];
        let (_, previous, _) = self.entries[index - 1];
        peak.saturating_sub(previous)
    }
}

/// The phase estimate's components as terms, so that each must be necessary in some
/// phase check.
fn components(estimate: &PhaseEstimate) -> [(&'static str, u64); 4] {
    [
        ("phase kappa", estimate.kappa),
        ("phase payloads", estimate.payloads),
        ("phase limits", estimate.limits),
        ("phase sources", estimate.sources),
    ]
}

fn check_reconcile(report: &mut Report, shape: Shape, observations: usize) {
    let agent = shape.agent();
    let case = format!("{shape:?} × {observations}");
    let base = live();
    let input = synthetic_input(shape, observations);
    let counts = ReconcileCounts::of(&input);
    let finalize = model::finalize_estimate(agent, &counts);
    let mut stages = Stages { entries: Vec::with_capacity(16) };
    let mut order = (0, 0);
    EXCESS.store(0, Ordering::Relaxed);
    PEAK.store(live(), Ordering::Relaxed);
    let capacity = ObservationCapacity::from_rows(usize::MAX);
    // `E` is each checkpoint's estimate: grouping without a group's scratch from the start,
    // then with the largest linked set's from `Order`, then finalize. Growth that grouping
    // pushes is only known afterwards, so live heap above `E` at any allocation is checked
    // against it below.
    // What reconciliation reports pushing, which an admission ledger charges at each push.
    let mut reported = 0;
    let ledger = reconcile_with_stages(input, &LatestRevision, &capacity, &mut |stage| {
        if let ReconcileStage::Pushed { bytes, .. } = stage {
            reported += bytes;
            return Ok(());
        }
        let now = live();
        let peak = PEAK.swap(now, Ordering::Relaxed);
        stages.entries.push((stage, now, peak));
        let estimate = match stage {
            ReconcileStage::Start => Some(model::grouping_estimate(agent, &counts)),
            ReconcileStage::Order { sets, largest_group } => {
                order = (sets, largest_group);
                let at_order = ReconcileCounts { largest_group, ..counts };
                Some(model::grouping_estimate(agent, &at_order))
            }
            ReconcileStage::Released => Some(finalize),
            ReconcileStage::Canonical
            | ReconcileStage::KeyGraph
            | ReconcileStage::Requests
            | ReconcileStage::Sorted
            | ReconcileStage::Finalized
            | ReconcileStage::Pushed { .. } => None,
        };
        if let Some(estimate) = estimate {
            LIMIT.store(base + estimate.total(), Ordering::Relaxed);
        }
        Ok(())
    })
    .expect("the synthetic input reconciles");
    LIMIT.store(u64::MAX, Ordering::Relaxed);
    let excess = EXCESS.swap(0, Ordering::Relaxed);
    let (sets, largest) = order;
    let grouping =
        model::grouping_estimate(agent, &ReconcileCounts { largest_group: largest, ..counts });

    // What grouping pushed, read from the result. A diagnostic's occurrences count the
    // evidence it held before compaction kept a sample.
    let requests = ledger.requests.len() as u64;
    let split = if requests > sets + sets / 32 { model::split_growth(requests) } else { 0 };
    let conflicting: u64 =
        ledger.candidate_sets.iter().map(|set| model::conflicting_key(set.len() as u64)).sum();
    let ambiguous: u64 = ledger
        .requests
        .values()
        .map(|request| match &request.ownership {
            Ownership::Ambiguous { candidates } => model::ambiguous_owners(candidates.len() as u64),
            Ownership::Owned { .. } | Ownership::Unknown => 0,
        })
        .sum();
    let diagnostics: u64 = ledger
        .diagnostics
        .iter()
        .map(|diagnostic| {
            model::diagnostic(diagnostic.detail.capacity() as u64, diagnostic.occurrences)
        })
        .sum();
    let clone = ledger
        .requests
        .values()
        .map(|request| request.usage.as_ref().map_or(0, DeepSize::heap))
        .max()
        .unwrap_or(0);
    let aliases: u64 = ledger.requests.values().map(|request| request.aliases.len() as u64).sum();
    let most_aliases =
        ledger.requests.values().map(|request| request.aliases.len() as u64).max().unwrap_or(0);
    let limits = ledger.limit_observations.len() as u64;
    let pushed = split + conflicting + ambiguous + diagnostics;
    report.bound_total("live above E", &case, excess, pushed);
    // The pushes reconciliation reports cover what grouping pushed, read from the result.
    report.bound_total("pushes reported", &case, pushed, reported);
    // Group scratch's pricing step is named apart: its share is what group scratch holds
    // above its lists and largest other step, which only the pricing group makes necessary.
    let scratch = model::group_scratch(agent, largest, counts.model_text, counts.pricing_text);
    let other_steps = [
        model::group_keys(largest * model::key_bound(agent)),
        model::group_revisions(largest),
        model::group_owners(largest),
        model::group_models(largest, counts.model_text),
        model::group_records(largest),
        model::group_fields(agent, largest),
    ];
    let without_pricing = model::group_lists(agent, largest)
        + other_steps.into_iter().max().expect("group scratch has steps");
    let pricing = scratch.saturating_sub(without_pricing);

    report.bound(
        "stage canonical",
        &case,
        stages.delta(ReconcileStage::Canonical),
        &[(
            "thread_reconcile",
            model::thread_reconcile(
                counts.threads,
                counts.thread_heap,
                counts.largest_thread_evidence,
            ),
        )],
    );
    report.bound(
        "stage key graph",
        &case,
        stages.delta(ReconcileStage::KeyGraph),
        &[("key_graph", model::key_graph(counts.key_nodes, counts.observations))],
    );
    report.bound(
        "stage order",
        &case,
        stages.delta(ReconcileStage::Order { sets: 0, largest_group: 0 }),
        &[("grouping_order", model::grouping_order(counts.observations))],
    );
    // The selected revision's per-model usage is cloned into its request just before the
    // group's observations release theirs, so one clone is live at a time.
    report.bound_beside(
        "stage requests",
        &case,
        stages.delta(ReconcileStage::Requests),
        &[
            ("request_vector", model::request_vector(sets, counts.observations, most_aliases)),
            ("group_scratch", scratch - pricing),
            ("group_pricing", pricing),
            ("split_growth", split),
            ("conflicting_key", conflicting),
            ("ambiguous_owners", ambiguous),
            ("diagnostic", diagnostics),
        ],
        clone,
    );
    report.bound(
        "stage sorted",
        &case,
        stages.delta(ReconcileStage::Sorted),
        &[("request_sort", model::request_sort(requests))],
    );
    report.bound(
        "stage finalized",
        &case,
        stages.delta(ReconcileStage::Finalized),
        &[
            ("alias_map", model::alias_map(aliases)),
            ("limit_row", limits.max(counts.limit_rows) * model::limit_row()),
            ("diagnostic", diagnostics),
            ("conflicting_key", conflicting),
        ],
    );
    // The whole run, from before the input existed, against the larger phase estimate by
    // component, plus what grouping pushed.
    let (_, end, _) = *stages.entries.last().expect("stages seen");
    let peak = stages.entries.iter().map(|(_, _, peak)| *peak).max().unwrap_or(0).max(end);
    let phase = if grouping.total() >= finalize.total() { grouping } else { finalize };
    report.bound_beside(
        "reconcile phases",
        &case,
        peak.saturating_sub(base),
        &components(&phase),
        pushed,
    );
    // The heap the ledger frees when dropped is what it retains.
    let heap = ledger.heap();
    let before = live();
    drop(ledger);
    report.bound_total("reconcile retained", &case, before.saturating_sub(live()), heap);
}

/// The request vector's growth once split parts push it past its presized capacity.
fn check_split_growth(report: &mut Report) {
    let (sets, requests) = (2_000_usize, 4_000_usize);
    let template = Request {
        id: id(IdPrefix::Request, "split", 0),
        basis: IdentityBasis::Native,
        aliases: Box::new([]),
        ownership: Ownership::Unknown,
        first_seen: None,
        last_seen: None,
        model: None,
        effort: None,
        pricing: None,
        usage: None,
        records: RecordRefs::Empty,
        originals: 0,
        counting: RequestCounting::Counted,
    };
    let ((), measured) = measure(|| {
        let mut rows = Vec::with_capacity(sets + sets / 32);
        let presized = live();
        PEAK.store(presized, Ordering::Relaxed);
        for _ in 0..requests {
            rows.push(template.clone());
        }
    });
    report.bound(
        "split growth",
        "2,000 sets, 4,000 requests",
        measured.peak,
        &[("split_growth", model::split_growth(requests as u64))],
    );
}

/// A report over a synthetic ledger with many requests and few rows, so the per-request
/// lists dominate the document.
fn check_query_reserve(report: &mut Report) {
    let mut ledger = reconcile_with_stages(
        synthetic_input(Shape::CodexSingles, 8_000),
        &LatestRevision,
        &ObservationCapacity::from_rows(usize::MAX),
        &mut |_| Ok(()),
    )
    .expect("the synthetic input reconciles");
    let threads = std::mem::take(&mut ledger.threads);
    let ingested = Ingested { ledger, threads, ..Ingested::default() };
    let mut index = SessionIndex::default();
    index.add(Agent::Codex, &ingested).expect("the index adds");
    let sources = [QuerySource { agent: Agent::Codex, ingested: &ingested }];
    let timezone = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC resolves");
    let metadata = QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone);
    let (document, measured) = measure(|| {
        query::report(&sources, &index, &BTreeSet::new(), true, metadata, &BTreeSet::new())
            .expect("the report queries")
    });
    let rows: usize = document.breakdowns.values().map(Vec::len).sum();
    let requests = ingested.ledger.requests.len() as u64;
    report.bound(
        "query report",
        "8,000 synthetic requests",
        measured.peak,
        &[
            ("query reserve", requests * model::QUERY_RESERVE),
            ("QUERY_PER_ROW", rows as u64 * model::QUERY_PER_ROW),
            ("QUERY_FIXED", model::QUERY_FIXED),
        ],
    );
}

/// Ingests a Codex home and then a Claude project under one ledger whose `E` the
/// allocator compares with live heap at every allocation, as [`ingest_tracked`] does for
/// one agent: the Codex ledger stays held, committed, while Claude decodes and reconciles.
fn ingest_both_tracked(codex: &Path, claude: &Path, count: usize) -> (Tracked, Ingested) {
    let start = live();
    let codex_discovery = discover(&roots(Agent::Codex, codex));
    let claude_discovery = discover(&roots(Agent::Claude, claude));
    let holds = [
        (Hold::Discovery(Agent::Codex), codex_rollout::discovery_heap(&codex_discovery)),
        (Hold::Discovery(Agent::Claude), claude_discovery.heap()),
    ];
    let threads = count.min(codex_discovery.sources.len().max(claude_discovery.sources.len()));
    let slot_term =
        slot_heap(&codex_discovery).max(slot_heap(&claude_discovery)) * threads.max(1) as u64;
    let admission = MemoryAdmission::unlimited().with_heap_mirror(&MIRROR);
    admission.hold(&holds).expect("an unlimited ledger holds");
    LEDGER_BASE.store(start + LEDGER_HOLDS, Ordering::Relaxed);
    SLOT_TERM.store(slot_term, Ordering::Relaxed);
    DECODE_EXCESS.store(0, Ordering::Relaxed);
    LATER_EXCESS.store(0, Ordering::Relaxed);
    for margin in &PHASE_MARGIN {
        margin.store(u64::MAX, Ordering::Relaxed);
    }
    TRACKING.store(true, Ordering::Relaxed);
    let decoding = Decoding::new(&admission, workers(count), 0);
    let codex = codex_rollout::ingest_discovery_with_admission(codex_discovery, true, &decoding)
        .expect("the Codex home ingests");
    let claude = claude_project::ingest_discovery_with_admission(claude_discovery, true, &decoding)
        .expect("the Claude project ingests");
    TRACKING.store(false, Ordering::Relaxed);
    let tracked = Tracked {
        ingested: claude,
        decode_excess: DECODE_EXCESS.load(Ordering::Relaxed),
        later_excess: LATER_EXCESS.load(Ordering::Relaxed),
        margins: phase_margins(),
        largest: admission.largest(),
        slot_term,
    };
    (tracked, codex)
}

/// Both agents' generated corpora ingested under one ledger, at one and eight workers.
fn check_both(report: &mut Report, case: &str, codex: &Path, claude: &Path) {
    // Warm both corpora's interns and lazily initialized state first.
    drop(ingest(Agent::Codex, codex, 1));
    drop(ingest(Agent::Claude, claude, 1));
    for count in [1, 8] {
        let label = format!("both/{case} ({count}w)");
        let (tracked, codex) = ingest_both_tracked(codex, claude, count);
        report.bound_total("decode above E", &label, tracked.decode_excess, 0);
        report.bound_total("later above E", &label, tracked.later_excess, 0);
        report.note(
            "ingest E",
            &label,
            format!("largest E {} and slot term {}", tracked.largest, tracked.slot_term),
        );
        drop((tracked, codex));
    }
}

/// Discovers and ingests `root`, checking discovery and the retained ledger against their
/// deep heap and live heap against the ledger's `E` at every allocation, and checks what a
/// fresh coordinating thread keeps once the result is dropped.
fn check_ingest(report: &mut Report, agent: Agent, case: &str, root: &Path) {
    check_ingest_with(report, agent, case, root, false);
}

/// [`check_ingest`], also requiring, when `sensitive`, that the largest `E` at one worker is
/// at least 10 × the slot term, so that a missing charge of the family the corpus makes
/// dominant passes live heap rather than hiding in the slots' allowance.
fn check_ingest_with(report: &mut Report, agent: Agent, case: &str, root: &Path, sensitive: bool) {
    // The first run warms lazily initialized state: interned names, timezone data and
    // thread-local caches, which belong to the baseline or to process interns.
    drop(ingest(agent, root, 1));
    let roots = roots(agent, root);
    let (discovery, measured) = measure(|| discover(&roots));
    report.bound_total(
        "discovery",
        &format!("{}/{case}", agent.token()),
        measured.retained,
        discovery.heap(),
    );
    drop(discovery);
    for count in [1, 8] {
        let interns_before = interns();
        let (tracked, measured) = measure(|| ingest_tracked(agent, &roots, count));
        let ingested = &tracked.ingested;
        let new_interns = interns() - interns_before;
        let label = format!("{}/{case} ({count}w)", agent.token());
        report.bound_total(
            "retained ledger",
            &label,
            measured.retained,
            ingested.heap() + new_interns,
        );
        // Live heap stays within `E` at every allocation, plus the slots' Rust heap
        // while workers decode.
        report.bound_total("decode above E", &label, tracked.decode_excess, 0);
        report.bound_total("later above E", &label, tracked.later_excess, 0);
        if sensitive && count == 1 {
            let ratio = tracked.largest / tracked.slot_term.max(1);
            report.note("E over slot term", &label, format!("{ratio}× (at least 10×)"));
            // What the adapter holds beside reconciliation's input, for the margins.
            report.note(
                "beside reconcile",
                &label,
                format!(
                    "manifest {}, source rows {}",
                    ingested.manifest.entries.heap(),
                    ingested.sources.heap()
                ),
            );
            if tracked.largest < 10 * tracked.slot_term {
                report.violations.push(format!(
                    "E over slot term {label}: largest E {} is below 10 × the slot term {}",
                    tracked.largest, tracked.slot_term
                ));
            }
        }
        report.note(
            "ingest E",
            &label,
            format!(
                "peak {} with largest E {} and slot term {} ({} requested retained); closest approach {}",
                measured.peak,
                tracked.largest,
                tracked.slot_term,
                measured.retained_requested,
                tracked
                    .margins
                    .iter()
                    .map(|(phase, margin)| format!("{phase} {margin}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
        );
        drop(tracked);
    }
    // A fresh thread coordinates the ingest, as the main thread does once the discovery
    // checkpoint releases the coordinating slot, and keeps its name and pricing caches
    // until it exits.
    let root = root.to_owned();
    let interns_before = interns();
    let kept = std::thread::spawn(move || {
        let before = live();
        drop(ingest(agent, &root, 8));
        live().saturating_sub(before)
    })
    .join()
    .expect("the coordinating thread runs");
    report.bound_beside(
        "coordinating caches",
        &format!("{}/{case}", agent.token()),
        kept,
        &[("COORDINATING_CACHES", model::COORDINATING_CACHES)],
        interns() - interns_before,
    );
}

fn write_lines(path: &Path, lines: &[serde_json::Value]) {
    fs::create_dir_all(path.parent().expect("a corpus file has a parent")).expect("corpus dir");
    let mut text = String::new();
    for line in lines {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    fs::write(path, text).expect("the corpus file is written");
}

/// A Gemini Antigravity corpus of `conversations` transcripts with `records` usage lines
/// each (alternating `PLANNER_RESPONSE` and `CHECKPOINT`) and ignored payload padding.
fn antigravity_corpus(conversations: usize, records: usize, padding: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    for conv in 0..conversations {
        let id = format!("00000000-0000-4000-8000-{conv:012}");
        let mut lines = Vec::new();
        for record in 0..records {
            if record % 10 == 9 {
                lines.push(json!({
                    "type": "CHECKPOINT",
                    "step_index": record,
                    "created_at": format!("2026-12-{:02}T10:{:02}:{:02}Z", conv % 28 + 1, record / 60 % 60, record % 60),
                    "input_tokens": record + 1,
                    "cache_read_tokens": 20,
                    "output_tokens": record % 7 + 1,
                    "content": "x".repeat(padding),
                }));
            } else {
                lines.push(json!({
                    "type": "PLANNER_RESPONSE",
                    "step_index": record,
                    "created_at": format!("2026-12-{:02}T10:{:02}:{:02}Z", conv % 28 + 1, record / 60 % 60, record % 60),
                    "model": if record % 2 == 0 { "gemini-2.5-pro" } else { "gemini-2.5-flash" },
                    "input_tokens": record + 1,
                    "cache_read_tokens": 50,
                    "output_tokens": record % 11 + 1,
                    "thinking": "x".repeat(padding),
                }));
            }
        }
        write_lines(
            &root.path().join(format!("brain/{id}/.system_generated/logs/transcript.jsonl")),
            &lines,
        );
    }
    // Also populate conversation_summaries.db so SQLite enrichment and its admission
    // charges are exercised under the counting allocator.
    let db = rusqlite::Connection::open(root.path().join("conversation_summaries.db"))
        .expect("summary db");
    db.execute_batch(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,
            workspace_uris TEXT,
            agent_name TEXT
        );",
    )
    .expect("summary schema");
    for conv in 0..conversations {
        let id = format!("00000000-0000-4000-8000-{conv:012}");
        let parent = if conv > 0 && conv % 3 == 0 {
            format!("00000000-0000-4000-8000-{:012}", conv - 1)
        } else {
            String::new()
        };
        db.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4)",
            (&id, &parent, r#"["file:///Users/example/project-alpha"]"#, "antigravity-worker"),
        )
        .expect("insert summary");
    }
    root
}

/// A Claude project of `sessions` sessions with `records` assistant records each: block
/// records share message IDs, some lines replay another session's record as a nested
/// progress copy, every fifth record reports quota limits, and models alternate.
fn claude_corpus(sessions: usize, records: usize, padding: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    for session in 0..sessions {
        let id = format!("00000000-0000-4000-8000-{session:012}");
        let mut lines = Vec::new();
        for record in 0..records {
            let message = format!("msg_{session}_{}", record / 3);
            let assistant = json!({
                "type": "assistant", "sessionId": id, "cwd": "/home/example/project",
                "version": "2.1.0",
                "uuid": format!("uuid-{session}-{record}"),
                "requestId": format!("req_{session}_{}", record / 3),
                "timestamp": format!("2026-09-{:02}T10:{:02}:{:02}.000Z", session % 28 + 1, record / 60 % 60, record % 60),
                "message": {"id": message, "model": if record % 2 == 0 { "claude-a" } else { "claude-b" },
                    "content": [{"type": "text", "text": "x".repeat(padding)}],
                    "usage": {"input_tokens": record + 1, "output_tokens": record % 7 + 1,
                        "cache_read_input_tokens": 10}},
                "quotaLimits": if record % 5 == 0 {
                    json!({"status": "allowed", "rateLimitType": "five_hour", "resetsAt": record})
                } else { serde_json::Value::Null },
            });
            if record % 11 == 10 && session > 0 {
                lines.push(json!({"type": "progress", "sessionId": id,
                    "uuid": format!("progress-{session}-{record}"),
                    "data": {"message": {
                        "type": "assistant", "sessionId": format!("00000000-0000-4000-8000-{:012}", session - 1),
                        "uuid": format!("uuid-{}-{record}", session - 1),
                        "message": {"id": format!("msg_{}_{}", session - 1, record / 3), "model": "claude-a",
                            "usage": {"input_tokens": 1, "output_tokens": 1}}}}}));
            }
            lines.push(assistant);
        }
        write_lines(
            &root.path().join(format!("projects/-home-example-project/{id}.jsonl")),
            &lines,
        );
    }
    root
}

/// Sidecar-less Claude subagent transcripts whose records each name a distinct session,
/// exercising the unspawned-subagent fallback and per-thread spawn relationship charges.
fn claude_multi_session_subagents(transcripts: usize, sessions_per: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    for transcript in 0..transcripts {
        let dir_session = format!("00000000-0000-4000-8000-{transcript:012}");
        let mut lines = Vec::new();
        for index in 0..sessions_per {
            let recorded = format!("00000000-0000-4000-8100-{transcript:04}{index:08}");
            lines.push(json!({
                "type": "assistant",
                "sessionId": recorded,
                "cwd": "/home/example/project",
                "version": "2.1.0",
                "uuid": format!("sub-{transcript}-{index}"),
                "requestId": format!("req_sub_{transcript}_{index}"),
                "timestamp": format!("2026-09-01T10:{:02}:{:02}.000Z", index / 60 % 60, index % 60),
                "message": {
                    "id": format!("msg_sub_{transcript}_{index}"),
                    "model": "claude-a",
                    "usage": {"input_tokens": 10, "output_tokens": 5}
                }
            }));
        }
        write_lines(
            &root.path().join(format!(
                "projects/-home-example-project/{dir_session}/subagents/agent-a{transcript}.jsonl"
            )),
            &lines,
        );
    }
    root
}

/// Claude parent sessions with long project names and spawned subagents (both in
/// subdirectories and without `cwd`, plus multi-hop grandchildren), exercising the
/// `thread_graph` inheritance structures and inherited `Thread::project` charges.
fn claude_subagent_inheritance(sessions: usize, subagents_per: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    let project_name = "p".repeat(256);
    let parent_cwd = format!("/home/example/{project_name}");
    for session in 0..sessions {
        let id = format!("00000000-0000-4000-8200-{session:012}");
        write_lines(
            &root.path().join(format!("projects/-home-example/{id}.jsonl")),
            &[json!({
                "type": "assistant",
                "sessionId": id,
                "cwd": parent_cwd,
                "version": "2.1.0",
                "uuid": format!("main-{session}"),
                "requestId": format!("req_main_{session}"),
                "timestamp": "2026-09-01T10:00:00.000Z",
                "message": {
                    "id": format!("msg_main_{session}"),
                    "model": "claude-a",
                    "usage": {"input_tokens": 10, "output_tokens": 5}
                }
            })],
        );
        for index in 0..subagents_per {
            let mut record = json!({
                "type": "assistant",
                "sessionId": id,
                "version": "2.1.0",
                "uuid": format!("sub-{session}-{index}"),
                "requestId": format!("req_sub_{session}_{index}"),
                "timestamp": "2026-09-01T10:01:00.000Z",
                "message": {
                    "id": format!("msg_sub_{session}_{index}"),
                    "model": "claude-a",
                    "usage": {"input_tokens": 10, "output_tokens": 5}
                }
            });
            if index % 2 == 0 {
                record["cwd"] = json!(format!("{parent_cwd}/sub-{index}"));
            }
            write_lines(
                &root
                    .path()
                    .join(format!("projects/-home-example/{id}/subagents/agent-sub{index}.jsonl")),
                &[record],
            );
        }
    }
    root
}

/// A Codex home of `rollouts` rollouts with `records` token counts each, whose rate limits
/// change every `limit_period` records, plus one direct-usage rollout.
fn codex_corpus(
    rollouts: usize,
    records: usize,
    limit_period: usize,
    padding: usize,
) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    for rollout in 0..=rollouts {
        let thread = format!("019f0000-0000-7000-8000-{rollout:012}");
        let mut lines = vec![
            json!({"timestamp": "2026-09-02T17:00:00.000Z", "type": "session_meta",
                "payload": {"id": thread, "cwd": "/home/example/project", "cli_version": "0.150.0",
                    "source": "cli", "thread_source": "user"}}),
            json!({"timestamp": "2026-09-02T17:00:00.100Z", "type": "turn_context",
                "payload": {"turn_id": format!("turn-{rollout}"), "model": "gpt-test", "effort": "medium"}}),
        ];
        for record in 0..records {
            let total = (record + 1) * 100;
            lines.push(json!({"timestamp": "2026-09-02T17:00:01.000Z", "type": "response_item",
                "payload": {"type": "message", "content": [{"type": "output_text", "text": "x".repeat(padding)}]}}));
            if rollout == rollouts {
                lines.push(
                    json!({"timestamp": "2026-09-02T17:00:02.000Z", "type": "token_usage_record",
                    "payload": {"thread_id": thread, "turn_id": format!("turn-{rollout}"),
                        "response_id": format!("resp-{record}"),
                        "usage": {"input_tokens": 100, "output_tokens": 10, "total_tokens": 110}}}),
                );
            } else {
                lines.push(json!({"timestamp": "2026-09-02T17:00:02.000Z", "type": "event_msg",
                    "payload": {"type": "token_count",
                        "info": {"total_token_usage": {"input_tokens": total, "output_tokens": total / 10, "total_tokens": total + total / 10},
                            "last_token_usage": {"input_tokens": 100, "output_tokens": 10, "total_tokens": 110}},
                        "rate_limits": {"limit_id": "codex", "primary": {"used_percent": record / limit_period, "window_minutes": 300},
                            "secondary": {"used_percent": 1, "window_minutes": 10080}}}}));
            }
        }
        let name = format!("sessions/2026/09/02/rollout-2026-09-02T17-00-00-{thread}.jsonl");
        write_lines(&root.path().join(name), &lines);
    }
    root
}

/// Generated Codex homes in which one family of charges dominates `E` (review A4 on
/// PR #40), so that dropping that family's charge lets live heap pass `E`.
#[derive(Clone, Copy, Debug)]
enum CodexShape {
    /// Many small rollouts: session metadata, a turn and `counts` token counts each, so
    /// per-rollout rows and the read's result slots dominate.
    ManySmall { rollouts: usize, counts: usize },
    /// Rollouts a worker observes, each with a direct usage record and a counted token
    /// count, then `estimates` token counts with zero input and output and a positive
    /// total, each of which raises an estimate diagnostic on the worker.
    WorkerDiagnostics { rollouts: usize, estimates: usize },
    /// Few requests and long strings: `turns` turns per rollout, each with its own model
    /// name and turn ID of `length` bytes, and one token count at the end.
    LongStrings { rollouts: usize, turns: usize, length: usize },
    /// Rate limits without usage: `counts` token counts per rollout that report no usage
    /// and a new snapshot each, and one counted token count at the end.
    Snapshots { rollouts: usize, counts: usize },
    /// Worker-observed rollouts with asymmetric rate-limit snapshot counts (review B1 on
    /// PR #40), so `normalize`'s `limit_observations.append` doubles while the worker's
    /// buffer is still live.
    AsymmetricWorkerLimits { counts: [usize; 3] },
}

impl CodexShape {
    fn label(self) -> String {
        match self {
            Self::ManySmall { rollouts, counts } => format!("{rollouts} small rollouts ×{counts}"),
            Self::WorkerDiagnostics { rollouts, estimates } => {
                format!("{rollouts} observed rollouts ×{estimates} estimates")
            }
            Self::LongStrings { rollouts, turns, length } => {
                format!("{rollouts} rollouts ×{turns} turns of {length} B strings")
            }
            Self::Snapshots { rollouts, counts } => {
                format!("{rollouts} rollouts ×{counts} snapshots")
            }
            Self::AsymmetricWorkerLimits { counts } => {
                format!("observed rollouts ×{counts:?} limit snapshots")
            }
        }
    }
}

/// A generated Codex home of `shape`.
fn codex_shaped(shape: CodexShape) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a temporary corpus root");
    let usage = |input: usize, output: usize, total: usize| json!({"input_tokens": input, "output_tokens": output, "total_tokens": total});
    let count = |total: serde_json::Value, last: serde_json::Value| {
        json!({"timestamp": "2026-09-02T17:00:02.000Z", "type": "event_msg",
            "payload": {"type": "token_count",
                "info": {"total_token_usage": total, "last_token_usage": last}}})
    };
    let rollouts = match shape {
        CodexShape::ManySmall { rollouts, .. }
        | CodexShape::WorkerDiagnostics { rollouts, .. }
        | CodexShape::LongStrings { rollouts, .. }
        | CodexShape::Snapshots { rollouts, .. } => rollouts,
        CodexShape::AsymmetricWorkerLimits { counts } => counts.len(),
    };
    for rollout in 0..rollouts {
        let thread = format!("019f0000-0000-7000-8000-{rollout:012}");
        let mut lines =
            vec![json!({"timestamp": "2026-09-02T17:00:00.000Z", "type": "session_meta",
            "payload": {"id": thread, "cwd": "/home/example/project", "cli_version": "0.150.0",
                "source": "cli", "model_provider": "openai"}})];
        match shape {
            CodexShape::ManySmall { counts, .. } => {
                lines.push(json!({"type": "turn_context",
                    "payload": {"turn_id": format!("turn-{rollout}"), "model": "gpt-test"}}));
                for step in 1..=counts {
                    lines
                        .push(count(usage(100 * step, 10 * step, 110 * step), usage(100, 10, 110)));
                }
            }
            CodexShape::WorkerDiagnostics { estimates, .. } => {
                lines.push(json!({"type": "token_usage_record",
                    "payload": {"thread_id": thread, "response_id": format!("resp-{rollout}"),
                        "usage": usage(100, 10, 110)}}));
                lines.push(count(usage(300, 30, 330), usage(200, 20, 220)));
                for estimate in 1..=estimates {
                    lines.push(count(usage(300, 30, 330 + 5 * estimate), usage(0, 0, 5)));
                }
            }
            CodexShape::LongStrings { turns, length, .. } => {
                for turn in 0..turns {
                    let text = |prefix: &str| {
                        let head = format!("{prefix}-{rollout}-{turn}-");
                        let pad = length.saturating_sub(head.len());
                        head + &"x".repeat(pad)
                    };
                    lines.push(json!({"type": "turn_context",
                        "payload": {"turn_id": text("turn"), "model": text("model")}}));
                }
                lines.push(count(usage(100, 10, 110), usage(100, 10, 110)));
            }
            CodexShape::Snapshots { counts, .. } => {
                for step in 0..counts {
                    lines.push(
                        json!({"timestamp": "2026-09-02T17:00:02.000Z", "type": "event_msg",
                        "payload": {"type": "token_count", "info": null,
                            "rate_limits": {"limit_id": "codex",
                                "primary": {"used_percent": step, "window_minutes": 300},
                                "secondary": {"used_percent": rollout, "window_minutes": 10080}}}}),
                    );
                }
                lines.push(count(usage(100, 10, 110), usage(100, 10, 110)));
            }
            CodexShape::AsymmetricWorkerLimits { counts } => {
                lines.push(json!({"type": "token_usage_record",
                    "payload": {"thread_id": thread, "response_id": format!("resp-{rollout}"),
                        "usage": usage(100, 10, 110)}}));
                for step in 0..counts[rollout] {
                    lines.push(
                        json!({"timestamp": "2026-09-02T17:00:02.000Z", "type": "event_msg",
                        "payload": {"type": "token_count", "info": null,
                            "rate_limits": {"limit_id": "codex",
                                "primary": {"used_percent": step, "window_minutes": 300},
                                "secondary": {"used_percent": rollout, "window_minutes": 10080}}}}),
                    );
                }
            }
        }
        let name = format!("sessions/2026/09/02/rollout-2026-09-02T17-00-00-{thread}.jsonl");
        write_lines(&root.path().join(name), &lines);
    }
    root
}

/// Checks the session index and the query documents over ingested sources, the document
/// apart from its rendering.
fn check_query(report: &mut Report, case: &str, sources: &[(Agent, &Ingested)]) {
    let mut index = SessionIndex::default();
    for (agent, ingested) in sources {
        let before = index.heap();
        let ((), measured) = measure(|| index.add(*agent, ingested).expect("the index adds"));
        report.bound_total(
            "session index",
            &format!("{case} {}", agent.token()),
            measured.retained,
            index.heap() - before,
        );
    }
    let query_sources: Vec<QuerySource<'_>> =
        sources.iter().map(|(agent, ingested)| QuerySource { agent: *agent, ingested }).collect();
    let timezone = ResolvedTimeZone::resolve(Some("UTC")).expect("UTC resolves");
    let requests: u64 =
        sources.iter().map(|(_, ingested)| ingested.ledger.requests.len() as u64).sum();
    let selected = BTreeSet::new();
    let metadata = || QueryMetadata::new("report", "all", Scope::SelfOnly, &timezone);
    let document_terms = |rows: usize| -> [Term; 3] {
        [
            ("query reserve", requests * model::QUERY_RESERVE),
            ("QUERY_PER_ROW", rows as u64 * model::QUERY_PER_ROW),
            ("QUERY_FIXED", model::QUERY_FIXED),
        ]
    };
    let (document, measured) = measure(|| {
        query::report(&query_sources, &index, &selected, true, metadata(), &BTreeSet::new())
            .expect("the report queries")
    });
    let rows: usize = document.breakdowns.values().map(Vec::len).sum();
    report.bound("query report", case, measured.peak, &document_terms(rows));
    let (text, rendered) =
        measure(|| serde_json::to_string(&document).expect("the report renders"));
    report.bound(
        "render report",
        case,
        rendered.peak,
        &[("render", model::render(text.len() as u64))],
    );
    drop((document, text));
    let (document, measured) = measure(|| {
        query::daily(&query_sources, &index, &selected, true, metadata(), &timezone).expect("daily")
    });
    report.bound("query daily", case, measured.peak, &document_terms(document.rows.len()));
    drop(document);
    let (document, measured) = measure(|| {
        query::sessions(&query_sources, &index, &selected, true, metadata(), &timezone)
            .expect("sessions")
    });
    report.bound("query sessions", case, measured.peak, &document_terms(document.rows.len()));
    let (text, rendered) = measure(|| serde_json::to_string(&document).expect("sessions render"));
    report.bound(
        "render sessions",
        case,
        rendered.peak,
        &[("render", model::render(text.len() as u64))],
    );
    let per_row = measured.peak.saturating_sub(requests * model::QUERY_RESERVE)
        / (document.rows.len().max(1) as u64);
    report.note(
        "query sessions",
        case,
        format!(
            "{requests} requests, {} rows: {per_row} bytes per row above the per-request lists",
            document.rows.len()
        ),
    );
}

/// Each decoder's Rust heap once it starts, a long line's scan, and zstd's C state.
fn check_decoders(report: &mut Report) {
    let admission = MemoryAdmission::unlimited();
    let line = "y".repeat(7 << 19);
    let plain = format!("{{\"a\":1}}\n{line}\n");
    // A gzip member whose header carries the longest name, comment and extra field.
    let mut gzip = flate2::GzBuilder::new()
        .filename(vec![b'n'; 65_535])
        .comment(vec![b'c'; 65_535])
        .extra(vec![b'e'; 65_535])
        .write(Vec::new(), flate2::Compression::fast());
    gzip.write_all(plain.as_bytes()).expect("gzip encodes");
    let gzip = gzip.finish().expect("gzip finishes");
    let mut zstd = zstd::stream::write::Encoder::new(Vec::new(), 1).expect("zstd encoder");
    zstd.window_log(23).expect("an 8 MiB window");
    zstd.write_all(plain.as_bytes()).expect("zstd encodes");
    let zstd = zstd.finish().expect("zstd finishes");
    let read_buffer: Term =
        ("read buffer", allocation(model::READ_BUFFER) + allocation(model::READER_STATE));
    for (name, representation, bytes, decoder) in [
        ("plain", Representation::Plain, plain.as_bytes(), None),
        (
            "gzip, longest header",
            Representation::Gzip,
            gzip.as_slice(),
            Some(("GZIP_DECODER", model::GZIP_DECODER)),
        ),
        (
            "zstd",
            Representation::Zstd,
            zstd.as_slice(),
            Some(("zstd input", allocation(model::ZSTD_INPUT_BUFFER))),
        ),
    ] {
        let ((), measured) = measure(|| {
            let mut reader = decode(bytes, representation, &admission).expect("the decoder starts");
            let first = reader.fill_buf().expect("the stream decodes").len();
            reader.consume(first);
        });
        let terms: Vec<Term> = std::iter::once(read_buffer).chain(decoder).collect();
        report.bound("decoder heap", name, measured.peak, &terms);
    }

    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("long-line.jsonl");
    fs::write(&path, &plain).expect("the long line is written");
    let files = LogicalSource { plain: Some(path), ..LogicalSource::default() };
    let spec = SourceSpec {
        environment: "local",
        dialect: "test",
        locator: "long-line",
        stable_locator: true,
    };
    let (entry, measured) = measure(|| {
        read_source(&spec, &files, &ReadOptions::default(), &admission, |_| {
            RecordDisposition::Skipped
        })
        .expect("the source reads")
    });
    // The scan's line buffer stays within the slot's line need at its 4 MiB capacity; the
    // read buffer, the boxed reader and the manifest entry the scan returns are beside it.
    report.bound_beside(
        "scan heap",
        "3.5 MiB line",
        measured.peak,
        &[read_buffer, ("line_need", model::line_need(model::SLOT_LINE_CAPACITY))],
        entry.heap(),
    );
    drop(entry);

    let context = zstd::zstd_safe::DCtx::create();
    report.bound(
        "zstd context",
        "ZSTD_sizeof_DCtx",
        context.sizeof() as u64,
        &[("ZSTD_CONTEXT", model::ZSTD_CONTEXT)],
    );
    let mut stream = zstd::zstd_safe::DCtx::create();
    let mut output = vec![0_u8; 1 << 16];
    let mut input = zstd::zstd_safe::InBuffer::around(&zstd);
    let mut out = zstd::zstd_safe::OutBuffer::around(&mut output[..]);
    stream.decompress_stream(&mut out, &mut input).expect("a frame decodes");
    report.bound(
        "zstd stream",
        "8 MiB window",
        stream.sizeof() as u64,
        &[("zstd_stream", model::zstd_stream(model::SLOT_ZSTD_WINDOW))],
    );
    // The wide decoders the permit pays for: a frame without a content size, whose window
    // descriptor (byte 5) declares 16 MiB and then zstd's 2^27 limit.
    let mut small = zstd::stream::write::Encoder::new(Vec::new(), 1).expect("zstd encoder");
    small.window_log(10).expect("a 1 KiB window");
    small.include_contentsize(false).expect("no content size");
    small.write_all(plain.as_bytes()).expect("zstd encodes");
    let small = small.finish().expect("zstd finishes");
    for (name, exponent) in [("16 MiB window", 14_u8), ("2^27 window", 17)] {
        let mut frame = small.clone();
        frame[5] = exponent << 3;
        let window = 1_u64 << (10 + u32::from(exponent));
        let mut stream = zstd::zstd_safe::DCtx::create();
        let mut input = zstd::zstd_safe::InBuffer::around(&frame);
        let mut out = zstd::zstd_safe::OutBuffer::around(&mut output[..]);
        stream.decompress_stream(&mut out, &mut input).expect("a wide frame decodes");
        report.bound(
            "zstd stream",
            name,
            stream.sizeof() as u64,
            &[("zstd_stream", model::zstd_stream(window))],
        );
    }
}

/// A source spec for the harness's own files.
const HARNESS_SPEC: SourceSpec<'static> =
    SourceSpec { environment: "local", dialect: "test", locator: "harness", stable_locator: true };

/// A string field of about `length` bytes whose one escape comes late, so `serde_json`
/// copies most of it into its scratch at once and then grows the scratch: the
/// costliest string for the line need.
fn late_escape(length: usize) -> String {
    let escape_at = length - length / 32;
    format!("{}\\n{}", "a".repeat(escape_at), "b".repeat(length - escape_at - 2))
}

/// The capacity the reader's line buffer reaches for a line of `length` bytes: doubling
/// from the retained capacity up to the default record limit.
fn line_capacity(length: u64) -> u64 {
    let limit = ReadOptions::DEFAULT_MAX_RECORD_BYTES as u64;
    let mut capacity = ReadOptions::RETAINED_LINE_CAPACITY as u64;
    while capacity < length {
        capacity = model::next_line_capacity(capacity, limit);
    }
    capacity
}

/// Lines of 3.9 MiB and 63 MiB, each with one long string whose first escape comes late,
/// read by the scan and parsed by `validate_record` and both adapters' line parsers, with
/// and without a copy the parser keeps: each stays within the line need `4 × C′` of the
/// buffer's capacity `C′`, beside the read buffer and the manifest entry the scan returns.
/// A buffer past 4 MiB is the large-record permit's need; one within it is the slot's.
fn check_long_lines(report: &mut Report) {
    type Parse = fn(&[u8]) -> bool;
    let validate: Parse = |line| urollup_core::sources::decode::validate_record(line).is_ok();
    let parsers: [(&str, Parse, &str, &str); 5] = [
        ("validate_record", validate, r#"{"padding":"#, "}"),
        (
            "Codex",
            codex_rollout::read_line_fields,
            r#"{"type":"session_meta","payload":{"content":"#,
            "}}",
        ),
        (
            "Codex kept",
            codex_rollout::read_line_fields,
            r#"{"type":"session_meta","payload":{"cwd":"#,
            "}}",
        ),
        (
            "Claude",
            claude_project::read_line_fields,
            r#"{"type":"assistant","message":{"usage":{"output_tokens":1}},"padding":"#,
            "}",
        ),
        (
            "Claude kept",
            claude_project::read_line_fields,
            r#"{"type":"assistant","message":{"usage":{"output_tokens":1}},"cwd":"#,
            "}",
        ),
    ];
    let admission = MemoryAdmission::unlimited();
    let directory = tempfile::tempdir().expect("a temporary directory");
    let read_buffer: Term =
        ("read buffer", allocation(model::READ_BUFFER) + allocation(model::READER_STATE));
    for (size, length) in [("3.9 MiB", (39 << 20) / 10), ("63 MiB", 63 << 20)] {
        for (parser, parse, before, after) in parsers {
            let line = format!("{before}\"{}\"{after}\n", late_escape(length));
            assert!(parse(line.trim_end().as_bytes()), "{parser}: the line is a document");
            let path = directory.path().join("long.jsonl");
            fs::write(&path, &line).expect("the long line is written");
            drop(line);
            let files = LogicalSource { plain: Some(path), ..LogicalSource::default() };
            let (entry, measured) = measure(|| {
                read_source(&HARNESS_SPEC, &files, &ReadOptions::default(), &admission, |raw| {
                    assert!(parse(raw.bytes));
                    RecordDisposition::Decoded
                })
                .expect("the source reads")
            });
            let capacity = line_capacity(entry.cutoff.complete_through);
            let need: Term = if capacity > model::SLOT_LINE_CAPACITY {
                ("large_record", model::large_record(capacity, 0, 0))
            } else {
                ("line_need", model::line_need(model::SLOT_LINE_CAPACITY))
            };
            report.bound_beside(
                "long line",
                &format!("{size} {parser}"),
                measured.peak,
                &[read_buffer, need],
                entry.heap(),
            );
        }
    }
}

/// A Claude subagent's `.meta.json` sidecar of about 1 MiB, the most decoding reads, whose
/// one kept string escapes late: read and parsed after the scan drops its line buffer, it
/// stays within the slot's line allowance.
fn check_sidecar(report: &mut Report) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let transcript = directory.path().join("agent-a1.jsonl");
    let sidecar =
        format!("{{\"agentType\":\"{}\",\"toolUseId\":\"toolu_1\"}}", late_escape((1 << 20) - 64));
    assert!(sidecar.len() <= 1 << 20);
    fs::write(transcript.with_extension("meta.json"), &sidecar).expect("the sidecar is written");
    drop(sidecar);
    let (read, measured) = measure(|| claude_project::read_sidecar(&transcript));
    assert!(read, "the sidecar parses");
    report.bound(
        "sidecar",
        "1 MiB",
        measured.peak,
        &[("line_need", model::line_need(model::SLOT_LINE_CAPACITY))],
    );
}

/// The parallel join of `try_read_in_parallel`, eight workers and one, with a result pair
/// of the model's largest `JOIN_PAIR` bytes: its peak stays within each worker's `done`
/// vector at its minimum capacity (`JOIN_DONE`, in the worker slot) and each source's
/// `join_copies`. Some reads stall, so workers take uneven shares, and each case repeats,
/// keeping its largest peak, since the shares vary from run to run.
fn check_join(report: &mut Report) {
    use urollup_core::sources::parallel::{ParallelReadError, try_read_in_parallel};
    /// Result bytes that make the `(index, result)` pair `JOIN_PAIR` bytes on this target:
    /// the index and the result's tag take the other 16.
    #[expect(clippy::cast_possible_truncation, reason = "the join pair is under 1 KiB")]
    const RESULT_BYTES: usize = model::JOIN_PAIR as usize - 16;
    type Result = [u8; RESULT_BYTES];
    assert_eq!(
        std::mem::size_of::<(usize, Option<std::result::Result<Result, ParallelReadError>>)>()
            as u64,
        model::JOIN_PAIR
    );
    for (count, threads) in [(1, 1), (8, 8), (9, 8), (64, 8), (1_000, 8), (1_000, 1)] {
        let items: Vec<usize> = (0..count).collect();
        // With as many sources as workers, each worker waits for the others, so each takes
        // one source and holds its `done` vector at the minimum capacity.
        let barrier = (count == threads).then(|| std::sync::Barrier::new(threads));
        let mut peak = 0;
        for round in 0..10 {
            let (values, measured) = measure(|| {
                try_read_in_parallel(
                    &items,
                    workers(threads),
                    |item| *item as u64,
                    |item| {
                        if let Some(barrier) = &barrier {
                            barrier.wait();
                        }
                        if (item + round) % 61 == 0 {
                            std::thread::sleep(std::time::Duration::from_millis(2));
                        }
                        Ok::<Result, ParallelReadError>([1; RESULT_BYTES])
                    },
                )
                .expect("the workers join")
            });
            assert_eq!(values.len(), count);
            drop(values);
            peak = peak.max(measured.peak);
        }
        report.bound(
            "join",
            &format!("{count} sources on {threads} workers"),
            peak,
            &[
                ("JOIN_DONE", threads as u64 * model::JOIN_DONE),
                ("join_copies", count as u64 * model::join_copies()),
                ("work_order", model::work_order(count as u64)),
            ],
        );
    }
    // Before the first read, the join holds its work order and its workers' spawning, which
    // the decode checkpoint charges whatever the thread count.
    let count = 100_000;
    let items: Vec<usize> = (0..count).collect();
    let first_read = std::sync::OnceLock::new();
    let ((), measured) = measure(|| {
        let values = try_read_in_parallel(
            &items,
            workers(8),
            |item| *item as u64,
            |_| {
                first_read.get_or_init(|| PEAK.load(Ordering::Relaxed));
                Ok::<u8, ParallelReadError>(1)
            },
        )
        .expect("the workers join");
        assert_eq!(values.len(), count);
    });
    let start = PEAK.load(Ordering::Relaxed) - measured.peak;
    let before_reads = first_read.get().copied().unwrap_or(start).saturating_sub(start);
    report.bound(
        "join",
        "work order of 100,000 sources",
        before_reads,
        &[("work_order", model::work_order(count as u64)), ("JOIN_DONE", 8 * model::JOIN_DONE)],
    );
}

/// `quotaLimits` documents read by Claude's body pass: building each stays within the cost
/// its counting visitor charges node by node, and a document of 4 KiB of the densest text,
/// one-entry objects side by side, within the worker slot's allowance; a value that is not
/// an object builds nothing.
fn check_quota(report: &mut Report) {
    let line = |quota: &str| {
        format!(
            r#"{{"type":"assistant","message":{{"usage":{{"output_tokens":1}}}},"quotaLimits":{quota}}}"#
        )
    };
    // Each `"kNNNNN":{"a":1},` is 16 bytes of text and one B-tree node.
    let dense = |text: usize| {
        let entries: Vec<String> =
            (0..text / 16).map(|index| format!(r#""k{index:05}":{{"a":1}}"#)).collect();
        format!("{{{}}}", entries.join(","))
    };
    let nested = |depth: usize| format!("{}1{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
    let array = |items: usize| {
        let values: Vec<String> = (0..items).map(|index| index.to_string()).collect();
        format!(r#"{{"a":[{}],"b":"{}"}}"#, values.join(","), "x".repeat(items))
    };
    let not_object = |items: usize| {
        let values: Vec<String> = (0..items).map(|_| r#"{"a":1}"#.to_owned()).collect();
        format!("[{}]", values.join(","))
    };
    let empty_arrays = |text: usize| {
        let count = text.saturating_sub(8) / 3;
        let items: Vec<&str> = vec!["[]"; count];
        format!(r#"{{"a":[{}]}}"#, items.join(","))
    };
    let single_arrays = |text: usize| {
        let count = text.saturating_sub(8) / 4;
        let items: Vec<&str> = vec!["[1]"; count];
        format!(r#"{{"a":[{}]}}"#, items.join(","))
    };
    let cases = [
        ("4 KiB densest", line(&dense(4 << 10))),
        ("4 KiB empty arrays", line(&empty_arrays(4 << 10))),
        ("4 KiB single arrays", line(&single_arrays(4 << 10))),
        ("64 KiB densest", line(&dense(64 << 10))),
        ("nested 100 deep", line(&nested(100))),
        ("array of 10,000", line(&array(10_000))),
        ("not an object", line(&not_object(10_000))),
    ];
    for (case, text) in cases {
        let (cost, measured) = measure(|| claude_project::read_quota_cost(text.as_bytes()));
        let cost = cost.expect("the line is a document");
        if case == "not an object" {
            report.bound_total("quota document", case, measured.peak + cost, 0);
            continue;
        }
        report.bound("quota document", case, measured.peak, &[("quota visitor", cost)]);
        if case.starts_with("4 KiB ") {
            report.bound(
                "quota allowance",
                case,
                cost,
                &[("QUOTA_DOCUMENT_ALLOWANCE", model::QUOTA_DOCUMENT_ALLOWANCE)],
            );
        }
    }
}

/// Eight workers read sources that each hold a 5 MiB line: the large-record permit lets
/// one buffer past a slot's 4 MiB be live at a time.
fn check_permit(report: &mut Report) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let sources: Vec<LogicalSource> = (0..8)
        .map(|index| {
            let path = directory.path().join(format!("source-{index}.jsonl"));
            let line = format!("{{\"i\":{index},\"pad\":\"{}\"}}\n", "x".repeat(5 << 20));
            fs::write(&path, line).expect("the source is written");
            LogicalSource { plain: Some(path), ..LogicalSource::default() }
        })
        .collect();
    let admission = MemoryAdmission::unlimited();
    LARGE_PEAK.store(LARGE_LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
    let read = urollup_core::sources::parallel::read_in_parallel(
        &sources,
        workers(8),
        |_| 0,
        |files| {
            read_source(&HARNESS_SPEC, files, &ReadOptions::default(), &admission, |raw| {
                assert!(urollup_core::sources::decode::validate_record(raw.bytes).is_ok());
                RecordDisposition::Decoded
            })
            .expect("the source reads")
            .counters
            .decoded
        },
    )
    .expect("the workers join");
    assert_eq!(read, [1; 8]);
    report.bound(
        "permit",
        "8 workers, 5 MiB lines",
        LARGE_PEAK.load(Ordering::Relaxed),
        &[("one large buffer", 1)],
    );
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if !selected(&arguments) {
        return;
    }
    let mut report = Report::default();
    let started = std::time::Instant::now();
    check_cold_interns(&mut report);
    check_name_structures(&mut report);
    let (_, measured) = measure(urollup_core::accounting::pricing::builtin::builtin_price_table);
    report.bound(
        "intern cold",
        "built-in price table",
        measured.peak,
        &[("BUILTIN_PRICE_TABLE", model::BUILTIN_PRICE_TABLE)],
    );
    for agent in [Agent::Codex, Agent::Claude, Agent::Antigravity] {
        let structure = model::request_structure(agent);
        report.note(
            "model",
            agent.token(),
            format!(
                "κ {} (construction {}, grouping {}, finalize {}, retained {}); decoded record {}; key bound {}",
                structure.kappa(),
                structure.construction,
                structure.grouping,
                structure.finalize,
                structure.retained,
                model::decoded_record(agent),
                model::key_bound(agent),
            ),
        );
    }
    report.note(
        "model",
        "worker slot",
        format!(
            "{} plain, {} with zstd, {} with gzip; limit row {}; F {}",
            model::worker_slot(false, false),
            model::worker_slot(true, false),
            model::worker_slot(false, true),
            model::limit_row(),
            model::BASELINE_BYTES,
        ),
    );
    report.note(
        "model",
        "slot parts",
        format!(
            "join pair {}, done vector {}, name cache {}, pricing cache {}, gzip {}, zstd {}, largest permit need {}, Codex turn state {}",
            model::JOIN_PAIR,
            model::JOIN_DONE,
            model::NAME_CACHE,
            model::PRICING_CACHE,
            model::GZIP_DECODER,
            model::ZSTD_DECODER,
            model::LARGEST_LARGE_RECORD,
            model::CODEX_TURN_STATE,
        ),
    );
    check_primitives(&mut report);
    report.note("time", "primitives", format!("{} ms", started.elapsed().as_millis()));
    check_structures(&mut report);
    check_split_growth(&mut report);
    for shape in Shape::ALL {
        // Warm the shape's names and identities first, so that no measured window interns:
        // one member's model name per observation, for the conflicting group, and its
        // pricing names and context, for the pricing group. The small run interns the
        // pricing group's merged context, which takes its first member's values.
        if matches!(shape, Shape::OneGroupConflicts | Shape::OneGroupPricing) {
            drop(synthetic_input(shape, 4_000));
        }
        drop(reconcile_with_stages(
            synthetic_input(shape, 10),
            &LatestRevision,
            &ObservationCapacity::from_rows(usize::MAX),
            &mut |_| Ok(()),
        ));
        check_reconcile(&mut report, shape, 4_000);
    }
    report.note("time", "reconcile", format!("{} ms", started.elapsed().as_millis()));
    for (agent, dialect) in [
        (Agent::Claude, "claude-project"),
        (Agent::Codex, "codex-rollout"),
        (Agent::Antigravity, "antigravity"),
    ] {
        for case in fixtures(dialect) {
            let name = case
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            check_ingest(&mut report, agent, &name, &case);
        }
    }
    for (sessions, records, padding) in
        [(2, 200, 0), (4, 200, 0), (4, 200, 2048), (8, 600, 0), (8, 600, 512)]
    {
        let corpus = claude_corpus(sessions, records, padding);
        let case = format!("generated {sessions}×{records} pad {padding}");
        check_ingest(&mut report, Agent::Claude, &case, corpus.path());
    }
    {
        let corpus = claude_multi_session_subagents(4, 150);
        check_ingest(&mut report, Agent::Claude, "multi-session subagents", corpus.path());
    }
    {
        let corpus = claude_subagent_inheritance(4, 80);
        check_ingest(&mut report, Agent::Claude, "subagent project inheritance", corpus.path());
    }
    {
        // Shared requestId across distinct message.id responses (`uro-pw9i`, `A4`).
        let root = tempfile::tempdir().expect("tempdir");
        let dir = root.path().join("projects/shared-req");
        fs::create_dir_all(&dir).expect("dir");
        let mut lines = Vec::with_capacity(600);
        for index in 0..600_usize {
            let shared_req = index / 2;
            lines.push(serde_json::json!({
                "type": "assistant",
                "sessionId": "00000000-0000-4000-8000-000000000099",
                "cwd": "/tmp/demo",
                "version": "2.1.270",
                "uuid": format!("u-{index}"),
                "requestId": format!("req-{shared_req}"),
                "timestamp": "2026-09-01T10:00:00.000Z",
                "message": {
                    "id": format!("msg-{index}"),
                    "model": "claude-sonnet-4-6",
                    "usage": {"input_tokens": 100, "output_tokens": 10}
                }
            }));
        }
        write_lines(&dir.join("00000000-0000-4000-8000-000000000099.jsonl"), &lines);
        check_ingest(&mut report, Agent::Claude, "shared requestId 600", root.path());
    }
    for (rollouts, records, period, padding) in
        [(2, 200, 1, 0), (4, 200, 50, 0), (4, 200, 50, 2048), (8, 600, 1, 0), (8, 600, 50, 512)]
    {
        let corpus = codex_corpus(rollouts, records, period, padding);
        let case = format!("generated {rollouts}×{records} limits/{period} pad {padding}");
        check_ingest(&mut report, Agent::Codex, &case, corpus.path());
    }
    for shape in [
        CodexShape::ManySmall { rollouts: 2_000, counts: 2 },
        CodexShape::ManySmall { rollouts: 2_000, counts: 0 },
        CodexShape::WorkerDiagnostics { rollouts: 4, estimates: 2_000 },
        CodexShape::LongStrings { rollouts: 4, turns: 500, length: 2_048 },
        CodexShape::Snapshots { rollouts: 4, counts: 2_000 },
        CodexShape::AsymmetricWorkerLimits { counts: [2_049, 1, 2_049] },
    ] {
        let corpus = codex_shaped(shape);
        check_ingest_with(&mut report, Agent::Codex, &shape.label(), corpus.path(), true);
    }
    for (conversations, records, padding) in [(2, 200, 0), (4, 200, 512), (8, 600, 0)] {
        let corpus = antigravity_corpus(conversations, records, padding);
        let case = format!("generated {conversations}×{records} pad {padding}");
        check_ingest(&mut report, Agent::Antigravity, &case, corpus.path());
    }
    {
        let claude = claude_corpus(8, 600, 0);
        let codex = codex_corpus(8, 600, 50, 0);
        check_both(&mut report, "generated 8×600", codex.path(), claude.path());
    }
    report.note("time", "ingest", format!("{} ms", started.elapsed().as_millis()));
    {
        let empty = Ingested::default();
        check_query(&mut report, "no requests", &[(Agent::Codex, &empty)]);
    }
    for (sessions, records) in [(4, 200), (100, 4)] {
        let claude = claude_corpus(sessions, records, 0);
        let codex = codex_corpus(sessions, records, 50, 0);
        let claude = ingest(Agent::Claude, claude.path(), 1);
        let codex = ingest(Agent::Codex, codex.path(), 1);
        let case = format!("generated {sessions}×{records}");
        check_query(&mut report, &case, &[(Agent::Claude, &claude), (Agent::Codex, &codex)]);
    }
    check_query_reserve(&mut report);
    check_decoders(&mut report);
    check_long_lines(&mut report);
    check_sidecar(&mut report);
    check_quota(&mut report);
    check_permit(&mut report);
    check_join(&mut report);
    report.require_necessary_terms();
    let mut out = String::new();
    writeln!(out, "memory model harness ({} ms)", started.elapsed().as_millis()).expect("writes");
    for line in &report.lines {
        writeln!(out, "{line}").expect("writes");
    }
    print!("{out}");
    assert!(
        report.violations.is_empty(),
        "live heap exceeded the model, or a term is never necessary:\n{}",
        report.violations.join("\n")
    );
}
