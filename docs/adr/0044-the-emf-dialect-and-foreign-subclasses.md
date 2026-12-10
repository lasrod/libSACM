# ADR 0044 — The EMF dialect and foreign subclasses

- Status: accepted (the maintainer, 2026-11-19: M6 decisions Q6 and Q7; 2026-11-23: this ADR,
  and the slice 0075 questions Q1 and Q2, both as recommended).
- Date: 2026-11-23
- Matrix rows: LIB-COMPAT-002, LIB-COMPAT-017; LIB-COMPAT-005 and LIB-CLI-004 use them;
  LIB-EDIT-016 (amendment 2); LIB-API-031 to LIB-API-033 (amendment 3).
- Amends: ADR 0016 D1, ADR 0041 D6; ADR 0033 (amendments 2 and 3).
- Amended: amendment 1 (2026-11-25, an attribute in both XMI namespaces), amendment 2
  (2026-12-09, discarding preserved content), amendment 3 (2026-12-10, reading preserved
  content).

## Context

Most SACM tools are built on EMF, which writes XMI in its own dialect. It binds `xmi` to
`http://www.omg.org/XMI`, not to XMI 2.5.1's `http://www.omg.org/spec/XMI/20131001`, and
names same-document targets by fragment paths (`//@argumentPackage.0/@argumentElement.3`, `/1`)
instead of `xmi:id`s. XMI 2.5.1 says "Each version of XMI is unambiguously identified by its
unique namespace URI" (§7.5.3), and has a reference name "the target element's XML ID"
(§7.10.2). So the dialect is not SACM 2.3 XMI. Until now both modes refused it with
SACM-XMI-015, so no file of the fetched corpus that comes from ACEditor, Epsilon or the EMF
SACM implementation opened.

The same tools type SACM roles with classes of their own metamodels, GSN above all
(`http://acwg.org/3.0/gsn`). ptc/22-03-13 sets no `allowMetamodelExtension`, so a foreign
class in a SACM role is not valid against the SACM XML Schema (rule 4f, Annex B.2).

## Decision

- **D1. The EMF XMI namespace, in tolerant mode only.**
  - A tolerant read reads the `XMI` element and the attributes `id`, `type`, `idref`,
    `version`, `uuid` and `label` in `http://www.omg.org/XMI` as XMI 2.5.1's. It reports one
    SACM-XMI-015 Warning per document, at the first name in that namespace.
  - What it reads is held as XMI 2.5.1's, so both saves write XMI 2.5.1.
  - Any other name in that namespace is content that is not SACM 2.3 (SACM-XMI-003), kept as
    written.
  - A strict read refuses, as `Unsupported` SACM-XMI-015, any name in
    `http://www.omg.org/XMI` outside the content of an `xmi:Extension` or of a Difference's
    `target`, which XMI.xsd leaves open and both modes keep as written. Names in that
    content are no ids, and the alias does not apply to them (slice 0075a verification,
    2026-11-24: XMI.xsd lets an Extension hold any element and a `target` any element and
    attribute, so a valid document may carry them).
  - An `XMI` element in any other namespace, or none, is refused in both modes, as a limit
    of this version.
- **D2. EMF fragment paths, in tolerant mode only.**
  - A tolerant read reads a same-document reference target written as an EMF fragment path
    as the id of the element it names. One SACM-XMI-017 Warning per document says how many
    paths were read, and whether some were kept.
  - The targets considered are a reference end's token, the fragment of a same-document
    `href`, and an ExpressionLangString's `expression`. A token that equals an `xmi:id` is that
    id.
  - Only EMF's default grammar is read. A path names an element read as an element, the root
    of a resolved same-file proxy, or a preserved element that has an id. A path that names
    nothing is kept as written, and `validate` reports it (SACM-REF-001).
  - Paths inside preserved content are never rewritten. A strict read resolves no path.
  - The scan and the resolution are linear in the input.
