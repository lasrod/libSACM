# Verification 0129 — copies that avoid reserved ids

- Date: 2026-12-12
- Row verdict: LIB-EDIT-031: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 3c82522; evidence: CI 49012299334 (PR-diff mutants: 5 caught, 0 missed,
  3 unviable); workspace tests 4007 passed on 3c82522
- Slice brief: [docs/slices/0129-copies-avoid-reserved.md](../slices/0129-copies-avoid-reserved.md)

## Result

`CopyElements::avoiding_reserved` makes a copy treat reserved ids as taken: reserved element
ids are generated anew with references following, reserved part ids are dropped, preserved
content and XMI metadata keep their rule, and the default is unchanged. Each of the 8
acceptance items has a test that fails when it breaks (11 hand mutations, one equivalent);
the tests are byte-identical to the red snapshot. Dropping a reserved part id loses no SACM
data: a part's `xmi:id` is XMI identity, dropped as ADR 0036 D2 drops one that is not free,
and the caller opts in (ADR 0019 amendment 7).

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-EDIT-031 | `avoiding_reserved` summary said "keeps none", though preserved ids are kept | Fixed with the verifier's text |
| Non-blocking | LIB-EDIT-031 | CHANGELOG left out the refusal for a dropped reserved part id | Fixed: "changes or drops" |
| Non-blocking | LIB-EDIT-031 | The part-id test did not check the copied value's content, or `k_d_content` without the switch | Assertions added |
| Non-blocking | LIB-EDIT-031 | A copy's `Mutation` does not report the part ids it dropped | `docs/follow-ups.md` |
