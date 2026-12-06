# Verification 0107: the first release from CI

- Date: 2026-12-06
- Row verdict: LIB-QA-025: PASS
- Rounds: one round; wording fixes applied after the PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: cf16cbc
- Evidence: PR #148; local gate at the head; the release facts below, checked by the verifier
- Slice brief: [docs/slices/0107-first-ci-release.md](../slices/0107-first-ci-release.md)

## Result

Release 0.5.3 was published by `release.yml`, and no API token can publish either crate now.

- **Run.** `release.yml` run 47635883405 (attempt 1, push of `v0.5.3`, head 37dde1b, the head of
  `main`) passed `release checks`, `publish to crates.io` and `GitHub release`. The approvals API
  shows one approval of `release`, by the maintainer.
- **Tag.** `v0.5.3` is the annotated tag 32c4cd7 on 37dde1b, with message "sacm 0.5.3". GitHub
  verifies its SSH signature (`verified: true`, `valid`).
- **crates.io.** `sacm` 0.5.3 (10:16:28Z) and then `sacm-cli` 0.5.3 (10:16:30Z) are published
  and not yanked. Each carries `trustpub_data` with provider `github`, repository
  `lasrod/libSACM`, run 47635883405 and commit 37dde1b, and has no `published_by` user.
  `sacm-cli` depends on `sacm ^0.5.3`. Both crates give `trustpub_only: true`.
- **GitHub release.** `v0.5.3` is titled "sacm 0.5.3", published by github-actions[bot] and
  immutable. It holds five assets: the two `.crate` files, a CycloneDX SBOM for each, and
  `sacm-0.5.3.sigstore.json`.
- **Provenance.** `gh attestation verify` passes for both `.crate` files, with signer
  workflow `release.yml` and source ref `refs/tags/v0.5.3`, and also offline with the
  `.sigstore.json` bundle. The same check with signer `ci.yml` fails. Each `.crate` asset is
  byte-identical to the file on static.crates.io.
- **docs.rs** built `sacm` 0.5.3.
- **Token.** The maintainer revoked the API token that published by hand and ran `cargo logout`
  (their statement, 2026-12-06). This cannot be checked from outside, but `trustpub_only` already
  makes crates.io refuse any token for these crates.
- **Docs and tests.** The threat model and `docs/releasing.md` no longer describe the time
  before the first release from CI. Each seeded doc defect makes the docs test fail, and so does
  each seeded CHANGELOG defect for its pin. LIB-QA-019's test behaves as before on its new
  shared helper. Every test file is byte-identical to the red snapshot.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| non-blocking | LIB-QA-025 | The break-glass item did not say that a release published by hand has no SBOMs or provenance. | Changed to the verifier's text. |
| non-blocking | LIB-QA-025 | The Publishing row's "since 0.5.3" read as if 0.5.3 had been published under the setting, and the row did not mention the break-glass path. | Changed to the verifier's text. |
| non-blocking | LIB-QA-025 | The Scorecard rows Packaging and Signed-Releases said no release had assets yet. | Changed to the verifier's text: they explain the run made before 0.5.3. |
| non-blocking | LIB-QA-025 | The one-time setup described the current setting instead of how to turn it on. | Changed to the verifier's text. |
