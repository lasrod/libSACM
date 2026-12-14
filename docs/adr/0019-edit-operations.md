# 0019. The edit API: operations as values

- Status: accepted (the maintainer, 2026-11-12, with the NCName rule E6)
- Date: 2026-11-12
- Matrix rows: LIB-EDIT-001. LIB-EDIT-002, LIB-EDIT-003 and every later create row extend it.

## Context

LIB-EDIT-001 is the first public editing API. Previews, audit results (LIB-EDIT-003),
batching and a later GSN layer all need an operation to be a value. The assurance-forge C++
library has one aggregate per operation (`commands/operations.h`), applied by
`Document::apply` (`model/document.h:119`).

## Decision

- **`sacm::edit::apply(document: &mut Document, operation: impl Into<Operation>) ->
  Result<Mutation, EditError>`.** It checks the operation completely first, so a refused
  operation leaves the document unchanged.
- **One struct per kind:** `CreateAssuranceCasePackage`, `CreateArgumentPackage` and
  `CreateClaim`. They are gathered in `#[non_exhaustive] enum Operation`, with a `From` impl
  for each.
  - The package operations have `root(name)` and `new(parent, name)`. `CreateClaim` has only
    `new(parent, name)`.
  - All three have `with_id(id)`.
- **The name is required, as a `LangString`** (ADR 0013): an edit never leaves a ModelElement
  without a name. Any value is accepted, `LangString::default()` included.
- **Parent legality comes from the crate's one containment table** (public as `ElementKind::may_contain`, ADR 0010 amendment 2), the same one the reader
  and writer use.
- **Read accessors:** `parent()`, `id()` and `name()` on each operation struct, so that previews, audit logs and a later GSN layer can read an operation they hold. `impl From<&ElementId> for ElementId` lets a returned id be passed on as the next parent (the maintainer, 2026-11-12).
- **`Mutation::created_ids()`** lists the ids created, in creation order, with the
  operation's own element first.
- **`EditError`** is `#[non_exhaustive]`, and `code()` returns `Code`. The checks run in this
  order:
  1. `ParentNotFound` (SACM-CMD-001);
  2. `InvalidParent` (SACM-CMD-005);
  3. `InvalidId` (SACM-ID-002): the caller id is not an XML NCName;
  4. `DuplicateId` (SACM-CMD-004).
- **Ids.** A caller id must be an NCName (XMI 2.5.1 §7.6.1: `xmi:id` is `xsd:ID`).
  - A generated id is `<snake_case kind>_<n>`, for example `claim_1`. It is the smallest `n`
    above a private per-kind counter that is not in use.
  - The counter advances only on success.
  - The result is deterministic per sequence of operations (D-ID), and `Clone` copies the
    counter.
  - Ids read from files are held exactly as read; only new ids are checked.
- **`Document::insert` stays test-only** (`test-support`). It is the seam for states and
  kinds the edit API does not produce.

**Adopted from C++:**
- one operation struct per kind;
- the operation names;
- the codes CMD-001, CMD-004, CMD-005 and ID-002;
- the check order;
- the `<snake_kind>_<n>` scheme with a per-kind counter that skips used ids (`commands.cpp:43-90`);
- `created_ids()`.

**Differences from C++, one line each:**
- **E1.** A free function `edit::apply` instead of `Document::apply` (`document.h:119`), as for
  ADR 0018.
- **E2.** `Result<Mutation, EditError>` instead of `MutationResult { applied, diagnostics }`
  (`mutation.h:37-48`), by ADR 0011 X1.
- **E3.** The name is a full `LangString`. C++ takes `std::string name`, with `language` on
  `CreateClaim` only (`operations.h:23-46`). This follows ADR 0012/0013.
- **E4.** Parents come from the containment table, so an ArtifactPackage and package
  interfaces and bindings are allowed too (§12.2, ADR 0014). C++ narrows the parent kinds
  (`commands.cpp:147, 191, 228`).
- **E5.** An ArgumentPackage can be created as a root (ADR 0010 D1, ADR 0016). C++ requires
  a parent.
- **E6.** A caller id must be an NCName (XMI 2.5.1 §7.6.1). C++ refuses only empty ids or
  ids containing whitespace (`commands.cpp:99`).
