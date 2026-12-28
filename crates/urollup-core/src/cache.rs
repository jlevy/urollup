//! Local rebuildable SQLite discovery metadata cache (`uro-43ad`).
//!
//! Stores per-file staleness fingerprints and lightweight discovery/accounting metadata
//! (thread identity, lineage links, resolved project, earliest/latest request timestamps,
//! and conservative copy-safety flags) so repeated filtered runs (`--project`,
//! `--exclude-project`, `--since`, `--session`, and `--current`) avoid re-opening and
//! re-decoding unchanged files outside the active query.
//!
//! Every entry is strictly advisory and rebuildable: any filesystem mismatch on
//! `(len, mtime_ns, dev, ino, adapter_version, schema_version)` invalidates the entry, and
//! any I/O or SQLite error degrades cleanly to uncached behavior without aborting a run.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::selection::Agent;
use crate::sources::roots::SourceFileMeta;

/// Current SQLite cache table schema version. Bump on any incompatible column change.
pub const CACHE_SCHEMA_VERSION: u32 = 1;

/// Environment variable overriding the directory where `discovery-v1.sqlite` is stored.
pub const CACHE_DIR_ENV: &str = "UROLLUP_CACHE_DIR";

/// Default SQLite filename inside the resolved cache directory.
pub const CACHE_FILENAME: &str = "discovery-v1.sqlite";

/// Per-agent adapter cache version. Bump whenever an agent's lineage, timestamp, or
/// project attribution rules change in a way that invalidates cached metadata.
pub const fn adapter_cache_version(agent: Agent) -> u32 {
    match agent {
        Agent::Claude | Agent::Codex | Agent::Antigravity | Agent::Pi => 1,
    }
}

/// Errors returned when opening or querying the local metadata cache.
/// Callers should degrade gracefully to uncached execution rather than aborting.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// Failed to create or set permissions on the cache directory or file.
    #[error("cache filesystem error: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite failed to open, initialize, read, or write the cache database.
    #[error("cache sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// Failed to serialize or deserialize `linked_threads_json`.
    #[error("cache json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Cached discovery and timestamp metadata for one canonical source file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CachedSourceMeta {
    /// Coding agent that wrote this source.
    pub agent: Agent,
    /// Primary native thread ID (e.g. Codex `thread_id`, Antigravity `conversation_id`,
    /// or Claude `session` / `session/agent`).
    pub thread_id: String,
    /// Native session ID when distinct from or parent of `thread_id` (e.g. Claude subagents).
    pub native_session: Option<String>,
    /// Direct parent thread ID when known.
    pub parent_thread: Option<String>,
    /// All linked thread/session IDs that must stay in the same connected component for
    /// lineage and copy deduplication.
    pub linked_threads: Vec<String>,
    /// Conclusive project attribution:
    /// - `Some(Some(name))`: conclusively attributed to `name`;
    /// - `Some(None)`: conclusively unattributed (`unknown`);
    /// - `None`: project not yet conclusively known.
    pub project: Option<Option<String>>,
    /// Earliest counted request timestamp in nanoseconds since Unix epoch, if any.
    pub first_ts_ns: Option<i128>,
    /// Latest counted request timestamp in nanoseconds since Unix epoch, if any.
    pub last_ts_ns: Option<i128>,
    /// Whether this source contributed at least one usage-bearing request.
    pub has_usage: bool,
    /// Conservative safety flag: `true` if this file had unreadable/malformed sections,
    /// pending tails, snapshot losses, or unverified cross-file copies and must not be
    /// pruned by `--since`.
    pub may_have_external_copies: bool,
    /// `true` when `first_ts_ns`, `last_ts_ns`, `has_usage`, and full cross-file
    /// `linked_threads` were captured from a complete decode (as opposed to a header peek).
    pub timestamps_complete: bool,
}

