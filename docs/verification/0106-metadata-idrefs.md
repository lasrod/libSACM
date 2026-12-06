# Verification 0106: metadata IDREFs in generated-id reservation

- Date: 2026-12-06
- Row verdict: LIB-COMPAT-026: PASS
- Rounds: two (round 1 FAIL on one blocking finding, fixed; round 2 PASS)
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 0d3366b
- Evidence: PR #146; CI runs 47612397234 and 47619835356 (PR-diff mutants: 0 missed); local gate at the head
- Slice brief: [docs/slices/0106-metadata-idrefs.md](../slices/0106-metadata-idrefs.md)

## Result

A generated id, in the reader, in edits and in copies, no longer takes an id that XMI metadata
names but no element carries, so a strict write that refused the dangling reference keeps
refusing it.

- **Standard.** `unqualified_idrefs` matches XMI.xsd exactly: `target` and `container` on
  Difference (lines 84-85), `addition` on Add (94), `replacement` on Replace (105); Delete
  extends Difference. The XMI 2.5.1 citations (§7.5.6, p. 12; §7.12.4, p. 39) and defect D34
  were checked against the PDF.
- **Behaviour.** Reader, edit, copy, move and delete paths, in both modes, are covered by nine
  tests. The change only reserves more ids or refuses a copy, so no data is dropped. Output is
  deterministic.
- **Mutation.** Fourteen hand mutations: thirteen killed, one equivalent (M8: Add and Replace
  carry Difference's attributes). The CI PR-diff shards report 0 missed.
- **Tests.** No test was changed after the red snapshot. The fix round only added tests.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-COMPAT-026 | An `xmi:idref` in EMF's XMI namespace on `xmi:XMI` was reserved by the reader but not by edits (a gap already on main), so the CHANGELOG claimed more than the code did. | Fixed in `take_metadata_attribute`'s EMF branch, with `lib_compat_026_an_emf_wrapper_xmi_idref_steers_an_edits_generated_id`; the requirement and the CHANGELOG use the verifier's text. |
| non-blocking | LIB-COMPAT-026 | Wording of the `EditError::DuplicateId` and "Which `n`" rustdoc, and D34 had no suggested resolution. | Changed to the verifier's text. |
| non-blocking | LIB-COMPAT-026 | `MetadataType::is_reference`'s `Some(_) => false` → `true` survived the suite (an untested arm already on main). | Killed by a new case in `the_idrefs_of_each_type_are_checked_and_nothing_else`. |
| non-blocking | LIB-COMPAT-026 | Two mutants pins were stale (`validation/metadata.rs`, and `roots.rs` `complete_element`, already stale on main). | Re-pinned to 114:71 and 4932:49. |
| non-blocking | LIB-COMPAT-026 | The new test had no acceptance item. | Added with the verifier's text. |
| non-blocking | LIB-COMPAT-026 | `Preserved::remove_unqualified` releases tokens only for reference-end names, not metadata IDREF names; harmless while no SACM property is named `container`, `addition` or `replacement`. | Logged in `docs/follow-ups.md`. |
