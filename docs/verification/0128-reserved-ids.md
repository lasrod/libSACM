# Verification 0128 — reserved ids

- Date: 2026-12-12
- Row verdict: LIB-EDIT-030: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 1d167c6; evidence: CI 48944711707 (PR-diff mutants: 11 caught, 0 missed) and
  48950296078; local gate on 1d167c6
- Slice brief: [docs/slices/0128-reserved-ids.md](../slices/0128-reserved-ids.md)

## Result

`Document::reserve_ids` keeps every create and copy from generating a reserved id, while a
caller id and a copy's kept id may still name one; clones keep the reservations, compare and
XMI ignore them, and a new reservation renews the revision. Shown by 12 tests in
`caller_reserved_ids.rs` and 13 hand mutations, each killed (two of them only after the
fix round).

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-EDIT-030 | Cumulative reservations were not shown: a `reserve_ids` that replaces the set survived (M7). | Two tests strengthened (disjoint calls; a second call keeps the first); M7 killed. |
| Blocking | LIB-EDIT-030 | "Answers as before" after edits was checked one way only: a delete that reserves what it deletes survived (M11). | `lib_edit_030_edits_keep_the_reservations` checks that no edit reserves an id; M11 killed. |
| Non-blocking | LIB-EDIT-030 | Three doc sentences overstated or left out the reserved ids (`reserve_ids` "Any id", the `edit` copy summary, `PartialEq for Document`). | Fixed with the verifier's text. |
| Non-blocking | LIB-EDIT-030 | `IdGenerator`'s internal `reserved` overlaps the new term. | In `docs/follow-ups.md`. |