/// One complete cache row combining key, staleness fingerprint, and cached metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CacheEntry {
    /// Canonical filesystem path of the primary source file.
    pub canonical_path: PathBuf,
    /// Filesystem staleness fingerprint captured during discovery.
    pub file_meta: SourceFileMeta,
    /// Cached metadata associated with that exact fingerprint.
    pub data: CachedSourceMeta,
}

/// Resolves the default cache SQLite path from the process environment.
pub fn default_cache_path() -> Option<PathBuf> {
    resolve_cache_path(
        std::env::var_os(CACHE_DIR_ENV).as_deref(),
        std::env::var_os("XDG_CACHE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
        std::env::var_os("LOCALAPPDATA").as_deref(),
    )
}

/// Pure helper resolving the cache SQLite path from explicit environment values.
pub fn resolve_cache_path(
    override_dir: Option<&OsStr>,
    xdg_cache_home: Option<&OsStr>,
    home: Option<&OsStr>,
    local_app_data: Option<&OsStr>,
) -> Option<PathBuf> {
    if let Some(dir) = override_dir.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(dir).join(CACHE_FILENAME));
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (xdg_cache_home, home);
        let base = local_app_data.filter(|value| !value.is_empty())?;
        Some(PathBuf::from(base).join("urollup").join("cache").join(CACHE_FILENAME))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = local_app_data;
        if let Some(xdg) = xdg_cache_home.filter(|value| !value.is_empty()) {
            return Some(PathBuf::from(xdg).join("urollup").join(CACHE_FILENAME));
        }
        let home = home.filter(|value| !value.is_empty())?;
        Some(
            PathBuf::from(home).join("Library").join("Caches").join("urollup").join(CACHE_FILENAME),
        )
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = local_app_data;
        if let Some(xdg) = xdg_cache_home.filter(|value| !value.is_empty()) {
            return Some(PathBuf::from(xdg).join("urollup").join(CACHE_FILENAME));
        }
        let home = home.filter(|value| !value.is_empty())?;
        Some(PathBuf::from(home).join(".cache").join("urollup").join(CACHE_FILENAME))
    }
}

/// Connection handle to the local rebuildable SQLite discovery cache.
pub struct DiscoveryCache {
    conn: Connection,
    path: PathBuf,
}

const CREATE_SCHEMA_SQL: &str = "\
CREATE TABLE IF NOT EXISTS discovery_cache (
    canonical_path TEXT PRIMARY KEY NOT NULL,
    file_len INTEGER NOT NULL,
    mtime_ns TEXT NOT NULL,
    dev INTEGER NOT NULL,
    ino INTEGER NOT NULL,
    adapter_version INTEGER NOT NULL,
    schema_version INTEGER NOT NULL,
    agent TEXT NOT NULL,
    thread_id TEXT NOT NULL,
    native_session TEXT,
    parent_thread TEXT,
    linked_threads_json TEXT NOT NULL,
    project_known INTEGER NOT NULL,
    project TEXT,
    first_ts_ns TEXT,
    last_ts_ns TEXT,
    has_usage INTEGER NOT NULL,
    may_have_external_copies INTEGER NOT NULL,
    timestamps_complete INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS idx_discovery_cache_agent_thread
    ON discovery_cache (agent, thread_id);
";

impl DiscoveryCache {
    /// Opens (or creates) the SQLite cache at `path`.
    ///
    /// When `rebuild` is `true`, clears all existing entries (and removes/recreates a
    /// corrupted database file if opening fails).
    pub fn open(path: &Path, rebuild: bool) -> Result<Self, CacheError> {
        ensure_cache_parent_dir(path)?;
        match Self::open_inner(path, rebuild) {
            Ok(cache) => Ok(cache),
            Err(err) if rebuild => {
                // On explicit `--rebuild-cache`, attempt to replace a corrupt DB file.
                let _ = fs::remove_file(path);
                remove_sqlite_sidecars(path);
                Self::open_inner(path, false).map_err(|_| err)
            }
            Err(err) => Err(err),
        }
    }

