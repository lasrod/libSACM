# Verification 0109: id lookups

- Date: 2026-12-07
- Row verdict: LIB-API-029: PASS
- Row verdict: LIB-API-030: PASS
- Rounds: two; LIB-API-030 failed the first and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: acf7175
- Evidence: PR #152; CI run 47803737851; local gate at the head
- Slice brief: [docs/slices/0109-id-lookups.md](../slices/0109-id-lookups.md)

## Result

Three read-only `Document` queries answer issues #150 and #151; no edit changed.

- **LIB-API-029.** `is_id_referenced` and `is_id_free` give the answers generated ids and
  copies already used, on samples with a dangling reference, XMI metadata and preserved
  content. A create's `with_id` still accepts an id that is only referenced. The XMI.xsd
  attribute lines and the XMI 2.5.1 §7.5.6 and §7.6.2 sentences match the row's quotations.
- **LIB-API-030.** `metadata_named_elements` and LIB-EDIT-026's check share one walk
  (`walk_held`), so they cannot drift. "Refused only if it removes an element in the set"
  held for deletes under every policy and for text edits, once worded per holder. The lookup
  starts no element walk.
- **Mutations.** Thirteen hand mutations by the verifier across both rounds; each fails a
  test. The repository walk cannot see a defect in the shared walk itself, so fixed samples
  pin it.
- **Tests.** The step-1 tests differ from the red snapshot only by the logged `c5` change;
  the fix round added two tests and changed none.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-API-030 | The docs said `SetTaggedValue` is refused only if the element it names is in the set; it names the holder and is refused for the tagged value it changes | Rustdoc and requirement reworded; `lib_api_030_a_text_edit_is_refused_only_for_an_element_in_the_set` added |
| Blocking | LIB-API-030 | A `break` after a holder's first metadata part in `walk_held` survived every test, and accepted a delete LIB-EDIT-026 must refuse | `lib_api_030_metadata_of_a_name_or_a_text_names_an_element_too` added; it fails under the mutant |
| Non-blocking | LIB-API-029, LIB-API-030 | Four wording items (cost of `is_id_free`, "exactly the ids", preserved content in the CHANGELOG, copies in "Ask first") | Fixed with the verifier's text |
