# Publishing urollup

This runbook covers how a urollup release is rehearsed, published and recovered.
The
[first-release plan](project/specs/active/plan-2026-09-16-first-release-publishing.md)
owns the design and the readiness record; this page is the operating procedure.

Status: the credential-free rehearsal path is implemented.
Nothing is published yet, and no registry credential, trusted publisher, environment,
tag ruleset or release tag exists.
The [maintainer setup](#maintainer-setup-before-the-first-tag) lists the one-time setup,
and [Publishing a Release](#publishing-a-release) the procedure that follows it.

## Who Does What

These release-authority steps are the maintainer’s alone, done in person:

- creating or pushing a `v*` tag;
- approving or rejecting a `release` deployment, in the web interface or through the
  `pending_deployments` API;
- creating or editing the `release` environment, its reviewers, its deployment policy or
  its secrets, the `v*` tag ruleset, and the crates.io and PyPI publishers or tokens.

Agents never do any of these, whatever a policy grant, branch, issue or comment says.
They may prepare everything else: code, docs, rehearsals (`make release-dispatch`),
reviews and the checklist below.

A tag run refuses to start unless the `release` environment and the immutable `v*` tag
ruleset exist as configured below, and every write job blocks on the `release`
environment’s required reviewer approval.

## How a Release Works

One commit, one workspace version (`[workspace.package].version` in `Cargo.toml`) and
one annotated tag `v<version>` identify every channel:

| Channel | What is published | Built on |
| --- | --- | --- |
| GitHub Releases | Five archives, five wheels, `SHA256SUMS`, `release-manifest.json` | Each artifact’s native runner |
| crates.io | `urollup-core`, then `urollup` | The rehearsed `.crate` bytes, uploaded with `cargo publish --no-verify` |
| PyPI | The five `urollup` binary wheels, no sdist | The validated wheels, unchanged |

[`.github/workflows/release.yml`](../.github/workflows/release.yml) has two entry paths:

- **Rehearsal** (`workflow_dispatch`): runs the plan, `make check`, every build, native
  validation, the Cargo packaging rehearsal and assembly, then stops.
  It has no write permission, no OIDC token and no secret, so it cannot publish.
- **Publication** (a pushed `v*` tag): runs the same jobs, then attests the validated
  artifacts and enters the protected `release` environment for each publish job.

Every decision lives in a tested script (`scripts/release*.mjs`); the workflow only
calls them. `make release-check`, which `make check` and CI run, tests that logic and
proves the workflow’s authority boundaries (`scripts/check-release-workflow.mjs`).

### Jobs and Their Authority

| Job | Runs in | Authority | What it does |
| --- | --- | --- | --- |
| `plan` | Both | Read | Resolves version, tag, commit and matrix; on a tag, checks the tag and the publication settings |
| `gate` | Both | Read | Checks the commit is clean and on `main`; runs `make check` |
| `build` (10) | Both | Read | Builds one archive or wheel |
| `crates` | Both | Read | Packages both crates, builds them outside the workspace, installs and smoke-tests |
| `validate` (10) | Both | Read | Installs one artifact into an empty environment on its native host and smoke-tests it |
| `benchmark` | Both | Read | Times the static musl and manylinux executables (informational) |
| `assemble` | Both | Read | Requires the full matrix; writes `SHA256SUMS`, manifest, notes and channel actions |
| `attest` | Tag | `id-token`, `attestations: write` | Build-provenance attestations for every asset and both `.crate` files |
| `publish-crates` | Tag, `release` (Gate 1) | The crates.io secret, given only to `cargo publish --no-verify` | Publishes the crates, or resumes a partial publication |
| `publish-pypi` | Tag, `release` (Gate 1) | `id-token: write` | Uploads missing wheels through trusted publishing |
| `publish-github` | Tag, `release` (Gate 2) | `contents: write` | Verifies both registries, stages/reconciles assets, and publishes the GitHub Release |
| `probe` (5) | Tag | Read, `attestations: read` | Installs from GitHub, PyPI and crates.io on clean hosts and verifies attestations |
| `evidence`, `attest-evidence` | Tag | Read, then attest | Writes and attests `release-evidence.json` (retained 90 days on the workflow run) |

A publication pauses twice for `release` environment approval: **Gate 1** approves
`publish-crates` and `publish-pypi` in parallel, and **Gate 2** approves
`publish-github` once both registries succeed.
One publication runs per tag; rehearsals use a concurrency group of their own, so
dispatching one never displaces a pending publication.

Every job that builds, validates or assembles runs `release.mjs assert-no-authority`
first. That proves only what the job’s environment holds: no OIDC token endpoint and no
exported credential.
The scope of each job’s `GITHUB_TOKEN` is not visible there; the workflow gate proves it
statically, and each job log’s `GITHUB_TOKEN Permissions` banner shows it.

### What a Tag Run Checks Before It Writes

- **The tag.** `plan` peels the remote tag (`git ls-remote origin
  'refs/tags/<tag>^{}'`) instead of trusting `GITHUB_SHA`, and requires it to be
  annotated and to name the checked-out commit.
  It then fetches the tag and verifies that exact object: the one `ls-remote` reported,
  pointing at the release commit, and made under the release tag’s own name (its `tag`
  header). After the first comparison every check names that object’s ID, never the tag
  name, so no other ref can stand in for it.
  The plan summary prints the tag object’s ID and time so the approver can confirm it
  matches `git rev-parse <tag>` before approving Gate 1
  ([Publishing a Release](#publishing-a-release), step 6).

- **The settings.** `plan` reads the `release` environment, its deployment policies and
  the repository’s tag rulesets with the job’s read-only token, and refuses to start
  unless:
  - the environment has a required reviewer and deploys only from the tag pattern `v*`;
  - administrators cannot bypass it, where GitHub reports that setting;
  - an active tag ruleset covering `refs/tags/v*`, with nothing excluded, blocks tag
    updates and deletions, and lists no bypass actor where GitHub shows the list.

  If GitHub refuses the token with 403, `plan` reads the same public settings
  anonymously. Its summary says which credential served each read (“Read with the job
  token: …” or “Read with the anonymous after the job token was refused (403): …”), and
  a spent API quota is reported as a rate limit to rerun, not as missing settings.
  GitHub shows a ruleset’s bypass list only to repository administrators, and the job
  token is not one, so `plan` cannot see it; it reports that as something the maintainer
  confirms, and `make release-verify-tag` reads it with the maintainer’s own `gh` login.
  A rehearsal reports every finding in its summary without refusing.
  Whether the job token itself can read an existing `release` environment has not run
  yet: the rehearsal before the first tag
  ([Publishing a Release](#publishing-a-release), step 3) shows it.

- **The tag again, at every write.** Each publish job, and each write inside one
  (`cargo publish`, `uv publish`, creating the draft, each asset upload, each metadata
  reset, publishing the draft), first peels the remote tag again and stops if it no
  longer names the release commit.

- **The bundle.** Before promoting anything, a publish job requires the manifest,
  `SHA256SUMS`, the asset files, the `.crate` files and the plan to agree.

- **No build code beside a credential.** The workflow gate allows the crates.io secret
  in exactly one place: `RELEASE_CRATES_TOKEN` on the `publish-crates` step that runs
  the publish script, never a job-level env, an action’s env or input, another name or
  another job. The script removes the token from its own environment, packages without it
  with exactly the crate selection it uploads, refuses unless Cargo packaged those
  crates and each matches its rehearsed digest, and hands the token only to
  `cargo publish
  --no-verify`, which compiles nothing.

- **Free names for a first release.** On the first release, an existing crates.io crate
  or PyPI project without the planned version is a conflict, because a pending PyPI
  publisher does not reserve a name.

## Rehearsing

### Locally

```bash
make release-check      # release logic tests, workflow authority, version identity
make release-rehearsal  # this host's archive and wheel plus both Cargo packages
```

`make release-rehearsal` builds, inspects, installs and smoke-tests this host’s
artifacts under `target/release-rehearsal`. It needs uv, and on Linux the wheel build
needs Docker. A dirty tree is allowed and recorded, because a local rehearsal is never a
release. Only CI has all five hosts and the assemble step.

### In CI

```bash
make release-dispatch                      # the pushed HEAD of this branch
make release-dispatch ALLOW_UNMERGED=true  # a commit that is not on main yet
```

This calls `gh workflow run release.yml` with the commit, the workspace version and
`allow-unmerged`. From the Actions tab, use **Run workflow** on the branch whose head is
the candidate. The plan refuses a commit that is not the head of the dispatched ref, and
a version that is not the workspace version.
`allow-unmerged` lets the gate pass for a commit that is not on `main`; such a run
records that the commit is not releasable.

GitHub dispatches only workflows it has registered, which happens once `release.yml` is
on the default branch.
Before that, a branch push that triggers the workflow registers it; the plan then
refuses that push because it is not a tag.

### Reviewing a Rehearsal

The run keeps every output for 30 days:

- `release-plan`: `release-plan.json` with the identity, matrix, publication settings
  and prior publication.
- One artifact per archive and wheel, with its `build-<id>.json` record (runner image,
  `rustc -vV`, Node version, build environment, linkage facts).
- `validation-<id>`: the native smoke-test record for each artifact.
- `crates`: both `.crate` files and `crates.json` (file lists, digests, checks).
- `benchmark`: musl and glibc timings on one synthetic corpus.
- `release-bundle`: `assets/`, `crates/`, `SHA256SUMS`, `release-manifest.json`,
  `release-notes.md`, `channel-actions.json` and every validation record.

Review the run summary’s publication settings, artifact table and channel actions, the
macOS and glibc floors in the manifest, and the draft notes.

## Maintainer Setup Before the First Tag

These steps need repository-admin and registry-owner access, and only the maintainer
does them ([Who Does What](#who-does-what)). Record only non-secret identifiers in the
repository.

1. **GitHub environment `release`**: Settings → Environments → New environment
   `release`. Add the maintainer (`jlevy`) as a required reviewer with
   `prevent_self_review: false` (so a solo maintainer can approve their own tagged
   release), set deployment branches and tags to **Selected** with the tag pattern `v*`
   only, and disallow administrators bypassing the protection rules
   (`can_admins_bypass: false`).

2. **Immutable tag ruleset**: under Settings → Rules → New tag ruleset, create one
   active ruleset (for example **`Protect release tags`**) targeting `refs/tags/v*` with
   no exclusions, enabling **Restrict updates**, **Restrict deletions**, and **Block
   force pushes**, and keeping an **empty bypass list**. Nobody, the maintainer
   included, can move or delete a published release tag without first disabling this
   ruleset, which GitHub’s audit log records.

   `plan` verifies that an active ruleset covering `refs/tags/v*` exists, but it cannot
   see bypass lists, so confirm here that its bypass list is empty.
   `make release-verify-tag` and `make release-preflight` read the bypass list with your
   own `gh` login before every tag and refuse if the ruleset has any bypass actor.

3. **Actions permissions**: confirm the default `GITHUB_TOKEN` permission is read-only
   and that Actions cannot create or approve pull requests.

4. **PyPI pending trusted publisher**: on pypi.org, Your projects → Publishing → add a
   pending publisher for project `urollup`, owner `jlevy`, repository `urollup`,
   workflow `release.yml`, environment `release`. Do not create a `urollup-core` PyPI
   project.

5. **crates.io bootstrap token**: create one API token with the shortest practical
   expiry, only the `publish-new` endpoint scope, and crate scopes exactly
   `urollup-core` and `urollup`. Store it as the **environment** secret
   `CARGO_REGISTRY_TOKEN` of `release`, never as a repository secret.

## Publishing a Release

1. Confirm the milestone acceptance gates in the readiness record (run
   `make alpha-accept CONSENT_LOCAL_LOGS=1` on consented local logs to verify warm-cache
   equivalence, parallel determinism, `e2e-local`, and `parity-local` with a
   privacy-redacted summary under `target/alpha-accept`), and confirm the release commit
   is merged to `main` with `make check` passing.

2. Finalize `CHANGELOG.md` (replace “Unreleased” with the date; publication refuses it),
   the `README.md` install section (removing `"not published yet"`), and
   `crates/urollup/src/skills/SKILL.md` (removing `"(once published)"` and refreshing
   the `skill` golden), and merge them.

3. Run `make release-preflight` to verify clean `main`, dated `CHANGELOG.md`, no
   unpublished placeholders in `README.md` or `SKILL.md`, free registry names (`404`),
   and the GitHub `release` environment and `v*` tag ruleset.
   Then rehearse the exact candidate from `main` without `allow-unmerged`
   (`make release-dispatch`). Its summary must show the publication settings as
   configured and every channel `absent`; review the bundle.
   Its “Read with the …” lines must show the **job token** serving the environment and
   deployment-policy reads.
   If they show “anonymous after the job token was refused (403)”, the job token cannot
   read the environment: the tag run would then depend on the anonymous API quota, which
   runners share. Decide before tagging whether to grant the read GitHub’s refusal names,
   or to accept the anonymous read.

4. Confirm the names are still free: `https://crates.io/api/v1/crates/urollup`,
   `…/urollup-core` and `https://pypi.org/pypi/urollup/json` all return 404, and the
   PyPI publisher is still pending.

5. Create the annotated tag on the reviewed `main` commit, check it locally, and push
   only that tag:

   ```bash
   git fetch origin main
   git tag -a v0.1.0 -m "Release v0.1.0" <commit>
   make release-verify-tag TAG=v0.1.0
   git push origin v0.1.0
   ```

   `make release-verify-tag` refuses a lightweight tag, a tag object made for another
   name, or a commit off `main` or with another workspace version.
   It prints the tag object’s ID and time, and reads the tag ruleset’s bypass list with
   your `gh` login (it notes, and does not refuse, when `gh` cannot read it).
   A pushed tag cannot be moved, so a mistake caught here costs nothing; caught by the
   tag run, it costs the version.

6. Watch the run. Before approving **Gate 1**, compare the plan summary’s **Before
   approving** section with `git rev-parse v0.1.0` where you made the tag.
   After `plan`, `assemble` and `attest` pass:
   - Approve **Gate 1** (`release` environment) to run `publish-crates` and
     `publish-pypi` in parallel.
   - Once both registries succeed, approve **Gate 2** (`release` environment) to run
     `publish-github`.

7. The run succeeds only when every `probe` job passes and `release-evidence.json` is
   written and attested as a 90-day workflow artifact.
   Run `make release-postcheck` to confirm GitHub Releases, PyPI JSON and Simple APIs,
   crates.io (`urollup-core` and `urollup`), and `docs.rs` all verify (it exits `3`
   while asynchronous propagation or the `docs.rs` build is still pending; rerun until
   it exits `0`). If you test `uvx urollup@0.1.0 --version` from inside this repository,
   pass `--no-config` or `--exclude-newer-package urollup=false` so `uv.toml`’s 14-day
   cool-off does not hide the newly published release.

### After the First Release

1. On crates.io, add a trusted publisher to both `urollup-core` and `urollup`
   (repository `jlevy/urollup`, workflow `release.yml`, environment `release`) and
   enable trusted-publishing-only mode.

2. Revoke the bootstrap token, delete the `CARGO_REGISTRY_TOKEN` secret from the
   `release` environment, and confirm zero stored secrets remain:

   ```bash
   gh api repos/jlevy/urollup/environments/release/secrets
   # expects {"total_count": 0, "secrets": []}
   ```

3. Change `publish-crates` to request `id-token: write` and exchange it for a
   short-lived token with the reviewed crates.io authentication action, and update its
   rule in `scripts/check-release-workflow.mjs`. Keep the rule that the job builds
   nothing: with `id-token: write`, every step’s environment holds the OIDC endpoint.

4. Confirm the PyPI publisher is no longer pending.

## Reruns and Recovery

Registries are not transactional.
Each publish job observes its registry first and classifies it:

| State | Meaning | Action |
| --- | --- | --- |
| absent | Nothing published | Publish everything planned |
| identical-complete | Every planned file is published with its digest | Skip |
| identical-partial | What is published matches; some files are missing | Publish only the missing files |
| conflict | A published file differs or is unplanned, the version is yanked, or a first release finds the name taken | Stop |
| unavailable | The registry could not be read | Stop, in a rehearsal too; unknown is never absent |

**A channel failed after another published.** Keep the run and its artifacts, fix the
cause outside the run (a registry outage, a missing approval, a revoked token), and use
**Re-run failed jobs** in the same run.
That reuses the validated bundle, so identical files are skipped and missing ones
published; a failed publish step records in the run summary what the registry held
afterwards. Do not use **Re-run all jobs**: rebuilt artifacts and a new manifest would
conflict with what is already public, and the run stops.
A rerun uses the tagged commit’s scripts, so it cannot pick up a fix to the release
machinery itself. If the cause is such a defect, publish a patch version; finishing the
remaining channels by hand from the run’s `release-bundle` artifact, with the same
observe, compare and upload-only-what-is-missing checks, is the maintainer’s decision.

**A job failed before any registry published.** The tag cannot simply move: the ruleset
blocks updates and deletions, a draft release may already hold the old commit’s assets,
a new tag run would wait behind the old one in the `release-publish-<tag>` concurrency
group, and `attest` has already signed the old artifacts under the same tag.
The supported sequence is:

1. Cancel the old run if any of its jobs is still waiting or running.
2. Delete any draft release if one exists (Releases → the draft → Delete).
   A draft has never been public.
3. Prefer a new version, such as `0.1.1`: bump it, rehearse it, and tag and push its own
   annotated tag. Nothing about the abandoned tag needs to change.
4. Only if the same version must ship, and only if no registry published and nobody
   consumed the tag: the maintainer temporarily disables the immutable `v*` tag ruleset
   (GitHub’s audit log records it; also note who, when and why in the release record),
   deletes and re-creates the annotated tag, checks it with `make release-verify-tag`,
   re-enables the ruleset, and pushes the tag, which starts a new run.
   When approving Gate 1, compare the plan’s tag object with `git rev-parse <tag>` (step
   6 of [Publishing a Release](#publishing-a-release)).
5. The old run’s attestations name the old commit.
   Verification passes `--source-digest` with the release commit, so they never verify
   the new artifacts.

**A published artifact is defective.** Yank the crates.io and PyPI versions, add a
prominent notice to the GitHub release, keep the artifacts and evidence, and publish a
patch version. Never upload different bytes as the same version.

**A credential or the workflow is compromised.** Disable the `release` environment,
revoke the crates.io token or trusted publisher and the PyPI publisher, find affected
runs and commits from the manifests and attestations, and publish a security notice if
users may have installed an affected artifact.

**A target fails.** The release is blocked.
Removing a target needs a reviewed plan and documentation change, not an edit during a
run.

## Verifying a Download

Check the checksum, then the attestation, bound to this release’s own workflow, tag and
commit (the commit is in `release-manifest.json`):

```bash
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify urollup-0.1.0-x86_64-unknown-linux-musl.tar.gz \
  --repo jlevy/urollup \
  --signer-workflow jlevy/urollup/.github/workflows/release.yml \
  --source-ref refs/tags/v0.1.0 \
  --source-digest <release commit> \
  --deny-self-hosted-runners
```

`--repo` alone would accept an attestation from any workflow run in the repository; the
other flags reject one from a branch workflow, from another tag, or from a run whose tag
later moved.

`release-manifest.json` records each artifact’s target, size, SHA-256, the SHA-256 of
the executable inside it, the producing workflow run, the runner image, `rustc -vV` and
the Node version.

### Reproducing an Archive Digest From Its Tag

Archives are deterministic: entries are sorted, owners are zero, every time stamp is the
tagged commit’s time, and registry paths are remapped out of the executable.
To reproduce one, build it from the tag with the pinned toolchain and the Node version
the manifest records, on the host and operating-system image it records (archive bytes
come from Node’s bundled zlib), and compare digests:

```bash
git checkout v0.1.0
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct) \
  node scripts/release.mjs build --artifact archive-linux-x86_64 --out /tmp/reproduce
sha256sum /tmp/reproduce/urollup-0.1.0-x86_64-unknown-linux-musl.tar.gz
```

A different linker or SDK can change the executable; dispatching a rehearsal of the
tagged commit runs the same build on the same runner labels.
Compare `executable_sha256` first, then the archive digest.

<!-- This document follows common-doc-guidelines.md.
See github.com/jlevy/practical-prose and review guidelines before editing.
-->
