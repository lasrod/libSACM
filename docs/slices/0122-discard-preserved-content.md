---
slice: 0122
name: discard-preserved-content
state: done
step: closed
rows: [LIB-EDIT-016]
mode: pr
---

# Slice 0122 — Discard preserved content (M10)

Base: `main` at 3bacd7f (the merge of #167).

## Scope

`edit::DiscardPreservedContent`: an explicit, previewable, batchable edit that removes all of one
element's preserved content and reports what it removed, so a file read tolerantly with subclass
declarations (Assurance Forge's GSN Metamodel import, lasrod/libSACM#162) can be saved strictly.
Left out: a finer discard (one attribute or child), content outside the elements, and a discard
flag on `sacm convert` (ADR 0044 amendment 2).

## Basis

No SACM clause governs editing. Project policy D-PRESERVE (content is dropped only on explicit
request), serving formal/23-05-08 §2.4 (p. 4), the strict export of the Assurance Case Model
compliance point; XMI 2.5.1 §7.3.3 (p. 7). ADR 0033, ADR 0044 amendment 2 (accepted by the
maintainer, 2026-12-09).

## Design

All additive: `DiscardPreservedContent`, `DiscardedContent`, `DiscardedAttribute`,
`DiscardedChild`, `Operation::DiscardPreservedContent`, `Mutation::discarded`. Details below
are the designer's brief (2026-12-09), which the matrix acceptance cites.

Corpus check (prototype, before design): in files 12 and 13 every piece of preserved content
sits on an element (46 and 25 holders), none on the document, none with an `xmi:id`; after a
per-element discard both save strictly and read back strictly with no diagnostic and no
difference.

## Acceptance details (tests `crates/sacm/tests/discard_preserved.rs`, `lib_edit_016_*`; corpus test in `xtask/tests/corpus.rs`)
1. Read: fixture A tolerantly with `with_subclass("urn:example:profile", "Proposition",
   ElementKind::Claim)` gives exactly 5 SACM-XMI-003 Warnings (subclass-type-kept, attribute-kept
   ×2, element-kept, text-kept), all affecting c1. `validate` gives exactly one SACM-REF-003, on c2.
2. Default policy refuses: `check`, `preview`, `apply` of `DiscardPreservedContent::new("c1")`
   each give `Referenced { holder: "c2", end: "metaClaim", id: "n1" }`, SACM-CMD-002; Display
   `the metaClaim of "c2" names "n1", and the edit would leave it dangling`. After `apply` the doc
   is `==` before, same revision, same next generated id.
3. `ScrubReferences` preview gives exactly the golden preview JSON; doc unchanged;
   `apply_preview` returns a mutation `==` `preview.mutation()`.
4. After apply: c1 still `Claim` "C1", `subclass() == None`, `!has_preserved_content()`;
   `c2.meta_claims()` empty; `Document::has_preserved_content()` false; strict write byte-equal to
   golden; tolerant write same bytes; strict read of output no diagnostic; `semantic_compare` empty.
5. Ids: before, `CreateClaim::new("p","N").with_id("n1")` is `DuplicateId`; after,
   `is_id_free("n1")` true and the create applies.
6. c3 (no content): discard `Ok`, mutation `is_empty()`, `discarded()` empty, doc `==` before
   with a new revision. Unknown id: `ElementNotFound`, SACM-CMD-001.
7. One element only: variant where p holds `v:colour="red"`; discarding c1 leaves p's content
   (`p.has_preserved_content()`). A preserved child of c1's child is untouched.
8. XMI metadata (A plus `<xmi:Extension xmi:idref="n1"/>` inside c3): under `ScrubReferences`
   `MetadataReference { holder: Some("c3"), element: "xmi:Extension", attribute: "xmi:idref",
   id: "n1" }`, SACM-REF-001; under default `Referenced` first.
9. Fixture B (adds `i`, AssertedInference `source="n1 c2" target="c3"`): `ScrubReferences`
   changed `[c1, c2, i]` deleted `[]`; `DeleteReferencingRelationships` changed `[c1, c2]` deleted
   `[i]`; dangling `[c2 metaClaim n1, i source n1]`.
10. Batch/undo: `edit::batch` of `SetAssertionDeclaration(c1, NeedsSupport)` then scrub discard →
    one `BatchMutation`, 2 mutations; `mutations()[1].discarded()` equals criterion 3's entry;
    `changed_ids()` `[c1, c2]`. Clone before, restore → `==` before, same tolerant bytes;
    `with_id("n1")` `DuplicateId` again; next generated claim id same. Batch `SetName(c3)` then
    default-policy discard → `Err` at index 1 (`Referenced`), doc `==` before.
11. Report forms: element read from `assertionDeclaration="Assumed"` reports `{namespace: None,
    name: "assertionDeclaration", value: "Assumed"}` and keeps `asserted`. Attributes in input
    order, children in held order, text trimmed.
12. Subclass-only discard: `semantic_compare(before, after)` exactly `[PreservedContent { id }]`
    `==` `changed_ids`.
13. Serde: operation JSON round-trips; missing `reference_policy` → `RejectIfReferenced`; unknown
    key refused. Every `Mutation` written with `"discarded"` after `"deleted_ids"` (`[]` for other
    ops); missing key → `[]`. `operations.json`, `mutations.json`, `previews.json` gain samples;
    `sampled!` arm compiles.
14. Docs name `edit::DiscardPreservedContent` instead of "delete the elements that hold it": the
    SACM-XMI-006 fix advice (`docs/sacm/diagnostics.md`), `Code::XMI_STRICT_SAVE_REFUSED`
    (`diagnostic.rs:365`), `WriteError::PreservedContent` (`xmi.rs:3247`), the SACM-CMD-002 row
    (covers the discard). `GUIDE.md` "Reading and writing" bullet: "**Save as SACM 2.3 what a
    tolerant read kept:** discard it, element by element, with `edit::DiscardPreservedContent`;
    preview first to see what goes."
15. Corpus test `lib_edit_016_the_gsn_files_save_strictly_once_their_preserved_content_is_discarded`,
    files 12 and 13 with `gsn_options()`: holders in pre-order 46 (first `argument_package_1`) /
    25 (first `artifact_1`); `preview_all` of one discard per holder → one `DiscardedContent` per
    mutation, no dangling reference, subclass counts by name as the table; attributes 0 / 12
    (`uninstantiated` 9, `undeveloped` 3); children 0 / 1 (`Element { namespace: None, name:
    "artifactProperty" }` on `artifact_1`). `apply_all` changed = holders, nothing created or
    deleted; element count 139 / 75; `has_preserved_content()` false. Strict write `Ok`; strict
    read of it no Warning/Error; `semantic_compare` empty; `validate` no SACM-REF-001. Skips
    without the corpus, naming LIB-EDIT-016.


## Public API (additive; new private `crates/sacm/src/edit/discard.rs`, re-exported from `edit`)
```rust
/// Removes all of one element's preserved content (ADR 0033): its subclass, and the attributes
/// and children a read kept. The element itself stays (kind, id, features, references,
/// children, XMI metadata). Ask first with `preview`: its `Mutation::discarded` says what goes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
pub struct DiscardPreservedContent {
    element: ElementId,
    #[cfg_attr(feature = "serde", serde(default))]
    reference_policy: ReferenceDeletePolicy,
}
impl DiscardPreservedContent {
    #[must_use] pub fn new(element: impl Into<ElementId>) -> Self;          // RejectIfReferenced
    #[must_use] pub fn with_reference_policy(self, policy: ReferenceDeletePolicy) -> Self;
    #[must_use] pub fn element(&self) -> &ElementId;
    #[must_use] pub fn reference_policy(&self) -> ReferenceDeletePolicy;
}

/// What a `DiscardPreservedContent` removed from one element.
#[derive(Clone, Debug, PartialEq, Eq)]   // serde: Serialize + Deserialize, deny_unknown_fields
pub struct DiscardedContent { element: ElementId, subclass: Option<ClassName /* private {namespace,name} */>,
                              attributes: Vec<DiscardedAttribute>, children: Vec<DiscardedChild> }
impl DiscardedContent {
    #[must_use] pub fn element(&self) -> &ElementId;
    #[must_use] pub fn subclass(&self) -> Option<model::Subclass<'_>>;   // reuses the existing type
    #[must_use] pub fn attributes(&self) -> &[DiscardedAttribute];        // input order
    #[must_use] pub fn children(&self) -> &[DiscardedChild];              // held order
}

/// One kept attribute: namespace URI (None for none), local name, value as read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]  // serde as above
pub struct DiscardedAttribute { namespace: Option<String>, name: String, value: String }
impl DiscardedAttribute {
    #[must_use] pub fn namespace(&self) -> Option<&str>;
    #[must_use] pub fn name(&self) -> &str;
    #[must_use] pub fn value(&self) -> &str;
}

/// One kept child.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]  // serde(tag = "type"), unknown keys refused
#[non_exhaustive]
pub enum DiscardedChild {
    /// A child element, with everything inside it.
    #[non_exhaustive] Element { namespace: Option<String>, name: String },
    /// Text in element-only content, trimmed of XML white space.
    #[non_exhaustive] Text { text: String },
}
```
- `Operation::DiscardPreservedContent(DiscardPreservedContent)`, before `DeleteElement`;
  `operation_name()` `"DiscardPreservedContent"`; `operation_from!` entry.
- `Mutation::discarded(&self) -> &[DiscardedContent]`. Doc: "What a `DiscardPreservedContent`
  removed: one entry for its element when it held preserved content, also when its policy
  deletes the element; empty otherwise and for every other operation." `Outcome` gains
  `discarded`. Serde key `"discarded"`, `#[serde(default)]`, always written (R3).
- No `BatchMutation`, `Preview` or `DanglingReference` change beyond docs:
  `dangling_references()` also lists, for a discard, each typed reference naming a freed id, in
  the delete's order; `DanglingReference::id` doc gains "or an id of preserved content a discard
  frees"; `ReferenceDeletePolicy` doc reads "a delete, or a discard of preserved content".
- Behaviour: freed ids leave the id space and stop blocking id generation. Cascade reuses
  delete's `Removed` machinery seeded with the freed ids and no doomed element; cross-package
  policy fixed to `ApplyReferencePolicy`, package policy `RejectIfNonEmpty` (check 3 only).
  `changed_ids` in pre-order after: the element (unless deleted by the policy), each surviving
  holder that loses an id, each parent whose preserved child moves. `deleted_ids` in pre-order
  before: what the policy deletes. Cost: the content plus references to its ids; no document
  walk (LIB-PERF-005).
- `EditError::Referenced` Display becomes `the {end} of {holder:?} names {id:?}, and the edit
  would leave it dangling` (was "the delete"); update doctest at `edit.rs:2349`; re-check
  LIB-EDIT-005.
- Module docs: section "Discarding preserved content" after "Deleting an element"; `Mutation`
  table row. Caution: content a strict read kept for a spelling (SACM-XMI-013) is SACM a tolerant
  read reads; read tolerantly before discarding.

## Check order (`apply#errors` gains "Discards"; no new codes)
| Check | Refusal | Code |
|---|---|---|
| 1. element in the document | `ElementNotFound` | SACM-CMD-001 |
| — holds no preserved content: changes nothing, nothing else checked | | |
| 2. each typed reference to a freed id, in `dangling_references` order, under `RejectIfReferenced` | `Referenced` | SACM-CMD-002 |
| 3. other policies: first interface or binding in pre-order the policy deletes for its bound that holds more than `UtilityElement`s | `NotEmpty` | SACM-CMD-006 |
| 4. no remaining element's end names the `xmi:id` of a name or text of an element the policy deletes | `PartReference` | SACM-REF-001 |
| 5. no XMI metadata names a freed id or id of a deleted element: document's first, then each element's in pre-order, own included | `MetadataReference` | SACM-REF-001 |

Checks 4 and 5 via `named::check`, as for delete.

## Golden samples
Fixture A (`crates/sacm/tests/data/edit/discard-preserved.xmi`):
```xml
<?xml version="1.0" encoding="UTF-8"?>
<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:p="urn:example:profile" xmlns:v="urn:vendor" xmi:id="p">
  <name content="Arguments"/>
  <argumentElement xmi:type="p:Proposition" xmi:id="c1" status="open" v:colour="red">
    <name content="C1"/>
    <v:note xmi:id="n1">kept</v:note>
    stray
  </argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c2" metaClaim="n1">
    <name content="C2"/>
  </argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c3">
    <name content="C3"/>
  </argumentElement>
</sacm:ArgumentPackage>
```
Golden preview for `{"type":"DiscardPreservedContent","element":"c1","reference_policy":"ScrubReferences"}`:
```json
{"revision": 0,
 "mutation": {"operation": {"type": "DiscardPreservedContent", "element": "c1", "reference_policy": "ScrubReferences"},
  "created_ids": [], "changed_ids": ["c1", "c2"], "deleted_ids": [],
  "discarded": [{"element": "c1",
    "subclass": {"namespace": "urn:example:profile", "name": "Proposition"},
    "attributes": [{"namespace": null, "name": "status", "value": "open"},
                   {"namespace": "urn:vendor", "name": "colour", "value": "red"}],
    "children": [{"type": "Element", "namespace": "urn:vendor", "name": "note"},
                 {"type": "Text", "text": "stray"}]}]},
 "dangling_references": [{"holder": "c2", "end": "metaClaim", "id": "n1", "crosses_package": false}]}
```
Golden strict write after it (trailing LF):
```xml
<?xml version="1.0" encoding="UTF-8"?>
<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">
  <name content="Arguments" />
  <argumentElement xmi:type="sacm:Claim" xmi:id="c1">
    <name content="C1" />
  </argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c2">
    <name content="C2" />
  </argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c3">
    <name content="C3" />
  </argumentElement>
</sacm:ArgumentPackage>
```
Fixture B = A plus, after c3: `<argumentElement xmi:type="sacm:AssertedInference" xmi:id="i" source="n1 c2" target="c3"><name content="I"/></argumentElement>`.

`operations.json` sample: `{"type": "DiscardPreservedContent", "element": "c1", "reference_policy": "RejectIfReferenced"}`.
Every existing mutation in `mutations.json`, `previews.json`, `batch-mutations.json` gains `"discarded": []`.


## Log

- 2026-12-09 lead: ADR 0044 amendment 2 accepted (the maintainer, 2026-12-09, with `convert`
  left without a discard flag); M10 added; LIB-EDIT-016 moved from M6 and analyzed from the
  designer's brief.
- 2026-12-09 tests: red confirmed by the lead: `discard_preserved.rs` and `xtask/tests/corpus.rs`
  fail to compile only on the missing API; 16 `serde.rs` tests, `api_review`'s operation JSON
  and `record.rs`'s sample test fail on the new sample and the `"discarded"` key. Criterion 1's
  test and the corpus skip test pass once compiled (a baseline, not new behaviour). All keys
  of a discarded entry are required (ADR 0030 R3; the lead). GUIDE.md has no "Reading and
  writing": the bullet goes under "Strict and tolerant modes" (acceptance reworded). The
  `NotEmpty` and `PartReference` checks get tests at the start of step 2. Snapshot `red-0122.tar`.
- 2026-12-09 implementation: as designed. Tests added in step 2, before the code and red by
  compile: the `NotEmpty` and `PartReference` checks; after the code, promoted from unit tests
  because hand mutants survived without them: a policy that deletes the discarded element
  (the mutant panicked inside the library) and the release of the ids the content names.
  Existing tests changed, approved by the lead: `lib_edit_017_move_element…` expects
  `"discarded":[]` (the design's key); property 6 runs 80 cases, not 64, on the same seed (the
  60th operation shifted its draws, and its coverage check saw no `ReorderElements`);
  `messages-0.1.0.txt` gains the new fixture's lines; the serde samples are built with
  constructors and reordered so LIB-EDIT-017's placement checks hold. Doc summaries split
  for LIB-DOC-014, words kept. Of 20 hand mutations one survives as equivalent (checks 2 and 3
  swapped: under `RejectIfReferenced` nothing cascades).
- 2026-12-09 verify round 1 (3f6ff12): FAIL on two blocking findings. (1) When the policy
  deleted the discarded element, `Removed::cascade` ran its freed ids twice, so a relationship
  that kept another source (or a binding that kept two participants) was deleted; fixed by
  running each id at most once. Tests `…a_relationship_that_keeps_another_source_stays…` and
  `…a_binding_that_keeps_two_participants_stays…`, red on 3f6ff12. (2) No test had XMI metadata
  on the discarded element itself: `…xmi_metadata_of_the_element_itself…` added (it passes on
  3f6ff12; a test gap, not a defect). Five wording fixes with the verifier's text.
- 2026-12-09 verify round 2 (258197f): PASS, no findings. LIB-EDIT-016 verified; record
  `docs/verification/0122-discard-preserved-content.md`.
