# Verification 0126: the security case, and the records of its two Assurance Forge reviews

- Date: 2026-12-11
- Row verdict: LIB-SEC-024: PASS
- Row verdict: LIB-DOC-021: PASS
- Row verdict: LIB-DOC-024: PASS
- Row verdict: LIB-SEC-031: PASS
- Row verdict: LIB-QA-044: PASS
- Row verdict: LIB-DOC-026: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 272113e, then three wording fixes from the verifier. Evidence: the full gate under
  vcvars (fmt, clippy, `cargo test --workspace --all-features`, `cargo test -p xtask`,
  rustdoc, matrix check, cargo-deny, hook tests); the red snapshots `red-0126.tar` and
  `red-0126b.tar`.
- Slice brief: [docs/slices/0126-security-records.md](../slices/0126-security-records.md)

## Result

- **No library code changed.** The only file under `crates/` is the new test
  `crates/sacm/tests/security_case.rs`, which reads the case strictly and validates it.
- **The case.** 84 nodes. Each of its 30 Solutions holds one link to a section of
  `docs/security/evidence.md` at `1f839f9`, and every anchor exists there.
- **The evidence index.** Every named test exists, the 47 `prefix_* (N)` counts match file by
  file, and every path and link resolves at `1f839f9`. The dependency counts match
  `cargo tree`; the workflow write-scope table matches the workflows.
- **The threat model.** The shared-state claim is true: the only mutable process-wide item
  in `crates/sacm/src` is `static NEXT: AtomicU64` in `model/revision.rs`; `WALKS_STARTED`
  exists only with `test-support`. The D-PRESERVE rows exist and are verified.
- **Overflow checks.** The `properties` job sets the overflow variable, and every
  `cargo fuzz run` in CI and in `fuzz/README.md` passes `--debug-assertions` before `--`.
  The LIB-SEC-004 tests still require the exact commands.
- **The records.** The counts in the R2 section match `assurance.review.json`: 37 new
  findings, 70 R1 findings marked no longer applies, and 12 cited again. The live settings
  it cites were read again: branch protection, private vulnerability reporting, and 243
  open CodeQL alerts.
- **Mutations.** All 30 hand mutations of the workflows, the docs and the checks were caught;
  one more (removing one of two README links to the record) is equivalent. No test was
  weakened or removed from the red snapshots to HEAD.

## Fixed before merge

- The R2 record listed six Assurance Forge issues and missed #1045; it now lists seven.
- `evidence.md` no longer gives LIB-SEC-024's status, which went stale.
- `evidence.md`, "Shared state", says `static TEMPLATES` stands for one `static` per template.

## Logged

- cargo-fuzz 0.13.2 turns on debug assertions by default unless `-O` is given; the flag
  keeps the checks on if `-O` is added.
