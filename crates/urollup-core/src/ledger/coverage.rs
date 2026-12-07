//! Coverage: what reconciliation saw, merged, left unresolved or could not observe
//! (design §2.1, §3.3).

use super::identity::AnalyticalId;
use super::tokens::TokenMeasures;
use crate::sources::evidence::EvidenceRef;

/// Why usage never reached local logs.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum UnobservedReason {
    /// A Codex `--ephemeral` thread writes no rollout.
    EphemeralThread,
    /// A parallel guardian review's usage is not written.
    ParallelGuardianReview,
    /// Legacy remote compaction consumed usage the rollout does not record.
    LegacyRemoteCompaction,
    /// Usage was written to a source that could not be read completely, such as a
    /// truncated compressed file or a transcript deleted during the run.
    UnreadableSource,
    /// A Codex fork boundary could not separate inherited history from the thread's own
    /// usage, so usage that may be the thread's own was excluded rather than counted.
    UnverifiedHistoryBoundary,
    /// A record's counters contradict each other, as Codex input below its cache reads and
    /// writes does, or exceed the plausibility bound, so its usage was excluded rather than
    /// counted.
    InconsistentUsage,
    /// A broken or outside-root symlink was skipped during discovery.
    SkippedLink,
    /// A malformed source line that may have carried usage could not be decoded.
    MalformedLine,
    /// Another reason, named by a registry token.
    Other(String),
}

impl UnobservedReason {
    /// Stable token describing this gap kind in reports and JSON output.
    pub fn token(&self) -> &str {
        match self {
            Self::EphemeralThread => "ephemeral-thread",
            Self::ParallelGuardianReview => "parallel-guardian-review",
            Self::LegacyRemoteCompaction => "legacy-remote-compaction",
            Self::UnreadableSource => "unreadable-source",
            Self::UnverifiedHistoryBoundary => "unverified-history-boundary",
            Self::InconsistentUsage => "inconsistent-usage",
            Self::SkippedLink => "skipped-link",
            Self::MalformedLine => "malformed-line",
            Self::Other(token) => token.as_str(),
        }
    }
}

/// Usage known to exist but not observed: reported as a gap, never as zero.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CoverageGap {
    /// Why the usage is unobserved.
    pub reason: UnobservedReason,
    /// The thread the gap belongs to, when known.
    pub thread: Option<AnalyticalId>,
    /// The records that reveal the gap, such as a spawn record for an unwritten thread.
    pub evidence: Vec<EvidenceRef>,
    /// Number of excluded requests/steps known to be hidden behind this gap, when known.
    pub excluded_requests: u64,
    /// Excluded token measures hidden behind this gap, when known; never added to totals.
    pub excluded_tokens: TokenMeasures,
}

impl CoverageGap {
    /// Constructs a coverage gap without known excluded request/token magnitudes.
    pub fn new(
        reason: UnobservedReason,
        thread: Option<AnalyticalId>,
        evidence: Vec<EvidenceRef>,
    ) -> Self {
        Self {
            reason,
            thread,
            evidence,
            excluded_requests: 0,
            excluded_tokens: TokenMeasures::default(),
        }
    }

    /// Attaches excluded request and token magnitudes to this gap.
    #[must_use]
    pub const fn with_excluded(mut self, requests: u64, tokens: TokenMeasures) -> Self {
        self.excluded_requests = requests;
        self.excluded_tokens = tokens;
        self
    }
}

/// Counters describing one reconciliation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ReconcileCoverage {
    /// Request observations received.
    pub observations: u64,
    /// Observations dropped as exact re-reads of a record already seen.
    pub rereads: u64,
    /// Observations of a record location whose content changed between reads.
    pub conflicting_rereads: u64,
    /// Copy observations, recorded as evidence only.
    pub copies: u64,
    /// Logical requests in the ledger.
    pub requests: u64,
    /// Requests observed only as copies.
    pub copy_only_requests: u64,
    /// Requests without any usage revision.
    pub requests_without_usage: u64,
    /// Shared keys split because their observations disagree.
    pub conflicting_keys: u64,
    /// Candidate sets with more than one member.
    pub candidate_sets: u64,
    /// Requests reported as unresolved candidates.
    pub unresolved_requests: u64,
}
