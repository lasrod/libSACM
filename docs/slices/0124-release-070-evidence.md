---
slice: 0124
name: release-070-evidence
state: done
step: close
rows: [LIB-QA-038, LIB-DOC-018, LIB-DOC-019]
mode: pr
---

# Slice 0124 — 0.7.0, the first release with the SBOM scan

## Scope

Records LIB-QA-038 from release 0.7.0 and dates the SBOM scan "from 0.7.0" in the threat
model and the OWASP mapping, with a test that keeps them dated (the LIB-QA-037 pattern):
M10's last row. Opens M11 (OpenSSF silver) with `GOVERNANCE.md` and `docs/roadmap.md`. The
security assurance case (LIB-SEC-024) and access continuity (LIB-QA-039) are planned rows,
not part of this slice.

## Basis

Quality row: acceptance by the lead. Base: `slice/0123-follow-ups` (PR #171).

## Log

- 2026-12-09 lead: `sacm-verifier` PASS on the release evidence: run 48301559662, job
  148294900687, signed tag `v0.7.0` at 0618b02; checksum `OK` and "No issues found" for both
  SBOMs before the `SHA256SUMS` step.
- 2026-12-09 lead: the maintainer's decisions for M11: draft governance and roles; the
  roadmap's aims are SACM 2.4 support, performance and quality; the security assurance case
  is a GSN diagram from Assurance Forge; access continuity not now (maybe in one to two
  months). Rows LIB-DOC-018, LIB-DOC-019, LIB-SEC-024 and LIB-QA-039 added.
- 2026-12-09 tests: LIB-QA-038 (1 test, `release.rs`) and LIB-DOC-018/019 (2 + 2 tests,
  `docs_style.rs`); red confirmed (5 problems; files missing), snapshot `red-0124.tar`.
- 2026-12-09 build: docs written by Fable. The hook refused `GOVERNANCE.md`; the maintainer
  added it to the builder's write scope. Two stale "the maintainer merges" sentences fixed
  (`docs/loop.md`, `README.md`) and CONTRIBUTING's "same review". `lib_sec_019` fails until
  LIB-QA-038 is verified (the OWASP row drops "(not yet verified)").
- 2026-12-09 verify (ccd2ff2): LIB-QA-038 and LIB-DOC-019 PASS; LIB-DOC-018 FAIL on two
  claims (the hook's reach; every release signed). One fix round with the verifier's text,
  plus the maintainer's two requests (one maintainer "currently", looking for a
  collaborator; no human review as a deliberate choice, with what the project relies on
  instead). Re-verified: PASS. Record: docs/verification/0124-release-070-evidence.md.
- 2026-12-09 M10 close (matrix-steward): both rows confirmed, goal met. Fixed: the GUIDE's
  discard bullet (content outside the elements, `with_subclass`), CHANGELOG 0.7.0 and
  README wording, `edit.rs` module doc, LIB-EDIT-016 requirement and depends_on, LIB-QA-038
  wording, ADR 0033 P10 (deleting the holder also removes its content, as D-PRESERVE says).
  New deferred row LIB-EDIT-028 (the document's own preserved content).