- **E7.** A caller id does not advance the counter. C++ `advance_id_counter`
  (`commands.cpp:1997-2009`) parses its suffix and can throw on a long one.
- **E8.** `EditError::code()` returns `Code`, not `Option<Code>`, because every edit refusal
  has a catalog code.

## Consequences

Later rows add operation structs, `Operation` and `EditError` variants, builder methods, and
`Mutation` accessors (`changed_ids`, `deleted_ids`, `operation()`). All of these are
additive. Atomic batches of several operations, as the GSN layer will want, belong in a later
row.

## Alternatives considered

- Plain methods (`Document::create_claim`): previews, audit and batching need values, and
  adding commands later would give two ways to do one thing.
- A generic `create(kind, …)`: kinds will grow their own required fields, and misuse such as
  a Claim root could be written.
- Accepting any non-empty id, as C++ does: it gives output that fails `xsd:ID`.

## Amendment 1 (2026-11-13): edit results and atomicity (slice 0034; LIB-EDIT-002, LIB-EDIT-003)

- **`Mutation`** holds two things: the operation as given (`operation()`), and three id
  lists.
  - `created_ids` and `deleted_ids` are the ids that `semantic_compare(before, after)`
    reports as right-only and left-only.
  - `changed_ids` are the ids, present on both sides, for which it reports any per-element
    difference.

  So creating a child does not change its parent: the parent's own features and the relative
  order of its existing children are unchanged, and the parent is in `operation()`.
  `changed_ids` and `deleted_ids` are empty for every operation in this release.
  `Operation::operation_name()` gives the stable struct name (`"CreateClaim"`) for logs. It
  is a promise, like a diagnostic code.
- **Atomicity.** `edit::apply` is the only public mutation.
  - On success, the document is structurally valid: ids are unique, parent and child links
    agree, roots are packages, every child is in a role of its parent's class, and every
    Assertion has a declaration.
  - On refusal, the document is `==` to before and generates the same next ids.
  - Content findings from `validate()` are not part of structural validity (D-VAL-LAYER): an edit may add or remove them, and
    `apply` does not check them.
  - References are not part of the model yet. The structural checks gain "references
    resolve" and the multiplicities of required ends (D-VAL-LAYER) with the first
    reference row. (Superseded by ADR 0026: the structural invariant is that no edit
    creates a dangling reference; a dangling reference read from a file is the content
    finding SACM-REF-001.)

**Adopted from C++:** created, changed and deleted ids; a create does not report its parent
as modified (`commands.cpp:162-171`); the stable operation name (`operations.h:406`).

**Differences from C++:**
- **E9.** `Mutation` holds the typed `Operation`, not `std::string operation`
  (`mutation.h:38`).
- **E10.** It has three typed id lists instead of `std::vector<ChangeRecord>` with serialized
  `before` and `after` strings (`mutation.h:18-33`). The first row whose operation destroys
  data (a set or a delete) adds typed before-values, without a break.
- **E11.** There is no `document_revision` (`mutation.h:44`) until the preview rows
  (D-PREVIEW).
- **E12.** `changed_ids()` is its own accessor. C++ has only `created_ids()` and
  `deleted_ids()`, and leaves the changed ids to a filter over `changes`.

*Amendment 1 status: accepted (the maintainer, 2026-11-13).*

## Amendment 2 (2026-11-15): before-values move to undo (slice 0045; LIB-EDIT-008, -009, -010, -012)

E10 is amended: the set operations do not add typed before-values. `Mutation` keeps the
operation and its three id lists, which is enough for an audit log. Before-values, or whatever
else undo and redo need, move to LIB-EDIT-011, which chooses its mechanism under Q-UNDO
(inverse operations or snapshots). Adding them then is still additive: a new `Mutation`
accessor or a separate undo type.

*Amendment 2 status: accepted (the maintainer, 2026-11-15).*

## Amendment 3 (2026-11-15): checking an operation without applying it (slice 0047; LIB-EDIT-013)

