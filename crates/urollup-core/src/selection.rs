//! Session discovery, exact current-session detection and hierarchy selection.

use std::borrow::Cow;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::adapters::Ingested;
use super::adapters::claude_project::located_native_id;
use super::ledger::entities::{Relationship, SourceArtifact, Thread};
use super::ledger::identity::{
    AnalyticalId, IdPrefix, IdentityError, IdentityKey, KeyComponent, StoredIdentity,
};

/// A coding agent whose sessions urollup can select.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Agent {
    /// Claude Code.
    Claude,
    /// Codex.
    Codex,
    /// Gemini Antigravity.
    Antigravity,
    /// Pi, recognized for current-session diagnostics but not yet supported.
    Pi,
}

impl Agent {
    /// The stable command-line token.
    pub const fn token(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::Pi => "pi",
        }
    }
}

/// Derives the analytical thread ID used by an agent adapter from its native thread key.
///
/// Claude main sessions use the session ID; Claude subagents use `session/agent`; Codex
/// uses the rollout thread ID. Keeping this derivation shared lets lightweight discovery
/// resolve ordinary analytical selectors without decoding complete transcripts.
pub fn agent_thread_identity(
    agent: Agent,
    native_thread_key: &str,
) -> Result<StoredIdentity, IdentityError> {
    StoredIdentity::derive(IdentityKey::new(
        IdPrefix::Thread,
        "agent-thread",
        vec![KeyComponent::text(agent.token()), KeyComponent::text(native_thread_key)],
    ))
}

/// Derives only the analytical ID for an agent-native thread key.
pub fn derive_agent_thread_id(
    agent: Agent,
    native_thread_key: &str,
) -> Result<AnalyticalId, IdentityError> {
    agent_thread_identity(agent, native_thread_key).map(|identity| identity.id)
}

/// Whether a session selection includes only the selected threads or their subagents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope {
    /// Only threads selected directly.
    SelfOnly,
    /// Selected threads and every child reached through a descendant-defining edge.
    Descendants,
}

/// One thread in the discovery index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedSession {
    /// The normalized thread entity.
    pub thread: Thread,
    /// The agent that wrote it.
    pub agent: Agent,
    /// Files whose records establish the thread.
    pub source_paths: Vec<PathBuf>,
}

impl IndexedSession {
    /// The agent-native session ID, read from the thread's native key.
    ///
    /// Claude main sessions use the session ID and Claude subagents `session/agent`, the
    /// native thread key [`agent_thread_identity`] derives from; Codex uses the thread ID.
    /// Threads without a native key, such as inline Claude sidechains, have none.
    pub fn native_id(&self) -> Option<String> {
        let key = &self.thread.native_key;
        match self.agent {
            Agent::Claude => {
                let session = key.get("session_id")?;
                Some(match key.get("agent_id") {
                    Some(agent) => format!("{session}/{agent}"),
                    None => session.clone(),
                })
            }
            Agent::Codex => key.get("thread_id").cloned(),
            Agent::Antigravity => key.get("conversation_id").cloned(),
            Agent::Pi => None,
        }
    }
}

/// Thread identities, source paths and native hierarchy edges across every adapter.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionIndex {
    sessions: BTreeMap<AnalyticalId, IndexedSession>,
    relationships: Vec<Relationship>,
}

impl crate::ledger::admission::deep_size::DeepSize for SessionIndex {
    fn heap(&self) -> u64 {
        let Self { sessions, relationships } = self;
        sessions.heap().saturating_add(relationships.heap())
    }
}

impl SessionIndex {
    /// Adds one adapter result to the index.
    pub fn add(&mut self, agent: Agent, ingested: &Ingested) -> Result<(), SelectionError> {
        // Index sources once, so each thread looks up its own sources instead of scanning
        // every source: a whole history has thousands of threads and sources.
        let mut by_identity: HashMap<&AnalyticalId, Vec<&SourceArtifact>> = HashMap::new();
        let mut by_locator_thread: HashMap<&str, Vec<&SourceArtifact>> = HashMap::new();
        for source in &ingested.sources {
            if let Some(identity) = &source.snapshot.source {
                by_identity.entry(&identity.id).or_default().push(source);
            }
            if let Some((thread_id, _)) = source.snapshot.locator.split_once('/') {
                by_locator_thread.entry(thread_id).or_default().push(source);
            }
        }
        for (id, thread) in &ingested.threads {
            let mut matched: Vec<&SourceArtifact> = Vec::new();
            // Inline children share the main transcript, so its path selects the native
            // main session; their analytical IDs select the children.
            if thread.source.value().map(String::as_str) != Some("inline-sidechain") {
                let evidence_sources: BTreeSet<_> = thread
                    .evidence
                    .iter()
                    .filter_map(|evidence| ingested.ledger.source_table.get(evidence.source))
                    .collect();
                for source in evidence_sources {
                    matched.extend(by_identity.get(source).into_iter().flatten());
                }
            }
            if let Some(thread_id) = codex_locator_thread(agent, thread) {
                matched.extend(by_locator_thread.get(thread_id).into_iter().flatten());
            }
            let mut paths = Vec::new();
            for source in matched {
                paths.push(source.snapshot.file.path.clone());
                paths.extend(source.snapshot.twins.iter().map(|twin| twin.path.clone()));
            }
            paths.sort();
            paths.dedup();
            // Query and selection keep native keys, project and paths. Evidence only
            // matched sources above, and aliases are unused after reconciliation.
            let mut thread = thread.clone();
            thread.evidence.clear();
            thread.evidence.shrink_to_fit();
            thread.aliases.clear();
            thread.aliases.shrink_to_fit();
            let session = IndexedSession { thread, agent, source_paths: paths };
            match self.sessions.entry(id.clone()) {
                Entry::Vacant(slot) => {
                    slot.insert(session);
                }
                Entry::Occupied(slot) => {
                    if slot.get() != &session {
                        return Err(SelectionError::ConflictingThread(id.clone()));
                    }
                }
            }
        }
        self.relationships.extend(ingested.relationships.iter().cloned());
        self.relationships.sort();
        self.relationships.dedup();
        Ok(())
    }

    /// Every indexed session in analytical-ID order.
    pub fn sessions(&self) -> impl Iterator<Item = (&AnalyticalId, &IndexedSession)> {
        self.sessions.iter()
    }

    /// Returns one indexed session.
    pub fn get(&self, id: &AnalyticalId) -> Option<&IndexedSession> {
        self.sessions.get(id)
    }

    /// Returns the deterministic canonical spawning parent of `id`, if one exists.
    ///
    /// Matches relationships whose kind defines descendants (`Spawn` or `InlineSidechain`),
    /// ignoring self-loops and preferring a parent present in the index when multiple edges
    /// exist.
    pub fn parent_of(&self, id: &AnalyticalId) -> Option<&AnalyticalId> {
        self.relationships
            .iter()
            .filter(|rel| rel.kind.defines_descendants() && rel.to == *id && rel.from != *id)
            .min_by_key(|rel| (!self.sessions.contains_key(&rel.from), &rel.from))
            .map(|rel| &rel.from)
    }

    /// Resolves a native ID, analytical `thr-` ID or transcript path.
    pub fn resolve(&self, selector: &OsStr) -> Result<AnalyticalId, SelectionError> {
        self.resolve_filtered(selector, None)
    }

    /// Resolves a slice of selectors in O(M + N) time, returning resolved IDs in input order.
    pub fn resolve_all(&self, selectors: &[OsString]) -> Result<Vec<AnalyticalId>, SelectionError> {
        match selectors {
            [] => Ok(Vec::new()),
            [only] => Ok(vec![self.resolve(only)?]),
            many => {
                let mut lookup = SelectorLookup::new(&self.sessions);
                many.iter().map(|selector| lookup.resolve(selector)).collect()
            }
        }
    }

    /// Resolves a selector for one agent, as exact current-session detection requires.
    pub fn resolve_for_agent(
        &self,
        selector: &OsStr,
        agent: Agent,
    ) -> Result<AnalyticalId, SelectionError> {
        self.resolve_filtered(selector, Some(agent))
    }

