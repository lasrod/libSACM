# 0005. XML backend for XMI read and write

- Status: accepted (the maintainer approved roxmltree and parser-based DOCTYPE detection on 2026-11-11)
- Date: 2026-11-07, decided 2026-11-11 (slice 0019)
- Matrix rows: LIB-SEC-001, LIB-SEC-002, LIB-API-009; inherited by SACM23-XMI-001, SACM23-XMI-007, SACM23-XMI-018

## Context

XMI import needs namespace-aware parsing, source positions for diagnostics, and
refusal of DTDs/entities. Export needs exact control over output for determinism. No
XML library type may appear in the public API.

## Options evaluated

| Option | Read | Write | Notes |
|---|---|---|---|
| `roxmltree` + hand-written writer | DOM, namespaces, text positions; DTD rejected unless enabled | Small, fully deterministic writer of our own | Read-only crate; minimal dependencies |
| `quick-xml` for both | Streaming reader with namespace resolution | Writer with escaping | One dependency; positions are byte offsets |
| `xml-rs` | Streaming | Writer | Slower, less active |

## Decision

- **Reading:** `roxmltree`, pinned at `>= 0.21.2`, the first release that parses deeply
  nested elements without recursion. DTDs stay disabled, which is its default. Its only
  dependency is `memchr`. It is MIT OR Apache-2.0, has MSRV 1.60, and uses
  `#![forbid(unsafe_code)]`.
- **Writing:** a private, hand-written writer that uses only std (SACM23-XMI-007).
- **Private DOM:** the DOM stays inside `sacm::xmi`. No roxmltree type is public, and its
  errors become our own message plus a `SourceLocation` (ADR 0011). This follows the
  C++ library, which keeps the pugixml DOM out of public headers and splits reading and
  writing in its `io` layer.
- **DOCTYPE detection:** the parser does it. roxmltree stops at a real `<!DOCTYPE`
  before it reads the internal subset, so nothing can be declared, resolved or
  expanded. That gives SACM-SEC-001. roxmltree reports no position for it, so the
  reader finds the `<!DOCTYPE` in the prolog itself and reports its location. A
  `<!DOCTYPE` or `<!ENTITY` string inside a comment, CDATA section or attribute value is
  not a declaration and is not refused.
- **Rejected:**
  - `quick-xml`: 0.42 needs Rust 1.86, above our MSRV. It is a tokenizer rather than a
    well-formedness checker, gives byte offsets only, and breaks often between
    releases.
  - `xml-rs`: slower and less active.
- **Deviations from C++:**
  - **B1.** roxmltree checks more of XML 1.0 and Namespaces well-formedness than pugixml
    does. A file with an undeclared prefix, an undeclared entity reference or a
    namespace-duplicate attribute is refused with SACM-XML-001, where C++ loads it. Such
    a file does not conform to the SACM XML Schema, so SACM 2.3 clause 2 (Conformance)
    holds. roxmltree is not a complete checker, though. It accepts a character reference
    to a surrogate (and turns it into U+FFFD), an undeclaring `xmlns:p=""`, unknown
    XML-declaration pseudo-attributes, and a repeated `xmlns` or `xmlns:xml` in one start
    tag (LIB-SEC-008). SACM23-XMI-001 must refuse or report these before any content is
    returned.
    Today LIB-SEC-005 refuses a closed list of such leniencies (slice 0021), and
    LIB-SEC-006 runs the W3C XML Conformance Test Suite 20130923 (fetched, never
    committed): every applicable not-well-formed case is refused. Leniencies outside the
    suite may remain.
  - **B2.** *(For UTF-16, amendment 1 below supersedes this paragraph.)* UTF-8 and
    ASCII are read now. UTF-16, UTF-32 and UCS-4, with or without a
    BOM, are refused as `Unsupported`, never misread. SACM23-XMI-018 will decode UTF-16
    with std, because XML 1.0 requires every processor to accept it. Other declared
    encodings stay refused, which XML allows. pugixml decodes UTF-16, UTF-32 and Latin-1.

    *Amendment 1 (accepted, the maintainer, 2026-11-12; SACM23-XMI-018).* This is the
    minimal UTF-16 support, chosen to keep the input layer small.
    - **Read:** UTF-16 with a byte order mark, decoded with std. The declaration may be
      absent or name `UTF-16`, `UTF-16LE` or `UTF-16BE`, in any letter case.
    - **`Malformed`:**
      - any other declared name after a UTF-16 mark, because it contradicts the mark
        (XML 1.0 §4.3.3);
      - an odd byte count;
      - an unpaired surrogate.
    - **`Unsupported`, as before:**
      - UTF-16 without a byte order mark. Nothing is guessed from a `<` next to a NUL
        byte.
      - UTF-32 and UCS-4.
      - A declared UTF-16 name in UTF-8 input.

    pugixml (`guess_buffer_encoding`, `pugixml.cpp:2055-2101`) also guesses UTF-16 without
    a byte order mark, and it never compares the declaration with the mark. That
    leniency is not taken here. Accepting `UTF-16LE` or `UTF-16BE` after a byte order mark
    is lenient by the letter of §4.3.3, and it is kept for simplicity.

    Two C++ behaviours are not inherited:
    - the raw-byte DOCTYPE scan (`xmi_reader.cpp:2354-2366`), which misses a DOCTYPE in
      UTF-16;
    - byte-counted locations (`xmi_reader.cpp:282-297`).
  - **B3.** C++ scans the raw bytes for `<!DOCTYPE` and `<!ENTITY` before parsing
    (`xmi_reader.cpp:2354-2366`). That also refuses a schema-conforming file that only
    mentions those strings in a comment or CDATA, which goes against SACM 2.3 clause 2. Here the
    parser detects a real declaration. A stray `<!ENTITY` outside a DOCTYPE is not
    well-formed XML, so it gets SACM-XML-001, and nothing can expand it.

