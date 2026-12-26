# ADR 0041 — Read limits and other SACM namespaces

- Status: accepted (the maintainer, 2026-11-19: M6 decisions Q5, Q9 and Q10, and the memory
  accounting in D2).
- Date: 2026-11-19
- Matrix rows: LIB-SEC-003, LIB-COMPAT-004, LIB-COMPAT-016; LIB-SEC-007 (amendment 2);
  LIB-COMPAT-024 (amendment 3); LIB-SEC-022 (amendment 4); LIB-SEC-023 (amendment 5);
  LIB-SEC-033, LIB-SEC-034, LIB-SEC-035 (amendment 7).
- Issue: https://github.com/lasrod/libSACM/issues/193 (amendment 6).
- Amends: ADR 0005 B2, ADR 0016 D6 (closed here), ADR 0030 amendment 3 (labels) and ADR 0035 D1.

## Context

Until now a read had no limits. roxmltree's namespace table also grows with the number of
elements times the number of bindings. No SACM revision publishes a namespace (spec defect D7),
but real files use many different ones.

The maintainer decided M6 Q5 (which namespaces are SACM), Q9 (configurable limits) and Q10
(ISO-8859-1 without aliases) on 2026-11-19. The same day, they approved counting namespace
copies, so that the limits really bound memory.

## Decision

- **D1. Limits.** `ReadOptions::with_limits(Limits)` sets four limits, which apply in both
  modes. Their defaults are:
  - the input: 32 MiB, checked on the bytes first;
  - the nesting depth: 256;
  - the XML nodes: 1,000,000, checked by roxmltree's node limit;
  - the namespace bindings in scope at any element: 256.

  Depth and bindings are checked by a linear scan before parsing. A breach is
  `ReadError::LimitExceeded`, SACM-SEC-003, which names the limit, its value and the location
  where known. The parser's own capacities stay `Unsupported` with SACM-SEC-002.
- **D2. Accounting.** Two counts need no new setting:
  - The pre-parse scan counts, against the node limit, the bindings in scope at each element
    that declares one, because roxmltree copies them.
  - The read counts, against the size limit, the namespace text that preserved content keeps:
    each kept URI and each binding.

  Without these counts, a 32 MiB file within all four limits could still allocate many
  gigabytes.

  The maintainer first decided on 128 MiB and 8M nodes. On 2026-11-19 they lowered the
  defaults to 32 MiB and 1M nodes, after the builder measured about 10 GiB peak for 8M
  preserved nodes.
- **D3. No write limit.** `write` documents its output bound instead. The peak memory of a read
  at the defaults is measured and recorded.
- **D4. Namespace classes, per root:**
  - the pinned SACM 2.3 namespace: as today;
  - a recognised older revision (a closed table): read in tolerant mode with SACM-XMI-008,
    refused in strict mode;
  - SACM 2.4: refused in both modes (LIB-COMPAT-018);
  - a SACM-like namespace, meaning one whose URI contains `sacm` in any letter case, on one of
    the twelve package-kind names: read in tolerant mode with SACM-XMI-002, refused in strict
    mode;
  - anything else, or no namespace: `InvalidRoot`, SACM-XMI-001.

  These checks run in pass 1, after every root's name has been checked, so `InvalidRoot`
  keeps its precedence.
- **D5. Families.** A root's family is its SACM namespace for types: the base URI and the
  base/package URIs, or the exact URI. Every other namespace is foreign (SACM-XMI-003). Only
  `argumentationElement` and the 2.0–2.2 Event `occurence` are mapped. A write writes the
  pinned namespace.
- **D6. Labels.** The new refusal kind `Tolerated(row)` covers input that tolerant mode reads.
  Its label is `(strict mode never reads it; ROW reads it in tolerant mode)`. An xtask check
  requires its row to exist and not be deferred.
- **D7. ISO-8859-1.** The exact name, in any letter case and with no byte order mark, is
  decoded byte for byte. A UTF-8 byte order mark contradicts it. Aliases wait until a real file
  needs one.

