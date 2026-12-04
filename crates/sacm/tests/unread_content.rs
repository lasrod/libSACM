//! Tests that a tolerant read keeps conforming content this release does
//! not read yet, and content outside every element, as preserved content
//! with a Warning (LIB-API-011, LIB-COMPAT-003; ADR 0035 D1-D3; ADR 0033
//! amendment 1; the maintainer, 2026-11-16, Option B).
//!
//! A strict read refuses each input here as `Unsupported`
//! (`interim_refusals.rs`, unchanged). A tolerant read keeps it at its
//! construct, with one Warning at the strict refusal's location:
//! SACM-XMI-014 for conforming content a later row reads, its message naming
//! that row, until slice 0073a read the last of it, XMI metadata
//! (SACM23-XMI-019, ADR 0042); SACM-XMI-007 for a cross-document link SACM23-XMI-029 is to
//! read (slice 0068 reads an `href` with a document part on a reference
//! element, SACM23-XMI-027); SACM-XMI-003 for
//! content on `xmi:XMI` and for a preserved attribute whose `sacm` or `xmi`
//! prefix is bound elsewhere. Content on or under `xmi:XMI` is held by the
//! document outside its elements (since slice 0067 every package kind is read
//! as a root, so no root is kept there; ADR 0035 amendment 1):
//! `Document::has_preserved_content` and
//! `Difference::DocumentPreservedContent` expose it.

use sacm::compare::{Difference, semantic_compare};
use sacm::diagnostic::{self, Code, Diagnostic, Severity, SourceLocation};
use sacm::edit::{
    self, CreateArgumentPackage, CreateClaim, DeleteElement, EditError, ReorderElements,
    SetReferences,
};
use sacm::model::{Document, ElementId, LangString, ReferenceEnd, SacmElement};
use sacm::xmi::{self, Mode, ReadError, ReadOptions, ReadOutput, WriteError, WriteOptions};

const API_011: &str = "LIB-API-011";
const COMPAT_003: &str = "LIB-COMPAT-003";

const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";
const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";

/// The namespace declarations of a root: `sacm`, `xmi`, `xsi` and a vendor
/// `v`.
const NS: &str = concat!(
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
    " xmlns:v=\"urn:v\"",
);

/// The declaration of `xsi` alone.
const XSI: &str = "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";

// --- Inputs ------------------------------------------------------------------------

/// A root ArgumentPackage `p` holding `body`.
fn package(body: &str) -> String {
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>{body}</sacm:ArgumentPackage>"
    )
}

/// A Claim `id` with the extra attributes `attributes`, holding `body` after
/// its name.
fn claim(id: &str, attributes: &str, body: &str) -> String {
    format!(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"{id}\"{attributes}>\
         <name content=\"{id}\"/>{body}</argumentElement>"
    )
}

/// The `xmi:XMI` wrapper with `attributes`, holding `body` and then the root
/// ArgumentPackage `p`.
fn wrapper(attributes: &str, body: &str) -> String {
    format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\" xmlns:v=\"urn:v\"{attributes}>\
         {body}<sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/></sacm:ArgumentPackage>\
         </xmi:XMI>"
    )
}

// --- Reading and writing -------------------------------------------------------------

fn read(mode: Mode, input: &str) -> Result<ReadOutput, ReadError> {
    xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode))
}

fn tolerant(row: &str, what: &str, input: &str) -> ReadOutput {
    match read(Mode::Tolerant, input) {
        Ok(output) => output,
        Err(error) => panic!("{row}: {what}: a tolerant read refused it: {error:?} ({error})"),
    }
}

fn strict_refusal(row: &str, what: &str, input: &str) -> ReadError {
    match read(Mode::Strict, input) {
        Ok(output) => panic!(
            "{row}: {what}: setup: a strict read returned a document, with {:?}",
            output.diagnostics()
        ),
        Err(error) => error,
    }
}

fn write(doc: &Document, mode: Mode) -> Result<String, WriteError> {
    xmi::write(doc, &WriteOptions::default().with_mode(mode))
}

fn write_tolerant(row: &str, what: &str, doc: &Document) -> String {
    match write(doc, Mode::Tolerant) {
        Ok(text) => text,
        Err(error) => panic!("{row}: {what}: a tolerant write refused: {error:?} ({error})"),
    }
}

/// Writes `doc` tolerantly, reads the output back and writes that again:
/// equal, and byte-identical. Returns the output.
fn assert_round_trips(row: &str, what: &str, doc: &Document) -> String {
    let text = write_tolerant(row, what, doc);
    let back = tolerant(row, &format!("{what}, written"), &text).into_document();
    assert_eq!(
        semantic_compare(doc, &back),
        [],
        "{row}: {what}: the tolerant output does not read back equal\n{text}"
    );
    assert!(
        back == *doc,
        "{row}: {what}: the tolerant output reads back !=\n{text}"
    );
    assert_eq!(
        write_tolerant(row, what, &back),
        text,
        "{row}: {what}: writing the read-back again is not byte-identical"
    );
    text
}

