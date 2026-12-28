//! Walking declared roots for source files (design §2.1, §2.2).
//!
//! [`discover`] walks each declared root in a deterministic order and returns the logical
//! sources it found, grouping a `.jsonl` file with its `.jsonl.zst` and `.jsonl.gz` twins
//! under one locator.
//! Its boundaries are the ones the design states:
//!
//! - **Symlinks are followed only within declared roots.** A link whose target resolves
//!   outside every root is reported as [`SkippedLinkReason::OutsideRoots`], a dangling one
//!   as [`SkippedLinkReason::Broken`], and a link back into a directory already walked as
//!   [`SkippedLinkReason::AlreadyVisited`], which also stops a loop.
//! - **Nothing is dropped silently.** A directory that cannot be read becomes an
//!   [`UnreadableEntry`], never an empty directory: `filter_map(Result::ok)` would turn "I
//!   could not read this" into "there is nothing here". A root that does not exist is
//!   listed in [`Discovery::missing_roots`] for the caller to decide about, since a
//!   missing default root is skipped while a missing named one is an error.
//! - **Locators are stable and path-shaped.** A locator is the root-relative path with
//!   `/` separators and any `.zst` or `.gz` suffix removed, so a source keeps its ID when
//!   it is compressed. Bytes that are not UTF-8 are percent-escaped rather than replaced, so two
//!   different names cannot collide into one locator.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;

use crate::progress::Progress;
use crate::sources::manifest::{Representation, SkippedLink, SkippedLinkReason};
use crate::sources::reader::LogicalSource;

/// Filesystem staleness fingerprint captured during discovery with zero extra syscalls
/// for regular files and resolved symlinks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SourceFileMeta {
    /// File byte length.
    pub len: u64,
    /// Modification time as nanoseconds since the Unix epoch (0 if unavailable).
    pub mtime_ns: i128,
    /// Device identifier (`0` on non-Unix platforms).
    pub dev: u64,
    /// Inode identifier (`0` on non-Unix platforms).
    pub ino: u64,
}

impl SourceFileMeta {
    /// Extracts staleness metadata from an already-fetched [`fs::Metadata`].
    pub fn from_metadata(meta: &fs::Metadata) -> Self {
        let len = meta.len();
        let mtime_ns = meta.modified().ok().map_or(0, system_time_to_unix_ns);
        #[cfg(unix)]
        let (dev, ino) = {
            use std::os::unix::fs::MetadataExt as _;
            (meta.dev(), meta.ino())
        };
        #[cfg(not(unix))]
        let (dev, ino) = (0, 0);
        Self { len, mtime_ns, dev, ino }
    }

    /// Modification time as a [`Timestamp`], when available and representable.
    pub fn mtime_timestamp(self) -> Option<Timestamp> {
        if self.mtime_ns == 0 {
            return None;
        }
        Timestamp::from_nanosecond(self.mtime_ns).ok()
    }
}

fn system_time_to_unix_ns(time: SystemTime) -> i128 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => i128::try_from(duration.as_nanos()).unwrap_or(i128::MAX),
        Err(earlier) => {
            let nanos = i128::try_from(earlier.duration().as_nanos()).unwrap_or(i128::MAX);
            nanos.saturating_neg()
        }
    }
}

/// One logical source found under a root.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredSource {
    /// The root it was found under.
    pub root: PathBuf,
    /// The root-relative locator, without any compression suffix.
    pub locator: String,
    /// Its plain and compressed files.
    pub files: LogicalSource,
    /// Filesystem metadata of the primary representation, captured during discovery.
    pub primary_meta: Option<SourceFileMeta>,
    /// Canonical path of the primary representation when it differs from `files.primary()`.
    pub canonical_primary: Option<PathBuf>,
}

impl DiscoveredSource {
    /// Returns the canonical path of the primary representation, falling back to the
    /// discovered primary path when already canonical or unrecorded.
    pub fn canonical_primary_path(&self) -> Option<&Path> {
        self.canonical_primary.as_deref().or_else(|| self.files.primary().map(|(path, _)| path))
    }
}

/// A path the walk could not read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnreadableEntry {
    /// The path.
    pub path: PathBuf,
    /// Why it could not be read.
    pub kind: io::ErrorKind,
}