## Consequences

- Real files in older namespaces open, with Warnings.
- Hostile input fails fast.
- An over-large trusted file needs explicit `Limits`.
- A root in no namespace now refuses with a different code. This is breaking, and is recorded
  in the CHANGELOG.
- The corpus outcomes change.

## Alternatives considered

- A write limit: rejected (Q9).
- Interning or sharing bindings instead of D2: this fixes memory, but not output.
- Declaring only the bindings a fragment uses: this changes verified output, which is
  LIB-COMPAT-013's ground.
- Accepting the ISO-8859-1 aliases: rejected (Q10).

## Amendment 1 (2026-11-20)

Verification 0072 found that the diagnostics a read emits copy ids and namespace text without
limit: a 169 KB input built 200 MB of Warning text. The maintainer decided on 2026-11-20 that
**everything a read keeps besides the parsed tree counts against the size limit, in one
budget.** That is D2's kept namespace text, counted as each element or attribute is kept
rather than after a subtree is built, and the text arguments and affected ids of every
diagnostic, counted where it is emitted. A breach is `LimitExceeded`, template
`SACM-SEC-003/kept-text`, or `kept-namespaces` when namespace text passes the limit. The
memory a read takes is then bounded by the limits.

Verification 0072 round 2 added two requirements, for the cost of a read as well as its memory. **The first breach of the budget ends the read**, so that no diagnostic is built after it. **Each namespace value is classified, and each family membership decided, once per read**, so that the classification stays linear in the input.

## Amendment 2 (2026-11-25): an attribute limit (LIB-SEC-007, slice 0077)

Slice 0075a found that one element with 100,000 attributes took about 214 s to read in a
debug build. The cause is roxmltree 0.21.2: it checks each attribute of an element against
the element's earlier ones (`src/parse.rs:1015`), so its time per element grows with the
square of the element's attributes, before the reader runs. One start tag within the
default size limit can hold about three million attributes. The reader itself is linear in
them (slice 0077: with the parser's check removed, 400,000 kept attributes on one Claim
read in 3.0 s debug, twice the time of 200,000).

- **D8. An attribute limit.** `Limits::with_max_attributes` adds a fifth limit, by default
  256: the attributes of one element, which is every attribute in its start tag except the first declaration of each prefix (`xmlns` or `xmlns:p`), which D1's bindings limit bounds. A declaration that repeats one in the same start tag counts: roxmltree 0.21.2 does not refuse a repeated `xmlns` or `xmlns:xml`, and each repeat lengthens every namespace lookup at and under the element. The
  pre-parse scan counts them at each start tag, after the depth, the bindings in scope and
  the copies. It refuses an element over the limit at its `<` with
  `ReadError::LimitExceeded`, `Limit::Attributes`, template `SACM-SEC-003/attributes`, in
  both modes. The parser then makes fewer than 256 comparisons per attribute, so a read at
  the defaults is linear in its input. A hostile 32 MiB input of 256-attribute elements
  reads in about 2 to 4 s in a release build, where ordinary content of that size takes
  about 1 s. The largest element in the corpus has 8 attributes.
- **D9. No parser fork.** roxmltree is not forked, vendored or patched. A `[patch]` does not
  reach users of the published crate, and a fork would make us maintain a security-critical
  parser for inputs no real file has. Its latest release, 0.21.2, is quadratic. Upstream
  knows (roxmltree issue 153, closed 2026-10-24): its unreleased master caps an element at
  65,535 attributes, which still costs about 2·10⁹ comparisons. If a release makes the check
  linear, the default can rise, and the limit stays.
- **D10. Writes.** `write` has no limit (D3). An element can be written with more
  attributes than it was read with: values read in element form (SACM23-XMI-014) and a
  generated `xmi:id`. Output of an element at the limit may need a raised limit to read
  back.