fn ids(values: &[&str]) -> Vec<ElementId> {
    values.iter().map(|&value| ElementId::from(value)).collect()
}

fn with_code(output: &ReadOutput, code: Code) -> Vec<&Diagnostic> {
    output
        .diagnostics()
        .iter()
        .filter(|found| found.code() == code)
        .collect()
}

/// The ids of the elements that hold preserved content.
fn holders(doc: &Document) -> Vec<String> {
    doc.elements()
        .filter(|element| element.has_preserved_content())
        .map(|element| element.id().as_str().to_owned())
        .collect()
}

/// The location of the first `needle` in `text`, whose lines end at LF.
fn position_of(row: &str, text: &str, needle: &str) -> SourceLocation {
    let Some(offset) = text.find(needle) else {
        panic!("{row}: setup: {needle:?} is not in the input");
    };
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    let (Ok(line), Ok(column)) = (u32::try_from(line), u32::try_from(column)) else {
        panic!("{row}: setup: the input is too large");
    };
    SourceLocation::new(line, column)
        .unwrap_or_else(|| panic!("{row}: setup: no location {line}:{column}"))
}

/// The byte offset of `needle` in `text`.
fn at(row: &str, text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("{row}: {needle:?} is not written\n{text}"))
}

/// Asserts that `needles` are written in this order.
fn assert_written_in_order(row: &str, what: &str, text: &str, needles: &[&str]) {
    let offsets: Vec<usize> = needles.iter().map(|needle| at(row, text, needle)).collect();
    assert!(
        offsets.windows(2).all(|pair| pair[0] < pair[1]),
        "{row}: {what}: not written in the order {needles:?}\n{text}"
    );
}

// =====================================================================================
// LIB-API-011: every kept entry, in tolerant mode
// =====================================================================================

/// One input of an `Unread` entry a tolerant read keeps.
struct Kept {
    entry: &'static str,
    what: &'static str,
    input: String,
    /// The Warning's code.
    code: Code,
    /// For an `Interim` entry, the row its message names: none is left
    /// since slice 0073a retired SACM-XMI-014.
    row: Option<&'static str>,
    /// The element that holds the content, or `None` for the document.
    holder: Option<&'static str>,
}

fn kept_entries() -> Vec<Kept> {
    let mut cases = Vec::new();
    // XMI metadata is read since slice 0073a, with no diagnostic
    // (SACM23-XMI-019, ADR 0042), so no entry is SACM-XMI-014.
    // The spellings SACM23-XMI-009 reads are no kept entry since slice
    // 0057: see `spelled_entries`.
    // A cross-document link is read since slice 0073b, with no diagnostic
    // (SACM23-XMI-029, ADR 0040 amendment 1), so no entry is SACM-XMI-007:
    // `lib_api_011_a_cross_document_href_is_held_and_never_sacm_xmi_007`
    // reads the XPointer this list gave for `CrossDocumentHref`.
    // Defects with nowhere to be kept before: SACM-XMI-003.
    for (what, input) in [
        (
            "an unqualified attribute on the wrapper",
            wrapper(" foo=\"bar\"", ""),
        ),
        (
            "a vendor attribute on the wrapper",
            wrapper(" v:w=\"1\"", ""),
        ),
        ("text before the root", wrapper("", "stray")),
        // An XMI-namespace element XMI does not define (slice 0073a,
        // SACM23-XMI-019, ADR 0042 D4).
        (
            "an XMI-namespace element XMI does not define under the wrapper",
            wrapper("", "<xmi:foo/>"),
        ),
    ] {
        cases.push(Kept {
            entry: "WrapperContent",
            what,
            input,
            code: Code::XMI_UNKNOWN_CONTENT,
            row: None,
            holder: None,
        });
    }
    cases.push(Kept {
        entry: "UnwritablePrefix",
        what: "an attribute whose prefix sacm is bound to another URI",
        input: package(&format!(
            "<argumentElement xmlns:s=\"{SACM_NS}\" xmlns:sacm=\"urn:example:other\" \
             xmi:type=\"s:Claim\" xmi:id=\"c1\" sacm:extra=\"1\"><name content=\"c1\"/>\
             </argumentElement>"
        )),
        code: Code::XMI_UNKNOWN_CONTENT,
        row: None,
        holder: Some("c1"),
    });
    cases
}

