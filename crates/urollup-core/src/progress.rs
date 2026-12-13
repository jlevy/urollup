//! A polled view of how much work a session-indexing run has done so far.
//!
//! Adapted from fdu `crates/fdu-core/src/progress.rs` at `bd7de58de`; see PROVENANCE.md.
//!
//! A [`Progress`] handle is created by the caller and passed into discovery and adapter
//! decoding ([`crate::sources::roots::discover_with_progress`],
//! [`crate::adapters::antigravity::discover_roots_with_progress`], and
//! [`crate::adapters::Decoding::progress`]). The pipeline adds to the handle as it goes;
//! the caller polls [`Progress::snapshot`] from a background ticker thread that redraws
//! one stderr status line. Nothing calls back into the caller, so there is no
//! re-entrancy and no callback cost on decoding worker threads.
//!
//! **Cost.** Discovery updates once per directory walked and once per discovered source;
//! decoding workers update once per completed source file (never per JSONL line). Without
//! a handle attached (`progress: None`), hot paths pay only one `Option` check per source.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use crate::selection::Agent;

/// Which kind of work a urollup invocation is currently doing.
///
/// A snapshot carries the phase most recently entered. A typical invocation moves through
/// `Discovering`, then per agent `Decoding` -> `Reconciling` -> `Indexing`, and finishes
/// in `Summarizing` while selection, pricing, aggregation, and rendering run.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ProgressPhase {
    /// No work has begun on this handle yet.
    ///
    /// A ticker polling while the handle is in `Starting` keeps waiting rather than
    /// drawing an invented phase.
    #[default]
    Starting,
    /// Walking declared source roots and narrowing session families.
    Discovering,
    /// Reading and decoding agent transcript files across worker threads.
    Decoding,
    /// Constructing normalized observations and reconciling deduplicated requests.
    Reconciling,
    /// Adding reconciled sessions and relationships to the cross-agent session index.
    Indexing,
    /// Selecting sessions, pricing requests, aggregating rollups, and rendering output.
    Summarizing,
}

impl ProgressPhase {
    /// Every phase, indexed by the byte code stored in the phase cell.
    const ALL: [Self; 6] = [
        Self::Starting,
        Self::Discovering,
        Self::Decoding,
        Self::Reconciling,
        Self::Indexing,
        Self::Summarizing,
    ];

    const fn code(self) -> u8 {
        match self {
            Self::Starting => 0,
            Self::Discovering => 1,
            Self::Decoding => 2,
            Self::Reconciling => 3,
            Self::Indexing => 4,
            Self::Summarizing => 5,
        }
    }

    /// Reads an unknown byte code back as [`Self::Starting`] so a poller never panics.
    fn from_code(code: u8) -> Self {
        Self::ALL.get(usize::from(code)).copied().unwrap_or_default()
    }
}

/// Which agent or overall scope the pipeline is currently processing.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProgressScope {
    /// One agent dialect, with its zero-based position and the total agent count for this run.
    Agent {
        /// The active agent dialect.
        agent: Agent,
        /// Zero-based index among the agents processed in this run.
        position: u64,
        /// Total number of agents processed in this run (1 when filtered to one agent).
        count: u64,
    },
    /// Cross-agent work (such as final selection and report summarization across all agents).
    All,
}

impl ProgressScope {
    const NONE_CODE: u64 = 0;
    const ALL_CODE: u64 = 1;
    const CLAUDE_TAG: u64 = 2;
    const CODEX_TAG: u64 = 3;
    const ANTIGRAVITY_TAG: u64 = 4;
    const PI_TAG: u64 = 5;
    const FIELD_BITS: u32 = 28;
    const FIELD_MASK: u64 = (1_u64 << Self::FIELD_BITS) - 1;

    fn pack_agent(agent: Agent, position: usize, count: usize) -> u64 {
        let tag = match agent {
            Agent::Claude => Self::CLAUDE_TAG,
            Agent::Codex => Self::CODEX_TAG,
            Agent::Antigravity => Self::ANTIGRAVITY_TAG,
            Agent::Pi => Self::PI_TAG,
        };
        let clamp = |value: usize| u64::try_from(value).unwrap_or(u64::MAX).min(Self::FIELD_MASK);
        (tag << (Self::FIELD_BITS * 2))
            | (clamp(position) << Self::FIELD_BITS)
            | clamp(count.max(1))
    }

    fn unpack(raw: u64) -> Option<Self> {
        match raw {
            Self::NONE_CODE => None,
            Self::ALL_CODE => Some(Self::All),
            packed => {
                let tag = packed >> (Self::FIELD_BITS * 2);
                let agent = match tag {
                    Self::CLAUDE_TAG => Agent::Claude,
                    Self::CODEX_TAG => Agent::Codex,
                    Self::ANTIGRAVITY_TAG => Agent::Antigravity,
                    Self::PI_TAG => Agent::Pi,
                    _ => return None,
                };
                let position = (packed >> Self::FIELD_BITS) & Self::FIELD_MASK;
                let count = (packed & Self::FIELD_MASK).max(1);
                Some(Self::Agent { agent, position, count })
            }
        }
    }
}

