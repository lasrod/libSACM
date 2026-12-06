//! Tests that generated ids skip the ids XMI metadata names (LIB-COMPAT-026;
//! XMI 2.5.1 XMI.xsd, complexTypes `Difference`, `Add` and `Replace`:
//! `target`, `container`, `addition` and `replacement` are `xsd:IDREFS`;
//! §7.5.6, §7.12.4; ADR 0026 "Generated ids skip referenced ids"; ADR 0036
//! D2; ADR 0042 D5, D6).
//!
//! A reference in XMI metadata may name an id no element carries. The reader,
//! edits and copies skip each such id, as they skip the id any other
//! reference names, so that a generated id never makes a dangling metadata
//! reference resolve, and a strict write that refuses it (SACM-REF-001) keeps
//! refusing it after any edit. Each token of an attribute in no namespace
//! named `target`, `container`, `addition` or `replacement` counts, wherever
//! it stands outside a Difference's `target` child (SACM23-XMI-031); an
//! attribute in another namespace, `extender` and `extenderID` do not.
//!
//! The cases are those of the design brief: T1-T14 are typed IDREFS of
//! XMI.xsd, C1 and C2 are controls an earlier row already decides, N1-N4 are
//! reserved by name only, and X1, X3 and X5 reserve nothing. Inputs end lines
//! with LF only.

use sacm::diagnostic::{ArgumentValue, Diagnostic, Severity};
use sacm::edit::{self, CopyElements, CreateClaim, DeleteElement, EditError, MoveElement};
use sacm::model::{Document, ElementKind, LangString, SacmElement};
use sacm::xmi::{self, Mode, ReadError, ReadOptions, ReadOutput, WriteError, WriteOptions};

const ROW: &str = "LIB-COMPAT-026";

/// Both modes, strict first.
const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";
const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";

/// The XMI namespace EMF writes, which no XMI version's is (ADR 0044 D1).
const EMF_NS: &str = "http://www.omg.org/XMI";

/// The fixture of the design brief and its tolerant output after `CreateClaim`.
const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/sacm23/xmi/metadata-idrefs-reserved.sacm.xmi"
);
const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/compat/golden/metadata-idrefs-reserved.golden.sacm.xmi"
);

/// The id the cases' metadata names and no element carries: the first id the
/// edit scheme gives a Claim.
const RESERVED: &str = "claim_1";

/// A Claim without an `xmi:id`, which a read gives a generated id.
const ID_LESS: &str =
    "<argumentElement xmi:type=\"sacm:Claim\"><name content=\"Id-less\"/></argumentElement>";

// --- Cases -----------------------------------------------------------------------

/// Where a case's metadata stands.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// Under `xmi:XMI`, before the root `p`.
    Xmi,
    /// In the body of the Claim `c1`, after its name.
    Body,
    /// In the `name` of the Claim `c1`.
    Name,
}

/// A case of the design brief: its label, the metadata and where it stands,
/// and, for one a strict write checks, the dangling reference it refuses:
/// the attribute and the element as written.
#[derive(Clone, Copy, Debug)]
struct Case {
    label: &'static str,
    place: Place,
    metadata: &'static str,
    dangling: Option<(&'static str, &'static str)>,
}

const fn typed(
    label: &'static str,
    place: Place,
    metadata: &'static str,
    attribute: &'static str,
    element: &'static str,
) -> Case {
    Case {
        label,
        place,
        metadata,
        dangling: Some((attribute, element)),
    }
}

const fn by_name(label: &'static str, metadata: &'static str) -> Case {
    Case {
        label,
        place: Place::Xmi,
        metadata,
        dangling: None,
    }
}