/// Each entry `Unread::tolerant()` keeps reads tolerantly with one Warning
/// of its code at the strict refusal's location, affecting its holder (none
/// for the document), naming its row; the content is kept, writes back and
/// makes a strict write `PreservedContent`.
#[test]
fn lib_api_011_each_kept_entry_reads_tolerantly_with_its_code_and_row() {
    assert_eq!(
        (
            Code::XMI_UNREAD_CONTENT.as_str(),
            Code::XMI_EXTERNAL_HREF.as_str()
        ),
        ("SACM-XMI-014", "SACM-XMI-007"),
        "{API_011}: the new codes"
    );
    let mut failures = Vec::new();
    for case in kept_entries() {
        let what = format!("{}: {}", case.entry, case.what);
        let strict = strict_refusal(API_011, &what, &case.input);
        assert!(
            matches!(strict, ReadError::Unsupported { .. }),
            "{API_011}: {what}: setup: the strict refusal is not Unsupported: {strict:?}"
        );
        let output = match read(Mode::Tolerant, &case.input) {
            Ok(output) => output,
            Err(error) => {
                failures.push(format!("{what}: a tolerant read refused it: {error:?}"));
                continue;
            }
        };
        let affected: Vec<ElementId> = case.holder.map(|id| ids(&[id])).unwrap_or_default();
        match with_code(&output, case.code).as_slice() {
            [one]
                if one.severity() == Severity::Warning
                    && one.location() == strict.location()
                    && one.affected() == affected.as_slice() =>
            {
                if let Some(row) = case.row {
                    let message = one.message();
                    if !message.contains(&format!("; {row} reads it"))
                        || message.contains("not SACM 2.3")
                    {
                        failures.push(format!(
                            "{what}: the message does not end naming {row}, or calls it \
                             defective: {message:?}"
                        ));
                    }
                }
            }
            other => failures.push(format!(
                "{what}: not one {} Warning at {:?} affecting {affected:?}: {other:?}",
                case.code,
                strict.location()
            )),
        }
        if case.code != Code::XMI_UNKNOWN_CONTENT
            && !with_code(&output, Code::XMI_UNKNOWN_CONTENT).is_empty()
        {
            failures.push(format!("{what}: conforming content is called SACM-XMI-003"));
        }
        if output.diagnostics().len() != 1 || diagnostic::has_errors(output.diagnostics()) {
            failures.push(format!(
                "{what}: not the one Warning: {:?}",
                output.diagnostics()
            ));
        }
        let doc = output.into_document();
        let expected_holders: Vec<String> = case.holder.into_iter().map(str::to_owned).collect();
        if !doc.has_preserved_content() || holders(&doc) != expected_holders {
            failures.push(format!(
                "{what}: the document's preserved content is not held by {:?}: {:?}",
                case.holder,
                holders(&doc)
            ));
        }
        assert_round_trips(API_011, &what, &doc);
        match write(&doc, Mode::Strict) {
            Err(WriteError::PreservedContent { elements, .. }) if elements == affected => {}
            other => failures.push(format!(
                "{what}: the strict write is not PreservedContent {affected:?}: {other:?}"
            )),
        }
    }
    assert!(
        failures.is_empty(),
        "{API_011}: {} kept entries are not kept as stated:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_spelled_entries_are_read();
}

/// The spellings that were the entry `TextSpelling` until slice 0057 are read
/// now (SACM23-XMI-009): a strict read returns the document, keeping the
/// construct with one SACM-XMI-013 Error at the same location, affecting the
/// same holder, and a tolerant read reads it with one SACM-XMI-013 Warning
/// there, keeping nothing.
fn assert_spelled_entries_are_read() {
    for (what, input, holder, was_read) in spelled_entries() {
        let at = position_of(API_011, &input, "<argumentationElement");
        let strict = match read(Mode::Strict, &input) {
            Ok(output) => output,
            Err(error) => panic!("{API_011}: {what}: a strict read refused it: {error:?}"),
        };
        assert_eq!(
            reported(&strict),
            [(
                Code::XMI_SPELLING_VARIANT,
                Severity::Error,
                Some(at),
                ids(&[holder])
            )],
            "{API_011}: {what}: a strict read does not keep it with one SACM-XMI-013 Error"
        );
        let doc = strict.into_document();
        assert_eq!(
            holders(&doc),
            [holder.to_owned()],
            "{API_011}: {what}: a strict read does not keep it in {holder}"
        );
        assert!(
            matches!(
                write(&doc, Mode::Strict),
                Err(WriteError::PreservedContent { .. })
            ),
            "{API_011}: {what}: a strict write of the strict read is not PreservedContent"
        );
        let output = tolerant(API_011, what, &input);
        assert_eq!(
            reported(&output),
            [(
                Code::XMI_SPELLING_VARIANT,
                Severity::Warning,
                Some(at),
                ids(&[holder])
            )],
            "{API_011}: {what}: a tolerant read does not read it with one SACM-XMI-013 Warning"
        );
        let doc = output.into_document();
        assert!(
            !doc.has_preserved_content() && was_read(&doc),
            "{API_011}: {what}: a tolerant read keeps it, or does not read it"
        );
        assert_round_trips(API_011, what, &doc);
    }
}

/// `(code, severity, location, affected)` of each diagnostic of `output`.
type Reported = Vec<(Code, Severity, Option<SourceLocation>, Vec<ElementId>)>;

fn reported(output: &ReadOutput) -> Reported {
    output
        .diagnostics()
        .iter()
        .map(|found| {
            (
                found.code(),
                found.severity(),
                found.location(),
                found.affected().to_vec(),
            )
        })
        .collect()
}

/// A spelling: what it is, the input, the element that holds the spelling,
/// and what a tolerant read must have read from it.
type Spelled = (&'static str, String, &'static str, fn(&Document) -> bool);

/// What the entry `TextSpelling` sampled until slice 0057, which
/// SACM23-XMI-009 reads now.
fn spelled_entries() -> [Spelled; 2] {
    [
        (
            "argumentationElement in an ArgumentPackage",
            package(
                "<argumentationElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\"><name content=\"c1\"/>\
                 </argumentationElement>",
            ),
            "p",
            |doc| doc.get("c1").is_some_and(|c1| c1.parent().is_some()),
        ),
        (
            "argumentationElement in an ArgumentGroup",
            package(
                "<argumentElement xmi:type=\"sacm:ArgumentGroup\" xmi:id=\"g\"><name content=\"g\"/>\
                 <argumentationElement xmi:idref=\"c1\"/></argumentElement>\
                 <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\"><name content=\"c1\"/>\
                 </argumentElement>",
            ),
            "g",
            |doc| {
                doc.get("g")
                    .is_some_and(|g| g.group_members() == [ElementId::from("c1")])
            },
        ),
    ]
}

/// What a cross-document link reads as, since slice 0073b holds it.
enum Link {
    /// The expression href of the name of `c1`.
    Expression(&'static str),
    /// The one href of the `metaClaim` of `c1`.
    MetaClaim(&'static str),
    /// The one proxy of `p`: its role and its href.
    Proxy(&'static str, &'static str),
    /// Not held: the reference element that starts with this text is kept
    /// whole in `c1`, with one SACM-XMI-003 at its start tag.
    Kept(&'static str),
}

/// A cross-document `href` SACM23-XMI-029 reads (an `expression`'s, an
/// `XPointer`), and the reference form of a composite, are held, in both
/// modes, with no diagnostic: never SACM-XMI-007, which no input gives since
/// slice 0073b, and never SACM-XMI-003 (ADR 0040 amendment 1). `XLink`
/// attributes on a reference element do not conform: that element is kept
/// with SACM-XMI-003, and its end stays empty. Since slice 0068 an `href`
/// with a document part on a reference element is read (SACM23-XMI-027).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the cases of one acceptance item read best as one list"
)]
fn lib_api_011_a_cross_document_href_is_held_and_never_sacm_xmi_007() {
    let cases = [
        (
            "an expression href to another document in a name",
            package(
                "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\">\
                 <name xmi:type=\"sacm:ExpressionLangString\" lang=\"en\">\
                 <expression href=\"other.sacm.xmi#t\"/></name></argumentElement>",
            ),
            Link::Expression("other.sacm.xmi#t"),
        ),
        // The input of the `CrossDocumentHref` entry, until slice 0073b.
        (
            "an XPointer href to another document",
            package(&claim(
                "c1",
                "",
                "<metaClaim href=\"other.sacm.xmi#xpointer(id('c'))\"/>",
            )),
            Link::MetaClaim("other.sacm.xmi#xpointer(id('c'))"),
        ),
        (
            "XLink attributes on a metaClaim element",
            package(&format!(
                "{}{}",
                claim(
                    "c1",
                    "",
                    "<metaClaim href=\"#c2\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
                     xlink:type=\"simple\"/>"
                ),
                claim("c2", "", "")
            )),
            Link::Kept("<metaClaim "),
        ),
        (
            "an untyped role element with an href to another document",
            package("<argumentElement href=\"other.sacm.xmi#c9\"/>"),
            Link::Proxy("argumentElement", "other.sacm.xmi#c9"),
        ),
        // To another document: a typed role element with `href="#c2"` is a
        // same-file proxy since slice 0073a (SACM23-XMI-030), so it is no
        // sample here.
        (
            "a typed role element with an href",
            package("<argumentElement xmi:type=\"sacm:Claim\" href=\"other.sacm.xmi#c2\"/>"),
            Link::Proxy("argumentElement", "sacm:Claim other.sacm.xmi#c2"),
        ),
    ];
    for (what, input, link) in &cases {
        for mode in [Mode::Strict, Mode::Tolerant] {
            let output = match read(mode, input) {
                Ok(output) => output,
                Err(error) => panic!("{API_011}: {what}: a {mode:?} read refused it: {error:?}"),
            };
            let found: Vec<(Code, Severity, Vec<ElementId>, Option<SourceLocation>)> = output
                .diagnostics()
                .iter()
                .map(|found| {
                    (
                        found.code(),
                        found.severity(),
                        found.affected().to_vec(),
                        found.location(),
                    )
                })
                .collect();
            let expected = match link {
                Link::Kept(start) => vec![(
                    Code::XMI_UNKNOWN_CONTENT,
                    if mode == Mode::Strict {
                        Severity::Error
                    } else {
                        Severity::Warning
                    },
                    ids(&["c1"]),
                    Some(position_of(API_011, input, start)),
                )],
                _ => Vec::new(),
            };
            assert_eq!(
                found, expected,
                "{API_011}: {what}: the diagnostics of a {mode:?} read (never SACM-XMI-007)"
            );
            let doc = output.into_document();
            let c1 = doc.get("c1");
            match link {
                Link::Expression(href) => assert_eq!(
                    c1.and_then(SacmElement::name)
                        .and_then(|name| name.expression_href())
                        .map(sacm::model::Href::as_str),
                    Some(*href),
                    "{API_011}: {what}: the name of c1 does not hold the href"
                ),
                Link::MetaClaim(href) => assert_eq!(
                    c1.map(|c1| c1
                        .hrefs(sacm::model::ReferenceEnd::MetaClaim)
                        .iter()
                        .map(sacm::model::Href::as_str)
                        .collect::<Vec<_>>()),
                    Some(vec![*href]),
                    "{API_011}: {what}: the metaClaim of c1 does not hold the href"
                ),
                Link::Proxy(role, href) => assert_eq!(
                    doc.get("p").map(|p| p
                        .proxies()
                        .iter()
                        .map(|proxy| (proxy.role(), proxy.href().as_str()))
                        .collect::<Vec<_>>()),
                    Some(vec![(*role, *href)]),
                    "{API_011}: {what}: p does not hold the proxy"
                ),
                Link::Kept(_) => assert!(
                    c1.is_some_and(SacmElement::has_preserved_content),
                    "{API_011}: {what}: c1 does not keep the reference element"
                ),
            }
            assert_eq!(
                doc.has_preserved_content(),
                matches!(link, Link::Kept(_)),
                "{API_011}: {what}: whether a {mode:?} read keeps preserved content"
            );
            assert!(
                doc.get("c1").is_none_or(|c1| c1.meta_claims().is_empty()),
                "{API_011}: {what}: a metaClaim id is read from it"
            );
            // A tolerant write round-trips it in either case.
            let text = assert_round_trips(API_011, what, &doc);
            assert!(
                text.contains("href=\""),
                "{API_011}: {what}: the href is not written back\n{text}"
            );
        }
    }
}

// =====================================================================================
// LIB-COMPAT-003: content outside every element
// =====================================================================================

/// Attributes, XMI-namespace children and text of `xmi:XMI` are held by the
/// document, each with its Warning at its construct, and written back in
/// place among the roots; the writer wraps the output in `xmi:XMI` for it.
/// Since slice 0073a `xsi:schemaLocation` is XMI metadata, read with no
/// diagnostic and written back on the wrapper, and the XMI-namespace child
/// is `<xmi:foo>`, which XMI does not define (`<xmi:Documentation>` until
/// then; SACM23-XMI-019, ADR 0042).
#[test]
fn lib_compat_003_wrapper_content_is_document_level_preserved_content_in_place() {
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\" {XSI} xmlns:v=\"urn:v\" \
         v:w=\"1\" xsi:schemaLocation=\"{SACM_NS} SACM.xsd\">\n\
         \x20 <sacm:ArgumentPackage xmi:id=\"a\"><name content=\"A\"/></sacm:ArgumentPackage>\n\
         \x20 <xmi:foo exporter=\"tool\"/>\n\
         \x20 <sacm:ArgumentPackage xmi:id=\"b\"><name content=\"B\"/></sacm:ArgumentPackage>\n\
         </xmi:XMI>\n"
    );
    let what = "a wrapper with a vendor attribute, xsi:schemaLocation and xmi:foo";
    let output = tolerant(COMPAT_003, what, &input);
    let mut found: Vec<(Code, Severity, Vec<ElementId>, Option<SourceLocation>)> = output
        .diagnostics()
        .iter()
        .map(|found| {
            (
                found.code(),
                found.severity(),
                found.affected().to_vec(),
                found.location(),
            )
        })
        .collect();
    found.sort_by_key(|entry| entry.3);
    assert_eq!(
        found,
        [
            (
                Code::XMI_UNKNOWN_CONTENT,
                Severity::Warning,
                vec![],
                Some(position_of(COMPAT_003, &input, "v:w="))
            ),
            (
                Code::XMI_UNKNOWN_CONTENT,
                Severity::Warning,
                vec![],
                Some(position_of(COMPAT_003, &input, "<xmi:foo"))
            ),
        ],
        "{COMPAT_003}: {what}: not one Warning at each construct, affecting no element"
    );
    let doc = output.into_document();
    let roots: Vec<&str> = doc.roots().map(|root| root.id().as_str()).collect();
    assert_eq!(roots, ["a", "b"], "{COMPAT_003}: {what}: the roots");
    assert!(
        doc.has_preserved_content() && holders(&doc).is_empty(),
        "{COMPAT_003}: {what}: the content is not held by the document alone"
    );
    let text = assert_round_trips(COMPAT_003, what, &doc);
    let Some(start) = text.lines().nth(1) else {
        panic!("{COMPAT_003}: {what}: the output has no second line\n{text}");
    };
    assert!(
        start.starts_with("<xmi:XMI ")
            && start.contains("v:w=\"1\"")
            && start.contains("xsi:schemaLocation="),
        "{COMPAT_003}: {what}: the wrapper does not carry its attributes: {start}"
    );
    assert_written_in_order(
        COMPAT_003,
        what,
        &text,
        &["xmi:id=\"a\"", "<xmi:foo", "xmi:id=\"b\""],
    );
    assert!(
        matches!(
            write(&doc, Mode::Strict),
            Err(WriteError::PreservedContent { elements, .. }) if elements.is_empty()
        ),
        "{COMPAT_003}: {what}: the strict write is not PreservedContent with no element"
    );

    // Text, and one root: the writer still emits xmi:XMI.
    let what = "text before the one root";
    let doc = tolerant(COMPAT_003, what, &wrapper("", "stray")).into_document();
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert!(
        text.contains("<xmi:XMI ")
            && at(COMPAT_003, &text, "stray") < at(COMPAT_003, &text, "xmi:id=\"p\""),
        "{COMPAT_003}: {what}: the text is not written in the wrapper before the root\n{text}"
    );
}

/// Root create, delete and reorder move document-level content as ADR 0033
/// moves a preserved child: it keeps its index among the roots.
#[test]
fn lib_compat_003_document_level_content_moves_with_root_edits() {
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <sacm:ArgumentPackage xmi:id=\"a\"><name content=\"A\"/></sacm:ArgumentPackage>\
         <xmi:foo/>\
         <sacm:ArgumentPackage xmi:id=\"b\"><name content=\"B\"/></sacm:ArgumentPackage>\
         <sacm:ArgumentPackage xmi:id=\"c\"><name content=\"C\"/></sacm:ArgumentPackage>\
         </xmi:XMI>"
    );
    let read_doc = || tolerant(COMPAT_003, "a, D, b, c", &input).into_document();
    let doc = read_doc();
    let text = write_tolerant(COMPAT_003, "as read", &doc);
    assert_written_in_order(
        COMPAT_003,
        "as read",
        &text,
        &["xmi:id=\"a\"", "<xmi:foo", "xmi:id=\"b\"", "xmi:id=\"c\""],
    );
    let apply = |doc: &mut Document, what: &str, operation: edit::Operation| {
        if let Err(error) = edit::apply(doc, operation) {
            panic!("{COMPAT_003}: {what}: refused: {error:?}");
        }
    };

    let what = "after deleting a, before it";
    let mut doc = read_doc();
    apply(&mut doc, what, DeleteElement::new("a").into());
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert_written_in_order(
        COMPAT_003,
        what,
        &text,
        &["<xmi:foo", "xmi:id=\"b\"", "xmi:id=\"c\""],
    );

    let what = "after deleting b, after it";
    let mut doc = read_doc();
    apply(&mut doc, what, DeleteElement::new("b").into());
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert_written_in_order(
        COMPAT_003,
        what,
        &text,
        &["xmi:id=\"a\"", "<xmi:foo", "xmi:id=\"c\""],
    );

    let what = "after reordering the roots to c, b, a";
    let mut doc = read_doc();
    apply(
        &mut doc,
        what,
        ReorderElements::roots(["c", "b", "a"]).into(),
    );
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert_written_in_order(
        COMPAT_003,
        what,
        &text,
        &["xmi:id=\"c\"", "<xmi:foo", "xmi:id=\"b\"", "xmi:id=\"a\""],
    );

    let what = "after creating the root d";
    let mut doc = read_doc();
    apply(
        &mut doc,
        what,
        CreateArgumentPackage::root(LangString::new("D"))
            .with_id("d")
            .into(),
    );
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert_written_in_order(
        COMPAT_003,
        what,
        &text,
        &[
            "xmi:id=\"a\"",
            "<xmi:foo",
            "xmi:id=\"b\"",
            "xmi:id=\"c\"",
            "xmi:id=\"d\"",
        ],
    );
}

