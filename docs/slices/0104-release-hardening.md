---
slice: 0104
name: release-hardening
state: done
step: closed
rows: [LIB-QA-020, LIB-QA-021, LIB-QA-022, LIB-QA-023, LIB-QA-024, LIB-SEC-009]
mode: pr
---

# Slice 0104 — Security and release hardening

## Scope

Releases are published from CI by crates.io trusted publishing, only from a signed tag on
`main` and after the maintainer approves. Each release carries SBOMs and a provenance
attestation. Every GitHub Action is pinned to a commit SHA, and workflow tokens are read-only by
default. OpenSSF Scorecard runs weekly. A threat model says what libSACM trusts and defends. No
library API changes. Left out: the first release from CI (LIB-QA-025, planned until the next
release), CodeQL, and moving `main`'s branch protection to a ruleset (the maintainer's clicks).

## Basis

Quality rows: design by `sacm-designer` (2026-12-06), acceptance by the lead. Base: `main` at
31d043e (after slice 0103). The maintainer approved the scope on 2026-12-05.

## Design

- **Pins.** 39 `uses:` references in `ci.yml`, `fuzz.yml` and `mutants.yml` move to commit SHAs
  with a version comment. `.github/dependabot.yml` gains (or keeps) a weekly, grouped
  `github-actions` update.
- **`release.yml`**, three jobs, so the job that creates the GitHub release never holds a
  crates.io token:
  - `check` (read-only): the six tag refusals (LIB-QA-022), the publish dry run, the SBOMs and
    the release notes; it outputs the version and the tag's commit.
  - `publish` (environment `release`, `id-token: write`): crates.io trusted publishing,
    `sacm` then `sacm-cli`, skipping a version the index already has.
  - `github-release` (`contents: write`, attestations): downloads the published `.crate` files,
    checks their sha256 against the index, attests them, and creates a draft release with the
    five assets, then publishes it.
- **`scorecard.yml`**: the action's example workflow, within its publishing restrictions; a
  README badge.
- **Choices** (recorded here, not in an ADR): SSH tag signing checked through GitHub's tag
  verification; the environment approval as the maintainer's "go"; CycloneDX through
  cargo-cyclonedx; Sigstore provenance through `actions/attest`; no personal access token for
  Scorecard.
- **The maintainer's one-time setup** is in `docs/releasing.md` (`## One-time setup`).

## Log

- 2026-12-06 design: `sacm-designer`; rows filed `analyzed` by the lead. Control tests kept
  only for LIB-QA-020, whose pin parser has logic of its own; the other rows check the real
  files (proportionate rigour for tooling).
- 2026-12-06 tests: builder step 1. `xtask/tests/supply_chain.rs` (8 tests) and one test in
  `docs_style.rs`. Red: 39 unpinned `actions/*`; `release.yml`, `scorecard.yml` and
  `docs/threat-model.md` missing. Passing already: the LIB-QA-020 control test and the
  permissions test (the three workflows already have `contents: read`, Dependabot already
  updates actions). LIB-QA-022's checkout wording aligned with LIB-QA-023 (`github-release`
  checks out nothing). The lead added the `SECURITY.md` link. Snapshot `red-0104.tar`. Rows
  `tests-failing`.
- 2026-12-06 implementation: builder step 2, as designed. 39 `actions/*` pins (SHAs re-checked
  live, none differ from the design); Dependabot groups action updates; `release.yml` and
  `scorecard.yml` as designed; `docs/releasing.md` keeps the old rules the design dropped
  (restart if anything merged after the release PR; re-date on a later go; patch both crates if
  `sacm-cli` had to change) and the manual commands as the fallback. actionlint not installed
  (YAML parses). SBOM run locally with cargo-cyclonedx 0.5.10: `sacm.cdx.json` and
  `sacm-cli.cdx.json`, CycloneDX 1.5, no dev-dependencies; files deleted. Gate green. Rows
  `implemented`.
- 2026-12-06 verification: PASS for LIB-QA-020 to 024; FAIL for LIB-SEC-009 (the threat model
  stated as current what holds only from the next release). Fix round: the verifier's text in
  `docs/threat-model.md`, `docs/releasing.md` and the CHANGELOG; LIB-QA-005's acceptance names
  the signed tag; three surviving weakenings logged in `docs/follow-ups.md`.
- 2026-12-06 re-verification: PASS on 63ce200
  ([docs/verification/0104-release-hardening.md](../verification/0104-release-hardening.md)).
  Rows `verified`.