Consequences: a file with an element of more than 256 attributes (none is known) is refused
by default. An application that reads trusted files of that kind raises the limit and
accepts the parser's quadratic cost for those elements. The CHANGELOG entry of LIB-SEC-003,
not yet released, gains the limit.

Alternatives considered: bumping roxmltree (no release fixes it); a fork (see D9); counting
namespace declarations (rejected: they would collide with the 256-binding limit at a root
that declares many namespaces, and the writer adds declarations to kept elements; a repeated declaration is counted, since it binds nothing new); refusing
at the first attribute over the limit (rejected: the other scan limits locate at the `<`).

*Amendment 2 status: accepted (the maintainer, 2026-11-25: a limit, not a fork; default
256).*

## Amendment 3 (2026-11-29): the written form keeps the element limits (LIB-COMPAT-024, slice 0094)

- **D11. The written form keeps the element limits.** Once a read has built its document, it
  writes it tolerantly, without indentation, into the pre-parse scan's checks of depth,
  bindings in scope and attributes. The first breach refuses the read, in both modes, with
  `LimitExceeded` and the scan's template, at the input start tag of the element it is written
  for. So whatever a read accepts, once written in either mode, reads back under the same depth,
  binding and attribute limits (D-RT). D10's last sentence ("Output of an element at the limit
  may need a raised limit to read back") is superseded.
- **The totals stay each file's own.** The size and node limits, namespace copies included,
  are measured on each file (D3): the pinned output form adds a declaration, indentation and
  per-holder declarations, and refusing a file within its own size for that would contradict
  the limit.
- **Why:** a chain of roots joined by same-file proxies, a C++ name shape, a moved root's
  `xmi:type`, a generated `xmi:id`, an element-form reference and a renamed EMF namespace each
  make a write break a limit its read kept; 9 of 175 fixture reads did.
- **Alternatives:** modelling the written shape in the reader (rejected: six sources, and it
  duplicates the writer); writing and parsing the whole output (rejected: memory up to
  (2·D+48)·B); writing proxies back (rejected: XMI 2.5.1 §7.10.1 replaces the proxy, and
  D-RT).