/// An id the document's own preserved content holds stays in use when the
/// last reference that names it goes: removing the reference frees no id
/// the document still writes (ADR 0035 D3).
#[test]
fn lib_compat_003_an_id_the_document_preserves_stays_in_use_after_its_last_reference_goes() {
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <xmi:foo xmi:id=\"x\"/>\
         <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"P\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\" metaClaim=\"x\">\
         <name content=\"C\"/></argumentElement>\
         </sacm:ArgumentPackage>\
         </xmi:XMI>"
    );
    let what = "xmi:foo with the id x, and the metaClaim of c naming x";
    let mut doc = tolerant(COMPAT_003, what, &input).into_document();
    assert!(
        doc.is_id_in_use("x") && !doc.contains("x"),
        "{COMPAT_003}: setup: x is not an id in use that identifies no element"
    );
    assert_eq!(
        doc.referrers("x").len(),
        1,
        "{COMPAT_003}: setup: the metaClaim of c does not name x"
    );

    if let Err(error) = edit::apply(&mut doc, SetReferences::clear("c", ReferenceEnd::MetaClaim)) {
        panic!("{COMPAT_003}: clearing the metaClaim of c was refused: {error:?}");
    }
    assert!(
        doc.referrers("x").is_empty(),
        "{COMPAT_003}: setup: a reference still names x after the clear"
    );
    assert!(
        doc.is_id_in_use("x"),
        "{COMPAT_003}: x is not in use once its last reference goes, though the document's \
         preserved content still holds it"
    );
    let create = CreateClaim::new("p", LangString::new("D")).with_id("x");
    match edit::apply(&mut doc, create) {
        Err(EditError::DuplicateId { .. }) => {}
        other => panic!(
            "{COMPAT_003}: a create with the id x, which the document's preserved content \
             holds, is not refused as a duplicate id: {other:?}"
        ),
    }
    let text = write_tolerant(COMPAT_003, "after the clear", &doc);
    assert_eq!(
        text.matches("xmi:id=\"x\"").count(),
        1,
        "{COMPAT_003}: the tolerant write does not hold exactly one xmi:id=\"x\"\n{text}"
    );
}

