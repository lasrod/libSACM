# Verification 0127: reading preserved content by value

- Date: 2026-12-10
- Row verdict: LIB-API-031: PASS
- Row verdict: LIB-API-032: PASS
- Row verdict: LIB-API-033: PASS
- Row verdict: LIB-COMPAT-027: PASS
- Row verdict: LIB-EDIT-029: PASS
- Row verdict: LIB-RT-007: PASS
- Row verdict: LIB-DOC-025: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commits: 9a17172 (round 1: FAIL on LIB-API-032 and LIB-API-033, the other five PASS),
  523f550 (fix round: PASS on all seven)
- Evidence: CI run 48452866748 on 9a17172, green; CI runs on 523f550, 21df496 and e2095a1
  cancelled (superseded); CI run 48464745135 on 0fb78eb, green but for one PR-diff mutant
  (`PreservedElement::top`'s fast-path arm, equivalent, triaged in e4dc9b4); full
  `mutants.yml` run 48452863364 on 9a17172, 32 shards, none missed, which predates the fix
  round's change to `PreservedElement::top`; the PR-diff mutation runs on 0fb78eb and
  e4dc9b4 cover that change (the 0.7.1 release gate); red snapshot `red-0127.tar`; PR #174
- Slice brief: [docs/slices/0127-preserved-reads.md](../slices/0127-preserved-reads.md)

## Result

- **The views.** `SacmElement::preserved_attributes` and `preserved_children`,
  `Document::preserved_elements` and `preserved_element` give what a read kept, as the design
  brief's golden tables say: attributes by namespace and local name, values after XML
  normalisation, a kept element's class, id, holder, attributes and content at any depth.
- **The reader's rules.** `id()` and `class()` agree with the reader's own functions; every id a
  view gives is in use and not an element's. After round 1, controls show that an id inside a
  Difference's `target`, an EMF id in open content, and an EMF-namespace Extension inside kept
  content are not taken as ids.
- **Nothing changes.** Reading every view leaves the document equal, its revision unchanged and
  its tolerant write byte-identical; read, write, edit and diagnostic behaviour is unchanged.
  The views follow discards, moves, deletes and refused edits.
- **Cost.** After round 1, a kept child's content is taken without a scan; measured flat from
  1,000 to 50,000 events, as documented.
- **Tests.** No step-1 test was weakened; the changes to existing tests are those the Log
  records. Hand mutation: the builder's 29 and the verifier's 6 new ones are caught or
  equivalent. The LIB-RT-007 property and the sweep over every fixture and fuzz input pass.
- **Gate.** fmt, clippy (workspace and sacm), MSRV 1.85, workspace and xtask tests, docs,
  `matrix check`, `cargo deny check`, hooks: all pass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-API-033 | The lookup's region logic was untested: three mutants survived. | Control C1, `lib_api_033_the_lookup_skips_what_the_reader_does_not_read_as_an_id`. |
| Blocking | LIB-API-032 | An EMF-namespace Extension inside kept content was untested. | Control C2, `lib_api_032_an_emf_extension_inside_kept_content_is_open_content`. |
| Blocking | LIB-API-033 | The documented cost of `preserved_children` and `preserved_elements` did not hold. | `PreservedElement::top` takes the content without a scan. |
| Non-blocking | LIB-DOC-025 | The threat model left out names and text of preserved content. | Sentence reworded; its test updated (approved by the lead). |
| Non-blocking | LIB-API-032 | `class()` misdescribed the `sacm` and `xmi` fallback. | Reworded. |
| Non-blocking | LIB-API-031 | A renamed kept type attribute had no assertion. | `lib_api_031_a_kept_type_whose_prefix_the_read_renamed_is_given_renamed`. |