- **`edit::check(document: &Document, operation: &Operation) -> Result<(), EditError>`.**
  - It returns `Ok` exactly when `apply` would accept the operation, and otherwise the same
    `EditError`.
  - It never changes the document. `Document` has no interior mutability, so the borrow
    guarantees it.
  - It takes `&Operation`, because what people check without applying is a value they hold:
    a menu entry, a proposed change, or a record read from JSON.
- **One code path.**
  - Each operation has a crate-private `plan(&self, &Document) -> Result<Plan, EditError>`
    that runs every check and computes what the change needs: the id to use, the new value,
    or the final id list.
  - `check` is `plan` alone. `apply` is `plan` followed by `commit`, and `commit` cannot
    fail.
  - Every refusal is built in `plan`.
- **`check` stays `()`.** What an operation would create, change or delete is a preview
  (D-PREVIEW; LIB-EDIT-004 and LIB-EDIT-007), and it goes in a separate function. A batch
  (LIB-EDIT-014) learns generated ids from each `Mutation`.

**Adopted from C++:** one check routine shared by preview and apply
(`commands::detail::check`, `document.cpp:36-70`), and the operation taken by reference.

**Differences from C++:**
- **E13.** `check` returns `Result<(), EditError>`. C++ `Document::preview` returns
  `OperationPreview { can_apply, effects, diagnostics, document_revision }`
  (`mutation.h:52-58`): its effects and revision are LIB-EDIT-004/007 here.
- **E14.** `check` is a free function, not a method, as E1 is.

*Amendment 3 status: accepted (the maintainer, 2026-11-15).*

## Amendment 4 (2026-11-27): edits store only text XML can hold

LIB-EDIT-025; the maintainer's decision of 2026-11-27.
- **Rule.** An edit never stores a string holding a character outside XML 1.0's `Char`
  production. Such a string is no `xsd:string` (XML Schema Part 2 §3.2.1), the type XMI 2.5.1
  rule 4j gives SACM's string attributes, so no file can carry it. Before, an edit stored it
  and every `xmi::write` refused the document (SACM-XML-003).
- **Refusal.** `EditError::UnrepresentableCharacter { element, character, attribute, position }`,
  SACM-XML-003. `attribute` and `position` name the text as `WriteError::UnrepresentableCharacter`
  does. `element` is the element that would hold it: the element a set changes, the new element
  of a create (given or to be generated), or the tagged value a `SetTaggedValue` sets or creates.
- **Order.** It is the last check of every operation that stores text, so every earlier refusal
  keeps its precedence. Texts are checked in `xmi::write`'s order; the first such character of
  the first text holding one is named. An operation that stores nothing is not checked.
- **Not checked:** ids (an `NCName` holds only `Char`s), hrefs (`Href::new` refuses), and
  `CopyElements`, which copies text its source holds.
- **Guarantee.** `xmi::read` cannot hold such text, so a document read and changed by accepted
  edits writes tolerantly while it has a root, and one built by edits alone also writes strictly.
- **The writer keeps its check;** only the test-support seams `Document::insert` and
  `edit::apply_unchecked_text` can still give a document such text.
- **No template:** `EditError` has none (ADR 0030 amendment 3); the English is the `Display`.
- **Amends** this ADR's "Any value is accepted" for the name, and ADR 0029's "Content is never
  refused": such a character is not content.

*Amendment 4 status: accepted (the maintainer, 2026-11-27).*

## Amendment 5 (2026-11-28): edits never remove an id that is still named

LIB-EDIT-026; the maintainer's direction of 2026-11-27 (an edit never leaves an app unable to
save), applied by the lead.
- **Rule.** No edit removes an `xmi:id` that a reference end or a metadata IDREF token still
  names after it, and no copy brings in metadata naming an id the target lacks. A strict write
  refuses an IDREF with no ID (XML Schema Part 1 §3.3.4).
- **Refusals.** `PartReference { holder, end, id }` and
  `MetadataReference { holder, element, attribute, id }`, both SACM-REF-001, the code the write
  gives.
- **Scope.** Deletes and the four text sets remove ids; copies bring metadata.
- **Tokens.** The strict write's own XMI.xsd walk; one implementation.
- **Policies unchanged (ADR 0031).** A part-id reference is already SACM-REF-001, so a delete
  refuses rather than scrubbing it. Metadata is never edited (ADR 0042 D3), so every policy
  refuses; an opt-in removal can be added later.