/// Document-level preserved content that differs, or is on one side only,
/// is one `Difference::DocumentPreservedContent`, about no element.
#[test]
fn lib_compat_003_document_preserved_content_is_one_difference() {
    let read_doc = |what: &str, input: &str| tolerant(COMPAT_003, what, input).into_document();
    let one = read_doc("v:w=\"1\"", &wrapper(" v:w=\"1\"", ""));
    let two = read_doc("v:w=\"2\"", &wrapper(" v:w=\"2\"", ""));
    let none = read_doc("no wrapper content", &wrapper("", ""));
    assert!(
        !none.has_preserved_content() && one.has_preserved_content(),
        "{COMPAT_003}: has_preserved_content is not false for a clean read and true for one \
         with wrapper content"
    );
    assert_eq!(
        semantic_compare(&one, &one.clone()),
        [],
        "{COMPAT_003}: a document differs from its clone"
    );
    for (what, left, right) in [
        ("values that differ", &one, &two),
        ("content on the left only", &one, &none),
        ("content on the right only", &none, &two),
    ] {
        let differences = semantic_compare(left, right);
        assert_eq!(
            differences,
            [Difference::DocumentPreservedContent],
            "{COMPAT_003}: {what}: not one DocumentPreservedContent"
        );
        assert!(left != right, "{COMPAT_003}: {what}: the documents are ==");
        let difference = &differences[0];
        assert_eq!(
            difference.element_id(),
            None,
            "{COMPAT_003}: {what}: the difference names an element"
        );
        let shown = difference.to_string();
        assert!(
            !shown.is_empty() && !shown.contains('\n'),
            "{COMPAT_003}: {what}: the Display is not one line: {shown:?}"
        );
    }
    // Moving the content among the roots is a difference too.
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <sacm:ArgumentPackage xmi:id=\"a\"><name content=\"A\"/></sacm:ArgumentPackage>\
         <xmi:foo/>\
         <sacm:ArgumentPackage xmi:id=\"b\"><name content=\"B\"/></sacm:ArgumentPackage>\
         </xmi:XMI>"
    );
    let before = read_doc("a, D, b", &input);
    let moved = read_doc(
        "a, b, D",
        &input.replace(
            "<xmi:foo/><sacm:ArgumentPackage xmi:id=\"b\"><name content=\"B\"/></sacm:ArgumentPackage>",
            "<sacm:ArgumentPackage xmi:id=\"b\"><name content=\"B\"/></sacm:ArgumentPackage><xmi:foo/>",
        ),
    );
    assert_eq!(
        semantic_compare(&before, &moved),
        [Difference::DocumentPreservedContent],
        "{COMPAT_003}: content moved among the roots is not one DocumentPreservedContent"
    );
}

