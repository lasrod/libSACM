# Verification 0110: hostile input beyond the read

- Date: 2026-12-08
- Row verdict: LIB-SEC-012: PASS
- Row verdict: LIB-SEC-013: PASS
- Row verdict: LIB-SEC-014: PASS
- Row verdict: LIB-SEC-015: PASS
- Row verdict: LIB-SEC-016: PASS
- Row verdict: LIB-QA-026: PASS
- Row verdict: LIB-QA-027: PASS
- Rounds: two; LIB-SEC-012 failed the first and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: dc2f34c
- Evidence: PR #153; local gate at the head, re-run by the verifier in both rounds
- Slice brief: [docs/slices/0110-hostile-input.md](../slices/0110-hostile-input.md)
- Security review: [docs/security/review-2026-12-07.md](../security/review-2026-12-07.md)

## Result

The library findings of the security review of 2026-12-07 (F1, F2, F2b, F6, F7, F8, F14)
are fixed or accepted, each under a row.

- **LIB-SEC-012.** Validation stops at its output limit and reports SACM-SEC-004. Count
  arguments cost nothing, rules run in table order within an element, and duplicate-gid
  findings come last. A finding past the limit is never built. The new public surface is
  `ValidateOptions`, `validate_with` and `Code::VALIDATION_OUTPUT_LIMIT`.
- **LIB-SEC-013.** With `document.rs` reverted to the base, both delete time tests miss
  their 60 s deadline. Releasing a delete's references at its end is safe: nothing in
  between reads the use counts or the referrer lists.
- **LIB-SEC-014.** All four `Display` implementations write through the escaping adapter.
- **Standards.** SACM 2.3 and XMI 2.5.1 set no size or length limit, so the rows' basis
  ("the standards are silent") holds.
- **Mutations.** Sixteen hand mutations by the verifier across both rounds. Each fails a
  test, except one that is equivalent through the public API (a delete lists each
  surviving holder once).
- **Tests.** The step-1 tests differ from the red snapshot only by the logged changes; the
  fix round added two tests and changed none.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-012 | No test had a Count argument at a limit boundary; a mutant counting 8 per Count argument passed every test | `lib_sec_012_a_count_argument_counts_nothing` added; it fails under the mutant |
| Blocking | LIB-SEC-012 | No limit test had two rules firing on one element; reversing the rule loop passed every test | `lib_sec_012_within_an_element_the_rules_run_in_table_order` added; it fails under the mutant |
| Non-blocking | LIB-SEC-012 | The source quoted XMI.xsd for text that is in XMI 2.5.1 §7.6.1; "ends with" the marker held for `validate` only by today's code order | Source corrected; docs say the result "holds" the marker |
| Non-blocking | LIB-SEC-014 | The "Escaped" bullet did not name combining marks and unassigned code points | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-015 | The read row and the edit-time cell claimed more than is verified; open findings F16 and F17 were not named | Fixed with the verifier's text; "Open findings" added under "Out of scope" |
| Non-blocking | LIB-QA-026 | Two items logged in `docs/follow-ups.md` (comment stripping inside string literals; one file-level invariant for 53 index sites) | Follow-ups |
