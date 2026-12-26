# Releasing

How to cut a release of `sacm` and `sacm-cli`, the first (0.1.0) included (LIB-QA-005).
Both crates share one version, `X.Y.Z` below.

**The tag, and the approval that publishes, wait for the maintainer's explicit go for that
version.** Steps 1 to 4 can be prepared without it.

## One-time setup

**crates.io: a trusted publisher for each crate.** For `sacm`, and again for `sacm-cli`:
the crate's Settings → Trusted Publishing → Add → GitHub.

| Field | Value |
|---|---|
| Repository owner | `lasrod` |
| Repository name | `libSACM` |
| Workflow filename | `release.yml` |
| Environment | `release` |

Do not leave **Environment** empty: the `GitHub release` job also requests an OIDC token (for
its provenance), and only the environment stops crates.io giving it one.

**GitHub: the `release` environment.** Settings → Environments → New environment `release`:

- **Required reviewers:** the maintainer. Leave *Prevent self-review* off.
- **Deployment branches and tags:** *Selected branches and tags*, one Tag rule, `v*`.
- **Administrators bypass:** off. **Secrets:** none.

**GitHub: release tags and releases.** Settings → Rules → Rulesets → New ruleset → New tag
ruleset: *Enforcement status* Active, target tags matching `v*`, *Restrict creations*,
*Restrict updates* and *Restrict deletions*, bypass list Repository admin. Then Settings →
General → Releases → *Enable release immutability*.

**A signing key.** Release tags are SSH-signed (Git 2.34 or later):

```sh
git config --global gpg.format ssh
git config --global user.signingkey "$HOME/.ssh/id_ed25519"
git config --global tag.gpgSign true
git config --global gpg.ssh.allowedSignersFile "$HOME/.ssh/allowed_signers"
echo "$(git config user.email) namespaces=\"git\" $(cat "$HOME/.ssh/id_ed25519.pub")" >> "$HOME/.ssh/allowed_signers"
```

On GitHub: Settings → SSH and GPG keys → New SSH key, Key type **Signing Key**, the
contents of `id_ed25519.pub`. `git config user.email` must be a verified email of the account.

**crates.io: Trusted Publishing only.** In both crates' settings on crates.io, turn on
*Trusted Publishing only*, so crates.io refuses any API token for them. It has been on since
0.5.3, the first release from CI, was published, and the token that had published by hand is
revoked.

## Steps

**A minor release (X.Y.0) needs a security review first:** of the changes since the last
review, recorded under `docs/security/` as `review-2026-12-10.md` is, with the threat model
updated for what it finds. A change that adds a public input path, a new way for untrusted
bytes or values to enter the library or the CLI, needs one too, before it is released.

### 1. Bump the version

In the root `Cargo.toml`, set the same version in both places:

```toml
[workspace.package]
version = "X.Y.Z"

[workspace.dependencies]
sacm = { path = "crates/sacm", version = "X.Y.Z" }
```

Then run `cargo update -w` to update `Cargo.lock`.

In `.github/workflows/release.yml`, set `RUSTUP_TOOLCHAIN` to the current stable version,
as `rustup check` names it (`"X.Y.Z"`, in quotes). The release packages and publishes with
that toolchain alone (LIB-QA-034). The runner's own `rustup` installs it, not a third-party
action (LIB-QA-048).

**Check:** `cargo test -p xtask --test release` passes. It checks that the two versions agree.

### 2. Date the CHANGELOG

In `CHANGELOG.md`, turn `## [Unreleased]` into `## [X.Y.Z] - YYYY-MM-DD` with today's
date. Above it, open a new empty section:

```markdown
## [Unreleased]

## [X.Y.Z] - YYYY-MM-DD
```

**Check:** the `X.Y.Z` section lists every user-visible change since the last release, with
breaking changes under **Breaking**, and the `[Unreleased]` section reads as the release's
notes: no entry says something is refused or missing "until" a row that is verified, and
nothing lists a change between unreleased states. An entry under **Breaking** that breaks the
Rust API starts with `- **API:**` (LIB-QA-047).

**Then run the tests,** before the release pull request: a test that pins a CHANGELOG entry
must still find it. The shared helper (`crates/sacm/tests/common/changelog.rs`) finds an
unreleased entry in `[Unreleased]` or in the newest dated section; a test whose entry an
earlier release shipped names that release.

