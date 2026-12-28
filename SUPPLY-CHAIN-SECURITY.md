# Supply-Chain Security

This repository delays new executable dependencies for at least 14 days, installs from
committed lockfiles, disables npm lifecycle scripts, pins GitHub Actions to reviewed
commits, and treats missing provenance as a hard failure.
The governing policy is the tbd `supply-chain-hardening` guideline and the
[Supply Chain Hardening guidebook](https://github.com/jlevy/supply-chain-hardening).

## The Gate

`make supply-chain` tests and runs `scripts/check-supply-chain.mjs`, a zero-dependency
validator driven by [supply-chain-policy.json](supply-chain-policy.json).
CI runs it first, and every other job waits for it.
It checks against the authoritative services:

- **Cargo:** every `Cargo.lock` registry package’s checksum, yank status and crates.io
  publication date.
- **npm:** every `package-lock.json` package’s integrity, tarball URL and publication
  date.
- **PyPI:** every `uv.lock` artifact’s SHA-256 hash and upload time.
- **GitHub Actions:** every `uses:` pins a 40-character commit that GitHub reports as
  verified, committed at least 14 days ago.
- **Toolchains and bootstrap tools:** the Rust channel manifests, the Node.js
  `SHASUMS256.txt`, and the GitHub release assets for uv, gh and cargo-deny match their
  pinned digests, and each file that names them uses the pinned version.
- **Release build inputs:** each container image a release build runs is pinned by
  digest and inventoried, the quay.io tag history shows that tag on that digest for at
  least 14 days, and no registry image is referenced by tag.
  Each apt package a release job installs is an exact inventoried version that Launchpad
  shows published for every listed architecture at least 14 days ago.
  The release plan’s list (`MUSL_APT_PACKAGES` in `scripts/release-targets.mjs`) must
  equal that inventory exactly.
  Workflows may run only two package commands, read with their continuation lines and
  options anywhere (`-y`, `-qq`, `-o …`): `apt-get update`, and an `apt-get install`
  naming at least one package, each an inventoried `name=version` pair or
  `$APT_PACKAGES` set from the plan’s matrix.
  Any other variable, apt verb (`upgrade`, `satisfy`, `build-dep`, `reinstall` and the
  rest), tool (`apt`, `aptitude`, `dpkg`) or form the gate cannot read (such as
  `xargs … apt-get install`) fails.
  These static checks run before any network request.
- **Workflow trust:** every workflow grants only `contents: read` at the top level;
  pull-request jobs grant no write permission, set `persist-credentials: false`, write
  no reusable cache, and run `npm ci --ignore-scripts`.
- **Scripts and hook manifests:** any shell script under `.agents`, `.claude`, `.codex`
  or `scripts` that downloads or executes packages is inventoried in the policy; shared
  tbd hook copies stay identical (except `.claude/scripts/ensure-gh-cli.sh` and
  `.codex/ensure-gh-cli.sh`, which `tbd 0.13.0` generates with agent-specific
  `GH_SKILL_AGENT` defaults while keeping both files inventoried with asset SHA-256
  digests under `bootstrap.githubReleases`). Agent hook JSON manifests
  (`.agents/hooks.json`, `.claude/settings.json`, `.codex/hooks.json`) are parsed
  strictly (failing closed on malformed JSON) and scanned recursively so no `"command"`
  or `"commandWindows"` entry can invoke `curl`, `wget`, `npx`, or `uvx` directly
  (`uro-28fw`).

GitHub API checks use `GITHUB_TOKEN` or `GH_TOKEN` when provided and otherwise reuse the
local GitHub CLI credential without invoking a shell or printing it.
CI passes only its read-only workflow token.

The release workflow’s per-job authority is a gate of its own: `make release-check`
(`scripts/check-release-workflow.mjs`) proves that its build, validation and assembly
jobs hold no write, OIDC, attestation, environment or secret authority, and that each
publish job holds only its own permission behind a tag and the protected `release`
environment ([publishing runbook](docs/publishing.md)).

Two other gates cover dependencies: `make audit` runs cargo-deny (advisories, licenses,
bans and sources, configured in [deny.toml](deny.toml)), and `make npm-audit` runs
`npm audit` and `npm audit signatures`. Every `deny.toml` ignore must name the tbd bead
that tracks it and the condition for removing it.

## Changing Dependencies

Dependency changes must be narrow and intentional:

1. Confirm the dependency is necessary and inspect its source and ownership.
2. Select a version that has been public for at least 14 full days.
   Cargo has no resolution-time cool-off, so after adding a crate run
   `cargo update -p <crate> --precise <version>` for any locked crate the gate reports
   as too new; for npm, resolve with `npm install --before=<date 14 days ago>`; uv
   applies `exclude-newer = "14 days"` from `uv.toml`.
3. Regenerate only the relevant lockfile and review the source and lock diffs.
4. Run `make supply-chain`, `make audit`, `make npm-audit` and `make check`.
5. Commit every changed lockfile with the manifest change.

Exceptions require a specific version, reason, prior maintainer approval, expiration and
follow-up in `supply-chain-policy.json`. An exception can waive release age only; it can
never waive missing or mismatched checksums, integrity, timestamps or source provenance.
The gate fails on an expired exception even when nothing uses it.
Agents do not approve new exceptions.

## First-Party Packages

Packages published from github.com/jlevy, the same authorship as this repository, are
exempt from release age by identity rather than by version, under `firstParty` in the
policy: npm `get-tbd` and `tryscript`, and PyPI `softschema` and `flowmark-rs`.
`uv.toml` carries the matching `exclude-newer-package` entries for the PyPI packages.
The cool-off exists so that a compromised upstream release is noticed by somebody else
before this repository takes it, which does not apply to a package this project’s own
authors publish. A `firstParty` entry carries no version and waives nothing but age:
integrity, hashes and publication-time provenance are verified on every run.

## Bootstrap Scripts

- `.claude/scripts/ensure-gh-cli.sh` and its `.codex` copy install gh 2.97.0 and verify
  each archive against a pinned SHA-256 digest.
- The tbd session and closing hooks fall back to `npx get-tbd@<version>`, where the
  version is `tbd_fallback_version` in `.tbd/config.yml`, checked against the policy.
- `scripts/install-cargo-deny.sh` installs cargo-deny 0.22.0 for CI and verifies the
  archive digest before extraction.
  Local development installs it with
  `cargo install cargo-deny --locked --version 0.22.0`.

## Reviewed Versions (Milestone 0.1 Scaffold)

Checked on 2026-09-15, when the cool-off cutoff was 2026-09-01. The gate re-verifies all
of these on every run; this record explains the choices.

| Item | Version | Published | Note |
| --- | --- | --- | --- |
| Rust toolchain (`rust-toolchain.toml`) | 1.98.0 | Channel manifest 2026-08-20 | Development and CI pin |
| Rust MSRV (`rust-version`) | 1.85.0 | Channel manifest 2025-02-20 | Builds and tests with no raise needed |
| clap | 4.6.6 | 2026-08-06 | 4.6.7 (2026-09-14) held back |
| clap_builder | 4.6.6 | 2026-08-06 |  |
| clap_derive | 4.6.4 | 2026-07-21 | Required exactly by clap 4.6.6 |
| clap_lex | 1.1.0 | 2026-03-12 | 1.1.1 (2026-09-14) held back |
| syn | 3.0.4 | 2026-08-24 | 3.0.5 (2026-09-04) held back |
| proc-macro2 | 1.0.107 | 2026-07-19 |  |
| quote | 1.0.47 | 2026-07-19 |  |
| anstyle | 1.0.14 | 2026-03-13 |  |
| unicode-ident | 1.0.24 | 2026-02-16 |  |
| heck | 0.5.0 | 2024-03-12 |  |
| tryscript (npm) | 0.2.1 | 2026-08-22 | First-party |
| @taplo/cli (npm) | 0.7.0 | 2024-02-01 | Bundles taplo 0.9.0; no dependencies |
| Other npm packages | 59 locked | Newest is fastq 1.20.3, 2026-08-29 | Resolved with `--before=2026-09-01` |
| ccusage (npm, parity only) | 20.0.20 | 2026-08-15 | Separate lockfile; native executable invoked directly with lifecycle scripts disabled |
| @ccusage platform packages (npm) | 20.0.20 | 2026-08-15 | Six optional OS/architecture binaries locked for CI and local parity |
| get-tbd (npm bootstrap) | 0.8.1 | 2026-08-26 | First-party |
| softschema (PyPI) | 0.8.1 | 2026-09-11 | First-party, pinned before this scaffold |
| flowmark-rs (PyPI) | 0.4.0 | 2026-09-04 | First-party, pinned before this scaffold |
| Node.js (CI) | 24.19.0 | 2026-08-03 | Matches local development |
| uv (CI and `UV_MIN_VERSION`) | 0.12.1 | 2026-07-31 | Oldest release that parses relative `exclude-newer` |
| cargo-deny | 0.20.2 | 2026-07-09 | Same release as fdu’s CI action image |
| gh (bootstrap) | 2.92.0 | 2026-04-28 |  |
| actions/checkout | `d23441a` (v6.1.0) | 2026-07-16 |  |
| actions/setup-node | `8207627` (v7.0.0) | 2026-07-14 |  |
| actions/upload-artifact | `ea165f8` (v4.6.2) | 2025-03-19 | Parity reports only; no reusable dependency cache |
| dtolnay/rust-toolchain | `2c7215f` | 2026-07-16 | Toolchain version given as an input |
| astral-sh/setup-uv | `37802ad` (v7) | 2026-03-16 |  |

## Reviewed Versions (Milestone 0.1 Core: Ledger and Snapshot Reading)

Checked on 2026-09-15 against the crates.io API, when the cool-off cutoff was
2026-09-01, for beads `uro-spce` and `uro-26dh`. Every crate below builds on the 1.85
MSRV. `urollup-core` gained no CLI, HTTP or async-runtime crate; `make dependency-guard`
checks that.

| Crate | Version | Published | Why, and what was held back |
| --- | --- | --- | --- |
| serde (derive) | 1.0.229 | 2026-07-18 | Typed lenient record decoding |
| serde_json | 1.0.151 | 2026-07-20 | JSONL record parsing; its `memchr` is shared with the prefilter |
| sha2 | 0.11.0 | 2026-03-25 | SHA-256 for analytical IDs and fingerprints; MSRV 1.85 |
| thiserror | 2.0.20 | 2026-08-08 | Typed library errors (`rust-rules`) |
| memchr | 2.8.3 | 2026-07-08 | `memmem` line prefilter ported from ccusage |
| jiff (`std`, `tz-fat`, `tz-system`, `tzdb-concatenated`, `tzdb-zoneinfo`) | 0.2.35 | 2026-07-25 | RFC 3339 timestamps and IANA time zones (superseded by 1.0.2 below; earlier note omitted the enabled tzdb features, fixed under `uro-6add`) |
| zstd (no default features) | 0.13.3 | 2025-02-20 | `.jsonl.zst` decoding; 0.14.0 (2026-09-04) held back |
| zstd-safe | 7.2.4 | 2025-03-20 | 7.3.0 (2026-09-04, relicensed BSD-3-Clause) held back |
| zstd-sys | 2.0.16+zstd.1.5.7 | 2025-09-04 | Bundled libzstd 1.5.7, built with `cc`; 2.1.0 (2026-09-04) held back |
| insta (dev, YAML only) | 1.48.0 | 2026-06-11 | Reconciled-ledger snapshots; default features disabled |
| proptest (dev, `std` only) | 1.11.0 | 2026-03-24 | Property tests; no `fork` or `timeout` features |
| tempfile (dev) | 3.27.0 | 2026-03-11 | Isolated filesystem test roots |

Transitive crates pinned below their newest release with `cargo update --precise`: `cc`
1.4.4 (1.4.6 is 2026-09-13), `find-msvc-tools` 0.1.11, `hybrid-array` 0.4.14,
`jiff-core` 0.1.0, `portable-atomic-util` 0.2.7, `zerocopy` and `zerocopy-derive`
0.8.56, and `bitflags` 2.13.1. The newest locked crate is `cpufeatures` 0.3.1, published
2026-08-26. Of jiff’s locked dependencies, `defmt` and `log` are optional features left
off, `portable-atomic` builds only for targets without pointer-width atomics, and
`jiff-static` sits behind a never-true `cfg(any())`.

## Reviewed Versions (gzip Sources)

Checked on 2026-10-08 against the crates.io API, when the cool-off cutoff was
2026-09-24, for bead `uro-nc34`. `urollup-core` decodes `.jsonl.gz` sources with
flate2’s pure-Rust backend, so no C compiler or system zlib enters the build; the
`urollup` executable uses flate2 and zstd only as dev-dependencies, to write compressed
test inputs. Every crate below builds on the 1.85 MSRV.

| Crate | Version | Published | Why, and what was held back |
| --- | --- | --- | --- |
| flate2 (`rust_backend` only) | 1.1.10 | 2026-08-28 | Multi-member gzip decoding; rust-lang/flate2-rs; default features disabled |
| miniz_oxide | 0.9.1 | 2026-03-13 | flate2’s pure-Rust inflate; MIT OR Zlib OR Apache-2.0 |
| simd-adler32 | 0.3.10 | 2026-07-14 | Adler-32 for miniz_oxide’s `simd` feature, which flate2’s backend enables |
| adler2 | 2.0.1 | 2025-06-09 | Adler-32 fallback for miniz_oxide |
| crc32fast | 1.5.2 | 2026-09-12 | gzip member CRC-32 |

`cfg-if` stays at its locked 1.0.4; 1.0.5 (2026-09-16) is newer than the cutoff.

`crc32fast` is the only new crate with a build script.
Its `build.rs` reads the compiler version from `$RUSTC --version` and, by the minor
version, emits the `stable_arm_crc32_intrinsics` and `stable_vpclmulqdq` cfgs; it does
nothing else (read at 1.5.2).

The `urollup` executable used to declare `zstd` as a normal dependency with its default
features (`legacy`, `arrays` and `zdict_builder`). It is now a dev-dependency without
them, so the shipped binary’s zstd, reached through `urollup-core`, has only `std`
(`cargo tree -p urollup -e normal,build -e features -i zstd-sys`). Without `legacy`, the
decoders for zstd frames older than format v0.8 are gone, which narrows the decoder
surface; such a `.jsonl.zst` no longer decodes and is reported as corrupt compressed
data.

## Reviewed Versions (tryscript Audit Fix)

Checked on 2026-10-08 for bead `uro-t4l1`. `npm audit` failed on GHSA-vfj7-8cjw-p6xm, a
stack-exhaustion advisory in `braces` with no patched release, reached through tryscript
0.2.1, `fast-glob` and `micromatch`. tryscript 0.3.0 (2026-10-04, first-party, so exempt
from the cool-off) replaces `fast-glob` with `tinyglobby`, which removes 17 packages
including `braces`. The new transitive packages, `tinyglobby` 0.2.17, `fdir` 6.5.0 and
`picomatch` 4.0.7, pass the 14-day gate.

## Reviewed Versions (Release Machinery)

Checked on 2026-10-13, when the cool-off cutoff was 2026-09-29, for beads `uro-uj8w`,
`uro-080d` and `uro-co0m`. Nothing here is a runtime dependency of the Rust crates.

| Item | Version | Published | Why |
| --- | --- | --- | --- |
| maturin (PyPI, `release` group) | 1.15.0 | 2026-08-24 | Builds the `bindings = "bin"` wheels; no dependencies; its Linux wheels are static, so the same binary runs inside the manylinux image |
| `quay.io/pypa/manylinux2014_x86_64` | `2026.09.26-1`, `sha256:6f74cabe…` | 2026-09-26 | glibc 2.17 environment for the x86_64 wheel |
| `quay.io/pypa/manylinux2014_aarch64` | `2026.09.26-1`, `sha256:d36e257b…` | 2026-09-26 | glibc 2.17 environment for the aarch64 wheel |
| Ubuntu noble `musl`, `musl-dev`, `musl-tools` | 1.2.4-2 | 2023-11-14 | `musl-gcc` for zstd’s C sources in the static musl archives |
| actions/download-artifact | `d3f86a1` (v4.3.0) | 2025-04-24 | Same artifact generation as the pinned upload-artifact v4.6.2 |
| actions/attest-build-provenance | `4d10147` (v4.2.2) | 2026-08-06 | Build-provenance attestations, tag runs only |
| yaml (npm) | 2.9.0 | 2026-05-11 | Already locked through tryscript; now a direct dev dependency for the release-workflow gate; 2.9.1 (2026-09-11) held back |

The release builds use the pinned Rust 1.98.0 with the `x86_64-unknown-linux-musl`,
`aarch64-unknown-linux-musl`, Apple and `x86_64-pc-windows-msvc` standard libraries from
the same channel manifest.
The Linux wheel builds mount that host toolchain read-only into the manylinux image and
run Cargo offline against the locked, prefetched crates.
PyPI uploads use the pinned uv’s `uv publish` with trusted publishing, so no publishing
action is added.

## Reviewed Versions (zstd and zod Advisories)

Checked on 2026-11-15 against the crates.io and npm registries, when the cool-off cutoff
was 2026-11-01. These versions supersede the zstd rows in the milestone 0.1 core table.

`make audit` failed on four RustSec advisories against the locked zstd crates:

| Advisory | Crate | What it needs |
| --- | --- | --- |
| RUSTSEC-2026-0391 | `zstd` | Stream encoders or decoders built `with_context` on a reused context |
| RUSTSEC-2026-0398 | `zstd-safe` | The `seekable` feature |
| RUSTSEC-2026-0403 | `zstd-safe` | The `legacy` feature and a streaming `write::Decoder` |
| RUSTSEC-2026-0410 | `zstd-sys` | A `wasm32` target |

None of these reaches urollup.
The shipped binary enables only zstd’s `std` feature, reads sources through the raw
`Decoder`, and builds for no wasm target.
The tests use `write::Encoder` and `encode_all`, not `with_context`.

The fixed 0.13-line releases, `zstd` 0.13.4 and `zstd-safe` 7.4.0, were published on
2026-11-01, inside the cool-off.
The 0.14 line is older and needs no source change:

| Crate | Version | Published | Why, and what was held back |
| --- | --- | --- | --- |
| zstd (no default features) | 0.14.3 | 2026-10-16 | Fixes RUSTSEC-2026-0391; 0.14.4 (2026-11-12) held back |
| zstd-safe | 8.2.0 | 2026-10-16 | Fixes RUSTSEC-2026-0398 and -0403; 8.3.0 (2026-11-12) held back |
| zstd-sys | 2.1.2+zstd.1.5.7 | 2026-10-16 | Fixes RUSTSEC-2026-0410; still bundles libzstd 1.5.7; 2.1.3 (2026-11-12, adds BSD-2-Clause) held back |

All three remain owned and published by the same single crates.io owner.
Each is relicensed from MIT or MIT/Apache-2.0 to BSD-3-Clause, which `deny.toml` already
allows. The bundled libzstd was BSD-licensed before.
The only change to `zstd-sys`’s `build.rs` is an optional CMake backend behind a `cmake`
feature, which urollup does not enable; no `cmake` crate enters the lockfile.
The build script starts no process and reads no network.
`zstd-safe`’s `build.rs` is unchanged.
`cargo tree -p urollup -e normal,build -e features -i zstd-sys` shows only `std`. No
other crate in `Cargo.lock` changed.

`npm audit` reported GHSA-mrhx-c7xc-m3w5 (high) in `zod` below 4.6.6, reached through
tryscript 0.3.0. tryscript 0.3.1 (2026-10-24, first-party) pins `zod` 4.6.6 (2026-10-11)
and changes no other dependency.
These two packages are the only lockfile changes.

## Reviewed Versions (2026-12-06 Dependency, Toolchain and tbd Upgrade)

Checked on 2026-12-06 against crates.io, npm, PyPI, GitHub, rust-lang.org, nodejs.org
and quay.io, when the 14-day cool-off cutoff was 2026-11-22 (`uro-kefw`, `uro-6add`).
First-party (`jlevy`) packages are upgraded to current releases under `firstParty`.
Every Cargo crate builds on the 1.85.0 MSRV.

| Item | Version | Published | Note |
| --- | --- | --- | --- |
| Rust toolchain (`rust-toolchain.toml`) | 1.100.0 | Channel manifest 2026-11-12 | 1.100.1 (2026-11-27) held back; MSRV stays 1.85.0 |
| Node.js (CI) | 24.22.3 | 2026-11-10 | 24.23.0 (2026-11-30) held back |
| uv (CI and `UV_MIN_VERSION`) | 0.13.9 | 2026-11-17 | `uv.lock` upgraded to version 1 revision 5; 0.13.13 held back |
| cargo-deny | 0.22.0 | 2026-11-19 | 0.22.3 held back |
| gh (bootstrap, managed by tbd 0.13.0) | 2.97.0 | 2026-07-31 | Pinned with SHA-256 digests in `.claude/scripts/ensure-gh-cli.sh` and `.codex/ensure-gh-cli.sh` |
| gh-stack (opt-in `--with-stack`, managed by tbd 0.13.0) | 0.1.0 | 2026-07-29 | Pinned with 4 platform SHA-256 digests and skill commit `a1b4a3d` in `.claude/scripts/ensure-gh-cli.sh` and `.codex/ensure-gh-cli.sh` |
| get-tbd (repo setup / fallback) | 0.13.0 / 0.11.0 | 2026-12-04 / 2026-11-09 | First-party; `tbd setup --auto` upgraded repo surfaces to 0.13.0 (`tbd_fallback_version: 0.11.0`) |
| tryscript (npm) | 0.4.0 | 2026-11-17 | First-party |
| softschema (PyPI) | 0.11.0 | 2026-11-30 | First-party |
| flowmark-rs (PyPI) | 0.4.0 | 2026-09-04 | First-party, already latest |
| yaml (npm) | 2.9.1 | 2026-09-11 | Dev dependency for release-workflow gate |
| maturin (PyPI, `release` group & wheel backend) | 1.16.0 | 2026-10-29 | Kept aligned between root `pyproject.toml` and `crates/urollup/pyproject.toml` |
| `quay.io/pypa/manylinux2014_x86_64` | `2026.11.21-1`, `sha256:8a79ff36…` | 2026-11-21 | glibc 2.17 x86_64 wheel image |
| `quay.io/pypa/manylinux2014_aarch64` | `2026.11.21-1`, `sha256:382236bf…` | 2026-11-21 | glibc 2.17 aarch64 wheel image |
| actions/checkout | `3d3c42e` (v7.0.1) | 2026-07-17 | Verified commit, Node 24 action runtime |
| actions/setup-node | `949feb2` (v7.1.0) | 2026-10-08 | Verified commit |
| actions/upload-artifact | `cf430e0` (v7.0.2) | 2026-10-07 | Verified commit |
| actions/download-artifact | `9000827` (v8.0.2) | 2026-10-07 | Verified commit |
| dtolnay/rust-toolchain | `683b588` (v1) | 2026-10-16 | Verified commit |
| astral-sh/setup-uv | `1db35dd` (v10.4.0) | 2026-11-18 | Verified commit |
| flate2 (`rust_backend` only) | 1.1.11 | 2026-11-06 |  |
| jiff (`std`, `tz-fat`, `tz-system`, `tzdb-concatenated`, `tzdb-zoneinfo`) | 1.0.2 | 2026-11-21 | MSRV 1.85; 1.0.3 and 1.1.0 held back |
| serde_json | 1.0.154 | 2026-10-11 | 1.0.156/1.0.157 held back |
| sha2 | 0.11.0 | 2026-03-25 | Held at 0.11.0 for MSRV 1.85 (0.11.1+ requires Rust 1.88) |
| thiserror | 2.0.21 | 2026-09-23 |  |
| zstd / zstd-safe / zstd-sys | 0.14.4 / 8.3.0 / 2.1.3+zstd.1.5.7 | 2026-11-12 | 0.14.5 / 8.4.0 / 2.2.0 held back |
| clap / clap_builder / clap_derive | 4.6.9 / 4.6.7 / 4.6.9 | 2026-11-20 | 4.6.10 held back |
| insta (dev, YAML only) | 1.49.0 | 2026-10-03 |  |
| proptest (dev, `std` only) | 1.11.0 | 2026-03-24 | Held at 1.11.0 for MSRV 1.85 (1.12.0 requires Rust 1.88) |

Transitive crates held back to the latest release clearing both the 2026-11-22 cutoff
and MSRV 1.85: `anstream` 1.0.0, `anstyle` 1.0.14, `anstyle-parse` 1.0.0,
`anstyle-query` 1.1.5, `anstyle-wincon` 3.0.11, `cc` 1.11.3, `colorchoice` 1.0.5,
`crc32fast` 1.5.5, `find-msvc-tools` 0.1.15, `jiff-core` 1.0.1, `memchr` 2.8.3,
`zerocopy`/`zerocopy-derive` 0.8.64.

## Reviewed Versions (2026-12-06 Gemini Antigravity Adapter & SQLite Support)

Added for bead `uro-sf4r` so the Antigravity adapter can read the optional
`conversation_summaries.db` SQLite database in read-only mode (including active WAL
files) to recover project workspaces and parent-subagent spawn relationships.
`rusqlite` 0.40.x (`libsqlite3-sys` 0.38.x, SQLite < 3.54.0) is affected by
`RUSTSEC-2026-0459` / `CVE-2026-119375`; `rusqlite` 0.43.0 (`libsqlite3-sys` 0.40.0,
bundled SQLite 3.54+) fixes the advisory, clears the 2026-11-22 cool-off cutoff, and
raises the workspace MSRV to Rust 1.89.0 (published 2025-08-07).

| Item | Version | Published | Note |
| --- | --- | --- | --- |
| Rust MSRV (`rust-version`, `Makefile`, CI) | 1.89.0 | Channel manifest 2025-08-07 | Required by patched `rusqlite` 0.43.0 |
| rusqlite (`bundled`, `default-features = false`) | 0.43.0 | 2026-11-15 | Read-only SQLite access for Antigravity `conversation_summaries.db` |
| libsqlite3-sys (transitive, bundled SQLite) | 0.40.0 | 2026-11-11 | Fixes `RUSTSEC-2026-0459` / `CVE-2026-119375` |
| fallible-iterator (transitive) | 0.3.0 | 2023-05-22 | Required by `rusqlite` |
| fallible-streaming-iterator (transitive) | 0.1.9 | 2018-05-02 | Required by `rusqlite` |
| smallvec (transitive) | 1.16.6 | 2026-11-18 | Required by `rusqlite` |
| vcpkg (build transitive) | 0.2.15 | 2021-06-19 | Build helper of `libsqlite3-sys` |

## Reviewed Versions (2026-12-12 tbd 0.14.0 Upgrade)

Checked on 2026-12-12 against the npm registry for bead `uro-sm75`. First-party
(`jlevy`) `get-tbd` is upgraded under `firstParty`, and `scripts/check-supply-chain.mjs`
now scans `.agents/` alongside `.claude/`, `.codex/` and `scripts/` so the new
Antigravity hook launchers (`.agents/scripts/tbd-session.sh`,
`.agents/scripts/tbd-post-tool.sh`, `.agents/scripts/tbd-stop.sh`) are covered by the
bootstrap inventory.

| Item | Version | Published | Note |
| --- | --- | --- | --- |
| get-tbd (repo setup and fallback) | 0.14.0 | 2026-12-09 | First-party; `tbd setup --auto` upgraded repo surfaces to 0.14.0 and raised `tbd_fallback_version` to 0.14.0 (required by `tbd hook` fallback launchers) |

Because `get-tbd` `0.14.0` was published on `2026-12-09`, machines without a local
`tbd 0.14.0` binary will see the hook launchers’ `npx --before=<14d>` cool-off reject
the fallback until `2026-12-23` (Antigravity hooks emit a safe `{}` no-op and
Claude/Codex hooks report the cool-off message).
Machines with `tbd 0.14.0` installed locally use the local-first path and do not invoke
`npx`.

## Reviewed Versions (2026-12-27 `serde_json` Advisory Fix and Hook Manifest Scan)

Checked on 2026-12-27 for beads `uro-azp4` and `uro-28fw`. `serde_json` `1.0.157`
(published `2026-12-07`) cleared the 14-day cool-off on `2026-12-21` and resolves
`RUSTSEC-2026-0649`, `RUSTSEC-2026-0650`, and `RUSTSEC-2026-0659`, allowing all three
temporary advisory ignores in `deny.toml` to be removed (`ignore = []`).
`scripts/check-supply-chain.mjs` also now validates `.agents/hooks.json`,
`.claude/settings.json`, and `.codex/hooks.json` against direct
`curl`/`wget`/`npx`/`uvx` commands (`uro-28fw`).

| Crate | Version | Published | Note |
| --- | --- | --- | --- |
| serde_json | 1.0.157 | 2026-12-07 | Resolves RUSTSEC-2026-0649, RUSTSEC-2026-0650, and RUSTSEC-2026-0659; clears `deny.toml` ignores |

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