- **D3. Foreign subclasses, declared by the application, in tolerant mode only.**
  - `ReadOptions::with_subclass(namespace, name, kind)` declares that a foreign class is a
    subclass of the SACM 2.3 class `kind`.
  - A tolerant read then reads a child element typed with that class, under a role that
    admits `kind`, as an element of `kind`. It holds the class as preserved content
    (`SacmElement::subclass()`), with the attributes and children SACM lacks.
  - A tolerant save writes the class back as the element's `xmi:type`; a strict save refuses
    the element, as for any preserved content.
  - A declaration never retypes a class of the root's SACM family, a root or a proxy. A
    strict read ignores the declarations.
  - A root's type that names a class the application declared a subclass of the root's own
    class is read as the root's subclass; the root's class still comes from its element name
    (the maintainer, 2026-11-24, slice 0075b Q1).
  - The crate names no foreign class (D-TERM): an application gives its own declarations.
- **D4.** A subclass type is reported as SACM-XMI-003 (`subclass-type-kept`), one per element,
  not under a new code: it is content SACM 2.3 does not have, kept.
- **`sacm convert`** (LIB-CLI-004, ADR 0023 amendment 2) reads tolerantly, writes strictly,
  reloads strictly and compares. It writes its output only when nothing is lost. It refuses a
  file that keeps content SACM 2.3 lacks. An application discards such content with
  `edit::DiscardPreservedContent` (LIB-EDIT-016); `convert` has no discard flag (amendment 2).
- **Two corpus files** hold loose `ArgumentReasoning` and `Assertion` elements beside their
  packages. They stay refused (SACM-XMI-001), recorded under LIB-COMPAT-014 (deferred; the
  maintainer, 2026-11-23).

## Alternatives

- **Reading the EMF namespace strictly:** it is not XMI 2.5.1, and strict mode reads only
  the standard (Q6).
- **Resolving paths inside preserved content:** that would rewrite content kept as written.
- **EMF `gid` or key-predicate identity:** no file needs it.
- **One declaration per namespace, or a callback:** less exact, and harder to compare and
  hash.
- **Normalising EMF `xmi:Extension`:** the binding rules get tangled, and no file has one.

## Consequences

- Five files of the fetched corpus, from three tool families, read tolerantly and write back
  without loss (LIB-COMPAT-005).
- The API change is additive: `ReadOptions::with_subclass` and `subclass`,
  `SacmElement::subclass`, `model::Subclass`, `Code::XMI_FRAGMENT_PATH`, the new templates and
  the `convert` subcommand.
- D-STRICT: EMF's XMI namespace and fragment paths (LIB-COMPAT-002), and an application's
  declared subclasses (LIB-COMPAT-017), are read in tolerant mode only.

## Amendment 1 (2026-11-25): an attribute in both XMI namespaces (LIB-COMPAT-019, slice 0076)

Under D1: when an element carries `id`, `type`, `uuid` or `label` in both XMI
namespaces, XMI 2.5.1's is read, and EMF's is content in another namespace, kept as written
(SACM-XMI-003); an `idref` in both on a SACM element is kept as written, both of them. XMI 2.5.1 §7.5.3 (p. 10): "Each version of XMI is unambiguously
identified by its unique namespace URI"; with XMI 2.5.1's attribute present, the alias has
nothing to stand in for. An element that keeps `type` in EMF's namespace or `xsi:type`, and no type in XMI
2.5.1's, is written with its own `xmi:type` (only a root keeps an `xsi:type`). This replaces slice 0075a's "the first in
document order". D3's rule that no declaration applies to an element typed in both
namespaces stays. A `version` in both namespaces is read as the version and ignored, both
of them, with one SACM-XMI-011 each (D-XMI-VERSION).

Under D3: a type value without a prefix is resolved in the default namespace in scope, as
XML Schema resolves a `QName` value and as a SACM class in a type value already is
(SACM23-XMI-002); with no default namespace it is in no namespace and names no subclass.
This replaces slice 0075b's "an unprefixed type never matches", which disagreed with the
reader's own resolution of SACM classes and broke a round trip once slice 0076 kept the
value's binding.

*Amendment 1 status: accepted (lead ruling, 2026-11-25: it follows §7.5.3 and keeps every
verified test; the maintainer may veto).*

## Amendment 2 (2026-12-09): discarding preserved content (LIB-EDIT-016, slice 0122)

