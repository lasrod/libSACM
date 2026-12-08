---
slice: 0119
name: release-060-evidence
state: done
step: closed
rows: [LIB-QA-037]
mode: pr
---

# Slice 0119 — 0.6.0, the first release with SBOM attestations

Base: `main` at f2ce207 (the merge of the 0.6.0 release PR #163, tagged `v0.6.0`).

## Scope

LIB-QA-037: record what release 0.6.0 proved of LIB-QA-033 and LIB-QA-034, which were
unproven until a release (`docs/verification/0113-release-tooling.md`), and say "from 0.6.0"
where the docs say "from the release after 0.5.3".

## Basis

Quality row: acceptance by the lead. LIB-QA-025 (the same pattern for 0.5.3).

## Log

- 2026-12-09 lead: evidence collected. `release.yml` run 48133986624 (attempt 1, push of the
  signed tag `v0.6.0` at f2ce207) passed `release checks`, `publish to crates.io` (the
  maintainer approved `release`) and `GitHub release`. The `GitHub release` job's log shows
  `release-files/SHA256SUMS`, `notes.md`, both SBOMs and both `.crate` files (each twice)
  `OK`. `sacm` (edc49e24…) and `sacm-cli` (0e7dc981…) 0.6.0 are on crates.io by trusted
  publishing, not yanked; the release's `.crate` assets have the same SHA-256. Both `gh
  attestation verify` commands pass for both crates downloaded from static.crates.io, signer
  `release.yml@refs/tags/v0.6.0`. The release is published and immutable; docs.rs built
  `sacm` 0.6.0. LIB-QA-037 analyzed; the builder adds the docs test, then the docs.
- 2026-12-09 tests: red confirmed by the lead (4 problems; snapshot `red-0119.tar`).
  Implementation: threat model (`Release contents` row, "Verifying a release") and OWASP
  (CICD-SEC-9, SCVS 2.4/2.5) say "from 0.6.0"; the "first run at that release" parenthesis
  went. `cargo test -p xtask` green.
- 2026-12-09 verification (08194bb): PASS
  ([record](../verification/0119-release-060-evidence.md)); every release fact re-checked by
  the verifier; the whole-page OWASP check to follow-ups.
