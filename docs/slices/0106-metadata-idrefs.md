---
slice: 0106
name: metadata-idrefs
state: done
step: closed
rows: [LIB-COMPAT-026]
mode: pr
---

# Slice 0106 — Generated ids skip what XMI metadata references

## Scope

Fixes a bug present in 0.5.2. A Claim read without `xmi:id`, or created by an edit, could take
an id that XMI metadata names but no element carries (`<xmi:Add addition="claim_1"/>`), so a
dangling reference silently resolved and a strict write that refused the file then accepted it.
The reader, edits and copies now skip each id a Difference's `container`, an Add's `addition`
or a Replace's `replacement` names. One row; nothing related is ready (LIB-COMPAT-025 stays a
candidate; the strict check under lax content is filed as candidate SACM23-XMI-034).

## Basis

XMI.xsd: `target`, `container`, `addition` and `replacement` are `xsd:IDREFS` on Difference,
Add and Replace. ADR 0026: "Generated ids skip referenced ids." ADR 0042 D5: metadata ids are in
the document's id space, and the strict save checks metadata's IDREFs. Design by
`sacm-designer` (2026-12-06). Base: `main` at 9ee92b5 (after slice 0105).

## Design

- `validation/metadata.rs`'s `Type` moves to `model/preserved.rs` as
  `pub(crate) enum MetadataType`, with `unqualified_idrefs()` (XMI.xsd's IDREFS attributes per
  type) and `is_reference()`; `is_metadata_idref_name(local)` answers for any type.
- `xmi/roots.rs::reference_tokens` also counts an unqualified attribute whose name
  `is_metadata_idref_name`. Every consumer (reader reservation, `Preserved.references`, edit
  reservation, copy freeness) derives from it, so all pick up the fix; the strict check and the
  reservation read the same table.
- Matching by name, as ADR 0026 does for reference-end names: reserving more only skips more
  candidates. A Difference's `target` child stays outside the id space (ADR 0042 amendment 2).
- No public API, diagnostic or existing golden change. Rustdoc: `xmi.rs`'s "Which `n`" bullet
  and `EditError::DuplicateId`. CHANGELOG "Fixed". No ADR amendment: ADR 0026 already decides
  this; the row records the scope.

## Log

- 2026-12-06 design: `sacm-designer`; row filed `analyzed`, candidate SACM23-XMI-034 filed, by
  the lead.
- 2026-12-06 tests: builder step 1. `tests/metadata_reserved_ids.rs` (8 tests): 1-7 red (the
  id-less Claim and new Claims take `claim_1`), 8 passes (what reserves nothing; it guards the
  fix). The messages file gains 8 lines, 2 red (`claim_4`). Unit tests in `model/preserved.rs`
  (does not compile until `MetadataType` exists) and `validation/metadata.rs` (red), named
  without the row prefix. The expected output moved to `compat/golden/`: it keeps dangling
  tokens, so it cannot sit with the strict goldens (LIB-COMPAT-001, -007). Snapshot
  `red-0106.tar`. Row `tests-failing`.
- 2026-12-06 implementation: builder step 2, as designed. `MetadataType` in `model/preserved.rs`
  (moved from `validation/metadata.rs`, with `unqualified_idrefs` and `is_reference`);
  `reference_tokens` counts `is_metadata_idref_name`. Rustdoc, CHANGELOG "Fixed", and
  specification defect D34 (Replace's `position`: `xsd:string` in the PDF, `xsd:integer` in
  XMI.xsd). Hand mutations 1-8 (12 variants) all killed. Gate green. Row `implemented`.
- 2026-12-06 verification round 1: FAIL on one blocking finding. An `xmi:idref` in EMF's XMI
  namespace on `xmi:XMI` was reserved by the reader but not by edits (a gap already on main), so
  the CHANGELOG claimed more than the code did. Fix round, as the verifier prescribed: the EMF
  branch of `take_metadata_attribute` records its references, with the new test
  `lib_compat_026_an_emf_wrapper_xmi_idref_steers_an_edits_generated_id`; the row's
  requirement gains the EMF sentence; the verifier's text is used for the CHANGELOG, the
  `EditError::DuplicateId` and "Which `n`" rustdoc, and D34 (now with a suggested resolution).
  The surviving mutant in `MetadataType::is_reference` is killed by a new unit test case. Two
  mutants pins are re-pinned (`roots.rs` 4932:49, `validation/metadata.rs` 114:71).
- 2026-12-06 verification round 2: PASS (`docs/verification/0106-metadata-idrefs.md`). The
  verifier's acceptance item for the new test is added. Row `verified`.
