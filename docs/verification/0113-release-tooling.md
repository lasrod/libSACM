# Verification 0113: release and tooling

- Date: 2026-12-08
- Row verdict: LIB-QA-033: PASS
- Row verdict: LIB-QA-034: PASS
- Row verdict: LIB-TOOL-025: PASS
- Row verdict: LIB-SEC-018: PASS
- Rounds: one, verified together with slice 0112
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 01b02f5, then one non-blocking fix checked by the lead
- Evidence: PR #156; CI run 47914830172; local gate at the head; the rehearsals below
- Slice brief: [docs/slices/0113-release-tooling.md](../slices/0113-release-tooling.md)
- Security review: [docs/security/review-2026-12-07.md](../security/review-2026-12-07.md)

## Result

The release and tooling findings of the security review of 2026-12-07 (F4, F11, F12) are
fixed, and F13 is accepted and documented.

- **LIB-QA-033.** The verifier rehearsed the release scripts on Linux with rustc 1.100.1,
  from a clean clone at `v0.5.3`, without publishing:
  - the packaging step gives `sacm` `4e54d949…e0d66fc2` and `sacm-cli` `ab09ddd2…0fbc3c49`,
    the crates.io index checksums, twice, and for each crate packaged alone;
  - the comparing step exits 1 for a changed or empty digest and for changed notes;
  - the publish step refuses a changed or empty digest with `::error::`, and does not
    publish a version already on the index again.
- **LIB-QA-034.** `RUSTUP_TOOLCHAIN=1.100.1` installs and overrides a toolchain file. The
  SBOM attestation steps match `actions/attest` at the pinned commit, by reading.
- **LIB-TOOL-025.** Twelve hand mutations of the curl limits and the extraction each fail a
  test. `tests/fetch.rs` passed 48 of 48 on Linux, macOS and Windows.
- **LIB-SEC-018.** The threat model's text matches what the write guard covers.
- **Verified rows re-checked.** LIB-SEC-006, LIB-TOOL-002, LIB-TOOL-012 and LIB-SEC-004
  hold; their test changes are exactly those the brief declares.
- **Pins.** Every action commit matches its tag; no job gained a permission.

## Unproven until a release

- The two SBOM attestation steps at run time, and `gh attestation verify` with the
  CycloneDX predicate type against a real attestation.
- The upload of a new version, and that `sacm-cli` packaged right after `sacm` is published
  has the digest of the `check` job. If not, the job refuses and nothing wrong is published.
- The artifact hand-over between jobs, and real cargo-cyclonedx output.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-QA-033 | A file in the release artifact that `SHA256SUMS` does not list passed the comparing step and would be released by a glob | The step moves the two SBOMs by name; the LIB-QA-023 check requires that and reports a glob; `lib_qa_023_the_check_reports_sboms_moved_by_a_glob_or_not_at_all` added |
| Non-blocking | LIB-TOOL-025 | The wiring of the fetch commands to the limited downloader has no control; no test shows a refused redirect | `docs/follow-ups.md` |
| Non-blocking | LIB-QA-033, LIB-QA-034 | No PR-diff mutants report: the baseline failed on the open LIB-QA-030 test | Covered by the hand mutations; the full run is at the close of M9 |