/// With every root deleted, a document whose preserved content outside its
/// elements is only XMI metadata, text or attributes of `xmi:XMI` holds no
/// SACM package, so both writes are
/// `NoRoot` (an `xmi:XMI` holding no package is `NoPackage` on read). Since
/// slice 0067 every package kind is read as a root, so no root is kept as
/// document content (ADR 0035 amendment 1).
#[test]
fn lib_compat_003_deleting_every_root_beside_document_level_content_is_no_root() {
    // XMI metadata, text and an attribute of the wrapper each hold no root.
    for (what, input) in [
        (
            "xmi:foo beside the one root p, p deleted",
            wrapper("", "<xmi:foo/>"),
        ),
        ("text beside the one root p, p deleted", wrapper("", "note")),
        (
            "a vendor attribute on the wrapper of the one root p, p deleted",
            wrapper(" v:w=\"1\"", ""),
        ),
    ] {
        let mut doc = tolerant(COMPAT_003, what, &input).into_document();
        if let Err(error) = edit::apply(&mut doc, DeleteElement::new("p")) {
            panic!("{COMPAT_003}: {what}: setup: the delete was refused: {error:?}");
        }
        assert!(
            doc.roots().next().is_none() && doc.has_preserved_content(),
            "{COMPAT_003}: {what}: setup: no root is left and the wrapper's content is"
        );
        for mode in [Mode::Strict, Mode::Tolerant] {
            assert_eq!(
                write(&doc, mode),
                Err(WriteError::NoRoot),
                "{COMPAT_003}: {what}: a {mode:?} write is not NoRoot"
            );
        }
    }
}

