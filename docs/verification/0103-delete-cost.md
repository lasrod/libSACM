# Verification 0103: delete cost

- Date: 2026-12-06
- Row verdict: LIB-PERF-005: PASS
- Rounds: one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 1e0788c
- Evidence: PR #143; CI runs 47561487716 (4336752) and 47579680869 (1e0788c); local gate on both heads
- Slice brief: [docs/slices/0103-delete-cost.md](../slices/0103-delete-cost.md)

## Result

A delete is planned from the deleted elements and the index of their referrers, not by walking
the document. What it returns, refuses and reports is the same as in 0.5.2.

- **Differential.** main (6848f50) and the slice, each built from `git archive`, ran every
  delete of every element under all 12 policy combinations: on the 82 repository files and 600
  generated documents, 199,536 deletes in all. Generated documents include nested interfaces and
  bindings, preserved content with ids, `xmi:Extension` ids, repeated IDREFS, cross-package
  references, citations and artifact relationships. The two builds gave identical mutations,
  dangling lists and writes, and `apply` equalled `preview`.
- **Benchmark.** 27 alternating rounds per build. `delete claim` took 0.004 ms at 17,760 and at
  35,520 elements, against 4.7-5.3 ms and 22-24 ms on main. Write and validate, whose code is
  byte-identical, moved by up to about 9% either way with code layout, which
  `docs/performance.md` says.
- **Tests.** No test was weakened. Every step-1 test file is byte-identical to the red snapshot.
  The fix round added a test and a fixture; golden files only gained lines.
- **Mutation.** Every hand mutant of the new code was killed or argued equivalent, and checked
  against the differential. The CI PR-diff job missed four. The fix round killed two with a test
  and a fixture, and triaged two as equivalent.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-PERF-005 | No deterministic test pinned that an id held twice in one end counts once; a mutant at `delete.rs:597:60` survived at CI's 16 property cases and lost data (`source="c1 c1 c2"`). | New test `lib_perf_005_an_id_held_twice_in_one_end_counts_once`; the verifier confirmed it kills the mutant and hand mutation 13 at 16 cases. |
| non-blocking | LIB-PERF-005 | The seam mutant `delete_by_walk.rs:465:85` survived: no file named a deleted element's parts through two ends. | New fixture `validation/invalid/citation-of-parts-through-two-ends.sacm.xmi`; it kills the mutant. |
| non-blocking | LIB-PERF-005 | Two equivalent mutants (`delete.rs:579:76`, `check_fragment_holders`) had no triage. | Triaged and excluded. |
| non-blocking | LIB-PERF-005 | Seven line-pinned exclusions in `document.rs` had moved. | Re-pinned. |
| non-blocking | LIB-PERF-005 | The seam doc, the Cost bullet, the CHANGELOG line and the noise note were unclear or overclaimed. | Changed to the verifier's text. |

Found outside this row and confirmed on main: generated ids do not skip the ids XMI metadata
names through `container`, `addition` and `replacement`. Filed as LIB-COMPAT-026.
