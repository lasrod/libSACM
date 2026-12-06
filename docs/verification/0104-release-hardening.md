# Verification 0104: release hardening

- Date: 2026-12-06
- Row verdict: LIB-QA-020: PASS
- Row verdict: LIB-QA-021: PASS
- Row verdict: LIB-QA-022: PASS
- Row verdict: LIB-QA-023: PASS
- Row verdict: LIB-QA-024: PASS
- Row verdict: LIB-SEC-009: PASS
- Rounds: one fix round (wording)
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 63ce200
- Evidence: PR #144; CI runs 47589564209 (f77e374) and 47590910301 (63ce200); local gate on both heads
- Slice brief: [docs/slices/0104-release-hardening.md](../slices/0104-release-hardening.md)

## Result

Releases are published from CI by crates.io trusted publishing, only from a signed tag on
`main` and after the maintainer's approval, with SBOMs and provenance. Every action is pinned
to a commit SHA, Scorecard runs weekly, and a threat model says what libSACM trusts.

- **Pins (LIB-QA-020 record).** Every pinned SHA equals its tag's commit in the action's own
  repository, annotated tags dereferenced; `dtolnay/rust-toolchain` is an ancestor of `master`.
  The CI logs show each `ci.yml` action downloaded at its pin.
- **Tag check (LIB-QA-022 record).** The API calls run by hand: `v0.5.2` is `verified=false
  reason=unsigned` (refused at check 4), `ossf/scorecard-action` `v2.6.0` is `verified=true`.
  The extracted step, run against the live API, stops at each of the six refusals in order and
  passes a signed tag on `main`.
- **SBOM (LIB-QA-023 record).** cargo-cyclonedx 0.5.10, run locally by the builder, wrote
  CycloneDX 1.5 SBOMs of `sacm` and `sacm-cli` with no dev-dependencies.
- **Security review of `release.yml`.** No defect: only `publish`, in the `release`
  environment, can get a crates.io token; no `${{ }}` inside a `run:`; checkout by commit SHA;
  a published version is skipped; the release is a draft until complete; sha256 checked
  against the index; no cache.
- **Tests.** No test was weakened; both test files are byte-identical to the red snapshot. Hand
  mutations of every weakening the design listed for LIB-QA-021 to 024 were caught by the
  real-file tests, so the dropped control tests leave no row unprotected.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-SEC-009 | The threat model stated as current what holds only from the release after 0.5.2: every release so far was published by hand from an unsigned tag, and the maintainer's API token can still publish. | Changed to the verifier's text. |
| non-blocking | LIB-QA-005 | Its acceptance named `git tag -a`, which LIB-QA-022 now forbids. | Acceptance names `git tag -s`, with the manual commands as the fallback. |
| non-blocking | LIB-QA-021 to 023 | `docs/releasing.md` did not say why the Environment field matters, gave no path for the ruleset, and said "no token is stored anywhere"; the CHANGELOG entry was vague. | Changed to the verifier's text. |
| non-blocking | LIB-QA-021, LIB-QA-022 | Three weakenings outside the acceptance survive the tests (`id-token: write` on `check`, a vacuous refusal 5, the setup table's Environment value). | Logged in `docs/follow-ups.md`. |

LIB-QA-025 (the first release from CI) stays planned until the next release.