/// What one walk of the declared roots found.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Discovery {
    /// Logical sources, ordered by root then locator.
    pub sources: Vec<DiscoveredSource>,
    /// Symlinks that were not followed.
    pub skipped_links: Vec<SkippedLink>,
    /// Roots that do not exist.
    pub missing_roots: Vec<PathBuf>,
    /// Paths that could not be read.
    pub unreadable: Vec<UnreadableEntry>,
    /// Further paths that reach a file already discovered, such as a second link to it.
    pub duplicate_paths: Vec<PathBuf>,
}

/// Walks `roots` and groups the `.jsonl`, `.jsonl.zst` and `.jsonl.gz` files under them.
pub fn discover(roots: &[PathBuf]) -> Discovery {
    discover_pruning_with_progress(roots, |_| false, None)
}

/// Walks `roots`, reporting directories read and logical sources found to `progress`.
pub fn discover_with_progress(roots: &[PathBuf], progress: Option<&Progress>) -> Discovery {
    discover_pruning_with_progress(roots, |_| false, progress)
}

/// Walks `roots`, skipping any subdirectory whose filename satisfies `skip_dir`.
pub fn discover_pruning(
    roots: &[PathBuf],
    skip_dir: impl Fn(&std::ffi::OsStr) -> bool,
) -> Discovery {
    discover_pruning_with_progress(roots, skip_dir, None)
}

/// Walks `roots`, skipping any subdirectory whose filename satisfies `skip_dir` and
/// reporting directories read and logical sources found to `progress`.
pub fn discover_pruning_with_progress(
    roots: &[PathBuf],
    skip_dir: impl Fn(&std::ffi::OsStr) -> bool,
    progress: Option<&Progress>,
) -> Discovery {
    let mut discovery = Discovery::default();
    let mut canonical_roots = Vec::new();
    let mut declared = Vec::new();
    for root in roots {
        match fs::canonicalize(root) {
            Ok(canonical) => {
                canonical_roots.push(canonical);
                declared.push(root.clone());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                discovery.missing_roots.push(root.clone());
            }
            Err(error) => {
                discovery
                    .unreadable
                    .push(UnreadableEntry { path: root.clone(), kind: error.kind() });
            }
        }
    }

    let mut seen_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut seen_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for (root, canonical_root) in declared.iter().zip(&canonical_roots) {
        let mut found: BTreeMap<String, FoundSource> = BTreeMap::new();
        let mut state = Walk {
            discovery: &mut discovery,
            found: &mut found,
            seen_files: &mut seen_files,
            seen_dirs: &mut seen_dirs,
            skip_dir: &skip_dir,
            progress,
        };
        if canonical_root.is_file() {
            if Representation::of_path(root).is_some() {
                let parent = root.parent().unwrap_or_else(|| Path::new(""));
                let meta =
                    fs::metadata(canonical_root).ok().map(|m| SourceFileMeta::from_metadata(&m));
                record_file(root, canonical_root, meta, parent, &mut state);
            } else {
                state.discovery.unreadable.push(UnreadableEntry {
                    path: root.clone(),
                    kind: io::ErrorKind::InvalidInput,
                });
            }
        } else {
            walk(root, canonical_root, &canonical_roots, &mut state);
        }
        for (locator, item) in found {
            discovery.sources.push(item.into_discovered(root.clone(), locator));
        }
    }
    discovery
}

#[derive(Default)]
struct FoundSource {
    files: LogicalSource,
    meta: [Option<SourceFileMeta>; 3],
    canonical: [Option<PathBuf>; 3],
}

impl FoundSource {
    const fn rep_slot(representation: Representation) -> usize {
        match representation {
            Representation::Plain => 0,
            Representation::Zstd => 1,
            Representation::Gzip => 2,
        }
    }

    fn insert(
        &mut self,
        path: PathBuf,
        canonical: &Path,
        meta: Option<SourceFileMeta>,
        representation: Representation,
    ) {
        let slot = Self::rep_slot(representation);
        self.meta[slot] = meta;
        self.canonical[slot] = (canonical != path).then(|| canonical.to_owned());
        self.files.insert(path, representation);
    }

