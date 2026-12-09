# Verification 0122: discard an element's preserved content

- Date: 2026-12-09
- Row verdict: LIB-EDIT-016: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commits: 3f6ff12 (round 1: FAIL), 258197f (fix round: PASS); 78b6a28 (the M9 close
  audit's row texts and this slice's ADR texts: PASS, checked once as a docs row)
- Evidence: CI run 48248742202 on 3f6ff12, green, PR-diff mutants 66: 48 caught, 18 unviable,
  0 missed; CI run 48254833357 and CodeQL on 258197f; the corpus test run on files 12 and 13;
  red snapshot `red-0122.tar`; PR #168
- Slice brief: [docs/slices/0122-discard-preserved-content.md](../slices/0122-discard-preserved-content.md)

## Result

- **What goes.** `edit::DiscardPreservedContent` removes exactly one element's preserved
  content, its subclass, attributes and children, and nothing else: its package's and its
  child's stay. `Mutation::discarded` reports all of it, also when the policy deletes the
  element, in input and held order.
- **Ids.** The content's ids are freed under the reference policy as a delete frees them:
  refused by default, scrubbed, or the relationship deleted; a nested id is freed too; an id
  other preserved content still names stays reserved; XMI metadata naming a freed id, on the
  element itself or elsewhere, refuses the discard. After round 1, each freed id runs through
  the cascade once, so a relationship or binding that keeps another end stays, as for a delete.
- **Undo and batch.** A snapshot restores ids, the next generated id and the tolerant bytes; a
  refusal inside a batch leaves the document unchanged.
- **No panic** on the path where the policy deletes the discarded element (a hand mutant
  panicked there; the integration test and a probe under both policies pass).
- **Serde.** Every key of a discarded entry is required; `reference_policy` defaults; every
  `Mutation` writes `"discarded"` after `"deleted_ids"`.
- **Corpus.** Files 12 and 13, read with the GSN declarations, save strictly after one discard
  per holder (46 and 25) and read back strictly with no Warning, Error or difference.
- **Tests.** No step-1 test was weakened; the changes to existing tests are those the Log
  records. Of the builder's 20 hand mutations one is equivalent (checks 2 and 3 swapped).
- **Gate.** fmt, clippy (workspace and sacm), MSRV 1.85, workspace and xtask tests with the
  corpus, docs, `matrix check`, `cargo deny check`, hooks: all pass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-EDIT-016 | When the policy deleted the discarded element, its freed ids ran through the cascade twice, deleting a relationship or binding that kept another end | Each id runs once; two tests, red on 3f6ff12 |
| Blocking | LIB-EDIT-016 | No test had XMI metadata on the discarded element itself | Test added |
| Non-blocking | LIB-EDIT-016 | The module docs and the "For." bullet promised a strict save that content outside the elements can still prevent | Fixed with the verifier's text |
| Non-blocking | LIB-EDIT-016 | `Code::CMD_DELETE_REFERENCED` and the SACM-CMD-002 summary covered a delete only | Fixed with the verifier's text |
| Non-blocking | LIB-EDIT-016 | `NotEmpty` for a discard did not say what to do | Field doc added with the verifier's text |
| Non-blocking | LIB-EDIT-016 | Nested parentheses in `docs/compat/corpus.md` | Fixed with the verifier's text |