    fn open_inner(path: &Path, clear_existing: bool) -> Result<Self, CacheError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags)?;
        restrict_file_permissions(path);
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        conn.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA busy_timeout = 5000;")?;
        // WAL improves concurrent read/write performance; fall back cleanly if unsupported.
        let _ = conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;");
        conn.execute_batch(CREATE_SCHEMA_SQL)?;
        if clear_existing {
            conn.execute("DELETE FROM discovery_cache", [])?;
        }
        restrict_file_permissions(path);
        Ok(Self { conn, path: path.to_owned() })
    }

    /// Filesystem path of this cache database.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Looks up cached metadata for `(canonical_path, file_meta)` pairs of `agent`.
    ///
    /// Only entries whose `(file_len, mtime_ns, dev, ino, adapter_version, schema_version)`
    /// match identically are returned.
    pub fn get_many(
        &self,
        agent: Agent,
        keys: &[(&Path, SourceFileMeta)],
    ) -> Result<HashMap<PathBuf, CachedSourceMeta>, CacheError> {
        if keys.is_empty() {
            return Ok(HashMap::new());
        }
        let agent_tok = agent.token();
        let adapter_ver = i64::from(adapter_cache_version(agent));
        let schema_ver = i64::from(CACHE_SCHEMA_VERSION);
        let mut hits = HashMap::new();

        if keys.len() <= 256 {
            let mut stmt = self.conn.prepare(
                "SELECT file_len, mtime_ns, dev, ino, adapter_version, schema_version, \
                        thread_id, native_session, parent_thread, linked_threads_json, \
                        project_known, project, first_ts_ns, last_ts_ns, \
                        has_usage, may_have_external_copies, timestamps_complete \
                 FROM discovery_cache \
                 WHERE canonical_path = ?1 AND agent = ?2",
            )?;
            for &(path, expected) in keys {
                let Some(path_str) = path.to_str() else { continue };
                let row: Option<(SourceFileMeta, i64, i64, CachedSourceMeta)> = stmt
                    .query_row(params![path_str, agent_tok], |row| decode_row(agent, row, 0))
                    .optional()?;
                if let Some((stored_meta, stored_adapter, stored_schema, data)) = row
                    && stored_meta == expected
                    && stored_adapter == adapter_ver
                    && stored_schema == schema_ver
                {
                    hits.insert(path.to_owned(), data);
                }
            }
            return Ok(hits);
        }

        let wanted: HashMap<&str, (&Path, SourceFileMeta)> = keys
            .iter()
            .filter_map(|&(path, meta)| path.to_str().map(|s| (s, (path, meta))))
            .collect();
        let mut stmt = self.conn.prepare(
            "SELECT canonical_path, file_len, mtime_ns, dev, ino, adapter_version, schema_version, \
                    thread_id, native_session, parent_thread, linked_threads_json, \
                    project_known, project, first_ts_ns, last_ts_ns, \
                    has_usage, may_have_external_copies, timestamps_complete \
             FROM discovery_cache \
             WHERE agent = ?1 AND adapter_version = ?2 AND schema_version = ?3",
        )?;
        let mut rows = stmt.query(params![agent_tok, adapter_ver, schema_ver])?;
        while let Some(row) = rows.next()? {
            let path_str: String = row.get(0)?;
            let Some(&(path, expected)) = wanted.get(path_str.as_str()) else {
                continue;
            };
            let (stored_meta, stored_adapter, stored_schema, data) = decode_row(agent, row, 1)?;
            if stored_meta == expected
                && stored_adapter == adapter_ver
                && stored_schema == schema_ver
            {
                hits.insert(path.to_owned(), data);
            }
        }
        Ok(hits)
    }

    /// Returns all schema- and adapter-valid cached entries for `agent`.
    ///
    /// Used by fast `--current` discovery to locate a thread's cached connected component
    /// without walking an entire agent root.
    pub fn entries_for_agent(&self, agent: Agent) -> Result<Vec<CacheEntry>, CacheError> {
        let agent_tok = agent.token();
        let adapter_ver = i64::from(adapter_cache_version(agent));
        let schema_ver = i64::from(CACHE_SCHEMA_VERSION);
        let mut stmt = self.conn.prepare(
            "SELECT canonical_path, file_len, mtime_ns, dev, ino, adapter_version, schema_version, \
                    thread_id, native_session, parent_thread, linked_threads_json, \
                    project_known, project, first_ts_ns, last_ts_ns, \
                    has_usage, may_have_external_copies, timestamps_complete \
             FROM discovery_cache \
             WHERE agent = ?1 AND adapter_version = ?2 AND schema_version = ?3",
        )?;
        let mut rows = stmt.query(params![agent_tok, adapter_ver, schema_ver])?;
        let mut entries = Vec::new();
        while let Some(row) = rows.next()? {
            let path_str: String = row.get(0)?;
            let (file_meta, stored_adapter, stored_schema, data) = decode_row(agent, row, 1)?;
            if stored_adapter == adapter_ver && stored_schema == schema_ver {
                entries.push(CacheEntry {
                    canonical_path: PathBuf::from(path_str),
                    file_meta,
                    data,
                });
            }
        }
        Ok(entries)
    }

    /// Inserts or updates a batch of cache entries in a single transaction.
    pub fn upsert_batch(&mut self, entries: &[CacheEntry]) -> Result<(), CacheError> {
        if entries.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO discovery_cache (
                    canonical_path, file_len, mtime_ns, dev, ino,
                    adapter_version, schema_version, agent, thread_id,
                    native_session, parent_thread, linked_threads_json,
                    project_known, project, first_ts_ns, last_ts_ns,
                    has_usage, may_have_external_copies, timestamps_complete
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16,
                    ?17, ?18, ?19
                )
                ON CONFLICT(canonical_path) DO UPDATE SET
                    file_len = excluded.file_len,
                    mtime_ns = excluded.mtime_ns,
                    dev = excluded.dev,
                    ino = excluded.ino,
                    adapter_version = excluded.adapter_version,
                    schema_version = excluded.schema_version,
                    agent = excluded.agent,
                    thread_id = excluded.thread_id,
                    native_session = excluded.native_session,
                    parent_thread = excluded.parent_thread,
                    linked_threads_json = excluded.linked_threads_json,
                    project_known = excluded.project_known,
                    project = excluded.project,
                    first_ts_ns = excluded.first_ts_ns,
                    last_ts_ns = excluded.last_ts_ns,
                    has_usage = excluded.has_usage,
                    may_have_external_copies = excluded.may_have_external_copies,
                    timestamps_complete = excluded.timestamps_complete",
            )?;
            let schema_ver = i64::from(CACHE_SCHEMA_VERSION);
            for entry in entries {
                let Some(path_str) = entry.canonical_path.to_str() else {
                    continue;
                };
                let linked_json = serde_json::to_string(&entry.data.linked_threads)?;
                let (project_known, project_val): (i64, Option<&str>) = match &entry.data.project {
                    Some(Some(name)) => (1, Some(name.as_str())),
                    Some(None) => (1, None),
                    None => (0, None),
                };
                let first_ts = entry.data.first_ts_ns.map(|ns| ns.to_string());
                let last_ts = entry.data.last_ts_ns.map(|ns| ns.to_string());
                stmt.execute(params![
                    path_str,
                    u64_to_sql(entry.file_meta.len),
                    entry.file_meta.mtime_ns.to_string(),
                    u64_to_sql(entry.file_meta.dev),
                    u64_to_sql(entry.file_meta.ino),
                    i64::from(adapter_cache_version(entry.data.agent)),
                    schema_ver,
                    entry.data.agent.token(),
                    entry.data.thread_id.as_str(),
                    entry.data.native_session.as_deref(),
                    entry.data.parent_thread.as_deref(),
                    linked_json,
                    project_known,
                    project_val,
                    first_ts.as_deref(),
                    last_ts.as_deref(),
                    i64::from(entry.data.has_usage),
                    i64::from(entry.data.may_have_external_copies),
                    i64::from(entry.data.timestamps_complete),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

fn decode_row(
    agent: Agent,
    row: &rusqlite::Row<'_>,
    offset: usize,
) -> rusqlite::Result<(SourceFileMeta, i64, i64, CachedSourceMeta)> {
    let file_len: i64 = row.get(offset)?;
    let mtime_str: String = row.get(offset + 1)?;
    let dev: i64 = row.get(offset + 2)?;
    let ino: i64 = row.get(offset + 3)?;
    let adapter_ver: i64 = row.get(offset + 4)?;
    let schema_ver: i64 = row.get(offset + 5)?;
    let thread_id: String = row.get(offset + 6)?;
    let native_session: Option<String> = row.get(offset + 7)?;
    let parent_thread: Option<String> = row.get(offset + 8)?;
    let linked_json: String = row.get(offset + 9)?;
    let project_known: i64 = row.get(offset + 10)?;
    let project_raw: Option<String> = row.get(offset + 11)?;
    let first_ts_raw: Option<String> = row.get(offset + 12)?;
    let last_ts_raw: Option<String> = row.get(offset + 13)?;
    let has_usage: i64 = row.get(offset + 14)?;
    let may_have_external_copies: i64 = row.get(offset + 15)?;
    let timestamps_complete: i64 = row.get(offset + 16)?;

    let mtime_ns = mtime_str.parse::<i128>().map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            offset + 1,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid mtime_ns")),
        )
    })?;
    let linked_threads: Vec<String> = serde_json::from_str(&linked_json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(
            offset + 9,
            rusqlite::types::Type::Text,
            Box::new(err),
        )
    })?;
    let first_ts_ns = first_ts_raw.map(|s| s.parse::<i128>()).transpose().map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            offset + 12,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid first_ts")),
        )
    })?;
    let last_ts_ns = last_ts_raw.map(|s| s.parse::<i128>()).transpose().map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            offset + 13,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid last_ts")),
        )
    })?;

    let file_meta = SourceFileMeta {
        len: sql_to_u64(file_len),
        mtime_ns,
        dev: sql_to_u64(dev),
        ino: sql_to_u64(ino),
    };
    let project = if project_known != 0 { Some(project_raw) } else { None };
    let data = CachedSourceMeta {
        agent,
        thread_id,
        native_session,
        parent_thread,
        linked_threads,
        project,
        first_ts_ns,
        last_ts_ns,
        has_usage: has_usage != 0,
        may_have_external_copies: may_have_external_copies != 0,
        timestamps_complete: timestamps_complete != 0,
    };
    Ok((file_meta, adapter_ver, schema_ver, data))
}