### 3. Run the gate and the dry run

From the release after 0.1.0 on, first run the full mutation run on the release candidate
(`gh workflow run mutants.yml --ref main`), and kill or triage every survivor in
`docs/quality/mutants-triage.md` before going on (ADR 0006 amendment 6). 0.1.0 is
published without it, on CI's per-PR evidence (the maintainer, 2026-11-17).

A full run started before the last change to the candidate counts when every later change
passed its PR-diff mutation run; the release's verification record then lists each such
change with its run (the maintainer, 2026-12-15). Otherwise, run it again on the merge
commit.

Run the full gate in [CONTRIBUTING.md](../CONTRIBUTING.md#the-gate), then:

```sh
cargo publish --dry-run --workspace --locked
```

**Check:** every command passes.

- **Packaged alone.** The dry run packages each crate and builds it from its packaged
  sources alone.
- **Files.** `cargo package --list -p sacm` and `-p sacm-cli` show only `Cargo.toml`,
  `README.md`, `LICENSE`, the files under `src/`, the files cargo adds itself and, for
  `sacm`, `GUIDE.md` and `PRIMER.md`: nothing from `tests/` and no test data.
- **Tests stay in the repository.** The unit tests and doctests in `src/` ship but run only
  from the repository: the published manifest drops the `test-support` dev-dependency that
  three doctests use, and the unit tests read unpackaged test data.
- **Expected warning:** `ignoring test … as … is not included in the published package`,
  once for each integration test.

The public API check (LIB-QA-006, the required `semver checks` job):

- `cargo xtask semver` passes. Before 1.0 it reads the new version's CHANGELOG section: an API
  break passes only in a minor release, and only when an entry under `### Breaking` starts with
  `- **API:**` (LIB-QA-047). From 1.0 the version bump decides.

### 4. Merge the release commit

Commit the bump and the CHANGELOG as `chore: release X.Y.Z`. Merge it to `main` through a
pull request, as usual.

**A fix found on the release branch goes through `main`,** in its own pull request, and is
then merged into the release branch. Agents cannot write in a worktree: the write-scope hook
resolves paths against the main tree.

**Check:** CI is green on `main` at the merge commit. The release workflow checks it too
(LIB-QA-042): it refuses a tag on a commit where a required check of `main` has no run,
has not finished or did not succeed. Only the runs that a push to `main` started count, not
those of a pull request. Two checks may be skipped: `MSRV`, which a docs-only change skips,
and `fuzz (smoke)`, which runs only on pull requests (LIB-QA-046). When `main`'s required
checks change, change `REQUIRED_CHECKS` in `release.yml`, [GOVERNANCE.md](../GOVERNANCE.md) and
`xtask/tests/supply_chain.rs` together.

### 5. Tag the release

On `main`, once `git log -1` shows the merge of the release pull request (if anything was
merged after it, stop and start again from step 1). If the go comes on a later day than the
step 4 merge, re-date the CHANGELOG section in a new release PR first. Wait until `main`'s
CI on that merge commit is green; the release workflow refuses the tag otherwise
(LIB-QA-042). A tag pushed before CI runs no longer fails `semver checks`: on the release
commit it compares against the release before it (LIB-QA-006).

```sh
git switch main && git pull
git tag -s vX.Y.Z -m "sacm X.Y.Z"
git tag -v vX.Y.Z
git push origin vX.Y.Z
```

**Check:** `git tag -v` reports a good signature, and GitHub shows the tag as Verified.

### 6. Approve the publish

The tag starts `release.yml`. Its `release checks` job refuses a tag that is not
`v<workspace version>`, not annotated and signed with a key GitHub verifies, or not on
`main`, and a tagged commit on which one of `main`'s required checks did not pass in a
push to `main` (LIB-QA-042, LIB-QA-046); it runs the dry run and writes the SBOMs and the
release notes, and scans each SBOM for known vulnerabilities with osv-scanner (LIB-QA-036).
It also packages both crates and records the SHA-256 of each `.crate` (LIB-QA-033). Then
`publish to crates.io` waits: open the run, *Review deployments*, approve `release`.

It publishes `sacm`, then `sacm-cli`, with a 30-minute token from crates.io's trusted
publishing; no token is stored in the repository or its settings. It uploads a crate only
if it packages it to the bytes `release checks` recorded, and it refuses a version that is
on crates.io with other bytes.

**Check:** both versions are on crates.io, and the `sacm` docs build on docs.rs.

### 7. Check the GitHub release

The `GitHub release` job creates the release `vX.Y.Z`, titled "sacm X.Y.Z", with the
CHANGELOG section as its notes and five assets: `sacm-X.Y.Z.crate`, `sacm-cli-X.Y.Z.crate`,
their CycloneDX SBOMs `sacm-X.Y.Z.cdx.json` and `sacm-cli-X.Y.Z.cdx.json`, and the
provenance bundle `sacm-X.Y.Z.sigstore.json`. Before it signs anything, it compares the
notes, the SBOMs and each `.crate` from crates.io with what `release checks` recorded. It
also signs an attestation that binds each SBOM to its `.crate`; those are in GitHub's
attestation store, not among the assets.

**Check:** both commands pass for the crate downloaded from
<https://static.crates.io/crates/sacm/sacm-X.Y.Z.crate>, the first for its provenance, the
second for its SBOM:

```sh
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM --predicate-type https://cyclonedx.org/bom
```

## When something fails

- **`release checks` fails:** nothing was published. Fix the problem and start again from
  the failed step. To move a pushed tag, delete it with `git push --delete origin vX.Y.Z`
  and `git tag -d vX.Y.Z`.
- **The SBOM scan fails (LIB-QA-036):** nothing was published. A dependency has a known
  vulnerability, or an SBOM lists no package. Update the dependency (`cargo update -p <crate>`)
  and release from a new tag. If the advisory does not affect libSACM, ignore it in both
  places, with the same id: in `deny.toml` under `[advisories] ignore`, as
  `{ id = "RUSTSEC-YYYY-NNNN", reason = "..." }`, and in the scan step of `release.yml`
  (an `[[IgnoredVulns]]` entry with the id and reason, in a config file the step writes and
  passes with `--config`). A test fails when the two lists differ.
- **`publish to crates.io` fails half-way:** use *Re-run failed jobs*. A version already
  on crates.io with the bytes `release checks` recorded is skipped. If `sacm-cli`'s sources
  had to change, release the next patch version of both crates.
- **A version is on crates.io with another SHA-256:** stop, and do not approve again.
  Someone published that version from other sources: treat it as a security incident.
- **`publish to crates.io` packages a crate differently:** nothing was published for that
  crate. The two jobs did not use the same toolchain: fix the `RUSTUP_TOOLCHAIN` pin, then
  release from a new tag.
- **`GitHub release` fails:** delete any draft (`gh release delete vX.Y.Z --yes`, which
  keeps the tag), then use *Re-run failed jobs*.
- **A mistake in a published version:** never re-publish it. Fix it on `main` and
  release the next patch version. Yanking does not fix a version; yank one only if new
  builds must not pick it (for example, it loses data), and only after the fix is out.
- **Without the workflow:** break glass, only when the workflow cannot publish. First, in
  both crates' settings on crates.io, turn *Trusted Publishing only* off. Create an API
  token scoped to `publish-update` for `sacm` and `sacm-cli`, with a short expiry, and
  `cargo login` with it. Publish `sacm` first, because `sacm-cli` depends on it, then create
  the release by hand:
  1. `cargo publish -p sacm`;
  2. once `sacm X.Y.Z` is on <https://crates.io/crates/sacm>, `cargo publish -p sacm-cli`;
  3. save the `## [X.Y.Z]` section of `CHANGELOG.md`, without its heading, as `notes.md`;
  4. `gh release create vX.Y.Z --verify-tag --title "sacm X.Y.Z" --notes-file notes.md`.

  Afterwards, revoke the token, run `cargo logout`, and turn *Trusted Publishing only* back
  on. A release made this way has no SBOMs and no provenance, so `gh attestation verify`
  fails for its crates: say so at the top of its notes. A crate published by hand from the
  tag's commit with the pinned toolchain has the bytes the workflow packages, so a later
  run of the workflow from the tag, with no release made by hand, completes the release
  with its attestations. Publish from a git checkout of the tag: without `.git`, cargo
  leaves `.cargo_vcs_info.json` out and the bytes differ.