- **Order.** After every other check, before amendment 4's text check: references first, then
  metadata, in pre-order.
- **Not checked.** Preserved content and `href`s.
- **Guarantee.** Strict-writable in, strict-writable out, while there is a root; what a copy
  brings from a source a strict write refuses stays a documented limit.

*Amendment 5 status: accepted (the lead, 2026-11-28, under the maintainer's direction of 2026-11-27).*

## Amendment 6 (2026-12-12): reserved ids (slice 0128; LIB-EDIT-030)

lasrod/libSACM#179. An application that names elements by id outside the document needs a
generated id never to repeat one it recorded. Undo restores earlier counters, and a read
starts them again (ADR 0031: freed ids may be used again). XMI 2.5.1 §7.6.1 leaves the
algorithm to the tool (said of deriving `xmi:id` from an `isId` property; the standard says
nothing else on how ids are chosen).

- **API.** `Document::reserve_ids(ids)` adds to a reserved set: cumulative, any id, no
  un-reserve. `Document::is_id_reserved(id)` answers for one id.
- **Generation only.** Creates and copies skip a reserved id as they skip one that is not
  free. The search bound adds the reserved count. The counter still becomes the `n` used,
  and reserved ids passed over do not move it. `is_id_free` is unchanged: a create
  `with_id` may give a reserved id, and a copy keeps a reserved original id free in the
  target. A caller may set an id that was used before and is free now (the maintainer,
  2026-12-12).
- **Part of the value, not of the content.** `Clone` copies the set (shared until written).
  Compare ignores it (ADR 0020). XMI neither writes nor reads it. The caller reserves again
  after a read or a restore.
- **Revision (amends ADR 0031).** Reserving an id not reserved before renews the revision,
  so a preview never applies with an id other than the one it showed. Reserving nothing
  new keeps the revision.
- **Not covered.** Ids a tolerant read generates for elements without an `xmi:id` come
  before any reservation. The read is deterministic.
- **Determinism (D-ID).** Generation depends on the ids held, the counter and the reserved
  set, not on the order in which ids were reserved.

*Amendment 6 status: accepted (the maintainer, 2026-12-12; released in 0.7.2).*

## Amendment 7 (2026-12-12): copies that avoid reserved ids (slice 0129; LIB-EDIT-031)

lasrod/libSACM#183. Assurance Forge reserves the ids of counter goals a review names. Using a
pattern copies it with `CopyElements`, and a pattern element whose id is reserved kept it
(amendment 6), so the review read the pattern's node as its counter goal
(lasrod/assurance-forge#1136). SACM is silent, and XMI 2.5.1 §7.6.1 requires only that an
`xmi:id` be unique within its file.

- **API.** `CopyElements::avoiding_reserved(self) -> Self`, a consuming builder. The operation
  value carries it, so `check`, `preview`, `apply_preview` and batches honour it, and `==`
  tells a copy with it from one without. Like the copy, it is not serialized (ADR 0030
  amendment 2).
- **A reserved id counts as taken.** With it, a copy keeps an element's or a part's id only
  when it is an `NCName`, free in the target and not reserved. A copied element whose id is
  reserved gets a generated id, and references within the copy name it. A name, `content`,
  `key`, `location` or `value` whose `xmi:id` is reserved is copied without one.
- **Preserved content and XMI metadata keep their rule** (ADR 0042 D5, D6). Their ids are
  copied verbatim and must be free; a reservation does not count, since they cannot be
  renamed and counting it would only refuse. A reference in them to an id the copy changes or
  drops, a reserved one included, refuses the copy with `DuplicateId` (SACM-CMD-004).
- **Default unchanged.** Without it a copy keeps a reserved id that is free in the target, so
  cut and paste keeps an element's id. Amendment 6 holds otherwise.
- **Determinism (D-ID).** The ids depend on the target, the copy and the reserved set, not on
  the order in which ids were reserved.
- **Semver.** Additive: a new method, and a private field of a struct whose fields are all
  private.

*Amendment 7 status: accepted (the maintainer, 2026-12-12; released in 0.7.3).*