/// A kept `xmi:id` of `xmi:XMI` is in the document's id space: a root that
/// repeats it is `DuplicateId`, and an edit cannot take it. Since slice 0073a
/// a strict read reads it as XMI metadata, with no diagnostic
/// (SACM23-XMI-019, ADR 0042 D5); until then it refused it as not read yet.
#[test]
fn lib_compat_003_a_wrapper_id_is_in_the_id_space() {
    let what = "xmi:id=\"w\" on the wrapper";
    let input = wrapper(" xmi:id=\"w\"", "");
    match read(Mode::Strict, &input) {
        Ok(output) => assert!(
            output.diagnostics().is_empty(),
            "{COMPAT_003}: {what}: a strict read gives {:?}",
            output.diagnostics()
        ),
        Err(error) => panic!("{COMPAT_003}: {what}: a strict read refuses it: {error:?}"),
    }
    let mut doc = tolerant(COMPAT_003, what, &input).into_document();
    let answer = edit::apply(
        &mut doc,
        CreateClaim::new("p", LangString::new("C")).with_id("w"),
    );
    assert!(
        matches!(&answer, Err(EditError::DuplicateId { id, .. }) if id.as_str() == "w"),
        "{COMPAT_003}: {what}: with_id(\"w\") is not DuplicateId: {answer:?}"
    );

    let what = "a wrapper xmi:id that the root repeats";
    match read(Mode::Tolerant, &wrapper(" xmi:id=\"p\"", "")) {
        Err(error) => assert_eq!(
            error.code(),
            Code::ID_DUPLICATE,
            "{COMPAT_003}: {what}: not DuplicateId: {error:?}"
        ),
        Ok(output) => panic!(
            "{COMPAT_003}: {what}: a tolerant read returned a document, with {:?}",
            output.diagnostics()
        ),
    }
}