## Amendment 2 (2026-12-25): the same reads with roxmltree 0.21.2 and 0.21.3 (slice 0132)

roxmltree 0.21.3 finds some of B1's leniencies itself: a processing instruction targeted
`xml`, a character reference to a surrogate or above U+10FFFF, and a repeated `xmlns`. It also
refuses a valid XML declaration with a tab or line break after `<?xml` (roxmltree issue 182).
The requirement stays `>= 0.21.2`, so a user may have either version, and a read must not
depend on which:

- the parser gets a copy of such a declaration's text with a space after `<?xml`; locations
  are computed on the original;
- when the parser refuses the text, our own check's construct is reported if it comes before
  the parser's error, unless a DOCTYPE stands in the prolog, which is then reported. Otherwise
  the parser's error is. Before, any parser error came before our checks;
- at the same offset our check wins, except over the four errors every version reports alike:
  a misplaced declaration, a wrong binding of `xml`, and a binding to the XML or the xmlns
  namespace.

Two errors in one start tag, and a construct before a breached limit, may still be reported
differently by the two versions; the input is refused either way. Two differences decide
whether an input is read:

- 0.21.3 refuses an element with more than 65,535 attributes (SACM-SEC-002), and 0.21.2 does
  not. It shows only when `Limits::with_max_attributes` is raised above 65,535 (default 256).
- Both take an attribute whose local name is `xmlns`, such as `p:xmlns`, for a declaration of
  the default namespace. 0.21.3 then refuses a second one in the same start tag, `xmlns` or
  another such attribute, as a repeated declaration of the prefix `""`, and 0.21.2 reads it.
  Amendment 3 ends this.

CI runs the crate's tests with both.

Alternative: requiring `< 0.21.3`. Rejected: it conflicts with any dependency that needs
0.21.3, and it withholds that release's hardening.

*Amendment 2 status: accepted (the maintainer, 2026-12-25).*

## Amendment 3 (2026-12-25): an attribute named `p:xmlns` is refused (LIB-SEC-032, slice 0133)

Namespaces 1.0 §3 makes only `xmlns` and `xmlns:p` declarations. roxmltree takes any attribute
with the local name `xmlns` for one, so `p:xmlns` was dropped without a diagnostic, and a
tolerant write could move a preserved element into another namespace. A read now refuses it,
in both modes, as `Unsupported` with SACM-SEC-002 and its own template, ordered as
amendment 2 says, except that at the same offset it wins only over the parser errors that take
the attribute for a declaration. This is breaking; no file with such an attribute is known.

Alternative: keeping the attribute. Rejected: the parser discards it, so every place that reads
attributes would need the source text, for a name no real file is likely to use.

*Amendment 3 status: accepted (the maintainer, 2026-12-25).*

## Amendment 4 (2026-12-26): roxmltree 0.21.3 is required (LIB-SEC-038, slice 0134)

roxmltree 0.21.2 reserves a node or attribute for every `<` or `=` in the input, about 2.2 GiB for 32 MB of them. 0.21.3 caps the reservation by the input's size, compares local names before URIs in its duplicate check, and refuses an element of more than 65,535 attributes. The requirement becomes `>= 0.21.3`. This ends amendment 2's support for 0.21.2 and its second CI run. Its rules for which error is reported stay, because they also order our own checks with the parser's. Amendment 2 rejected `< 0.21.3`; this is the opposite bound and conflicts with no dependency that accepts 0.21.3.

*Amendment 4 status: accepted (the maintainer, 2026-12-26).*

## Consequences

The backend stays private to the `xmi` module, so it can be replaced without a breaking
change. Configurable resource limits are LIB-SEC-003, and fuzzing is LIB-SEC-004.