const fn u64_to_sql(value: u64) -> i64 {
    i64::from_ne_bytes(value.to_ne_bytes())
}

const fn sql_to_u64(value: i64) -> u64 {
    u64::from_ne_bytes(value.to_ne_bytes())
}

fn ensure_cache_parent_dir(path: &Path) -> Result<(), std::io::Error> {
    let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return Ok(());
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        let existed = parent.exists();
        fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
        if !existed {
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn restrict_file_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        for suffix in ["-wal", "-shm"] {
            let mut sidecar = path.as_os_str().to_owned();
            sidecar.push(suffix);
            let sidecar_path = PathBuf::from(sidecar);
            if sidecar_path.exists() {
                let _ = fs::set_permissions(&sidecar_path, fs::Permissions::from_mode(0o600));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn remove_sqlite_sidecars(path: &Path) {
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        let _ = fs::remove_file(PathBuf::from(sidecar));
    }
}

/// Queries optional read-only `conversation_summaries.db` files directly under
/// `app_data_roots` to find every transitive descendant conversation ID of `root_conv_id`
/// for fast `--current` Antigravity discovery (`uro-kxna`).
///
/// Returns `None` if any `conversation_summaries.db` failed to open or query so the caller
/// falls back safely to a full root walk (which reports the incomplete DB diagnostic).
pub fn antigravity_descendant_ids(
    app_data_roots: &[PathBuf],
    root_conv_id: &str,
) -> Option<BTreeSet<String>> {
    const MAX_ROWS: usize = 1_000_000;
    const MAX_FIELD_BYTES: usize = 64 * 1024;

    let mut db_paths: BTreeSet<PathBuf> = BTreeSet::new();
    for root in app_data_roots {
        let Ok(canonical_root) = fs::canonicalize(root) else { continue };
        let direct = root.join("conversation_summaries.db");
        let Ok(meta) = fs::symlink_metadata(&direct) else { continue };
        let candidate = if meta.file_type().is_symlink() {
            let Ok(target) = fs::canonicalize(&direct) else { continue };
            if !target.starts_with(&canonical_root) || !target.is_file() {
                continue;
            }
            target
        } else if meta.is_file() {
            fs::canonicalize(&direct).unwrap_or(direct)
        } else {
            continue;
        };
        db_paths.insert(candidate);
    }

    let mut children_by_parent: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for db_path in db_paths {
        let conn = open_readonly_summary_db(&db_path).ok()?;
        let table_sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'conversation_summaries'",
                [],
                |row| row.get(0),
            )
            .ok()?;
        if table_sql.trim_start().to_ascii_uppercase().starts_with("CREATE VIRTUAL TABLE") {
            return None;
        }
        let mut stmt = conn
            .prepare(
                "SELECT substr(conversation_id, 1, 65537), \
                        substr(parent_conversation_id, 1, 65537) \
                 FROM conversation_summaries \
                 WHERE parent_conversation_id IS NOT NULL AND parent_conversation_id != ''",
            )
            .ok()?;
        let mut rows = stmt.query([]).ok()?;
        let mut scanned = 0_usize;
        while let Some(row) = rows.next().ok()? {
            scanned = scanned.saturating_add(1);
            if scanned > MAX_ROWS {
                break;
            }
            let child: String = row.get(0).ok()?;
            let parent: String = row.get(1).ok()?;
            if child.len() > MAX_FIELD_BYTES
                || parent.len() > MAX_FIELD_BYTES
                || child.is_empty()
                || parent.is_empty()
                || child == parent
            {
                continue;
            }
            children_by_parent.entry(parent).or_default().push(child);
        }
    }

    let mut descendants = BTreeSet::new();
    let mut queue = VecDeque::from([root_conv_id.to_owned()]);
    let mut visited = BTreeSet::from([root_conv_id.to_owned()]);
    while let Some(current) = queue.pop_front() {
        if let Some(children) = children_by_parent.get(&current) {
            for child in children {
                if visited.insert(child.clone()) {
                    descendants.insert(child.clone());
                    queue.push_back(child.clone());
                }
            }
        }
    }
    Some(descendants)
}

fn open_readonly_summary_db(path: &Path) -> Result<Connection, rusqlite::Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = match Connection::open_with_flags(path, flags) {
        Ok(conn) if conn.query_row("SELECT 1", [], |_| Ok(())).is_ok() => conn,
        _ => {
            let raw = path.to_string_lossy();
            let mut encoded = String::with_capacity(raw.len());
            for ch in raw.replace('\\', "/").chars() {
                match ch {
                    '?' => encoded.push_str("%3f"),
                    '#' => encoded.push_str("%23"),
                    '%' => encoded.push_str("%25"),
                    other => encoded.push(other),
                }
            }
            let uri = format!("file:{encoded}?immutable=1");
            Connection::open_with_flags(uri, flags | OpenFlags::SQLITE_OPEN_URI)?
        }
    };
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.execute_batch(
        "PRAGMA query_only = ON; PRAGMA trusted_schema = OFF; PRAGMA busy_timeout = 2000;",
    )?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::PathBuf;

    use tempfile::tempdir;

    use super::{
        CACHE_FILENAME, CacheEntry, CachedSourceMeta, DiscoveryCache, antigravity_descendant_ids,
        resolve_cache_path,
    };
    use crate::selection::Agent;
    use crate::sources::roots::SourceFileMeta;

    fn sample_meta() -> SourceFileMeta {
        SourceFileMeta { len: 4096, mtime_ns: 1_790_000_000_123_456_789, dev: 42, ino: 9001 }
    }

    fn sample_entry(path: &str, agent: Agent, meta: SourceFileMeta) -> CacheEntry {
        CacheEntry {
            canonical_path: PathBuf::from(path),
            file_meta: meta,
            data: CachedSourceMeta {
                agent,
                thread_id: "thread-1".to_owned(),
                native_session: Some("sess-1".to_owned()),
                parent_thread: Some("parent-0".to_owned()),
                linked_threads: vec!["parent-0".to_owned(), "fork-2".to_owned()],
                project: Some(Some("urollup".to_owned())),
                first_ts_ns: Some(1_789_000_000_000_000_000),
                last_ts_ns: Some(1_789_500_000_000_000_000),
                has_usage: true,
                may_have_external_copies: false,
                timestamps_complete: true,
            },
        }
    }

    #[test]
    fn cache_round_trip_and_staleness_invalidation() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("cache").join(CACHE_FILENAME);
        let mut cache = DiscoveryCache::open(&db_path, false).expect("open cache");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let dir_mode = fs::metadata(db_path.parent().unwrap()).unwrap().permissions().mode();
            assert_eq!(dir_mode & 0o777, 0o700);
            let file_mode = fs::metadata(&db_path).unwrap().permissions().mode();
            assert_eq!(file_mode & 0o777, 0o600);
        }

        let meta = sample_meta();
        let entry = sample_entry("/tmp/a.jsonl", Agent::Codex, meta);
        cache.upsert_batch(std::slice::from_ref(&entry)).expect("upsert");

        // Exact fingerprint hits.
        let hits = cache
            .get_many(Agent::Codex, &[(entry.canonical_path.as_path(), meta)])
            .expect("get_many");
        assert_eq!(hits.get(&entry.canonical_path), Some(&entry.data));

        // Changing any fingerprint field misses.
        for changed in [
            SourceFileMeta { len: meta.len + 1, ..meta },
            SourceFileMeta { mtime_ns: meta.mtime_ns + 1, ..meta },
            SourceFileMeta { dev: meta.dev + 1, ..meta },
            SourceFileMeta { ino: meta.ino + 1, ..meta },
        ] {
            let miss = cache
                .get_many(Agent::Codex, &[(entry.canonical_path.as_path(), changed)])
                .expect("get_many");
            assert!(miss.is_empty(), "expected miss for {changed:?}");
        }

        // Wrong agent misses.
        let wrong_agent = cache
            .get_many(Agent::Claude, &[(entry.canonical_path.as_path(), meta)])
            .expect("get_many");
        assert!(wrong_agent.is_empty());

        // `entries_for_agent` returns the stored row.
        assert_eq!(cache.entries_for_agent(Agent::Codex).expect("entries"), vec![entry.clone()]);

        // Reopen with `rebuild = true` clears existing entries.
        drop(cache);
        let rebuilt = DiscoveryCache::open(&db_path, true).expect("rebuild");
        assert!(rebuilt.entries_for_agent(Agent::Codex).expect("empty after rebuild").is_empty());
    }

    #[test]
    fn bulk_lookup_handles_over_256_entries() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join(CACHE_FILENAME);
        let mut cache = DiscoveryCache::open(&db_path, false).expect("open");
        let mut entries = Vec::new();
        for i in 0..300_u64 {
            let meta =
                SourceFileMeta { len: 100 + i, mtime_ns: 1000 + i128::from(i), dev: 1, ino: i };
            entries.push(sample_entry(&format!("/tmp/file-{i}.jsonl"), Agent::Claude, meta));
        }
        cache.upsert_batch(&entries).expect("bulk upsert");
        let keys: Vec<(&std::path::Path, SourceFileMeta)> =
            entries.iter().map(|e| (e.canonical_path.as_path(), e.file_meta)).collect();
        let hits = cache.get_many(Agent::Claude, &keys).expect("bulk get_many");
        assert_eq!(hits.len(), 300);
    }

    #[test]
    fn corrupt_cache_degrades_on_open_and_recovers_on_rebuild() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join(CACHE_FILENAME);
        fs::write(&db_path, b"not a valid sqlite database at all").expect("write garbage");

        assert!(DiscoveryCache::open(&db_path, false).is_err());

        let mut recovered = DiscoveryCache::open(&db_path, true).expect("rebuild recovers");
        let entry = sample_entry("/tmp/recovered.jsonl", Agent::Antigravity, sample_meta());
        recovered.upsert_batch(&[entry]).expect("upsert after recovery");
        assert_eq!(recovered.entries_for_agent(Agent::Antigravity).unwrap().len(), 1);
    }

    #[test]
    fn resolve_cache_path_honors_override_and_platform_defaults() {
        let override_path = resolve_cache_path(
            Some(OsStr::new("/custom/cache")),
            Some(OsStr::new("/xdg")),
            Some(OsStr::new("/home/u")),
            Some(OsStr::new("C:\\Users\\u\\AppData\\Local")),
        )
        .expect("override path");
        assert_eq!(override_path, PathBuf::from("/custom/cache").join(CACHE_FILENAME));

        #[cfg(not(target_os = "windows"))]
        {
            let xdg_path = resolve_cache_path(
                None,
                Some(OsStr::new("/xdg")),
                Some(OsStr::new("/home/u")),
                None,
            )
            .expect("xdg path");
            assert_eq!(xdg_path, PathBuf::from("/xdg/urollup").join(CACHE_FILENAME));
        }

        #[cfg(target_os = "macos")]
        {
            let mac_path =
                resolve_cache_path(None, None, Some(OsStr::new("/Users/u")), None).expect("mac");
            assert_eq!(
                mac_path,
                PathBuf::from("/Users/u/Library/Caches/urollup").join(CACHE_FILENAME)
            );
        }
    }

    #[test]
    fn antigravity_descendant_ids_finds_transitive_children_and_bails_on_corrupt_db() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("conversation_summaries.db");
        let conn = rusqlite::Connection::open(&db_path).expect("open db");
        conn.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY,
                parent_conversation_id TEXT
            );
            INSERT INTO conversation_summaries VALUES ('root', NULL);
            INSERT INTO conversation_summaries VALUES ('child-1', 'root');
            INSERT INTO conversation_summaries VALUES ('grand-1', 'child-1');
            INSERT INTO conversation_summaries VALUES ('other', NULL);",
        )
        .expect("seed db");
        drop(conn);

        let desc = antigravity_descendant_ids(&[dir.path().to_owned()], "root")
            .expect("descendants resolved");
        assert_eq!(desc, ["child-1", "grand-1"].into_iter().map(str::to_owned).collect());

        // Corrupt DB returns None so caller falls back safely to full walk.
        fs::write(&db_path, b"corrupt sqlite").expect("corrupt db");
        assert!(antigravity_descendant_ids(&[dir.path().to_owned()], "root").is_none());
    }
}