/// What a session-indexing run has done so far, as read at one moment.
///
/// A display snapshot, not a transactional cut: each counter is monotonic within a run,
/// read independently via relaxed atomics except for the Release/Acquire publication of
/// the decode total (`decode`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ProgressSnapshot {
    /// The phase most recently entered.
    pub phase: ProgressPhase,
    /// The active agent or cross-agent scope, if set.
    pub scope: Option<ProgressScope>,
    /// Directories walked during discovery.
    pub dirs: u64,
    /// Logical source files discovered during root walks.
    pub sources_discovered: u64,
    /// Sources decoded so far paired with the total sources scheduled for decoding,
    /// or `None` until discovery completes and publishes the total.
    pub decode: Option<(u64, u64)>,
    /// On-disk bytes of decoded source files so far.
    pub bytes_read: u64,
    /// Complete JSONL records scanned across decoded sources so far.
    pub records: u64,
    /// Reconciled threads/sessions accumulated so far.
    pub sessions: u64,
    /// Reconciled logical requests accumulated so far.
    pub requests: u64,
}

/// Cache-line-aligned counters written during root discovery on the coordinating thread.
#[repr(align(128))]
#[derive(Default)]
struct DiscoveryCells {
    dirs: AtomicU64,
    sources_discovered: AtomicU64,
}

/// Cache-line-aligned counters written once per completed source by decoding workers.
#[repr(align(128))]
#[derive(Default)]
struct DecodeCells {
    /// Release-stored after `sources_total` is written; Acquire-loaded before reading it.
    total_known: AtomicBool,
    sources_total: AtomicU64,
    sources_done: AtomicU64,
    bytes_read: AtomicU64,
    records: AtomicU64,
}

/// Cache-line-aligned counters written at agent reconciliation and indexing boundaries.
#[repr(align(128))]
#[derive(Default)]
struct IndexCells {
    sessions: AtomicU64,
    requests: AtomicU64,
}

/// Written rarely, at phase and agent-scope boundaries.
#[repr(align(128))]
#[derive(Default)]
struct PhaseCells {
    phase: AtomicU8,
    scope: AtomicU64,
}

#[derive(Default)]
struct Cells {
    discovery: DiscoveryCells,
    decode: DecodeCells,
    index: IndexCells,
    phase: PhaseCells,
}

/// A shared handle that the ingestion pipeline updates and a CLI ticker polls.
///
/// Cheap to clone: clones share one set of cache-line-aligned atomic counters. A handle
/// represents one monotonic run.
#[derive(Clone, Default)]
pub struct Progress {
    cells: Arc<Cells>,
}

impl Progress {
    /// Creates a fresh handle in [`ProgressPhase::Starting`] with all counters at zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the current phase, scope, and every counter.
    ///
    /// Safe to call from any thread at any rate; each call performs a handful of atomic
    /// loads with no locks.
    #[must_use]
    pub fn snapshot(&self) -> ProgressSnapshot {
        let cells = &*self.cells;
        let decode = cells.decode.total_known.load(Ordering::Acquire).then(|| {
            (
                cells.decode.sources_done.load(Ordering::Relaxed),
                cells.decode.sources_total.load(Ordering::Relaxed),
            )
        });
        ProgressSnapshot {
            phase: ProgressPhase::from_code(cells.phase.phase.load(Ordering::Acquire)),
            scope: ProgressScope::unpack(cells.phase.scope.load(Ordering::Relaxed)),
            dirs: cells.discovery.dirs.load(Ordering::Relaxed),
            sources_discovered: cells.discovery.sources_discovered.load(Ordering::Relaxed),
            decode,
            bytes_read: cells.decode.bytes_read.load(Ordering::Relaxed),
            records: cells.decode.records.load(Ordering::Relaxed),
            sessions: cells.index.sessions.load(Ordering::Relaxed),
            requests: cells.index.requests.load(Ordering::Relaxed),
        }
    }

    /// Records that the run has entered `phase`.
    pub fn enter(&self, phase: ProgressPhase) {
        self.cells.phase.phase.store(phase.code(), Ordering::Release);
    }

    /// Records that the run is currently working on `agent` (`position` of `count`).
    pub fn set_agent_scope(&self, agent: Agent, position: usize, count: usize) {
        self.cells
            .phase
            .scope
            .store(ProgressScope::pack_agent(agent, position, count), Ordering::Relaxed);
    }

    /// Records that the run has entered a cross-agent scope (`all`).
    pub fn set_all_scope(&self) {
        self.cells.phase.scope.store(ProgressScope::ALL_CODE, Ordering::Relaxed);
    }

    /// Adds directories walked and logical source files found during discovery.
    pub fn add_discovered(&self, dirs: u64, sources: u64) {
        let discovery = &self.cells.discovery;
        if dirs > 0 {
            discovery.dirs.fetch_add(dirs, Ordering::Relaxed);
        }
        if sources > 0 {
            discovery.sources_discovered.fetch_add(sources, Ordering::Relaxed);
        }
    }