    fn into_discovered(mut self, root: PathBuf, locator: String) -> DiscoveredSource {
        let slot = self.files.primary().map(|(_, rep)| Self::rep_slot(rep));
        let primary_meta = slot.and_then(|s| self.meta[s]);
        let canonical_primary = slot.and_then(|s| self.canonical[s].take());
        DiscoveredSource { root, locator, files: self.files, primary_meta, canonical_primary }
    }
}

struct Walk<'a> {
    discovery: &'a mut Discovery,
    found: &'a mut BTreeMap<String, FoundSource>,
    seen_files: &'a mut BTreeSet<PathBuf>,
    seen_dirs: &'a mut BTreeSet<PathBuf>,
    skip_dir: &'a dyn Fn(&std::ffi::OsStr) -> bool,
    progress: Option<&'a Progress>,
}

/// Walks one root: every real path first, then the symlinks it holds, so a file reached
/// both directly and through a link is recorded under its real path and the link is a
/// duplicate rather than a second source. Across roots the earlier declared root wins.
fn walk(root: &Path, canonical_root: &Path, canonical_roots: &[PathBuf], state: &mut Walk<'_>) {
    let mut stack = vec![root.to_owned()];
    let mut links: Vec<PathBuf> = Vec::new();
    state.seen_dirs.insert(canonical_root.to_owned());
    loop {
        while let Some(directory) = stack.pop() {
            if let Some(progress) = state.progress {
                progress.add_discovered(1, 0);
            }
            for path in read_sorted(&directory, state) {
                let metadata = match fs::symlink_metadata(&path) {
                    Ok(metadata) => metadata,
                    // A file or directory removed between `read_dir` and `symlink_metadata`
                    // is a benign race (`uro-57db`), not an unreadable path.
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        state
                            .discovery
                            .unreadable
                            .push(UnreadableEntry { path, kind: error.kind() });
                        continue;
                    }
                };
                let file_type = metadata.file_type();
                if file_type.is_symlink() {
                    links.push(path);
                } else if file_type.is_dir() {
                    if path.file_name().is_some_and(state.skip_dir) {
                        continue;
                    }
                    match fs::canonicalize(&path) {
                        Ok(canonical) => {
                            if state.seen_dirs.insert(canonical) {
                                stack.push(path);
                            }
                        }
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        Err(error) => {
                            state
                                .discovery
                                .unreadable
                                .push(UnreadableEntry { path, kind: error.kind() });
                        }
                    }
                } else if file_type.is_file() {
                    // Only canonicalize files that could be sources so racing or unrelated
                    // files do not cause spurious discovery errors (`uro-57db`).
                    if Representation::of_path(&path).is_none() {
                        continue;
                    }
                    let file_meta = Some(SourceFileMeta::from_metadata(&metadata));
                    match fs::canonicalize(&path) {
                        Ok(canonical) => record_file(&path, &canonical, file_meta, root, state),
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        Err(error) => {
                            state
                                .discovery
                                .unreadable
                                .push(UnreadableEntry { path, kind: error.kind() });
                        }
                    }
                }
            }
        }
        if links.is_empty() {
            return;
        }
        let mut deferred = std::mem::take(&mut links);
        deferred.sort();
        for path in deferred {
            let Some(target) = resolve_link(&path, canonical_roots, state) else { continue };
            let target_meta = match fs::metadata(&target) {
                Ok(meta) => meta,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    state.discovery.unreadable.push(UnreadableEntry { path, kind: error.kind() });
                    continue;
                }
            };
            if target_meta.is_dir() {
                if state.seen_dirs.insert(target) {
                    stack.push(path);
                } else {
                    state
                        .discovery
                        .skipped_links
                        .push(SkippedLink { path, reason: SkippedLinkReason::AlreadyVisited });
                }
            } else if target_meta.is_file() {
                // Only regular files are recorded (`uro-zd3m`); symlinks to FIFOs, sockets,
                // or devices are never opened.
                let file_meta = Some(SourceFileMeta::from_metadata(&target_meta));
                record_file(&path, &target, file_meta, root, state);
            }
        }
    }
}