/// An empty `xmi:id` on `xmi:XMI` identifies nothing: a tolerant read keeps
/// it as written, outside the id space, with one SACM-ID-002 Warning
/// affecting no element. Since slice 0073a it is kept as the document's XMI
/// metadata, not as preserved content, and gives no SACM-XMI-014 beside its
/// SACM-ID-002 (SACM23-XMI-019, ADR 0042 D2, D5).
#[test]
fn lib_compat_003_an_empty_wrapper_id_is_id_002() {
    let what = "xmi:id=\"\" on the wrapper";
    let output = tolerant(COMPAT_003, what, &wrapper(" xmi:id=\"\"", ""));
    let found: Vec<(Code, Severity, usize, &str)> = output
        .diagnostics()
        .iter()
        .map(|found| {
            (
                found.code(),
                found.severity(),
                found.affected().len(),
                found.template(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [(
            Code::ID_INVALID,
            Severity::Warning,
            0,
            "SACM-ID-002/empty-id-of-xmi-element"
        )],
        "{COMPAT_003}: {what}: not one SACM-ID-002 affecting no element"
    );
    let doc = output.into_document();
    assert!(
        !doc.has_preserved_content(),
        "{COMPAT_003}: {what}: the empty id is held as preserved content, not as metadata"
    );
    let text = assert_round_trips(COMPAT_003, what, &doc);
    assert!(
        text.lines()
            .any(|line| line.starts_with("<xmi:XMI ") && line.contains("xmi:id=\"\"")),
        "{COMPAT_003}: {what}: the empty id is not written back on the wrapper\n{text}"
    );
}

/// The `xmi:id` of document-level content stays in the id space when an
/// element is deleted: the delete frees only what the element owned.
#[test]
fn lib_compat_003_a_document_level_id_stays_in_the_id_space_after_a_delete() {
    let what = "xmi:foo xmi:id=\"d\" beside a package holding c1, c1 deleted";
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <xmi:foo xmi:id=\"d\"/>{}</xmi:XMI>",
        package(&claim("c1", "", ""))
    );
    let mut doc = tolerant(COMPAT_003, what, &input).into_document();
    if let Err(error) = edit::apply(&mut doc, DeleteElement::new("c1")) {
        panic!("{COMPAT_003}: {what}: setup: the delete was refused: {error:?}");
    }
    let answer = edit::apply(
        &mut doc,
        CreateClaim::new("p", LangString::new("C")).with_id("d"),
    );
    assert!(
        matches!(&answer, Err(EditError::DuplicateId { id, .. }) if id.as_str() == "d"),
        "{COMPAT_003}: {what}: with_id(\"d\") is not DuplicateId: {answer:?}"
    );
}
