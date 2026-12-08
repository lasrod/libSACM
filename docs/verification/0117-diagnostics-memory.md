# Verification 0117: each diagnostic a read keeps counts 160 bytes

- Date: 2026-12-08
- Row verdict: LIB-SEC-022: PASS
- Row verdict: LIB-SEC-003: PASS
- Re-checked: LIB-SEC-003's tests that count diagnostics moved by 160
- Rounds: two; LIB-SEC-022 failed the first and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 2677230, then 2a178c6 (the fix round)
- Evidence: PR #161; CI run 48060313385 and CodeQL run 48060313365 on 2677230, all green;
  the full local gate at 2677230; v0.5.3 built and measured for comparison; red snapshot
  `red-0117.tar`
- Slice brief: [docs/slices/0117-diagnostics-memory.md](../slices/0117-diagnostics-memory.md)

## Result

- **LIB-SEC-022.** `Budget::keep_diagnostic` counts 160 and the text as one sum, and
  `Findings::push_at` is the only way a diagnostic enters a read's output; `xmi::read` adds
  none after it. The refusal is `LimitExceeded { InputBytes, max }`, `SACM-SEC-003/kept-text`,
  equal in both modes. Every figure in the tests was recomputed independently. The memory
  test's peaks, 170.57 and 248.25 MiB, are the same in debug and release and in both modes,
  under its 320 MiB bound. Each row of the peak table was re-measured and matches.
- **0.5.3, built.** It reads 999,998 preserved `<x/>` at 1,326 MiB, as the CHANGELOG says,
  and the flat 33.4 MB Claims at 836 MiB, so the drop from 1,154 MiB predates this slice.
- **Tests.** Equal to the red snapshot except the approved change (the write bound's
  TaggedValues input passes its real kept bytes, 35,580, recomputed).
- **Mutants.** The charge set to 0, 159 or 161, skipped for Warnings, in tolerant mode, or
  after the first diagnostic, or counted as namespace text, each fail a test; after the fix
  round, so do skipping it for Info, without text or without an affected id, and charging it
  per affected id. Equivalent: the 160 and the text charged separately in either order,
  `wrapping_add`, and storing a diagnostic before charging it (the read stops at the
  refusal).
- **Docs.** OWASP V15.2.2 Met is honest: the remaining case, preserved structures, stays
  within the node and attribute limits and is named as LIB-SEC-023.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-022 | No test charged an Info diagnostic, one with no text, or one with no affected id; five mutants survived the suite | The verifier's control test, `lib_sec_022_an_info_diagnostic_with_no_text_or_affected_id_counts_160`; all five fail it |
| Blocking | LIB-SEC-022 | The `Code::LIMIT_EXCEEDED` rustdoc described the old charge | Fixed with the verifier's text |
| Blocking | LIB-SEC-022 | The SACM-SEC-003 entry of `docs/sacm/diagnostics.md` described the old charge | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-022 | The peak table's second row overstated "the most the budget keeps" | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-022 | No test shows the budget's count never decreases (un-charging on rollback survives; pre-existing) | `docs/follow-ups.md` |
