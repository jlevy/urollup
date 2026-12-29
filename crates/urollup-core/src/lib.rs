//! The urollup accounting core.
//!
//! This library holds everything a usage rollup needs apart from the process boundary:
//! source discovery ([`sources`]), local rebuildable SQLite discovery metadata caching
//! ([`cache`]), Claude Code, Codex, and Gemini Antigravity adapters ([`adapters`]),
//! analytical identities, the normalized ledger and reconciliation ([`ledger`]),
//! ownership-aware totals and offline list-price estimation ([`accounting`]), exact
//! session/project/time selection ([`selection`]), progress reporting ([`progress`]),
//! and the shared query API ([`query`]) that both the CLI and the planned `serve`
//! feature call. Its modules follow the design's layers (`docs/urollup-design.md` §1.6);
//! [`artifacts`] remains reserved for portable mergeable summaries and bundles.
//!
//! The crate has no CLI, HTTP or async-runtime dependencies.

// Library code reports failures as values; a panic here would take down a `serve`
// process's request, or turn a malformed log line into a crash (design §8.2).
#![deny(clippy::panic)]

pub mod accounting;
pub mod adapters;
pub mod artifacts;
pub mod cache;
pub mod ledger;
pub mod progress;
pub mod query;
pub mod selection;
pub mod sources;

#[cfg(test)]
mod test_support;

/// The version of this crate, as declared in the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_the_workspace_semver() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "expected MAJOR.MINOR.PATCH, got {VERSION}");
        assert!(
            parts.iter().all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
            "expected numeric semver components, got {VERSION}"
        );
    }
}