/// T1-T14, the IDREFS attributes XMI.xsd gives a Difference, an Add, a Replace
/// or a Delete, wherever they stand; then the controls C1 (`target`) and C2
/// (`xmi:idref`), which an earlier row already reserves.
const TYPED: [Case; 16] = [
    typed(
        "T1",
        Place::Xmi,
        "<xmi:Difference container=\"claim_1\"/>",
        "container",
        "xmi:Difference",
    ),
    typed(
        "T2",
        Place::Xmi,
        "<xmi:difference container=\"claim_1\"/>",
        "container",
        "xmi:difference",
    ),
    typed(
        "T3",
        Place::Xmi,
        "<xmi:Delete container=\"claim_1\"/>",
        "container",
        "xmi:Delete",
    ),
    typed(
        "T4",
        Place::Xmi,
        "<xmi:Add addition=\"claim_1\"/>",
        "addition",
        "xmi:Add",
    ),
    typed(
        "T5",
        Place::Xmi,
        "<xmi:Add container=\"claim_1\"/>",
        "container",
        "xmi:Add",
    ),
    typed(
        "T6",
        Place::Xmi,
        "<xmi:Replace replacement=\"claim_1\"/>",
        "replacement",
        "xmi:Replace",
    ),
    typed(
        "T7",
        Place::Xmi,
        "<xmi:Replace container=\"claim_1\"/>",
        "container",
        "xmi:Replace",
    ),
    typed(
        "T8",
        Place::Xmi,
        "<xmi:Difference><difference container=\"claim_1\"/></xmi:Difference>",
        "container",
        "difference",
    ),
    typed(
        "T9",
        Place::Xmi,
        "<xmi:Difference><container container=\"claim_1\"/></xmi:Difference>",
        "container",
        "container",
    ),
    typed(
        "T10",
        Place::Xmi,
        "<xmi:Extension><xmi:Add addition=\"claim_1\"/></xmi:Extension>",
        "addition",
        "xmi:Add",
    ),
    typed(
        "T11",
        Place::Xmi,
        "<xmi:Documentation><xmi:Extension><xmi:Replace replacement=\"claim_1\"/>\
         </xmi:Extension></xmi:Documentation>",
        "replacement",
        "xmi:Replace",
    ),
    typed(
        "T12",
        Place::Body,
        "<xmi:Extension><xmi:Add addition=\"claim_1\"/></xmi:Extension>",
        "addition",
        "xmi:Add",
    ),
    typed(
        "T13",
        Place::Name,
        "<xmi:Extension><xmi:Difference container=\"claim_1\"/></xmi:Extension>",
        "container",
        "xmi:Difference",
    ),
    typed(
        "T14",
        Place::Xmi,
        "<xmi:Add addition=\" p&#9;claim_1 \"/>",
        "addition",
        "xmi:Add",
    ),
    typed(
        "C1",
        Place::Xmi,
        "<xmi:Difference target=\"claim_1\"/>",
        "target",
        "xmi:Difference",
    ),
    typed(
        "C2",
        Place::Xmi,
        "<xmi:Extension xmi:idref=\"claim_1\"/>",
        "xmi:idref",
        "xmi:Extension",
    ),
];

/// N1-N3: attributes so named where XMI.xsd does not type them, which reserve
/// by name only and a strict write never checks.
const NAMED: [Case; 3] = [
    by_name(
        "N1",
        "<xmi:Difference addition=\"claim_1\" replacement=\"claim_1\"/>",
    ),
    by_name(
        "N2",
        "<xmi:Extension><v container=\"claim_1\"/></xmi:Extension>",
    ),
    by_name(
        "N3",
        "<xmi:Extension><v><xmi:Add addition=\"claim_1\"/></v></xmi:Extension>",
    ),
];

/// X1, X3 and X5: what no IDREF name holds, which reserves nothing.
const NOTHING: [Case; 3] = [
    by_name(
        "X1",
        "<xmi:Extension extender=\"claim_1\" extenderID=\"claim_1\"/>",
    ),
    by_name(
        "X3",
        "<xmi:Difference><target container=\"claim_1\" addition=\"claim_1\" \
         replacement=\"claim_1\"/></xmi:Difference>",
    ),
    by_name(
        "X5",
        "<xmi:Add xmlns:v=\"urn:example:v\" v:addition=\"claim_1\" v:container=\"claim_1\"/>",
    ),
];

// --- Inputs ----------------------------------------------------------------------

fn file(path: &str) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{ROW}: setup: cannot read {path}: {error}"))
}

/// A Claim `id` named `id`, holding `body` after its name.
fn claim(id: &str, body: &str) -> String {
    format!(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"{id}\">\
         <name content=\"{id}\"/>{body}</argumentElement>"
    )
}

