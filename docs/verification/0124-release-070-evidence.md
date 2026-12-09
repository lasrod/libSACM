# Verification 0124: 0.7.0's SBOM scan, governance and the roadmap

- Date: 2026-12-09
- Row verdict: LIB-QA-038: PASS
- Row verdict: LIB-DOC-018: PASS
- Row verdict: LIB-DOC-019: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: ccd2ff2, then the fix round; evidence: `release.yml` run 48301559662 (job
  148294900687), signed tag `v0.7.0` at 0618b02; red snapshot `red-0124.tar`
- Slice brief: [docs/slices/0124-release-070-evidence.md](../slices/0124-release-070-evidence.md)

## Result

- **LIB-QA-038.** The first release after 0.6.0 ran the scan: the scanner's checksum line is
  `OK`, and both SBOMs give "No issues found" (9 and 27 packages) before the `SHA256SUMS`
  step; then `publish to crates.io` and `GitHub release` passed. The threat model and the
  OWASP mapping date the scan "From 0.7.0", kept so by
  `lib_qa_038_the_docs_date_the_sbom_scan_from_0_7_0`, red before the docs changed.
- **LIB-DOC-018.** `GOVERNANCE.md`: decisions, roles and continuity, true against ADR 0006,
  `docs/loop.md`, the hook, the branch protection (16 required checks, no required
  approval) and the tag signatures. FAIL at ccd2ff2 on two claims (the hook's reach; every
  release signed); PASS after one fix round.
- **LIB-DOC-019.** `docs/roadmap.md`, reviewed 2026-12-09, horizon 2027-12-31; its tests
  check the dates, the sections and the README link, with controls for each problem.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-DOC-018 | "No agent can change the hook or its scopes": the hook leaves the lead and shell commands alone, and amendment 1 lets the lead change it after the maintainer's review | Fixed with the verifier's text; `docs/loop.md` too |
| Blocking | LIB-DOC-018 | "Each release is a signed tag": tags are signed only from 0.5.3 | Fixed: "Each release from 0.5.3" |
| Non-blocking | LIB-DOC-018/019, M11, LIB-SEC-024, LIB-QA-039 | Wording: continuity, the threat model's Code-Review row, roadmap bullets, README status, OpenSSF quotations | Fixed with the verifier's text |
| Non-blocking | LIB-QA-038 | Only the 2.8 date has a control in the dating check | `docs/follow-ups.md` |
