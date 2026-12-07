# ADR 0042 — XMI metadata and same-file proxies

- Status: accepted (the maintainer, 2026-11-19: M6 decisions Q2 and Q3; 2026-11-20: a link on a
  definition is SACM-XMI-003).
- Date: 2026-11-20
- Matrix rows: SACM23-XMI-019, SACM23-XMI-030.
- Amends: ADR 0033 ("What stays refused"), ADR 0035 D1, D2 and amendment 1, and D-PRESERVE.

## Context

XMI 2.5.1 expects tools "to store the extension information and export it again" (§7.3.3).
It says any modifier "must preserve the original UUID" (§7.13), and that a label "is ignored on
import" (§7.6.1). OMG's own ptc/22-03-13 opens with `xmi:documentation`.

Until now this conforming content was refused by a strict read and kept with SACM-XMI-014, so
a strict save could not write it. Separately, §7.10.1 makes every element "either a definition
or a proxy", and says that "the definition of the proxy is replaced by the referenced element".

## Decision

- **D1. What metadata is.**
  - On `xmi:XMI`: the attributes XMI.xsd gives it (id, label, uuid, href, idref, type), and
    the two XSI schema locations.
  - Under `xmi:XMI`: the XMI-namespace elements documentation, Documentation, difference,
    Difference, Add, Replace, Delete, extension and Extension.
  - On every object (a root, a child, a name, a content, key or location, a value): uuid,
    label and the schema locations.
  - Inside every object: extension and Extension.
  - XMI.xsd declares no global `Documentation` (a spec defect; §7.5.3 names
    `xmi:Documentation`); it is read and written as the `Documentation` type.
- **D2. How it is kept.** It is held exactly and written back by both saves, with no read
  diagnostic. It is never preserved content, so `has_preserved_content()` ignores it.
  - Attributes follow the typed ones and precede preserved ones.
  - Bindings are declared once per prefix.
  - Children are placed by their typed index, before preserved content at the same index.
- **D3. Typed surface.** `SacmElement::uuid()` and `label()` are read-only. No edit sets
  metadata.
- **D4. What is not metadata.**
  - Any other XMI-namespace element is SACM-XMI-003. Under `xmi:XMI`, a strict read refuses
    it as a defect.
  - An XMI-namespace document element other than `xmi:XMI` is `InvalidRoot`.
  - `href` and `xmi:idref` on a definition (a root or a text part) are SACM-XMI-003,
    because production 2a gives a definition no LinkAttribs.
  - Identity attributes on a reference element are SACM-XMI-003 (production 2c, rule 4e).
- **D5. Ids.** Metadata ids are in the document's id space, handled as preserved ids are:
  DuplicateId, never generated, ReferenceNotFound, SACM-REF-003.
  - A strict save checks them as NCNames (SACM-ID-002).
  - It also checks the XMI.xsd IDREF and IDREFS attributes of metadata (SACM-REF-001).
  - Other content inside an extension is not checked.
  - Differences are never applied (§2.3.1, an optional compliance point).
- **D6. Edits.**
  - A copy drops the `xmi:uuid` of each copied element and part, because "if the same value
    is used in multiple XML elements, then they are all deemed to reference the same MOF
    element" (§7.6.1). Its other metadata is copied, and its ids must be free.
  - A delete removes the metadata. A move keeps it.
  - A part's metadata follows the part's `xmi:id`, by position.
- **D7. Compare.** Two new differences: `Difference::Metadata { id }` and
  `Difference::DocumentMetadata`.
- **D8. Same-file proxies.** A role element that carries one link naming an id of this
  document is a proxy. It may carry one type attribute and holds no content.
  - **Resolved:** when the id names a root of a kind the role and the type admit, the root
    moves into the proxy's place. Chains are followed, and success gives no diagnostic.
  - **Kept:** for a target that is no root, a wrong kind, a root that itself carries a kept
    `href` or `xmi:idref`, two proxies naming one root, or a cycle, every proxy involved
    stays with SACM-XMI-003 and nothing moves. A root with a kept link would not read back
    as a definition once nested.
  - **Depth:** depth is counted as resolved. A moved root takes its proxy's depth and its
    tree shifts with it; an element deeper than `max_depth` refuses the read as
    `LimitExceeded` (SACM-SEC-003), in both modes. Otherwise a chain of flat roots would
    write a file the reader refuses.
  - D-RT holds: a write writes the nested form.
- **D9. Bookkeeping.** `Unread::XmiMetadata` and the SACM-XMI-014 templates are removed. The
  code constant stays.

## Consequences

- Files from MagicDraw, Cameo and EMF with documentation, uuids or extensions open strictly,
  save strictly and stay byte-stable.