    /// Publishes the exact total number of source files scheduled for decoding across the
    /// invocation, enabling percentage and `done / total` display.
    pub fn begin_decoding(&self, total_sources: u64) {
        let decode = &self.cells.decode;
        decode.sources_total.store(total_sources, Ordering::Relaxed);
        decode.total_known.store(true, Ordering::Release);
    }

    /// Records completed source files, their on-disk bytes, and complete JSONL records read.
    pub fn add_decoded(&self, sources: u64, bytes: u64, records: u64) {
        let decode = &self.cells.decode;
        if sources > 0 {
            decode.sources_done.fetch_add(sources, Ordering::Relaxed);
        }
        if bytes > 0 {
            decode.bytes_read.fetch_add(bytes, Ordering::Relaxed);
        }
        if records > 0 {
            decode.records.fetch_add(records, Ordering::Relaxed);
        }
    }

    /// Records reconciled threads/sessions and logical requests produced for an agent.
    pub fn add_reconciled(&self, sessions: u64, requests: u64) {
        let index = &self.cells.index;
        if sessions > 0 {
            index.sessions.fetch_add(sessions, Ordering::Relaxed);
        }
        if requests > 0 {
            index.requests.fetch_add(requests, Ordering::Relaxed);
        }
    }
}

impl fmt::Debug for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ProgressSnapshot {
            phase,
            scope,
            dirs,
            sources_discovered,
            decode,
            bytes_read,
            records,
            sessions,
            requests,
        } = self.snapshot();
        f.debug_struct("Progress")
            .field("phase", &phase)
            .field("scope", &scope)
            .field("dirs", &dirs)
            .field("sources_discovered", &sources_discovered)
            .field("decode", &decode)
            .field("bytes_read", &bytes_read)
            .field("records", &records)
            .field("sessions", &sessions)
            .field("requests", &requests)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_handle_starts_empty_in_starting_phase() {
        assert_eq!(
            Progress::new().snapshot(),
            ProgressSnapshot {
                phase: ProgressPhase::Starting,
                scope: None,
                dirs: 0,
                sources_discovered: 0,
                decode: None,
                bytes_read: 0,
                records: 0,
                sessions: 0,
                requests: 0,
            }
        );
    }

    #[test]
    fn clones_share_counters_across_every_phase() {
        let polled = Progress::new();
        let worker = polled.clone();
        worker.set_agent_scope(Agent::Codex, 0, 3);
        worker.enter(ProgressPhase::Discovering);
        worker.add_discovered(12, 48);
        worker.begin_decoding(48);
        worker.enter(ProgressPhase::Decoding);
        worker.add_decoded(10, 409_600, 12_345);
        worker.enter(ProgressPhase::Reconciling);
        worker.add_reconciled(7, 250);
        worker.set_all_scope();
        worker.enter(ProgressPhase::Summarizing);

        assert_eq!(
            polled.snapshot(),
            ProgressSnapshot {
                phase: ProgressPhase::Summarizing,
                scope: Some(ProgressScope::All),
                dirs: 12,
                sources_discovered: 48,
                decode: Some((10, 48)),
                bytes_read: 409_600,
                records: 12_345,
                sessions: 7,
                requests: 250,
            }
        );
    }

    #[test]
    fn decode_pair_stays_none_until_total_is_published() {
        let progress = Progress::new();
        progress.add_decoded(2, 1_024, 50);
        assert_eq!(progress.snapshot().decode, None);
        assert_eq!(progress.snapshot().bytes_read, 1_024);
        assert_eq!(progress.snapshot().records, 50);
        progress.begin_decoding(10);
        assert_eq!(progress.snapshot().decode, Some((2, 10)));
    }

    #[test]
    fn every_phase_and_scope_survives_atomic_round_trip() {
        let progress = Progress::new();
        for phase in ProgressPhase::ALL {
            progress.enter(phase);
            assert_eq!(progress.snapshot().phase, phase);
            assert_eq!(ProgressPhase::from_code(phase.code()), phase);
        }
        assert_eq!(ProgressPhase::from_code(u8::MAX), ProgressPhase::Starting);

        for (index, agent) in
            [Agent::Claude, Agent::Codex, Agent::Antigravity, Agent::Pi].into_iter().enumerate()
        {
            progress.set_agent_scope(agent, index, 4);
            assert_eq!(
                progress.snapshot().scope,
                Some(ProgressScope::Agent {
                    agent,
                    position: u64::try_from(index).unwrap_or(0),
                    count: 4,
                })
            );
        }
        progress.set_all_scope();
        assert_eq!(progress.snapshot().scope, Some(ProgressScope::All));
        assert_eq!(ProgressScope::unpack(u64::MAX), None);
    }

    #[test]
    fn shared_cells_keep_each_writer_on_its_own_cache_line() {
        assert_eq!(std::mem::align_of::<DiscoveryCells>(), 128);
        assert_eq!(std::mem::align_of::<DecodeCells>(), 128);
        assert_eq!(std::mem::align_of::<IndexCells>(), 128);
        assert_eq!(std::mem::align_of::<PhaseCells>(), 128);
        assert!(std::mem::size_of::<DecodeCells>() <= 128);
    }
}