Assurance Forge imports files typed with a foreign metamodel's classes into SACM 2.3 cases
saved strictly (issue #162). After a tolerant read with D3's declarations, each such element
holds its class as preserved content, so a strict save refuses it; until now only deleting the
element removed it. D-PRESERVE allows content to be dropped on explicit request. On corpus
files 12 and 13 all preserved content sits on elements: none on the document, none with an id.

- **D5. An explicit discard, per element.** `edit::DiscardPreservedContent` removes all of one
  element's preserved content: its subclass, and the attributes and children a read kept. The
  element keeps its kind, id, features, references, children and XMI metadata. It is one
  operation: `check`, `preview`, `batch` and `apply_all` take it, so an import is one change
  and one undo step (ADR 0037). Nothing finer, and nothing for content outside the elements,
  until a file needs it.
- **D6. It says what goes.** Its mutation, and so its preview, lists the subclass, each
  attribute (namespace, name, value) and each child (an element's namespace and name, or its
  text). An application maps what SACM 2.3 can carry, and refuses what it cannot, before it
  applies. The list is read-only; preserved content still has no constructors (ADR 0033). On
  an element that holds none, the discard changes nothing.
- **D7. Freed ids follow the reference policy.** The content's `xmi:id`s are freed. A typed
  reference to one is handled by `ReferenceDeletePolicy`, as a delete handles one to its
  holder's preserved ids (ADR 0033): refused by default, scrubbed, or its relationship
  deleted. The cross-package policy is not consulted. XMI metadata naming a freed id refuses
  the discard (ADR 0019 amendment 5).
- **`sacm convert` is unchanged.** It still refuses a file that keeps content SACM 2.3 lacks,
  and gets no discard flag (ADR 0023 amendment 2): it reads no subclass declarations, so a
  discard there would drop whole elements.
- **Amends ADR 0033.** "An explicit 'discard preserved content' edit is a later M6 row"
  becomes this amendment. P10 reads "No edit loses preserved content except
  `DiscardPreservedContent`, which the application asks for and which reports what it
  removes".
- **Evidence.** Corpus files 12 and 13 then save strictly and read back strictly with no
  Warning or Error and no difference (LIB-EDIT-016).

*Amendment 2 status: accepted (the maintainer, 2026-12-09, with `convert` left without a
discard flag).*

## Amendment 3 (2026-12-10): reading preserved content (LIB-API-031 to LIB-API-033, slice 0127)

Assurance Forge opens files typed with a foreign metamodel's classes read-only (issue #170).
After a tolerant read with D3's declarations, what SACM 2.3 lacks is preserved content:
attributes on elements the read read, and whole elements of classes nobody declared. Until now
the API said whether an element holds such content, and gave its subclass, but no values.

- **D8. Read-only views.** `SacmElement::preserved_attributes` and `preserved_children`;
  `Document::preserved_elements`, every element kept whole with its holder; and
  `Document::preserved_element(id)`. The views borrow the document; nothing is constructed or
  changed. Preserved content still has no constructors (ADR 0033).
- **D9. As held.** Names are given by namespace URI and local name, never by prefix; values
  after XML attribute-value normalisation; text as the read kept it. A kept type attribute
  whose prefix the read renamed gives its renamed value (ADR 0033 amendment 2).
- **D10. A kept element's class** is what its type attribute names (XMI 2.5.1 §7.6.3, §9.5.2
  rule 2g): XMI 2.5.1's `type`, else EMF's (in closed content only, D1), else `xsi:type`,
  resolved in the bindings in scope where the element is written; none when the value names
  no namespace. `sacm` and `xmi`, unless bound there, name SACM 2.3's and XMI 2.5.1's
  namespaces, as every write binds them.
- **D11. A kept element's id** is the `xmi:id` the document's id space holds for it, by the
  reader's rule.
- **D12. Holder and order.** The holder is the SACM element whose preserved content holds the
  kept element, or none for the document's own. Attributes come in input order and children
  in held order. The document-wide list goes by holder: the document's own first, then each
  element's in `elements()` order.
- **D13. Not in this amendment.** The document's own attributes and text, until a file needs
  them (LIB-API-034, as LIB-EDIT-028); serde for the views; any change to reading, writing or
  diagnostics. SACM-XMI-003 stays one diagnostic per construct (D4): an application groups
  them by template.
- **Amends ADR 0033.** Its "API" decision gains the read-only views of this amendment.

*Amendment 3 status: accepted (the maintainer, 2026-12-10; to be released in 0.7.1).*
