# Verification 0102: write speed

- Date: 2026-12-06
- Row verdict: LIB-PERF-004: PASS
- Rounds: one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 9983315
- Evidence: PR #141; CI runs 47536669743 (d7cd27c) and 47544477308 (9983315); local gate on both heads
- Slice brief: [docs/slices/0102-write-speed.md](../slices/0102-write-speed.md)

## Result

`xmi::write` and `validation::validate` return what they did in 0.5.2, byte for byte, and
take less time.

- **Differential.** main (9a42487) and the head, each built from `git archive`, were run on
  6,195 inputs: every repository input file read strict and tolerant, with random edits; 1,500
  documents built through the editing API; and 1,500 generated documents built around
  references (dangling, repeated, wrongly typed, hrefs, preserved attributes). The two builds
  gave identical `validate` output, schema-check output, strict and tolerant writes, and
  findings when each write was read back.
- **Benchmark.** Run alternately against 0.5.2, best of each figure. Write was 37% faster at
  17,760 elements and 28% faster at 35,520. Validate and read were faster. Memory was
  identical. These agree with `docs/performance.md`.
- **Tests.** No test was weakened. Every test file is byte-identical to the red snapshot; the
  fix round added one test.
- **Mutation.**
  - Every hand mutant of the new code was killed: the early returns, the run escape, the ASCII
    name check, the lazy sets, and each deduplication.
  - The CI PR-diff job missed two mutants. Both replace `holds_references` or `holds_hrefs`
    with `true`, which changes only cost. They are triaged as equivalent.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-PERF-004 | No test pinned that a strict write reports a repeated unwritten id once (`references.rs:101`); a mutant removing that deduplication survived the full suite. | New test `lib_perf_004_a_strict_write_reports_a_repeated_unwritten_id_once`; the verifier confirmed it kills the mutant. |
| non-blocking | LIB-PERF-004 | Two equivalent mutants (`holds_references`, `holds_hrefs` → `true`) had no triage. | Triaged and excluded. |
| non-blocking | LIB-PERF-004 | Seven line-pinned exclusions in `document.rs` had moved. | Re-pinned. |
| non-blocking | LIB-PERF-004 | The requirement overclaimed; the CHANGELOG had stray commas and no figure; a comment was separated from the code it describes. | Changed to the verifier's text. |

Logged for release: rename the `Unreleased` column in `docs/performance.md` to the version.