    fn resolve_filtered(
        &self,
        selector: &OsStr,
        agent: Option<Agent>,
    ) -> Result<AnalyticalId, SelectionError> {
        let text = selector.to_str();
        let parsed_analytical = text.and_then(|value| AnalyticalId::parse(value).ok());
        let path = Path::new(selector);
        let canonical = std::fs::canonicalize(path).ok();
        let mut candidates = BTreeSet::new();
        let mut by_path_only = true;
        for (id, session) in &self.sessions {
            if agent.is_some_and(|expected| session.agent != expected) {
                continue;
            }
            let analytical = parsed_analytical.as_ref() == Some(id);
            let native =
                text.is_some_and(|value| native_selectors(session).iter().any(|s| s == value));
            let source_path = session.source_paths.iter().any(|source| {
                source == path
                    || canonical.as_ref().is_some_and(|selected| {
                        std::fs::canonicalize(source).is_ok_and(|source| source == *selected)
                    })
            });
            if analytical || native || source_path {
                candidates.insert(id.clone());
                by_path_only &= !(analytical || native);
            }
        }
        finish_resolve(&self.sessions, selector, path, candidates, by_path_only)
    }

    /// Applies session selectors, agent filters and hierarchy scope.
    pub fn select(&self, query: &SelectionQuery) -> Result<BTreeSet<AnalyticalId>, SelectionError> {
        let has_explicit_session = query.current.is_some() || !query.sessions.is_empty();
        let has_project_filter = !query.projects.is_empty() || !query.exclude_projects.is_empty();
        let mut clauses = Vec::new();
        if let Some(current) = &query.current {
            clauses
                .push(BTreeSet::from([self.resolve_for_agent(&current.selector, current.agent)?]));
        }
        match query.sessions.as_slice() {
            [] => {}
            [only] => {
                clauses.push(BTreeSet::from([self.resolve(only)?]));
            }
            many => {
                let mut lookup = SelectorLookup::new(&self.sessions);
                clauses.push(
                    many.iter()
                        .map(|selector| lookup.resolve(selector))
                        .collect::<Result<_, _>>()?,
                );
            }
        }
        if query.all {
            clauses.push(self.sessions.keys().cloned().collect());
        }
        if !query.agents.is_empty() {
            clauses.push(
                self.sessions
                    .iter()
                    .filter(|(_, session)| query.agents.contains(&session.agent))
                    .map(|(id, _)| id.clone())
                    .collect(),
            );
        }
        // Without explicit `--session`/`--current` selectors, `--project`/`--exclude-project`
        // seeds the selection before optional `--scope descendants` expansion (so
        // `--project P --scope descendants` keeps cross-project descendants spawned by `P`
        // threads). With an explicit session selector, apply `--project` after
        // `with_descendants` so `--session <parent> --scope descendants --project <child>`
        // selects matching descendants within the parent's subtree. `--exclude-project` also
        // filters post-expansion so explicitly excluded projects never leak back in via
        // descendant expansion.
        if !has_explicit_session && has_project_filter {
            clauses.push(
                self.sessions
                    .iter()
                    .filter(|(_, session)| {
                        session_matches_project_filter(
                            session,
                            &query.projects,
                            &query.exclude_projects,
                        )
                    })
                    .map(|(id, _)| id.clone())
                    .collect(),
            );
        }
        let Some(mut selected) = clauses.pop() else {
            return Err(SelectionError::NoSelector);
        };
        for clause in clauses {
            selected = selected.intersection(&clause).cloned().collect();
        }

        let scope = query.scope.unwrap_or(if has_explicit_session {
            Scope::Descendants
        } else {
            Scope::SelfOnly
        });
        if scope == Scope::Descendants {
            selected = self.with_descendants(selected);
        }
        if !query.agents.is_empty() {
            selected.retain(|id| {
                self.sessions.get(id).is_some_and(|session| query.agents.contains(&session.agent))
            });
        }
        if has_explicit_session && !query.projects.is_empty() {
            selected.retain(|id| {
                self.sessions.get(id).is_some_and(|session| {
                    session_matches_project_filter(
                        session,
                        &query.projects,
                        &query.exclude_projects,
                    )
                })
            });
        } else if !query.exclude_projects.is_empty() {
            selected.retain(|id| {
                self.sessions.get(id).is_some_and(|session| {
                    !session_matches_any_pattern(session, &query.exclude_projects)
                })
            });
        }
        Ok(selected)
    }

    /// Expands `selected` with every thread reached through a descendant-defining edge.
    pub fn with_descendants(&self, mut selected: BTreeSet<AnalyticalId>) -> BTreeSet<AnalyticalId> {
        let mut children: BTreeMap<&AnalyticalId, Vec<&AnalyticalId>> = BTreeMap::new();
        for relationship in &self.relationships {
            if relationship.kind.defines_descendants()
                && self.sessions.contains_key(&relationship.from)
                && self.sessions.contains_key(&relationship.to)
            {
                children.entry(&relationship.from).or_default().push(&relationship.to);
            }
        }
        let mut queue: VecDeque<_> = selected.iter().cloned().collect();
        while let Some(parent) = queue.pop_front() {
            for child in children.get(&parent).into_iter().flatten() {
                if selected.insert((*child).clone()) {
                    queue.push_back((*child).clone());
                }
            }
        }
        selected
    }

    /// Resolves and validates a hook input against the indexed transcript.
    pub fn resolve_hook(&self, hook: &HookInput) -> Result<CurrentSession, SelectionError> {
        let path = hook
            .transcript_path
            .as_ref()
            .ok_or(SelectionError::UnsavedSession { agent: hook.agent_hint })?;
        let id = self.resolve_for_agent(path.as_os_str(), hook.agent_hint)?;
        let session =
            self.sessions.get(&id).expect("a resolved analytical ID is present in the index");
        let matches = match session.agent {
            Agent::Claude => {
                session.thread.native_key.get("session_id") == Some(&hook.session_id)
                    && hook.agent_id.as_ref().is_none_or(|agent| {
                        session.thread.native_key.get("agent_id") == Some(agent)
                    })
            }
            Agent::Codex => {
                let expected = hook.agent_id.as_ref().unwrap_or(&hook.session_id);
                session.thread.native_key.get("thread_id") == Some(expected)
            }
            Agent::Antigravity => {
                session.thread.native_key.get("conversation_id") == Some(&hook.session_id)
            }
            Agent::Pi => false,
        };
        if !matches {
            return Err(SelectionError::HookMismatch);
        }
        Ok(CurrentSession { agent: session.agent, selector: OsString::from(id.to_string()) })
    }
}

fn finish_resolve(
    sessions: &BTreeMap<AnalyticalId, IndexedSession>,
    selector: &OsStr,
    path: &Path,
    candidates: BTreeSet<AnalyticalId>,
    by_path_only: bool,
) -> Result<AnalyticalId, SelectionError> {
    if candidates.len() > 1 && by_path_only {
        // A Claude transcript can hold records of several threads, as a copied subagent
        // transcript continued under the session that holds it does. Its path then names
        // the thread its location implies, the one a hook's transcript path means.
        let located = located_native_id(path);
        let mut at_location = candidates.iter().filter(|id| {
            sessions.get(*id).is_some_and(|session| {
                session.agent == Agent::Claude
                    && session.native_id().as_deref() == Some(located.as_str())
            })
        });
        if let (Some(id), None) = (at_location.next(), at_location.next()) {
            return Ok(id.clone());
        }
    }
    let mut iter = candidates.into_iter();
    match (iter.next(), iter.next()) {
        (None, _) => Err(SelectionError::UnknownSelector(selector.to_string_lossy().into_owned())),
        (Some(id), None) => Ok(id),
        (Some(_), Some(_)) => Err(SelectionError::AmbiguousSelector {
            selector: selector.to_string_lossy().into_owned(),
            count: 2 + iter.count(),
        }),
    }
}

/// Indexed lookup over a [`SessionIndex`] so resolving many `--session` selectors runs
/// in O(M + N) time and canonicalizes paths lazily at most once per index.
struct SelectorLookup<'a> {
    sessions: &'a BTreeMap<AnalyticalId, IndexedSession>,
    by_native: HashMap<Cow<'a, str>, Vec<&'a AnalyticalId>>,
    by_path: HashMap<&'a Path, Vec<&'a AnalyticalId>>,
    by_canonical: Option<HashMap<PathBuf, Vec<&'a AnalyticalId>>>,
}

