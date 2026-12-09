# Verification 0125: fixes from the first Assurance Forge review and the 0.7.0 security review

- Date: 2026-12-10
- Row verdict: LIB-SEC-026: PASS
- Row verdict: LIB-SEC-027: PASS
- Row verdict: LIB-SEC-028: PASS
- Row verdict: LIB-SEC-029: PASS
- Row verdict: LIB-SEC-030: PASS
- Row verdict: LIB-DOC-022: PASS
- Row verdict: LIB-DOC-023: PASS
- Row verdict: LIB-QA-040: PASS
- Row verdict: LIB-SEC-025: PASS
- Row verdict: LIB-CLI-011: PASS
- Row verdict: LIB-CLI-012: PASS
- Row verdict: LIB-QA-041: PASS
- Row verdict: LIB-QA-042: PASS
- Row verdict: LIB-DOC-020: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: dba02b4, then the fix round cbef826. Evidence:
  - CI run 48377076944, where every required check is green, including `fuzz (smoke)`.
    `lib_cli_012_a_replaced_output_does_not_keep_setuid_or_setgid` passed on Linux and
    macOS. The PR-diff mutants caught 56, missed 1 and had 15 unviable.
  - CodeQL run 48377076873, with `threat-models: local` in its configuration and 0 results.
  - The red snapshots `red-0125.tar` and `red-0125-tooling.tar`.
- Slice brief: [docs/slices/0125-af-review-fixes.md](../slices/0125-af-review-fixes.md)

## Result

- **Library.** The verifier restored 3125817's `preserve.rs`, `delete.rs` and `named.rs`
  in a scratch copy. There, the three LIB-SEC-029 tests and the LIB-SEC-027 test fail
  their 60 s deadlines. At dba02b4 they take 2.1, 2.1, 3.9 and 11.1 s, in a debug build.
  - Results and refusal orders are unchanged; the LIB-PERF-005 differential and the
    LIB-EDIT-016 and LIB-EDIT-026 tests pass.
  - SACM-XML-004 matches across the catalog, the templates, `diagnostics.md`, the serde
    golden and the `WriteError` tables.
  - LIB-DOC-022's numbers were measured again by the table's method: 32,000,290 bytes and
    1,266 MiB in both modes, times within machine variance.
  - Hand mutations are killed, except the equivalent ones and the M11 order gap, which
    the fix round closes.
- **Repository.**
  - Branch protection lists 17 required checks, including `fuzz (smoke)`.
  - The release gate passes on 0618b02 (v0.7.0) and 3125817, and fails with the check
    named on a missing, failed or unfinished run.
  - The pinned codeql-action documents its `config` input.
  - A probe use of `symlink_file` in `sacm` is denied by clippy.
- **Tests.** Only the approved tests changed after the red. None was weakened.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-CLI-011 | LIB-CLI-009's requirement still said operating-system error text is written as given | Fixed with the verifier's text; checked by the lead |
| Non-blocking | LIB-CLI-012 | Missed mutant `main.rs:622:5`, in `carried_permissions`. The function is `#[cfg(not(unix))]` and `Permissions` has no `Default` | Excluded and triaged with the verifier's text |
| Non-blocking | LIB-SEC-030 | The documented check order (text before duplicates) was untested: mutation M11 survived | A case added to the unit test; it kills M11 |
| Non-blocking | LIB-QA-042 | The `check` token reads check runs only while the repository is public | `checks: read` added to `check` |
| Non-blocking | LIB-SEC-012, LIB-SEC-028, LIB-SEC-030, LIB-CLI-008 | Wording: LIB-SEC-012's acceptance boundaries, the `DuplicateAttribute` modes, LIB-CLI-008's permission sentence, and a long GUIDE line | Fixed with the verifier's text |
| Non-blocking | LIB-QA-042 | The gate matches checks by name. A check run of the same name from another app would count | `docs/follow-ups.md` |