/// One directory's entries, sorted by path; an entry that cannot be read is reported.
fn read_sorted(directory: &Path, state: &mut Walk<'_>) -> Vec<PathBuf> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            state
                .discovery
                .unreadable
                .push(UnreadableEntry { path: directory.to_owned(), kind: error.kind() });
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => paths.push(entry.path()),
            Err(error) => state
                .discovery
                .unreadable
                .push(UnreadableEntry { path: directory.to_owned(), kind: error.kind() }),
        }
    }
    paths.sort();
    paths
}

/// Resolves a symlink, reporting it instead of following it when it is broken or leaves
/// the declared roots.
fn resolve_link(path: &Path, canonical_roots: &[PathBuf], state: &mut Walk<'_>) -> Option<PathBuf> {
    match fs::canonicalize(path) {
        Ok(target) => {
            if canonical_roots.iter().any(|root| target.starts_with(root)) {
                Some(target)
            } else {
                state.discovery.skipped_links.push(SkippedLink {
                    path: path.to_owned(),
                    reason: SkippedLinkReason::OutsideRoots,
                });
                None
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            state
                .discovery
                .skipped_links
                .push(SkippedLink { path: path.to_owned(), reason: SkippedLinkReason::Broken });
            None
        }
        Err(error) => {
            state
                .discovery
                .unreadable
                .push(UnreadableEntry { path: path.to_owned(), kind: error.kind() });
            None
        }
    }
}

fn record_file(
    path: &Path,
    canonical: &Path,
    meta: Option<SourceFileMeta>,
    root: &Path,
    state: &mut Walk<'_>,
) {
    let Some(representation) = Representation::of_path(path) else { return };
    if !state.seen_files.insert(canonical.to_owned()) {
        state.discovery.duplicate_paths.push(path.to_owned());
        return;
    }
    let Some(relative) = path.strip_prefix(root).ok() else { return };
    let locator = locator_for(relative);
    let mut is_new = false;
    state
        .found
        .entry(locator)
        .or_insert_with(|| {
            is_new = true;
            FoundSource::default()
        })
        .insert(path.to_owned(), canonical, meta, representation);
    if is_new && let Some(progress) = state.progress {
        progress.add_discovered(0, 1);
    }
}

/// The root-relative locator: `/` separators, no `.zst` or `.gz` suffix after `.jsonl`,
/// and percent-escaped bytes that are not UTF-8, so two names cannot collide into one
/// locator.
pub fn locator_for(relative: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => parts.push(escape_component(part)),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                parts.push(escape_component(component.as_os_str()));
            }
        }
    }
    let joined = parts.join("/");
    let trimmed = Representation::ALL.into_iter().find_map(|representation| {
        let extension = representation.compression_extension()?;
        let stem = joined.strip_suffix(extension)?;
        stem.ends_with(Representation::Plain.suffix()).then(|| stem.to_owned())
    });
    trimmed.unwrap_or(joined)
}

fn escape_component(part: &OsStr) -> String {
    match part.to_str() {
        Some(text) => text.replace('%', "%25"),
        None => escape_bytes(part),
    }
}

#[cfg(unix)]
fn escape_bytes(part: &OsStr) -> String {
    use std::fmt::Write as _;
    use std::os::unix::ffi::OsStrExt as _;
    let mut out = String::new();
    let mut bytes = part.as_bytes();
    loop {
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                out.push_str(&text.replace('%', "%25"));
                return out;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                if let Some(text) =
                    bytes.get(..valid).and_then(|head| std::str::from_utf8(head).ok())
                {
                    out.push_str(&text.replace('%', "%25"));
                }
                let skip = error.error_len().unwrap_or(1).max(1);
                for byte in bytes.iter().skip(valid).take(skip) {
                    // Writing to a String cannot fail.
                    let _ = write!(out, "%{byte:02X}");
                }
                match bytes.get(valid.saturating_add(skip)..) {
                    Some(rest) => bytes = rest,
                    None => return out,
                }
            }
        }
    }
}

// On Windows a name that is not valid UTF-8 holds unpaired surrogates, which have no byte
// form to escape; the lossy text is used, and two such names could share a locator.
#[cfg(not(unix))]
fn escape_bytes(part: &OsStr) -> String {
    part.to_string_lossy().replace('%', "%25")
}

#[cfg(test)]
mod tests;