impl<'a> SelectorLookup<'a> {
    fn new(sessions: &'a BTreeMap<AnalyticalId, IndexedSession>) -> Self {
        let mut by_native: HashMap<Cow<'a, str>, Vec<&'a AnalyticalId>> =
            HashMap::with_capacity(sessions.len());
        let mut by_path: HashMap<&'a Path, Vec<&'a AnalyticalId>> =
            HashMap::with_capacity(sessions.len());
        for (id, session) in sessions {
            for native in native_selectors(session) {
                by_native.entry(native).or_default().push(id);
            }
            for path in &session.source_paths {
                by_path.entry(path.as_path()).or_default().push(id);
            }
        }
        Self { sessions, by_native, by_path, by_canonical: None }
    }

    fn canonical_map(&mut self) -> &HashMap<PathBuf, Vec<&'a AnalyticalId>> {
        let sessions = self.sessions;
        self.by_canonical.get_or_insert_with(|| {
            let mut map: HashMap<PathBuf, Vec<&'a AnalyticalId>> = HashMap::new();
            for (id, session) in sessions {
                for path in &session.source_paths {
                    if let Ok(canonical) = std::fs::canonicalize(path) {
                        map.entry(canonical).or_default().push(id);
                    }
                }
            }
            map
        })
    }

    fn resolve(&mut self, selector: &OsStr) -> Result<AnalyticalId, SelectionError> {
        let text = selector.to_str();
        let path = Path::new(selector);
        let mut candidates = BTreeSet::new();
        let mut by_path_only = true;

        if let Some(value) = text {
            if let Ok(parsed) = AnalyticalId::parse(value)
                && self.sessions.contains_key(&parsed)
            {
                candidates.insert(parsed);
                by_path_only = false;
            }
            if let Some(ids) = self.by_native.get(value) {
                for &id in ids {
                    candidates.insert(id.clone());
                    by_path_only = false;
                }
            }
        }
        if let Some(ids) = self.by_path.get(path) {
            for &id in ids {
                candidates.insert(id.clone());
            }
        }
        if let Ok(canonical) = std::fs::canonicalize(path)
            && let Some(ids) = self.canonical_map().get(&canonical)
        {
            candidates.extend(ids.iter().map(|&id| id.clone()));
        }

        finish_resolve(self.sessions, selector, path, candidates, by_path_only)
    }
}

/// Matches `text` against a glob `pattern` supporting `*` (zero or more Unicode scalar
/// values) and `?` (any single Unicode scalar value).
///
/// Uses an iterative two-pointer algorithm without recursion or heap allocation, avoiding
/// catastrophic backtracking on adversarial patterns such as `*a*a*a*b`.
pub fn glob_matches(mut pattern: &str, mut text: &str) -> bool {
    let mut star_pattern: Option<&str> = None;
    let mut star_text = "";
    loop {
        let mut text_chars = text.chars();
        let Some(tc) = text_chars.next() else {
            return pattern.trim_start_matches('*').is_empty();
        };
        let mut pattern_chars = pattern.chars();
        if let Some(pc) = pattern_chars.next() {
            if pc == '*' {
                pattern = pattern.trim_start_matches('*');
                star_pattern = Some(pattern);
                star_text = text;
                continue;
            }
            if pc == '?' || pc == tc {
                pattern = pattern_chars.as_str();
                text = text_chars.as_str();
                continue;
            }
        }
        let Some(sp) = star_pattern else {
            return false;
        };
        let mut star_chars = star_text.chars();
        if star_chars.next().is_none() {
            return false;
        }
        star_text = star_chars.as_str();
        text = star_text;
        pattern = sp;
    }
}

/// Whether `project` (using `"unknown"` when a thread's project is
/// [`crate::ledger::entities::Basis::Unknown`]) matches the combined `--project` include
/// patterns and `--exclude-project` exclude patterns.
///
/// Every pattern is matched with [`glob_matches`] against `project`, so:
/// - `--project "xflock*"` matches `xflock` and `xflock-rs` and does not match `"unknown"`.
/// - `--exclude-project "tmp-*"` excludes `tmp-foo` and does not exclude `"unknown"`.
/// - `--project unknown` / `--exclude-project unknown` matches `"unknown"` explicitly.
/// - `--project "*"` matches every project including `"unknown"`.
pub fn project_matches_filter(
    project: &str,
    projects: &BTreeSet<String>,
    exclude_projects: &BTreeSet<String>,
) -> bool {
    let included = projects.is_empty() || projects.iter().any(|pat| glob_matches(pat, project));
    let excluded = exclude_projects.iter().any(|pat| glob_matches(pat, project));
    included && !excluded
}

fn session_matches_project_filter(
    session: &IndexedSession,
    projects: &BTreeSet<String>,
    exclude_projects: &BTreeSet<String>,
) -> bool {
    let project = session.thread.project.value().map_or("unknown", String::as_str);
    project_matches_filter(project, projects, exclude_projects)
}

fn session_matches_any_pattern(session: &IndexedSession, patterns: &BTreeSet<String>) -> bool {
    let project = session.thread.project.value().map_or("unknown", String::as_str);
    patterns.iter().any(|pat| glob_matches(pat, project))
}

/// The native thread ID whose rollouts a Codex thread owns: a Codex source locator starts
/// with its thread ID and a `/`.
fn codex_locator_thread(agent: Agent, thread: &Thread) -> Option<&str> {
    match agent {
        Agent::Codex => thread.native_key.get("thread_id").map(String::as_str),
        Agent::Claude | Agent::Antigravity | Agent::Pi => None,
    }
}

fn native_selectors(session: &IndexedSession) -> Vec<Cow<'_, str>> {
    let mut selectors = Vec::new();
    match session.agent {
        Agent::Claude => {
            if let Some(agent) = session.thread.native_key.get("agent_id") {
                selectors.push(Cow::Borrowed(agent.as_str()));
                if let Some(sess) = session.thread.native_key.get("session_id") {
                    selectors.push(Cow::Owned(format!("{sess}/{agent}")));
                }
            } else if let Some(sess) = session.thread.native_key.get("session_id") {
                selectors.push(Cow::Borrowed(sess.as_str()));
            }
        }
        Agent::Codex => {
            if let Some(thread) = session.thread.native_key.get("thread_id") {
                selectors.push(Cow::Borrowed(thread.as_str()));
            }
        }
        Agent::Antigravity => {
            if let Some(conv) = session.thread.native_key.get("conversation_id") {
                selectors.push(Cow::Borrowed(conv.as_str()));
            }
        }
        Agent::Pi => {}
    }
    selectors
}

/// A current-session signal whose selector still needs resolution in the index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurrentSession {
    /// Which agent supplied the signal.
    pub agent: Agent,
    /// Native session or thread ID, analytical ID, or transcript path.
    pub selector: OsString,
}

/// The process environment relevant to exact current-session detection.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CurrentEnvironment {
    variables: BTreeMap<String, OsString>,
}

