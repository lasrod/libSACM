# Verification 0121: what preserved content keeps is counted in the read budget

- Date: 2026-12-09
- Row verdict: LIB-SEC-023: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commits: 1b8d4b9 (round 1: FAIL), 28f67a4 (fix round: PASS)
- Evidence: CI run 48231071979 and CodeQL 48231071989 on 28f67a4; round 1's CI 48222739854
  and CodeQL 48222739863, green; PR-diff mutants 4 caught, 0 missed; red snapshot
  `red-0121.tar`; PR #167
- Slice brief: [docs/slices/0121-kept-content-budget.md](../slices/0121-kept-content-budget.md)

## Result

- **The charge.** Each kept element counts 240 bytes and each kept attribute 96, besides their
  namespace text, as one sum where each is kept, in both modes (ADR 0041 amendment 5). The rule
  tables E, A, A2, H, T, N, C, the EMF and the `lang` inputs pin the totals and columns; strict
  and tolerant reads give `==` results. The 21,788-`<x>` input is read tolerantly in the test; a
  release probe by the verifier refuses it strictly at the same column 2,066,814.
- **Memory.** The two accepted inputs peak at 57.6 and 117.4 MiB besides the input (bound 160);
  the LIB-SEC-022 inputs at 104 and 111 MiB.
- **Numbers.** 139,810 and 349,525 (32 MiB / 240 and / 96), the 1,343rd, 80,274th and
  123,818th refusals, and 99,863 / 998,767 agree across the ADR, the `xmi::read` and `Limits`
  docs, `ReadError`, `diagnostics.md`, the threat model, `owasp.md`, the CHANGELOG and the tests.
  The 935 MiB (counting allocator) and 1,046 MiB (working set) for 0.6.0 each name their method.
- **Mutations.** By hand: the constants, the sum's terms, the template, each call site, its
  order and its offset, nested elements; each caught. Two survivors during the slice, each now
  caught by a test added for it: the EMF branch charged as `kept-namespaces` (builder), and the
  missing `lang` charge (round 1).
- **Tests.** The unit-test modules are identical to the red snapshot. `preserved_budget.rs`
  changed only as the brief's Log records. The edits to existing tests move their totals by
  the new charge and weaken none; `kept-namespaces` stays asserted for subclass types and
  gained bindings.
- **Gate.** fmt, clippy (workspace and sacm), MSRV 1.85, `cargo test --workspace
  --all-features` (3,851 passed), `cargo test -p xtask`, the corpus (7 of 7, report unchanged),
  docs, `matrix check`, `cargo deny check`, hooks: all pass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-023 | A `lang` kept on a UtilityElement (`finish` in `roots.rs`) was not charged 96 bytes | Charged before its diagnostic; test `lib_sec_023_a_lang_attribute_kept_on_a_utility_element_counts_96_bytes`, red on 1b8d4b9 |
| Non-blocking | LIB-SEC-023 | Acceptance 3 said "both modes" for the 21,788-`<x>` input | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-023 | Threat model line 31 was unclear | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-023 | "# Limits" gave two figures for plain Claims without saying why | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-023 | The 2026-12-07 security review left F16's LIB-SEC-023 without a disposition | Line added |
| Non-blocking | LIB-SEC-023 | "(not yet verified)" in `owasp.md` | Removed with the status change |