*Amendment 3 status: accepted (the maintainer, 2026-11-29: refuse up front, in both modes;
size and node limits stay each file's own).*

## Amendment 4 (2026-12-08): each kept diagnostic counts 160 bytes (LIB-SEC-022, slice 0117)

Finding F16 of the security review of 2026-12-07: amendment 1 counts a diagnostic's text
arguments and affected ids, but not the diagnostic itself. Slice 0117 measured it (a counting
allocator, a release build, both modes alike): a kept diagnostic takes 600 to 700 bytes and
was counted 7 to 18. 999,998 preserved `<x/>`, 4 MB, peaked at 1,249 MiB; 17.8 MB of Terms
with 254 unknown attributes each kept 2,965,450 diagnostics and peaked at 2,651 MiB, where
32 MiB of plain Claims peak at 671 MiB. The real corpus gives at most 508 diagnostics per file.

- **D12. A fixed cost per kept diagnostic.** Each diagnostic a read keeps counts 160 bytes
  against the budget, besides its text (amendment 1), as one sum where it is emitted, in both
  modes. The first that passes the limit refuses the read there with `SACM-SEC-003/kept-text`,
  whose message ("the namespace text and diagnostics that the read keeps") already covers it.
  So a read keeps at most `max_input_bytes / 160` diagnostics, 209,715 at the defaults. The
  most diagnostics-heavy reads the budget admits peaked at about 170 to 260 MiB.
- **D13. A constant.** 160 is `size_of::<Diagnostic>()` on a 64-bit target in 0.6.0. The
  budget uses the constant, not `size_of`, so that a file reads or is refused alike on every
  target; a 32-bit target's diagnostic is smaller. A test pins the size on 64-bit targets, so
  a change to it is a decision on the charge. The constant is not public: `Limits` states it,
  as validation states its own (LIB-SEC-012).
- **Unchanged.** The count never decreases: a diagnostic dropped when a part is preserved
  after all stays counted. Namespace text has no fixed cost.
- **Not covered.** Preserved elements and attributes are counted by their namespace text only,
  not by the structures that hold them (about 520 and 100 bytes each): 32 MiB of preserved
  `<x>` of 256 attributes each peaked at 966 MiB. That is LIB-SEC-023.

Consequences: breaking, in both modes. Input read today is refused once its diagnostics pass
the budget, such as 999,998 preserved `<x/>`, refused at the 188,509th. No corpus file comes
near: 508 diagnostics count about 0.1 MB. An application that sets the size limit close to its
files' size may need to raise it.

Alternatives considered: `size_of::<Diagnostic>()` (rejected: the outcome would depend on the
target); the measured live size, about 650 bytes (rejected: it varies with the template and
the allocator, and 160 already bounds the count); a separate limit on the number of
diagnostics (rejected: a new setting where the one budget of amendment 1 suffices); stating a
bound and changing nothing (rejected: 2.65 GiB from 17.8 MB).

*Amendment 4 status: accepted (the maintainer, 2026-12-08).*

## Amendment 5 (2026-12-09): each kept element counts 240 bytes and each kept attribute 96 (LIB-SEC-023, slice 0121)

Amendment 4 left preserved elements and attributes counted by their namespace text only. Slice
0121 measured them (a counting allocator, a release build, both modes alike). A kept element takes
two events of 120 bytes, its start and its end, and a kept attribute 96 bytes, before the slack of
growing vectors. 32 MiB of preserved `<x>` of 256 attributes each peaked at 935 MiB, and 29 MB of
preserved elements of five attributes each at 1,115 MiB, where 32 MiB of plain Claims peak at
766 MiB. The real corpus keeps at most 1,431 elements and 1,529 attributes per file.

- **D14. A fixed cost per kept element and attribute.** Each element that preserved content keeps
  counts 240 bytes against the budget, and each attribute it keeps 96, besides their namespace text
  (D2), in both modes. An element is counted at its start tag, with its attributes. An attribute of
  a SACM element or of `xmi:XMI` is counted at its name. Each is one sum. The first that passes the
  limit refuses the read there with a new template, `SACM-SEC-003/kept-content`. `kept-namespaces`
  stays for the namespace text kept apart from them: a subclass type, and the bindings a preserved
  element gains where it is written. So a read keeps at most 139,810 preserved elements, or 349,525
  attributes, at the defaults.
- **D15. Constants.** 240 is two of `size_of::<Event>()`, and 96 is `size_of::<Attr>()`, on a
  64-bit target in 0.6.0. As in D13, the budget uses constants, not `size_of`; a test pins the
  sizes on 64-bit targets; the constants are not public.
- **Unchanged.** Text in preserved content has no fixed cost: it is about one piece per kept
  element, and its characters are the input's. A namespace binding keeps D2's count, and its copies
  the node limit. The ids and references derived from preserved content are not counted: 32 MiB of
  them peaks at 656 MiB, below a plain read. The count never decreases.
- **Bound.** Whatever fills the budget now costs at most about 120 MiB at the defaults. A read
  peaks at no more than a plain strict read of its size and about 120 MiB more: at most 862 MiB
  measured, 1.13 times 32 MiB of plain Claims.

Consequences: breaking, in both modes. Input read today is refused once its preserved content
passes the budget: 32 MiB of preserved `<x>` of 256 attributes each, at the 1,343rd; 188,508
preserved `<x/>`, at the 80,274th; 754 Claims of 254 unknown attributes each, at the 123,818th
attribute. No corpus file comes near: the heaviest keeps 0.6 MB, 1.9% of the budget, so a file of
its shape is refused from about 4 MB. An application that reads larger files of mostly preserved
content raises the size limit.

Alternatives considered: the measured live sizes, 250 to 390 bytes: rejected, as in amendment 4;
they depend on the shape and the allocator. A cost per piece of text: rejected; it changes the
worst kept document by about 22 MiB. A separate limit on preserved nodes: rejected; a new setting
where amendment 1's one budget suffices. Stating the bound and changing nothing: rejected; 1.45
times a plain read from 29 MB, and amendment 1 promises that what a read keeps is counted.

*Amendment 5 status: accepted (the maintainer, 2026-12-09).*

## Amendment 6 (2026-12-25): every later SACM revision is refused (LIB-COMPAT-004, slice 0133)

D4 refuses SACM 2.4 in two namespaces, `…/SACM/20260504` and `…/SACM/2.4`. SACM 2.4 Beta1
declares neither: its documents and model file give no package `URI`, and `20260504` is only
the folder of the model file's address, the inference D-NS-PIN makes for 2.3. OMG dates each
version's folder, so a formal SACM 2.4 file will probably have another date. It would be
SACM-like, so a tolerant read would take it for SACM 2.3 and a write would turn it into 2.3.

- **D16. Later revisions are refused in both modes.** A root in
  `http://www.omg.org/spec/SACM/` followed by eight digits greater than `20220301`, or by a
  version `major.minor` later than 2.3, alone or with a package, is `Unsupported` with
  SACM-XMI-008. The template is new, `SACM-XMI-008/later-revision`, because only the date or
  version is known. The two namespaces of D4 keep theirs, `SACM-XMI-008/sacm-2-4`.
- **Unchanged.** An earlier date or version that is not recognised stays SACM-like, as does a
  URI of any other form.

Consequences: breaking for a tolerant read of a root in such a namespace. No such file is known.

Alternatives considered: adding the formal date once OMG publishes it (rejected: releases
already in use would misread the file until then); refusing every unrecognised OMG namespace
(rejected: older ones are read without known loss, with a Warning).

*Amendment 6 status: accepted (the maintainer, 2026-12-25).*

## Amendment 7 (2026-12-26): a namespace URI has a length limit (LIB-SEC-033, slice 0134)

D8 says "a read at the defaults is linear in its input". That holds for the size of a file, but not for the cost per byte: roxmltree compares the whole URIs of attributes with the same local name, and our own reader read the bindings in scope again for each kept element and copied a URI for each attribute before counting it. An 8 MB file could take seconds, or 1.9 GB.

- **D17. A URI limit.** `Limits::with_max_namespace_uri_bytes` adds a sixth limit, by default 512: the bytes of each namespace URI an element declares, as written between its quotes. Every `xmlns` and `xmlns:p` counts. The pre-parse scan checks it last at each start tag, in both modes, and refuses at the `<` with `SACM-SEC-003/namespace-uri-bytes`. The raw length is enough: without a DTD, no reference is shorter than the character it gives.
- **D18. The written form too.** Escaping can make a written URI longer than the one read, so D11's check includes this limit.
- **D19. Our own costs.** What a kept element costs is counted before anything is copied, and bindings are compared by identity, not by text (LIB-SEC-034, LIB-SEC-035).
- **D15's bound, corrected.** The budget adds at most about 120 MiB, but a plain read of Claims is
  not the worst read without it: the budget counts neither SACM elements nor lists of ids. 1,000,000
  small elements and an id list in 33.6 MB peaked at 2,774 MiB. The node and size limits bound them.
- **D8, corrected.** At the defaults each attribute costs at most 255 comparisons of at most 512 bytes. Read time is linear in the file's size, with a factor that grows with the URI length.

Consequences: breaking, in both modes. The longest namespace URI in the corpus is under 80 bytes. A caller that trusts a file raises the limit and accepts the parser's cost.

Alternatives considered: waiting for a parser fix (rejected: users of released versions stay exposed, and D9 rules out a fork); measuring the value after references (rejected: the scan would have to decode them, and the raw length is an upper bound); limiting prefixes too (rejected: once D19 is in, no cost known grows with their length beyond a constant factor).

*Amendment 7 status: accepted (the maintainer, 2026-12-26: a limit, default 512 bytes).*