impl CurrentEnvironment {
    /// Captures current-session variables from the process.
    pub fn from_process() -> Self {
        let variables = [
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_THREAD_ID",
            "CODEX_SESSION_ID",
            "ANTIGRAVITY_CONVERSATION_ID",
            "PI_SESSION_ID",
            "PI_SESSION_FILE",
        ]
        .into_iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (name.to_owned(), value)))
        .collect();
        Self { variables }
    }

    /// Builds a hermetic environment from explicit values.
    pub fn new(variables: impl IntoIterator<Item = (impl Into<String>, OsString)>) -> Self {
        Self {
            variables: variables.into_iter().map(|(name, value)| (name.into(), value)).collect(),
        }
    }

    /// Detects the current session without guessing.
    ///
    /// An empty `allowed` set admits every agent; otherwise only named agents count.
    pub fn detect(&self, allowed: &BTreeSet<Agent>) -> Result<CurrentSession, SelectionError> {
        let admits = |agent| allowed.is_empty() || allowed.contains(&agent);
        let value = |name: &str| self.variables.get(name).filter(|value| !value.is_empty());
        let mut candidates = Vec::new();
        if admits(Agent::Claude)
            && let Some(id) = value("CLAUDE_CODE_SESSION_ID")
        {
            candidates.push(CurrentSession { agent: Agent::Claude, selector: id.clone() });
        }
        if admits(Agent::Codex)
            && let Some(id) = value("CODEX_THREAD_ID")
        {
            candidates.push(CurrentSession { agent: Agent::Codex, selector: id.clone() });
        }
        if admits(Agent::Antigravity)
            && let Some(id) = value("ANTIGRAVITY_CONVERSATION_ID")
        {
            candidates.push(CurrentSession { agent: Agent::Antigravity, selector: id.clone() });
        }
        if admits(Agent::Pi) {
            let file = value("PI_SESSION_FILE");
            let id = value("PI_SESSION_ID");
            if let Some(selector) = file.or(id) {
                candidates.push(CurrentSession { agent: Agent::Pi, selector: selector.clone() });
            }
        }
        if candidates.len() > 1 {
            return Err(SelectionError::AmbiguousCurrent(
                candidates.iter().map(|candidate| candidate.agent).collect(),
            ));
        }
        let Some(current) = candidates.pop() else {
            return Err(SelectionError::CurrentNotDetected);
        };
        if current.agent == Agent::Pi {
            if value("PI_SESSION_FILE").is_none() {
                return Err(SelectionError::UnsavedSession { agent: Agent::Pi });
            }
            return Err(SelectionError::UnsupportedAgent(Agent::Pi));
        }
        Ok(current)
    }
}

/// A normalized subset of Claude Code or Codex hook input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookInput {
    session_id: String,
    agent_id: Option<String>,
    transcript_path: Option<PathBuf>,
    agent_hint: Agent,
}

impl HookInput {
    /// Parses hook input and selects `agent_transcript_path` for `SubagentStop`.
    pub fn parse(bytes: &[u8], agent_hint: Agent) -> Result<Self, SelectionError> {
        if agent_hint == Agent::Pi {
            return Err(SelectionError::UnsupportedAgent(Agent::Pi));
        }
        let value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|source| SelectionError::HookJson { source })?;
        let session_id = value
            .get("session_id")
            .and_then(serde_json::Value::as_str)
            .ok_or(SelectionError::HookField("session_id"))?
            .to_owned();
        let agent_id = value.get("agent_id").and_then(serde_json::Value::as_str).map(str::to_owned);
        let path_field = if value.get("hook_event_name").and_then(serde_json::Value::as_str)
            == Some("SubagentStop")
        {
            "agent_transcript_path"
        } else {
            "transcript_path"
        };
        let transcript_path = match value.get(path_field) {
            Some(serde_json::Value::String(path)) => Some(PathBuf::from(path)),
            Some(serde_json::Value::Null) => None,
            Some(_) | None => return Err(SelectionError::HookField(path_field)),
        };
        Ok(Self { session_id, agent_id, transcript_path, agent_hint })
    }
}

/// Session selectors shared by report commands.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SelectionQuery {
    /// Exact current-session signal, when requested.
    pub current: Option<CurrentSession>,
    /// Native IDs, analytical IDs or transcript paths; repeated selectors form a union.
    pub sessions: Vec<OsString>,
    /// Select every indexed session.
    pub all: bool,
    /// Agent filters; repeated agents form a union and intersect other flags.
    pub agents: BTreeSet<Agent>,
    /// Project filters (exact names or `*`/`?` globs); repeated projects form a union and
    /// intersect other flags. `"unknown"` matches threads whose project is
    /// [`crate::ledger::entities::Basis::Unknown`].
    pub projects: BTreeSet<String>,
    /// Excluded project filters (exact names or `*`/`?` globs); any thread whose project
    /// matches one of these patterns is excluded from the selection.
    pub exclude_projects: BTreeSet<String>,
    /// Explicit hierarchy scope, or the design default when omitted.
    pub scope: Option<Scope>,
}