- Modular files whose packages link each other within one file open nested.
- The `Interim` list keeps only `CrossDocumentHref`, until ADR 0040 amendment 1.

## Alternatives considered

- Keeping metadata as preserved content: a strict save would stay refused (Q2 a).
- Typed Documentation and Extension: they need a model no one uses yet (Q2 c).
- Holding a same-file proxy as a link: the package would then be both a root and a child
  (Q3 b).
- Picking the first of two proxies that name one root: that is a reader that picks for the
  user (sacm-expert rule 4).

## Amendment 1 (2026-11-25): a root that keeps a type attribute (LIB-COMPAT-020, slice 0079)

Under D8, **Kept** gains a root that keeps `type` in XMI 2.5.1's namespace or `xsi:type` as
preserved content: `proxy-of-typed-root`, checked after `proxy-of-linked-root` and before
`proxy-shared`. Only a root can carry such a type (D-ROOT-NAME). On a child a type
attribute gives the class (XMI 2.5.1 §9.5.2 rule 2g), so the root written in the proxy's
place would read back as another class or be kept whole, and D-RT would fail. This is the
rule `MoveElement` and `CopyElements` follow (`EditError::KeptRootType`, ADR 0033 amendment
2). In tolerant mode, a root whose types name a declared subclass of its own class holds the
subclass, not a type attribute, and moves; a strict read ignores declarations, so its type
is kept and its proxy is `proxy-of-typed-root`. So does a root keeping only an EMF `type`, which a write gives
its own `xmi:type` (ADR 0044 amendment 1).

Rejected alternatives: moving the root and dropping the type (D-PRESERVE); moving it and
writing it back as a root behind a proxy (the writer would undo the resolution, and a child
would hold a type only a root can carry, which edits refuse).

*Amendment 1 status: accepted (lead ruling, applying slice 0076 Q1, the maintainer,
2026-11-25, to proxies; the maintainer may veto).*

## Amendment 2 (2026-11-27): a Difference's `target` holds no ids (SACM23-XMI-031)

D5 gains an exception. XMI.xsd declares a Difference's `target` with
`<xsd:any processContents="skip"/>` and `<xsd:anyAttribute processContents="skip"/>`; skip is
"No constraints at all: the item must simply be well-formed XML" (XML Schema Part 1 §3.10.1),
so nothing there is an `xsd:ID` (§3.15.5), and a file that repeats an `xmi:id` only there is
valid against the SACM XML Schema, which §2.4 requires us to import. XMI 2.5.1 §7.6.1
(p. 14) asks for unique values "to be a valid XML document"; validity is the schema's,
which skips the target (spec defect D33).
- **What is kept.** The attributes of an unqualified `target` child of a Difference
  (`xmi:Difference`, `xmi:difference`, `xmi:Add`, `xmi:Replace`, `xmi:Delete`, or an
  unqualified `difference` or `container` in one), and all it holds, are kept as written in
  both modes with no diagnostic, wherever the Difference stands.
- **No ids, no references.** No token there is checked (empty, NCName, repeat), none is in
  the id space (`is_id_in_use`, `with_id`), and none steers a generated id.
- **Saving.** A strict save does not check them. A metadata IDREF naming only such an
  `xmi:id` dangles (SACM-REF-001), as XML Schema has it.

Rejected: keeping them as ids (refuses schema-valid files); counting their tokens as
references (a copy would refuse for text that names nothing).

*Amendment 2 status: accepted (the lead, 2026-11-27, under SACM 2.3 §2.4; the maintainer's rule that compliance comes first).*

## Amendment 3 (2026-11-28): no edit leaves a metadata IDREF dangling

D6 gains: no edit leaves a metadata IDREF dangling; it refuses as `MetadataReference`
(LIB-EDIT-026).

*Amendment 3 status: accepted (the lead, 2026-11-28).*

## Amendment 4 (2026-11-28): a copy's metadata bindings (LIB-COMPAT-023)

D6 gains: a copy's metadata keeps only the bindings its remaining attributes use, so a binding
only the dropped `xmi:uuid` used is not copied.

*Amendment 4 status: accepted (the lead, 2026-11-28).*


## Amendment 5 (2026-12-07): the elements metadata names (LIB-API-030)

D5 gains: `Document::metadata_named_elements` lists the elements that hold an id a metadata
IDREF names, by the walk a strict save and LIB-EDIT-026 use. It is conservative and never
walks the elements. Rejected: a per-id bool (a new index to keep in step with every edit)
and raw ids (a caller cannot enumerate the ids of names, texts, preserved content and
metadata).

*Amendment 5 status: accepted (the lead, 2026-12-07; additive, the designer's recommendation).*