/// An `xmi:XMI` in the XMI namespace `xmi_ns` holding `before`, then the root
/// ArgumentPackage `p`, which holds `in_p` after its name.
fn document_in(xmi_ns: &str, before: &str, in_p: &str) -> String {
    format!(
        "<xmi:XMI xmlns:xmi=\"{xmi_ns}\" xmlns:sacm=\"{SACM_NS}\">{before}\
         <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/>{in_p}</sacm:ArgumentPackage>\
         </xmi:XMI>"
    )
}

/// [`document_in`] the XMI 2.5.1 namespace.
fn document(before: &str, in_p: &str) -> String {
    document_in(XMI_NS, before, in_p)
}

/// The document of `case`: its metadata where it stands, `p` holding the
/// Claim `c1`, then, when `id_less` is true, [`ID_LESS`].
fn case_document(case: &Case, id_less: bool) -> String {
    let (before, name, body) = match case.place {
        Place::Xmi => (case.metadata, "", ""),
        Place::Body => ("", "", case.metadata),
        Place::Name => ("", case.metadata, ""),
    };
    let c1 = format!(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\">\
         <name content=\"c1\">{name}</name>{body}</argumentElement>"
    );
    let id_less = if id_less { ID_LESS } else { "" };
    document(before, &format!("{c1}{id_less}"))
}

/// Whether the metadata of `case` is held by `c1`.
fn held_by_c1(case: &Case) -> bool {
    !matches!(case.place, Place::Xmi)
}

// --- Reading, writing and editing -------------------------------------------------

fn read(mode: Mode, input: &str) -> Result<ReadOutput, ReadError> {
    xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode))
}

/// Reads `input` in `mode`, which must return a document.
fn read_ok(what: &str, mode: Mode, input: &str) -> ReadOutput {
    match read(mode, input) {
        Ok(output) => output,
        Err(error) => {
            panic!("{ROW}: {what}: a {mode:?} read refused it: {error:?} ({error})\n{input}")
        }
    }
}

fn write(doc: &Document, mode: Mode) -> Result<String, WriteError> {
    xmi::write(doc, &WriteOptions::default().with_mode(mode))
}

/// `doc` written in `mode`, which must succeed.
fn written(what: &str, doc: &Document, mode: Mode) -> String {
    match write(doc, mode) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: a {mode:?} write refused it: {error:?} ({error})"),
    }
}

/// The diagnostics of the strict write refusal of `doc`, which must be
/// `WriteError::Invalid`.
fn invalid_diagnostics(what: &str, doc: &Document) -> Vec<Diagnostic> {
    match write(doc, Mode::Strict) {
        Err(error @ WriteError::Invalid { .. }) => error.diagnostics().to_vec(),
        Err(error) => panic!("{ROW}: {what}: the strict write is not Invalid: {error:?}"),
        Ok(text) => panic!("{ROW}: {what}: the strict write writes it:\n{text}"),
    }
}

/// Applies `operation` to `doc`, which must succeed.
fn apply(what: &str, doc: &mut Document, operation: impl Into<edit::Operation>) -> edit::Mutation {
    match edit::apply(doc, operation) {
        Ok(mutation) => mutation,
        Err(error) => panic!("{ROW}: {what}: the edit was refused: {error:?} ({error})"),
    }
}