/// Session detection or selector resolution failed.
#[derive(Debug, thiserror::Error)]
pub enum SelectionError {
    /// Two inputs derived the same analytical ID for different threads.
    #[error("conflicting threads derive the same analytical ID {0}")]
    ConflictingThread(AnalyticalId),
    /// No indexed session matches a selector.
    #[error("session selector {0:?} did not match any discovered session")]
    UnknownSelector(String),
    /// More than one indexed session matches a selector.
    #[error("session selector {selector:?} matches {count} discovered sessions")]
    AmbiguousSelector {
        /// The selector.
        selector: String,
        /// Number of matches.
        count: usize,
    },
    /// No selection clause was supplied.
    #[error("no session selector was supplied")]
    NoSelector,
    /// No current-session signal was present.
    #[error("current session was not detected; use --session or --all")]
    CurrentNotDetected,
    /// Several nested-agent signals were present.
    #[error("current session is ambiguous among agents {0:?}; use --agent")]
    AmbiguousCurrent(Vec<Agent>),
    /// The agent is recognized but its adapter has not shipped.
    #[error("the {} session dialect is not supported by this build", .0.token())]
    UnsupportedAgent(Agent),
    /// The detected agent session has no persistent transcript.
    #[error("the detected {} session is unsaved", .agent.token())]
    UnsavedSession {
        /// The agent.
        agent: Agent,
    },
    /// Hook input is not valid JSON.
    #[error("cannot parse hook input: {source}")]
    HookJson {
        /// The JSON decoder error.
        #[source]
        source: serde_json::Error,
    },
    /// A required hook field is missing or has the wrong type.
    #[error("hook input field {0:?} is missing or invalid")]
    HookField(&'static str),
    /// Hook IDs disagree with the transcript they name.
    #[error("hook session fields do not match the selected transcript")]
    HookMismatch,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::{OsStr, OsString};
    use std::path::PathBuf;

    use super::{
        Agent, CurrentEnvironment, HookInput, Scope, SelectionError, SelectionQuery, SessionIndex,
    };
    use crate::adapters::{claude_project, codex_rollout};

    fn fixture(dialect: &str, case: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(dialect).join(case)
    }

    fn index() -> SessionIndex {
        let claude = claude_project::ingest_root(&fixture("claude-project", "workflow-subagents"))
            .expect("Claude fixture ingests");
        let codex = codex_rollout::ingest_root(&fixture("codex-rollout", "token-usage-records"))
            .expect("Codex fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Claude, &claude).expect("Claude sessions index");
        index.add(Agent::Codex, &codex).expect("Codex sessions index");
        index
    }

    #[test]
    fn native_analytical_and_path_selectors_resolve_one_session() {
        let index = index();
        let native = OsString::from("00000000-0000-4000-8000-001100000001");
        let id = index.resolve(&native).expect("native ID resolves");
        assert_eq!(index.resolve(OsStr::new(&id.to_string())).expect("thr ID resolves"), id);
        let path = index.get(&id).expect("session exists").source_paths[0].as_os_str();
        assert_eq!(index.resolve(path).expect("path resolves"), id);
    }

    #[test]
    fn session_selections_default_to_descendants_and_all_defaults_to_self() {
        let index = index();
        let parent = OsString::from("00000000-0000-4000-8000-001100000001");
        let descendants = index
            .select(&SelectionQuery { sessions: vec![parent.clone()], ..SelectionQuery::default() })
            .expect("selection succeeds");
        assert_eq!(descendants.len(), 3);

        let own = index
            .select(&SelectionQuery {
                sessions: vec![parent],
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect("selection succeeds");
        assert_eq!(own.len(), 1);

        let all = index
            .select(&SelectionQuery { all: true, ..SelectionQuery::default() })
            .expect("selection succeeds");
        assert_eq!(all.len(), index.sessions().count());
    }

    #[test]
    fn different_filter_kinds_intersect_and_repeated_sessions_form_a_union() {
        let index = index();
        let selected = index
            .select(&SelectionQuery {
                sessions: vec![
                    OsString::from("00000000-0000-4000-8000-001100000001"),
                    OsString::from("019f0000-0000-7000-8000-000500000002"),
                ],
                agents: BTreeSet::from([Agent::Claude]),
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect("selection succeeds");
        assert_eq!(selected.len(), 1);
        assert_eq!(
            index.get(selected.first().expect("one selection")).expect("indexed").agent,
            Agent::Claude
        );
    }

    #[test]
    fn current_environment_detects_exactly_one_agent() {
        let only_claude =
            CurrentEnvironment::new([("CLAUDE_CODE_SESSION_ID", OsString::from("claude-session"))]);
        let current = only_claude.detect(&BTreeSet::new()).expect("Claude is detected");
        assert_eq!(current.agent, Agent::Claude);

        let nested = CurrentEnvironment::new([
            ("CLAUDE_CODE_SESSION_ID", OsString::from("claude-session")),
            ("CODEX_THREAD_ID", OsString::from("codex-thread")),
        ]);
        assert!(matches!(
            nested.detect(&BTreeSet::new()),
            Err(SelectionError::AmbiguousCurrent(_))
        ));
        let codex =
            nested.detect(&BTreeSet::from([Agent::Codex])).expect("agent filter selects Codex");
        assert_eq!(codex.agent, Agent::Codex);
    }

    #[test]
    fn pi_detection_distinguishes_unsaved_from_unsupported() {
        let unsaved = CurrentEnvironment::new([("PI_SESSION_ID", OsString::from("pi-session"))]);
        assert!(matches!(
            unsaved.detect(&BTreeSet::new()),
            Err(SelectionError::UnsavedSession { agent: Agent::Pi })
        ));
        let persisted = CurrentEnvironment::new([
            ("PI_SESSION_ID", OsString::from("pi-session")),
            ("PI_SESSION_FILE", OsString::from("/tmp/pi-session.jsonl")),
        ]);
        assert!(matches!(
            persisted.detect(&BTreeSet::new()),
            Err(SelectionError::UnsupportedAgent(Agent::Pi))
        ));
    }

    #[test]
    fn subagent_stop_uses_the_agent_transcript_and_validates_ids() {
        let index = index();
        let child = index
            .sessions()
            .map(|(_, session)| session)
            .find(|session| {
                session.agent == Agent::Claude && session.thread.native_key.contains_key("agent_id")
            })
            .expect("fixture has a Claude subagent");
        let child_path = child.source_paths[0].to_string_lossy();
        let agent_id = child.thread.native_key["agent_id"].clone();
        let session_id = child.thread.native_key["session_id"].clone();
        let json = serde_json::json!({
            "hook_event_name": "SubagentStop",
            "session_id": session_id,
            "agent_id": agent_id,
            "transcript_path": "/wrong/parent.jsonl",
            "agent_transcript_path": child_path,
        });
        let hook = HookInput::parse(json.to_string().as_bytes(), Agent::Claude)
            .expect("hook input parses");
        let current = index.resolve_hook(&hook).expect("hook resolves");
        assert_eq!(current.agent, Agent::Claude);
    }

    #[test]
    fn native_ids_name_sessions_subagents_and_codex_threads() {
        let index = index();
        let native_ids: BTreeSet<_> = index
            .sessions()
            .map(|(id, session)| {
                let native = session.native_id().expect("fixture threads have native keys");
                let derived = super::derive_agent_thread_id(session.agent, &native)
                    .expect("native IDs derive analytical IDs");
                assert_eq!(&derived, id, "the native ID is the key the thread ID derives from");
                (session.agent, native)
            })
            .collect();
        assert!(
            native_ids
                .contains(&(Agent::Claude, "00000000-0000-4000-8000-001100000001".to_owned()))
        );
        assert!(native_ids.iter().any(|(agent, native)| *agent == Agent::Claude
            && native.starts_with("00000000-0000-4000-8000-001100000001/")));
        assert!(
            native_ids.contains(&(Agent::Codex, "019f0000-0000-7000-8000-000500000002".to_owned()))
        );

        let inline = claude_project::ingest_root(&fixture("claude-project", "inline-sidechains"))
            .expect("Claude fixture ingests");
        let mut inline_index = SessionIndex::default();
        inline_index.add(Agent::Claude, &inline).expect("Claude sessions index");
        let without: Vec<_> = inline_index
            .sessions()
            .filter(|(_, session)| {
                session.thread.source.value().map(String::as_str) == Some("inline-sidechain")
            })
            .map(|(_, session)| session.native_id())
            .collect();
        assert!(!without.is_empty(), "fixture has inline sidechains");
        assert!(without.iter().all(Option::is_none), "inline sidechains have no native ID");
    }

    /// The scan the source index replaced: every source checked against every thread.
    fn scanned_paths(agent: Agent, ingested: &crate::adapters::Ingested) -> Vec<Vec<PathBuf>> {
        ingested
            .threads
            .values()
            .map(|thread| {
                let evidence: BTreeSet<_> = thread
                    .evidence
                    .iter()
                    .filter_map(|evidence| ingested.ledger.source_table.get(evidence.source))
                    .collect();
                let mut paths: Vec<PathBuf> = ingested
                    .sources
                    .iter()
                    .filter(|source| {
                        let establishes = source
                            .snapshot
                            .source
                            .as_ref()
                            .is_some_and(|identity| evidence.contains(&identity.id))
                            && thread.source.value().map(String::as_str)
                                != Some("inline-sidechain");
                        let located = agent == Agent::Codex
                            && thread.native_key.get("thread_id").is_some_and(|id| {
                                source
                                    .snapshot
                                    .locator
                                    .strip_prefix(id.as_str())
                                    .is_some_and(|tail| tail.starts_with('/'))
                            });
                        establishes || located
                    })
                    .flat_map(|source| {
                        std::iter::once(source.snapshot.file.path.clone())
                            .chain(source.snapshot.twins.iter().map(|twin| twin.path.clone()))
                    })
                    .collect();
                paths.sort();
                paths.dedup();
                paths
            })
            .collect()
    }

    #[test]
    fn indexed_source_paths_match_scanning_every_source() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut compared = 0;
        for (agent, dialect) in [(Agent::Claude, "claude-project"), (Agent::Codex, "codex-rollout")]
        {
            let mut cases: Vec<PathBuf> = std::fs::read_dir(root.join(dialect))
                .expect("fixture directory reads")
                .map(|entry| entry.expect("fixture entry reads").path())
                .filter(|path| path.is_dir())
                .collect();
            cases.sort();
            for case in cases {
                let ingested = match agent {
                    Agent::Claude => claude_project::ingest_root(&case),
                    Agent::Codex | Agent::Pi => codex_rollout::ingest_root(&case),
                    Agent::Antigravity => crate::adapters::antigravity::ingest_root(&case),
                };
                let Ok(ingested) = ingested else { continue };
                let mut index = SessionIndex::default();
                index.add(agent, &ingested).expect("sessions index");
                let indexed: Vec<Vec<PathBuf>> = ingested
                    .threads
                    .keys()
                    .map(|id| index.get(id).expect("thread is indexed").source_paths.clone())
                    .collect();
                assert_eq!(indexed, scanned_paths(agent, &ingested), "{}", case.display());
                compared += indexed.len();
            }
        }
        assert!(compared > 20, "only {compared} threads compared");
    }

    #[test]
    fn every_codex_rollout_path_resolves_to_its_thread() {
        let codex = codex_rollout::ingest_root(&fixture("codex-rollout", "revert-file"))
            .expect("Codex fixture ingests");
        let mut index = SessionIndex::default();
        index.add(Agent::Codex, &codex).expect("Codex sessions index");
        for source in &codex.sources {
            let selected = index
                .resolve(source.snapshot.file.path.as_os_str())
                .expect("every rollout path resolves");
            assert_eq!(index.get(&selected).expect("thread is indexed").agent, Agent::Codex);
        }
    }

    #[test]
    fn multi_session_select_matches_single_resolve_and_scales_linearly() {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Thread, agent_thread_identity};
        use crate::ledger::entities::Basis;
        use crate::ledger::scope::IdentityBasis;

        let mut index = SessionIndex::default();
        let mut selectors = Vec::new();
        let mut expected = BTreeSet::new();
        for i in 0..2_000_u32 {
            let native = format!("019c9611-9b8f-7583-aef3-{i:012x}");
            let identity = agent_thread_identity(Agent::Codex, &native).expect("identity");
            let id = identity.id.clone();
            let mut native_key = BTreeMap::new();
            native_key.insert("thread_id".to_owned(), native.clone());
            let thread = Thread {
                identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed("codex-rollout".to_owned()),
                initiator: Basis::Unknown,
                purpose: Basis::Unknown,
                execution_environment: Basis::Observed("local".to_owned()),
                project: Basis::Observed("squares".to_owned()),
                account: Basis::Unknown,
                evidence: Vec::new(),
            };
            let path = PathBuf::from(format!("/nonexistent/rollout-{native}.jsonl"));
            index.sessions.insert(
                id.clone(),
                IndexedSession { thread, agent: Agent::Codex, source_paths: vec![path.clone()] },
            );
            if i % 2 == 0 {
                let selector = match i % 6 {
                    0 => OsString::from(id.to_string()),
                    2 => OsString::from(native),
                    _ => path.into_os_string(),
                };
                selectors.push(selector);
                expected.insert(id);
            }
        }

        let query = SelectionQuery {
            sessions: selectors.clone(),
            scope: Some(Scope::SelfOnly),
            ..SelectionQuery::default()
        };
        let selected = index.select(&query).expect("batch select resolves");
        assert_eq!(selected, expected);
        for selector in selectors.iter().take(6) {
            let single = index.resolve(selector).expect("single resolve matches batch");
            assert!(selected.contains(&single));
        }
    }

    fn synthetic_session(
        agent: Agent,
        native_thread_key: &str,
        native_key: &[(&str, &str)],
        source_paths: Vec<PathBuf>,
    ) -> (crate::ledger::identity::AnalyticalId, super::IndexedSession) {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Thread, agent_thread_identity};
        use crate::ledger::entities::Basis;
        use crate::ledger::scope::IdentityBasis;

        let identity = agent_thread_identity(agent, native_thread_key).expect("identity");
        let id = identity.id.clone();
        let native_key: BTreeMap<String, String> =
            native_key.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        let thread = Thread {
            identity,
            basis: IdentityBasis::Native,
            aliases: Vec::new(),
            native_key,
            source: Basis::Observed("synthetic".to_owned()),
            initiator: Basis::Unknown,
            purpose: Basis::Unknown,
            execution_environment: Basis::Observed("local".to_owned()),
            project: Basis::Observed("project".to_owned()),
            account: Basis::Unknown,
            evidence: Vec::new(),
        };
        (id, IndexedSession { thread, agent, source_paths })
    }

    #[test]
    fn multi_session_select_resolves_non_canonical_and_symlink_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sub = dir.path().join("sub");
        std::fs::create_dir_all(&sub).expect("create sub");
        let file_a = dir.path().join("rollout-a.jsonl");
        let file_b = dir.path().join("rollout-b.jsonl");
        std::fs::write(&file_a, "\n").expect("write a");
        std::fs::write(&file_b, "\n").expect("write b");

        let (id_a, sess_a) = synthetic_session(
            Agent::Codex,
            "019c9611-9b8f-7583-aef3-00000000000a",
            &[("thread_id", "019c9611-9b8f-7583-aef3-00000000000a")],
            vec![file_a.clone()],
        );
        let (id_b, sess_b) = synthetic_session(
            Agent::Codex,
            "019c9611-9b8f-7583-aef3-00000000000b",
            &[("thread_id", "019c9611-9b8f-7583-aef3-00000000000b")],
            vec![file_b.clone()],
        );
        let mut index = SessionIndex::default();
        index.sessions.insert(id_a.clone(), sess_a);
        index.sessions.insert(id_b.clone(), sess_b);

        // Non-canonical `sub/..` misses `by_path` and exercises `SelectorLookup::canonical_map()`.
        let non_canonical_a = sub.join("../rollout-a.jsonl");
        assert_ne!(non_canonical_a, file_a);

        #[cfg(unix)]
        let selector_b = {
            let link_b = dir.path().join("link-b.jsonl");
            std::os::unix::fs::symlink(&file_b, &link_b).expect("symlink");
            link_b.into_os_string()
        };
        #[cfg(not(unix))]
        let selector_b = sub.join("../rollout-b.jsonl").into_os_string();

        let selectors = vec![non_canonical_a.into_os_string(), selector_b];
        let from_resolve: BTreeSet<_> =
            selectors.iter().map(|s| index.resolve(s).expect("single resolve")).collect();
        let from_select = index
            .select(&SelectionQuery {
                sessions: selectors,
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect("multi-session select resolves via canonical_map");
        assert_eq!(from_select, BTreeSet::from([id_a, id_b]));
        assert_eq!(from_select, from_resolve);
    }

    #[test]
    fn multi_session_select_matches_resolve_on_claude_disambiguation_and_errors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let original_session = "00000000-0000-4000-8000-001800000001";
        let resumed_session = "00000000-0000-4000-8000-001800000002";
        let agent_id = "a0000000000180001";
        let subagents_dir = dir
            .path()
            .join("projects/-Users-example-project")
            .join(resumed_session)
            .join("subagents");
        std::fs::create_dir_all(&subagents_dir).expect("subagents dir");
        let shared_claude_path = subagents_dir.join(format!("agent-{agent_id}.jsonl"));
        std::fs::write(&shared_claude_path, "\n").expect("write claude file");

        let codex_shared_path = dir.path().join("ambiguous-codex.jsonl");
        std::fs::write(&codex_shared_path, "\n").expect("write codex file");
        let codex_unique_path = dir.path().join("unique-codex.jsonl");
        std::fs::write(&codex_unique_path, "\n").expect("write unique codex file");

        // Two Claude subagent threads share `shared_claude_path`; its location names `resumed_session/agent_id`.
        let (orig_id, orig_sess) = synthetic_session(
            Agent::Claude,
            &format!("{original_session}/{agent_id}"),
            &[("session_id", original_session), ("agent_id", agent_id)],
            vec![shared_claude_path.clone()],
        );
        let (resumed_id, resumed_sess) = synthetic_session(
            Agent::Claude,
            &format!("{resumed_session}/{agent_id}"),
            &[("session_id", resumed_session), ("agent_id", agent_id)],
            vec![shared_claude_path.clone()],
        );
        // Two Codex threads share `codex_shared_path`, which cannot be disambiguated by path.
        let (first_ambiguous_id, first_ambiguous_sess) = synthetic_session(
            Agent::Codex,
            "019c9611-9b8f-7583-aef3-0000000000c1",
            &[("thread_id", "019c9611-9b8f-7583-aef3-0000000000c1")],
            vec![codex_shared_path.clone()],
        );
        let (second_ambiguous_id, second_ambiguous_sess) = synthetic_session(
            Agent::Codex,
            "019c9611-9b8f-7583-aef3-0000000000c2",
            &[("thread_id", "019c9611-9b8f-7583-aef3-0000000000c2")],
            vec![codex_shared_path.clone()],
        );
        let (unique_id, unique_sess) = synthetic_session(
            Agent::Codex,
            "019c9611-9b8f-7583-aef3-0000000000c3",
            &[("thread_id", "019c9611-9b8f-7583-aef3-0000000000c3")],
            vec![codex_unique_path.clone()],
        );

        let mut index = SessionIndex::default();
        for (id, sess) in [
            (orig_id, orig_sess),
            (resumed_id.clone(), resumed_sess),
            (first_ambiguous_id, first_ambiguous_sess),
            (second_ambiguous_id, second_ambiguous_sess),
            (unique_id.clone(), unique_sess),
        ] {
            index.sessions.insert(id, sess);
        }

        // 1. Claude `by_path_only` disambiguation via `SelectorLookup` (`sessions.len() > 1`).
        assert_eq!(index.resolve(shared_claude_path.as_os_str()).expect("resolve"), resumed_id);
        let disambiguated = index
            .select(&SelectionQuery {
                sessions: vec![
                    shared_claude_path.clone().into_os_string(),
                    codex_unique_path.clone().into_os_string(),
                ],
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect("multi-session select disambiguates Claude path");
        assert_eq!(disambiguated, BTreeSet::from([resumed_id, unique_id]));

        // 2. `UnknownSelector` parity via `SelectorLookup` (`sessions.len() > 1`).
        let missing = OsString::from("does-not-exist-selector");
        assert!(matches!(
            index.resolve(&missing),
            Err(SelectionError::UnknownSelector(ref s)) if s == "does-not-exist-selector"
        ));
        let err = index
            .select(&SelectionQuery {
                sessions: vec![codex_unique_path.clone().into_os_string(), missing],
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect_err("unknown selector errors");
        assert!(matches!(
            err,
            SelectionError::UnknownSelector(ref s) if s == "does-not-exist-selector"
        ));

        // 3. `AmbiguousSelector` parity via `SelectorLookup` (`sessions.len() > 1`).
        assert!(matches!(
            index.resolve(codex_shared_path.as_os_str()),
            Err(SelectionError::AmbiguousSelector { count: 2, .. })
        ));
        let err = index
            .select(&SelectionQuery {
                sessions: vec![
                    codex_unique_path.into_os_string(),
                    codex_shared_path.into_os_string(),
                ],
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect_err("ambiguous selector errors");
        assert!(matches!(err, SelectionError::AmbiguousSelector { count: 2, .. }));
    }

    #[test]
    fn project_filter_matches_named_and_unknown_projects_and_intersects_agent() {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Thread, agent_thread_identity};
        use crate::ledger::entities::Basis;
        use crate::ledger::scope::IdentityBasis;

        let make_session = |agent: Agent, native: &str, project: Basis<String>| {
            let identity = agent_thread_identity(agent, native).expect("identity");
            let id = identity.id.clone();
            let mut native_key = BTreeMap::new();
            native_key.insert(
                match agent {
                    Agent::Claude => "session_id",
                    Agent::Codex | Agent::Pi => "thread_id",
                    Agent::Antigravity => "conversation_id",
                }
                .to_owned(),
                native.to_owned(),
            );
            let thread = Thread {
                identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed("test".to_owned()),
                initiator: Basis::Unknown,
                purpose: Basis::Unknown,
                execution_environment: Basis::Observed("local".to_owned()),
                project,
                account: Basis::Unknown,
                evidence: Vec::new(),
            };
            (id, IndexedSession { thread, agent, source_paths: Vec::new() })
        };

        let mut index = SessionIndex::default();
        let (sq_codex, s1) =
            make_session(Agent::Codex, "c1", Basis::Observed("squares".to_owned()));
        let (sq_claude, s2) =
            make_session(Agent::Claude, "cl1", Basis::Observed("squares".to_owned()));
        let (fdu_ag, s3) =
            make_session(Agent::Antigravity, "ag1", Basis::Observed("fdu".to_owned()));
        let (unk_ag, s4) = make_session(Agent::Antigravity, "ag2", Basis::Unknown);
        for (id, sess) in [
            (sq_codex.clone(), s1),
            (sq_claude.clone(), s2),
            (fdu_ag.clone(), s3),
            (unk_ag.clone(), s4),
        ] {
            index.sessions.insert(id, sess);
        }

        let sq_only = index
            .select(&SelectionQuery {
                all: true,
                projects: BTreeSet::from(["squares".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("select squares");
        assert_eq!(sq_only, BTreeSet::from([sq_codex.clone(), sq_claude]));

        let sq_codex_only = index
            .select(&SelectionQuery {
                all: true,
                agents: BTreeSet::from([Agent::Codex]),
                projects: BTreeSet::from(["squares".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("select codex squares");
        assert_eq!(sq_codex_only, BTreeSet::from([sq_codex]));

        let unk_and_fdu = index
            .select(&SelectionQuery {
                all: true,
                projects: BTreeSet::from(["unknown".to_owned(), "fdu".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("select unknown + fdu");
        assert_eq!(unk_and_fdu, BTreeSet::from([fdu_ag, unk_ag]));
    }

    #[test]
    fn project_filter_orders_descendants_scope_for_explicit_session_and_filter_queries() {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Thread, agent_thread_identity};
        use crate::ledger::entities::{Basis, Confidence, Relationship, RelationshipKind};
        use crate::ledger::scope::IdentityBasis;

        let make_session = |agent: Agent, native: &str, project: Basis<String>| {
            let identity = agent_thread_identity(agent, native).expect("identity");
            let id = identity.id.clone();
            let mut native_key = BTreeMap::new();
            native_key.insert("conversation_id".to_owned(), native.to_owned());
            let thread = Thread {
                identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed("test".to_owned()),
                initiator: Basis::Unknown,
                purpose: Basis::Unknown,
                execution_environment: Basis::Observed("local".to_owned()),
                project,
                account: Basis::Unknown,
                evidence: Vec::new(),
            };
            (id, IndexedSession { thread, agent, source_paths: Vec::new() })
        };

        // Cross-project parent/child/grandchild tree:
        // parent (`other`) -> child (`squares`) -> grandchild (`fdu`), plus unrelated `other2`.
        let mut index = SessionIndex::default();
        let (parent, s_parent) =
            make_session(Agent::Antigravity, "conv-parent", Basis::Observed("other".to_owned()));
        let (child, s_child) =
            make_session(Agent::Antigravity, "conv-child", Basis::Observed("squares".to_owned()));
        let (grandchild, s_grandchild) =
            make_session(Agent::Antigravity, "conv-grand", Basis::Observed("fdu".to_owned()));
        let (unrelated, s_unrelated) =
            make_session(Agent::Antigravity, "conv-other2", Basis::Observed("squares".to_owned()));
        for (id, sess) in [
            (parent.clone(), s_parent),
            (child.clone(), s_child),
            (grandchild.clone(), s_grandchild),
            (unrelated.clone(), s_unrelated),
        ] {
            index.sessions.insert(id, sess);
        }
        index.relationships.push(Relationship {
            kind: RelationshipKind::Spawn,
            from: parent.clone(),
            to: child.clone(),
            confidence: Confidence::Proven,
            evidence: Vec::new(),
        });
        index.relationships.push(Relationship {
            kind: RelationshipKind::Spawn,
            from: child.clone(),
            to: grandchild.clone(),
            confidence: Confidence::Proven,
            evidence: Vec::new(),
        });

        // 1. Explicit `--session <parent> --project squares` (default scope = Descendants)
        // expands parent's subtree first, then filters to `squares` -> `{child}` (not `unrelated`).
        let explicit_default = index
            .select(&SelectionQuery {
                sessions: vec![OsString::from("conv-parent")],
                projects: BTreeSet::from(["squares".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("explicit default scope");
        assert_eq!(explicit_default, BTreeSet::from([child.clone()]));

        // 2. Explicit `--session <parent> --scope descendants --project squares` -> `{child}`.
        let explicit_desc = index
            .select(&SelectionQuery {
                sessions: vec![OsString::from("conv-parent")],
                scope: Some(Scope::Descendants),
                projects: BTreeSet::from(["squares".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("explicit descendants scope");
        assert_eq!(explicit_desc, BTreeSet::from([child.clone()]));

        // 3. Explicit `--session <parent> --scope self --project squares` -> empty (parent is `other`).
        let explicit_self = index
            .select(&SelectionQuery {
                sessions: vec![OsString::from("conv-parent")],
                scope: Some(Scope::SelfOnly),
                projects: BTreeSet::from(["squares".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("explicit self scope");
        assert!(explicit_self.is_empty());

        // 4. Filter-only `--project other` (default scope = SelfOnly) -> `{parent}`.
        let filter_default = index
            .select(&SelectionQuery {
                projects: BTreeSet::from(["other".to_owned()]),
                ..SelectionQuery::default()
            })
            .expect("filter default scope");
        assert_eq!(filter_default, BTreeSet::from([parent.clone()]));

        // 5. Filter-only `--project other --scope descendants` -> includes cross-project
        // descendants `{parent, child, grandchild}` (but not `unrelated`).
        let filter_desc = index
            .select(&SelectionQuery {
                projects: BTreeSet::from(["other".to_owned()]),
                scope: Some(Scope::Descendants),
                ..SelectionQuery::default()
            })
            .expect("filter descendants scope");
        assert_eq!(
            filter_desc,
            BTreeSet::from([parent.clone(), child.clone(), grandchild.clone()])
        );
        assert!(!filter_desc.contains(&unrelated));

        // 6. `--project` + `--exclude-project` with `--scope descendants`: excludes `squares`
        // while keeping `parent` (`other`) and non-excluded descendant `grandchild` (`fdu`).
        let filter_desc_excl = index
            .select(&SelectionQuery {
                projects: BTreeSet::from(["oth*".to_owned()]),
                exclude_projects: BTreeSet::from(["squ*".to_owned()]),
                scope: Some(Scope::Descendants),
                ..SelectionQuery::default()
            })
            .expect("filter descendants with exclude");
        assert_eq!(filter_desc_excl, BTreeSet::from([parent, grandchild]));
        assert!(!filter_desc_excl.contains(&child));
        assert!(!filter_desc_excl.contains(&unrelated));
    }

    #[test]
    fn glob_matches_covers_wildcards_unicode_and_adversarial_inputs() {
        use super::{glob_matches, project_matches_filter};

        assert!(glob_matches("", ""));
        assert!(!glob_matches("", "a"));
        assert!(glob_matches("*", ""));
        assert!(glob_matches("***", ""));
        assert!(!glob_matches("?", ""));
        assert!(glob_matches("?", "a"));
        assert!(glob_matches("?", "é"));
        assert!(!glob_matches("?", "ab"));
        assert!(glob_matches("xflock*", "xflock"));
        assert!(glob_matches("xflock*", "xflock-rs"));
        assert!(!glob_matches("xflock*", "unknown"));
        assert!(glob_matches("proj-?-*", "proj-a-123"));
        assert!(!glob_matches("proj-?-*", "proj-ab-123"));
        assert!(glob_matches("*core*", "urollup-core-v1"));
        assert!(!glob_matches("*core", "urollup-core-v1"));

        // Adversarial catastrophic-backtracking shape completes immediately.
        let pat = format!("{}b", "*a".repeat(200));
        let txt = format!("{}c", "a".repeat(2000));
        assert!(!glob_matches(&pat, &txt));
        let txt_match = format!("{}b", "a".repeat(2000));
        assert!(glob_matches(&pat, &txt_match));

        // Combined include/exclude semantics including `unknown`.
        let inc = BTreeSet::from(["xflock*".to_owned()]);
        let exc = BTreeSet::from(["*-old".to_owned()]);
        assert!(project_matches_filter("xflock", &inc, &exc));
        assert!(project_matches_filter("xflock-rs", &inc, &exc));
        assert!(!project_matches_filter("xflock-old", &inc, &exc));
        assert!(!project_matches_filter("unknown", &inc, &exc));

        let only_exc = BTreeSet::from(["tmp-*".to_owned()]);
        assert!(project_matches_filter("unknown", &BTreeSet::new(), &only_exc));
        assert!(!project_matches_filter("tmp-scratch", &BTreeSet::new(), &only_exc));
        assert!(!project_matches_filter(
            "unknown",
            &BTreeSet::new(),
            &BTreeSet::from(["unknown".to_owned()])
        ));
    }

    #[test]
    fn qualified_session_slash_agent_selector_disambiguates_subagents() {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Thread, agent_thread_identity};
        use crate::ledger::entities::Basis;
        use crate::ledger::scope::IdentityBasis;

        let make_sub = |session: &str, agent: &str| {
            let native = format!("{session}/{agent}");
            let identity = agent_thread_identity(Agent::Claude, &native).expect("identity");
            let id = identity.id.clone();
            let mut native_key = BTreeMap::new();
            native_key.insert("session_id".to_owned(), session.to_owned());
            native_key.insert("agent_id".to_owned(), agent.to_owned());
            let thread = Thread {
                identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed("subagent".to_owned()),
                initiator: Basis::Unknown,
                purpose: Basis::Unknown,
                execution_environment: Basis::Observed("local".to_owned()),
                project: Basis::Observed("proj".to_owned()),
                account: Basis::Unknown,
                evidence: Vec::new(),
            };
            (id, IndexedSession { thread, agent: Agent::Claude, source_paths: Vec::new() })
        };

        let mut index = SessionIndex::default();
        let (id1, s1) = make_sub("sess-one", "agent-shared");
        let (id2, s2) = make_sub("sess-two", "agent-shared");
        index.sessions.insert(id1.clone(), s1);
        index.sessions.insert(id2.clone(), s2);

        // Bare agent ID is ambiguous across both sessions.
        assert!(matches!(
            index.resolve(OsStr::new("agent-shared")),
            Err(SelectionError::AmbiguousSelector { count: 2, .. })
        ));
        // Qualified `<session>/<agent>` resolves uniquely in both `resolve` and `SelectorLookup`.
        assert_eq!(index.resolve(OsStr::new("sess-one/agent-shared")).unwrap(), id1);
        assert_eq!(index.resolve(OsStr::new("sess-two/agent-shared")).unwrap(), id2);

        let both = index
            .select(&SelectionQuery {
                sessions: vec![
                    OsString::from("sess-one/agent-shared"),
                    OsString::from("sess-two/agent-shared"),
                ],
                scope: Some(Scope::SelfOnly),
                ..SelectionQuery::default()
            })
            .expect("multi-selector lookup resolves qualified subagent selectors");
        assert_eq!(both, BTreeSet::from([id1, id2]));
    }

    #[test]
    fn parent_of_returns_canonical_descendant_defining_parent_and_ignores_forks_and_self_loops() {
        use std::collections::BTreeMap;

        use super::{IndexedSession, Relationship, Thread, agent_thread_identity};
        use crate::ledger::entities::{Basis, Confidence, RelationshipKind};
        use crate::ledger::scope::IdentityBasis;

        let make_thread = |native: &str| {
            let identity = agent_thread_identity(Agent::Codex, native).expect("identity");
            let id = identity.id.clone();
            let mut native_key = BTreeMap::new();
            native_key.insert("thread_id".to_owned(), native.to_owned());
            let thread = Thread {
                identity,
                basis: IdentityBasis::Native,
                aliases: Vec::new(),
                native_key,
                source: Basis::Observed("cli".to_owned()),
                initiator: Basis::Unknown,
                purpose: Basis::Unknown,
                execution_environment: Basis::Observed("local".to_owned()),
                project: Basis::Observed("proj".to_owned()),
                account: Basis::Unknown,
                evidence: Vec::new(),
            };
            (id, IndexedSession { thread, agent: Agent::Codex, source_paths: Vec::new() })
        };

        let mut index = SessionIndex::default();
        let (parent_id, parent) = make_thread("t-parent");
        let (child_id, child) = make_thread("t-child");
        let (fork_id, fork) = make_thread("t-fork");
        let (unindexed_parent, _) = make_thread("t-missing");
        index.sessions.insert(parent_id.clone(), parent);
        index.sessions.insert(child_id.clone(), child);
        index.sessions.insert(fork_id.clone(), fork);

        index.relationships = vec![
            Relationship {
                kind: RelationshipKind::Fork,
                from: parent_id.clone(),
                to: fork_id.clone(),
                confidence: Confidence::Proven,
                evidence: Vec::new(),
            },
            Relationship {
                kind: RelationshipKind::Spawn,
                from: child_id.clone(),
                to: child_id.clone(),
                confidence: Confidence::Proven,
                evidence: Vec::new(),
            },
            Relationship {
                kind: RelationshipKind::Spawn,
                from: unindexed_parent.clone(),
                to: child_id.clone(),
                confidence: Confidence::Proven,
                evidence: Vec::new(),
            },
            Relationship {
                kind: RelationshipKind::Spawn,
                from: parent_id.clone(),
                to: child_id.clone(),
                confidence: Confidence::Proven,
                evidence: Vec::new(),
            },
        ];

        assert_eq!(index.parent_of(&parent_id), None);
        assert_eq!(index.parent_of(&fork_id), None, "Fork edges do not define descendants");
        assert_eq!(
            index.parent_of(&child_id),
            Some(&parent_id),
            "prefers indexed parent over unindexed parent and ignores self-loops"
        );
        assert_eq!(
            index.resolve_all(&[OsString::from("t-child"), OsString::from("t-parent")]).unwrap(),
            vec![child_id, parent_id]
        );
    }
}
