# Verification 0100: validation walks the document once

- Date: 2026-12-05
- Row verdict: LIB-PERF-003: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 28187bc. Evidence: CI run 47470277646, PR #138.
- Slice brief: [docs/slices/0100-validate-one-walk.md](../slices/0100-validate-one-walk.md)

## Result

Running every rule in one walk changes nothing in what validation reports. The verifier compared this commit with `main` (d705ba0) on two kinds of input:

- **XMI files:** all 97 files in the repository, read in strict and in tolerant mode.
- **Built documents:** 7 documents built through the editing API, which together trigger 31 requirements. They include repeated gids and dangling `xmi:idref`s in the document-level metadata.

In every case, `validate`'s output and the result of a strict write were byte-identical. That includes the 30 writes a strict write refuses.

Hand mutations:

- **Caught:** changing the walk, the gid rule, the document-level metadata check, the sort or the walk counter.
- **Equivalent:** joining the rules' findings in another order, or sorting them with `sort_unstable`. `Diagnostic`'s `Ord` is total and agrees with `Eq`, so these give the same output.

`validate` on the same machine, run alternately against the previous commit: 12.5 → 9.6 ms at 17,760 elements, and 42.0 → 21.7 ms at 35,520.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| non-blocking | LIB-PERF-003 | Eight mutant pins in `.cargo/mutants.toml` and the triage point at moved lines. | Re-pinned in the fix round. |
| non-blocking | LIB-PERF-003 | Wording in four places: the `test-support` comment in `Cargo.toml`, the rustdoc of the two reference runners, the CHANGELOG ("read" → "walk") and the row requirement. | Changed to the verifier's text in the fix round. |
| non-blocking | LIB-PERF-003 | `docs/performance.md` had no slice 0100 figures. | Paragraph added in the fix round, using the verifier's text. |
| non-blocking | LIB-PERF-003 | No test reached the document-level part of the schema check twice. | The walk test now asserts exactly one SACM-REF-001 for `elsewhere`, added in the fix round. |