/// The ids `mutation` created, as text.
fn created(mutation: &edit::Mutation) -> Vec<String> {
    mutation
        .created_ids()
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

/// The ids a `CreateClaim` in `p` of `doc` creates.
fn create_claim(what: &str, doc: &mut Document) -> Vec<String> {
    created(&apply(
        what,
        doc,
        CreateClaim::new("p", LangString::new("Added")),
    ))
}

/// `CopyElements::new(source, elements, "p")`, which must succeed.
fn copy_into_p(what: &str, source: &Document, elements: &[&str]) -> CopyElements {
    CopyElements::new(source, elements.iter().copied(), "p").unwrap_or_else(|error| {
        panic!("{ROW}: {what}: CopyElements::new refused {elements:?}: {error:?}")
    })
}

/// The source of a copy: the root `p` holding the Claim `claim_1`.
fn copy_source() -> Document {
    read_ok(
        "the copy source",
        Mode::Strict,
        &document("", &claim(RESERVED, "")),
    )
    .into_document()
}

/// The ids of the Claims of `doc` other than `c1`, in document order.
fn other_claims(doc: &Document) -> Vec<&str> {
    doc.elements()
        .filter(|found| found.kind() == ElementKind::Claim && found.id().as_str() != "c1")
        .map(|found: SacmElement<'_>| found.id().as_str())
        .collect()
}

/// The affected ids of each SACM-XMI-004 of `output`, in order.
fn missing_id_affected(output: &ReadOutput) -> Vec<Vec<String>> {
    output
        .diagnostics()
        .iter()
        .filter(|found| found.code().as_str() == "SACM-XMI-004")
        .map(affected)
        .collect()
}

fn affected(found: &Diagnostic) -> Vec<String> {
    found
        .affected()
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

/// The text of the argument `name` of `found`.
fn argument(found: &Diagnostic, name: &str) -> String {
    found
        .arguments()
        .iter()
        .find(|argument| argument.name() == name)
        .map_or_else(String::new, |argument| match argument.value() {
            ArgumentValue::Text(text) => text.clone(),
            other => format!("{other:?}"),
        })
}

/// A SACM-REF-001 `metadata-dangling` as the test compares it: the
/// attribute, the element, the target and the affected ids.
type Dangling = (String, String, String, Vec<String>);

fn dangling(attribute: &str, element: &str, target: &str, affected: &[&str]) -> Dangling {
    (
        attribute.to_owned(),
        element.to_owned(),
        target.to_owned(),
        affected.iter().map(|id| (*id).to_owned()).collect(),
    )
}

/// The strict write refusal of `doc`, each diagnostic as a [`Dangling`],
/// sorted; any diagnostic other than an Error SACM-REF-001
/// `metadata-dangling` fails the test.
fn strict_refusal(what: &str, doc: &Document) -> Vec<Dangling> {
    let found = invalid_diagnostics(what, doc);
    let mut out: Vec<Dangling> = found
        .iter()
        .map(|found| {
            assert_eq!(
                (found.code().as_str(), found.severity(), found.template()),
                (
                    "SACM-REF-001",
                    Severity::Error,
                    "SACM-REF-001/metadata-dangling"
                ),
                "{ROW}: {what}: the strict write gives another diagnostic: {found:?}"
            );
            (
                argument(found, "attribute"),
                argument(found, "element"),
                argument(found, "target"),
                affected(found),
            )
        })
        .collect();
    out.sort();
    out
}

/// The one dangling reference to [`RESERVED`] the strict write of the
/// document of `case` refuses.
fn expected_refusal(case: &Case) -> Vec<Dangling> {
    let Some((attribute, element)) = case.dangling else {
        return Vec::new();
    };
    let affected: &[&str] = if held_by_c1(case) {
        &["c1", RESERVED]
    } else {
        &[RESERVED]
    };
    vec![dangling(attribute, element, RESERVED, affected)]
}

// --- 1. The fixture's id-less Claim --------------------------------------------------

#[test]
fn lib_compat_026_the_fixture_reads_its_id_less_claim_as_claim_4_in_both_modes() {
    let input = file(FIXTURE);
    for mode in MODES {
        let what = format!("the fixture, read {mode:?}");
        let output = read_ok(&what, mode, &input);
        let found: Vec<(&str, Severity, Vec<String>)> = output
            .diagnostics()
            .iter()
            .map(|found| (found.code().as_str(), found.severity(), affected(found)))
            .collect();
        assert_eq!(
            found,
            [("SACM-XMI-004", Severity::Info, vec!["claim_4".to_owned()])],
            "{ROW}: {what}: not exactly one Info SACM-XMI-004 for claim_4"
        );
        let doc = output.document();
        let claims: Vec<&str> = doc
            .elements()
            .filter(|found| found.kind() == ElementKind::Claim)
            .map(|found| found.id().as_str())
            .collect();
        assert_eq!(
            claims,
            ["c1", "claim_4"],
            "{ROW}: {what}: the Claims are not c1 and claim_4"
        );
        let id_less = doc.get("claim_4").map(|found| {
            (
                found.name().and_then(LangString::content),
                found.parent().map(|parent| parent.id().as_str()),
            )
        });
        assert_eq!(
            id_less,
            Some((Some("Read"), Some("p"))),
            "{ROW}: {what}: claim_4 is not the Claim \"Read\" in p"
        );
        for id in ["claim_1", "claim_2", "claim_3", "claim_5", "other"] {
            assert!(
                !doc.contains(id),
                "{ROW}: {what}: an element was given {id}, which the metadata names"
            );
        }
    }
}

// --- 2. The fixture after CreateClaim ------------------------------------------------

#[test]
fn lib_compat_026_the_fixture_after_create_claim_gives_claim_6_writes_the_golden_output_and_still_refuses_strictly()
 {
    let input = file(FIXTURE);
    let golden = file(GOLDEN);
    let expected = {
        let mut expected = vec![
            dangling("addition", "xmi:Add", "claim_5", &["c1", "claim_5"]),
            dangling("addition", "xmi:Add", "other", &["c1", "other"]),
            dangling("container", "xmi:Difference", "claim_1", &["claim_1"]),
            dangling("addition", "xmi:Add", "claim_2", &["claim_2"]),
            dangling("replacement", "xmi:Replace", "claim_3", &["claim_3"]),
        ];
        expected.sort();
        expected
    };
    for mode in MODES {
        let what = format!("the fixture, read {mode:?}");
        let mut doc = read_ok(&what, mode, &input).into_document();
        assert_eq!(
            strict_refusal(&what, &doc),
            expected,
            "{ROW}: {what}: the strict write before the edit does not refuse the five dangling \
             tokens"
        );
        let what = format!("the fixture, read {mode:?}, after CreateClaim");
        assert_eq!(
            create_claim(&what, &mut doc),
            ["claim_6"],
            "{ROW}: {what}: CreateClaim does not create claim_6"
        );
        assert_eq!(
            written(&what, &doc, Mode::Tolerant),
            golden,
            "{ROW}: {what}: the tolerant write is not the golden output"
        );
        assert_eq!(
            strict_refusal(&what, &doc),
            expected,
            "{ROW}: {what}: the strict write after the edit does not refuse the five dangling \
             tokens"
        );
    }
}

// --- 3. The reader's generated id ----------------------------------------------------

#[test]
fn lib_compat_026_each_metadata_idref_steers_the_readers_generated_id() {
    let mut wrong = Vec::new();
    let mut checked = 0;
    for case in TYPED.iter().chain(&NAMED) {
        let input = case_document(case, true);
        for mode in MODES {
            let what = format!("{} {}, read {mode:?}", case.label, case.metadata);
            let output = read_ok(&what, mode, &input);
            let claims = other_claims(output.document());
            let reported = missing_id_affected(&output);
            if claims != ["claim_2"] || reported != [vec!["claim_2".to_owned()]] {
                wrong.push(format!(
                    "{what}: the id-less Claim is {claims:?}, SACM-XMI-004 affects {reported:?}"
                ));
            }
            checked += 1;
        }
    }
    // N4: an EMF document, whose xmi:Add is preserved content; tolerant only.
    let input = document_in(
        EMF_NS,
        "<xmi:Add addition=\"claim_1\"/>",
        &format!("{}{ID_LESS}", claim("c1", "")),
    );
    let what = "N4 <xmi:Add addition=\"claim_1\"/> in an EMF document, read Tolerant";
    let output = read_ok(what, Mode::Tolerant, &input);
    let claims = other_claims(output.document());
    if claims != ["claim_2"] {
        wrong.push(format!("{what}: the id-less Claim is {claims:?}"));
    }
    checked += 1;
    assert_eq!(
        checked,
        (16 + 3) * 2 + 1,
        "{ROW}: every case and mode is checked"
    );
    assert!(
        wrong.is_empty(),
        "{ROW}: the id-less Claim is not claim_2 beside metadata naming claim_1:\n{}",
        wrong.join("\n")
    );
}

// --- 4. An edit's generated id --------------------------------------------------------

#[test]
fn lib_compat_026_an_edits_generated_id_skips_a_metadata_idref_and_the_strict_write_still_refuses()
{
    let mut wrong = Vec::new();
    for case in &TYPED {
        let what = format!("{} {}", case.label, case.metadata);
        let mut doc = read_ok(&what, Mode::Strict, &case_document(case, false)).into_document();
        let expected = expected_refusal(case);
        let before = strict_refusal(&what, &doc);
        assert_eq!(
            before, expected,
            "{ROW}: {what}: the strict write before the edit does not refuse the one dangling \
             {RESERVED}"
        );
        let ids = create_claim(&what, &mut doc);
        if ids != ["claim_2"] {
            wrong.push(format!("{what}: CreateClaim creates {ids:?}"));
            continue;
        }
        let after = strict_refusal(&format!("{what}, after CreateClaim"), &doc);
        if after != before {
            wrong.push(format!(
                "{what}: after CreateClaim the strict write refuses {after:?}, not {before:?}"
            ));
        }
    }
    for case in &NAMED {
        let what = format!("{} {}", case.label, case.metadata);
        let mut doc = read_ok(&what, Mode::Strict, &case_document(case, false)).into_document();
        let ids = create_claim(&what, &mut doc);
        if ids != ["claim_2"] {
            wrong.push(format!("{what}: CreateClaim creates {ids:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{ROW}: an edit's generated id is not claim_2 beside metadata naming claim_1, or the \
         strict write changed:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn lib_compat_026_an_emf_wrapper_xmi_idref_steers_an_edits_generated_id() {
    // An xmi:idref in EMF's XMI namespace on xmi:XMI, which a tolerant read
    // holds as XMI 2.5.1's (ADR 0044 D1); tolerant only.
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{EMF_NS}\" xmlns:sacm=\"{SACM_NS}\" xmi:idref=\"{RESERVED}\">\
         <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/></sacm:ArgumentPackage>\
         </xmi:XMI>"
    );
    let what = "an EMF xmi:XMI whose xmi:idref names claim_1, read Tolerant";
    let mut doc = read_ok(what, Mode::Tolerant, &input).into_document();
    let expected = vec![dangling("xmi:idref", "xmi:XMI", RESERVED, &[RESERVED])];
    assert_eq!(
        strict_refusal(what, &doc),
        expected,
        "{ROW}: {what}: the strict write before the edit does not refuse the one dangling \
         {RESERVED}"
    );
    assert_eq!(
        create_claim(what, &mut doc),
        ["claim_2"],
        "{ROW}: {what}: CreateClaim does not create claim_2"
    );
    let what = format!("{what}, after CreateClaim");
    assert_eq!(
        strict_refusal(&what, &doc),
        expected,
        "{ROW}: {what}: the strict write after the edit does not refuse the one dangling \
         {RESERVED}"
    );
}

// --- 5. A copy keeps no id metadata names ---------------------------------------------

#[test]
fn lib_compat_026_a_copy_keeps_no_id_a_metadata_idref_names() {
    let source = copy_source();
    for case in [&TYPED[0], &TYPED[3], &TYPED[5]] {
        let what = format!("{} {}: a copy of claim_1 into p", case.label, case.metadata);
        let mut doc = read_ok(&what, Mode::Strict, &case_document(case, false)).into_document();
        let mutation = apply(&what, &mut doc, copy_into_p(&what, &source, &[RESERVED]));
        assert_eq!(
            created(&mutation),
            ["claim_2"],
            "{ROW}: {what}: the copy is not given claim_2"
        );
        assert_eq!(
            strict_refusal(&what, &doc),
            expected_refusal(case),
            "{ROW}: {what}: the strict write after the copy does not refuse the dangling \
             {RESERVED}"
        );
    }
    // Control: with no metadata, the copy keeps its id.
    let what = "a copy of claim_1 into p, with no metadata";
    let mut doc = read_ok(what, Mode::Strict, &document("", &claim("c1", ""))).into_document();
    let mutation = apply(what, &mut doc, copy_into_p(what, &source, &[RESERVED]));
    assert_eq!(
        created(&mutation),
        [RESERVED],
        "{ROW}: {what}: the copy does not keep claim_1"
    );
}

// --- 6. A copy refuses metadata naming an id it changes --------------------------------

#[test]
fn lib_compat_026_a_copy_refuses_metadata_naming_a_copied_id_it_changes() {
    for (label, body) in [
        (
            "an xmi:Add's addition",
            "<xmi:Extension><xmi:Add addition=\"c2\"/></xmi:Extension>",
        ),
        (
            "an xmi:Replace's replacement",
            "<xmi:Extension><xmi:Replace replacement=\"c2\"/></xmi:Extension>",
        ),
        (
            "an xmi:Difference's container",
            "<xmi:Extension><xmi:Difference container=\"c2\"/></xmi:Extension>",
        ),
        (
            "control: an xmi:Extension's xmi:idref",
            "<xmi:Extension xmi:idref=\"c2\"/>",
        ),
    ] {
        let input = document("", &format!("{}{}", claim("c1", body), claim("c2", "")));
        let what = format!("c1 holding {label} naming c2: a copy of c1 and c2 into p");
        let mut doc = read_ok(&what, Mode::Strict, &input).into_document();
        let before = doc.clone();
        let copy = copy_into_p(&what, &before, &["c1", "c2"]);
        let answer = edit::apply(&mut doc, copy);
        assert!(
            matches!(&answer, Err(EditError::DuplicateId { id, .. }) if id.as_str() == "c2"),
            "{ROW}: {what}: the copy is not refused as DuplicateId c2: {answer:?}"
        );
        assert!(
            doc == before,
            "{ROW}: {what}: the refused copy changed the document"
        );
        let what = format!("c1 holding {label} naming c2: a copy of c1 alone into p");
        let mutation = apply(&what, &mut doc, copy_into_p(&what, &before, &["c1"]));
        assert_eq!(
            created(&mutation).len(),
            1,
            "{ROW}: {what}: the copy does not create one element"
        );
    }
}

// --- 7. A move keeps the reservation, a delete releases it ------------------------------

#[test]
fn lib_compat_026_a_move_keeps_the_reservation_and_a_delete_releases_it_with_the_metadata() {
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/>{}{}</sacm:ArgumentPackage>\
         <sacm:ArgumentPackage xmi:id=\"q\"><name content=\"q\"/></sacm:ArgumentPackage>\
         </xmi:XMI>",
        claim(
            "c1",
            "<xmi:Extension><xmi:Add addition=\"claim_1\"/></xmi:Extension>"
        ),
        claim("c2", "")
    );
    let source = copy_source();
    let mut doc = read_ok("p holding c1 and c2, and q", Mode::Strict, &input).into_document();

    let what = "after MoveElement c1 to q";
    apply(what, &mut doc, MoveElement::new("c1", "q"));
    assert_eq!(
        create_claim(what, &mut doc),
        ["claim_2"],
        "{ROW}: {what}: CreateClaim in p does not create claim_2"
    );
    assert_eq!(
        strict_refusal(what, &doc),
        [dangling("addition", "xmi:Add", RESERVED, &["c1", RESERVED])],
        "{ROW}: {what}: the strict write does not refuse the dangling {RESERVED} of c1"
    );

    let what = "after DeleteElement c2";
    apply(what, &mut doc, DeleteElement::new("c2"));
    let mutation = apply(what, &mut doc, copy_into_p(what, &source, &[RESERVED]));
    assert_eq!(
        created(&mutation),
        ["claim_3"],
        "{ROW}: {what}: a copy of claim_1 into p is not given claim_3"
    );

    let what = "after DeleteElement c1, which holds the metadata";
    apply(what, &mut doc, DeleteElement::new("c1"));
    let mutation = apply(what, &mut doc, copy_into_p(what, &source, &[RESERVED]));
    assert_eq!(
        created(&mutation),
        [RESERVED],
        "{ROW}: {what}: a copy of claim_1 into p does not keep claim_1"
    );
    written(what, &doc, Mode::Strict);
}

// --- 8. What reserves nothing ------------------------------------------------------------

#[test]
fn lib_compat_026_what_no_idref_name_holds_reserves_nothing() {
    let mut wrong = Vec::new();
    for case in &NOTHING {
        let input = case_document(case, true);
        for mode in MODES {
            let what = format!("{} {}, read {mode:?}", case.label, case.metadata);
            let output = read_ok(&what, mode, &input);
            let claims = other_claims(output.document());
            if claims != [RESERVED] {
                wrong.push(format!("{what}: the id-less Claim is {claims:?}"));
            }
        }
        let what = format!("{} {}", case.label, case.metadata);
        let mut doc = read_ok(&what, Mode::Strict, &case_document(case, false)).into_document();
        let ids = create_claim(&what, &mut doc);
        if ids != [RESERVED] {
            wrong.push(format!("{what}: CreateClaim creates {ids:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{ROW}: metadata that names claim_1 through no IDREF name reserved it:\n{}",
        wrong.join("\n")
    );
}
