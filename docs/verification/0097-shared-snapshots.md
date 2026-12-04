# Verification 0097 — Undo snapshots share what did not change

- Date: 2026-12-04
- Row verdict: LIB-EDIT-027: PASS
- Row verdict: LIB-EDIT-011: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: caba44c; evidence: CI run 47343032434 (tests on three OSes, MSRV, wasm32, semver, coverage), full mutants run 47343029917 (release gate)
- Slice brief: [docs/slices/0097-shared-snapshots.md](../slices/0097-shared-snapshots.md)

## Result

`Document::clone` now shares storage, and a step holds what it changed. 100 one-name steps
hold 610,508 B at 1,110 elements and 676,854 B at 4,440 (ratio 1.11); 100 structural steps
hold 1,161,635 B and 1,674,104 B (ratio 1.44). The step-1 tests are byte-identical to the
red snapshot, and every LIB-EDIT-011 test and the recipe doctest pass unchanged. Thirteen
hand mutations of the new storage and delete path were killed; one is equivalent (a
release of `IdUse.preserved` on an id that can never be re-owned while referenced).
LIB-EDIT-011 was re-checked for its reworded cost sentence.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| non-blocking | LIB-EDIT-027 | The `release_holder` mutant exclusion was justified by `compact`, which is gone; the mutant is now killed. | Exclusion removed; triage row marked killed. |
| non-blocking | LIB-EDIT-027 | Seven line-pinned mutant exclusions moved with `document.rs`. | Re-pinned in `.cargo/mutants.toml` and the triage. |
| non-blocking | LIB-EDIT-027 | ADR 0031 still said the arena compacts on delete. | Marked superseded by ADR 0037 amendment 1. |
| non-blocking | LIB-EDIT-027 | Reads and writes are slower (`xmi::write` 17.6 to 39.3 ms at 17,760 elements, loaded machine). | Recorded in ADR 0037 amendment 1; hashing once is a follow-up. |
