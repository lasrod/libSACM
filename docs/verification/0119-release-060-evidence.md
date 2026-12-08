# Verification 0119: 0.6.0, the first release with SBOM attestations

- Date: 2026-12-09
- Row verdict: LIB-QA-037: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 08194bb
- Evidence: `release.yml` run 48133986624; PR #165; the release facts below, checked by the
  verifier; red snapshot `red-0119.tar`
- Slice brief: [docs/slices/0119-release-060-evidence.md](../slices/0119-release-060-evidence.md)

## Result

Release 0.6.0 ran what LIB-QA-033 and LIB-QA-034 left unproven until a release.

- **Run.** Run 48133986624 (attempt 1, push of `v0.6.0`, head f2ce207, the head of `main`)
  passed `release checks`, `publish to crates.io` (the maintainer approved `release`) and
  `GitHub release`. The tag has a good SSH signature and GitHub reports it verified.
- **Comparisons.** The `GitHub release` job's four `sha256sum --check` commands print eight
  `OK` lines (`SHA256SUMS`, the notes, both SBOMs, each `.crate` twice); the log has no
  failure. The publish job compared what it packaged with what `release checks` recorded.
- **crates.io.** `sacm` 0.6.0 (edc49e24…) then `sacm-cli` 0.6.0 (0e7dc981…), not yanked,
  each by trusted publishing from this run. The release's `.crate` assets are byte-identical.
- **Attestations.** For each crate from static.crates.io, `gh attestation verify` passes with
  the SLSA provenance (both crates as subjects) and with `--predicate-type
  https://cyclonedx.org/bom` (that crate as subject); signer
  `release.yml@refs/tags/v0.6.0`.
- **Release.** "sacm 0.6.0", published and immutable, five assets.
- **Test and docs.** `lib_qa_037_the_docs_date_the_sbom_attestations_from_0_6_0` failed on the
  red tree with its four stated problems and passes now; the threat model and OWASP page
  say "from 0.6.0", and no public doc still calls these checks future.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-QA-037 | The OWASP check reads the whole page, so reverting only the CICD-SEC-9 cell to "from the release after it" survives | `docs/follow-ups.md` |
| Non-blocking | LIB-QA-037 | The brief's `step` lagged its log | Fixed at the close |
