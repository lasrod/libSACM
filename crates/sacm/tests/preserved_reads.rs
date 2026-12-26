//! Reading preserved content by value (slice 0127; issue #170; ADR 0044
//! amendment 3).
//!
//! XMI 2.5.1 §7.3.3 (p. 7): "Tools that rely on XMI are expected to store the
//! extension information and export it again to enable round trip
//! engineering, even though it is unlikely they will be able to process it
//! further." A tolerant read keeps what is not SACM 2.3 as preserved content
//! (ADR 0033); these views give it back, read-only and by value:
//!
//! - **LIB-API-031:** `SacmElement::preserved_attributes`, each a
//!   `PreservedAttribute`: namespace URI, local name, value as read.
//! - **LIB-API-032:** `PreservedElement`, an element kept whole: its name,
//!   `class()` (XMI 2.5.1 §7.6.3, §9.5.2 rule 2g), `id()`, attributes,
//!   children (`PreservedChild`) and holder.
//! - **LIB-API-033:** `SacmElement::preserved_children`,
//!   `Document::preserved_elements` and `Document::preserved_element`.
//! - **LIB-COMPAT-027:** the views in strict and tolerant mode.
//! - **LIB-EDIT-029:** the views follow edits, and reading them changes
//!   nothing.
//! - **LIB-RT-007:** the invariants on every fixture and fuzz input (the
//!   property is in `properties.rs`).
//! - **LIB-SEC-036:** a view of deeply nested content drops without
//!   recursion.
//! - **LIB-DOC-025:** the guide, the changelog and the docs show the views.
//!
//! Fixture F is `tests/data/compat/preserved-reads.xmi`; E1, K1, I1, H1 and S1
//! are inline. The golden values are the design brief's
//! (`target/slice-0127-design.md`).

#[path = "common/changelog.rs"]
mod changelog;
#[path = "common/preserved_views.rs"]
mod preserved_views;

use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use changelog::{Release, changelog_entry};
use preserved_views::{
    Attr, Class, Kept, Node, attr, dump, every_kept, held, invariants, kept, node,
};
use sacm::diagnostic::{Code, Severity};
use sacm::edit::{
    self, CreateArgumentPackage, CreateAssuranceCasePackage, CreateClaim, DeleteElement,
    DiscardPreservedContent, DiscardedChild, DiscardedContent, EditError, MoveElement, Operation,
    PackageDeletePolicy, ReferenceDeletePolicy,
};
use sacm::model::{
    AssertionDeclaration, ClassName, Document, ElementId, ElementKind, LangString,
    PreservedAttribute, PreservedChild, PreservedElement, SacmElement,
};
use sacm::xmi::{self, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const API_031: &str = "LIB-API-031";
const API_032: &str = "LIB-API-032";
const API_033: &str = "LIB-API-033";
const COMPAT_027: &str = "LIB-COMPAT-027";
const EDIT_029: &str = "LIB-EDIT-029";
const RT_007: &str = "LIB-RT-007";
const SEC_036: &str = "LIB-SEC-036";
const DOC_025: &str = "LIB-DOC-025";
const QA_005: &str = "LIB-QA-005";

/// XMI 2.5.1's namespace.
const XMI: &str = "http://www.omg.org/spec/XMI/20131001";
/// The XMI namespace EMF writes.
const EMF: &str = "http://www.omg.org/XMI";
/// XML Schema's instance namespace, of `xsi:type`.
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
/// The `xml` prefix's namespace.
const XML: &str = "http://www.w3.org/XML/1998/namespace";
/// SACM 2.3's namespace.
const SACM: &str = "http://www.omg.org/spec/SACM/20220301";
/// The application's profile, whose `Proposition` is declared a subclass of
/// Claim.
const PROFILE: &str = "urn:example:profile";
/// A vendor's namespace.
const VENDOR: &str = "urn:vendor";

/// Fixture F.
const FIXTURE_F: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/compat/preserved-reads.xmi"
);

/// Fixture F's package beside a read package that binds `p`, the prefix of
/// x1's type, to another namespace.
const REBOUND_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/compat/preserved-reads-rebound.xmi"
);

/// LIB-EDIT-016's fixture A: c1 keeps its subclass, the attributes `status`
/// and `v:colour`, the element `v:note` (id `n1`) and the text `stray`; c2's
/// metaClaim names n1.
const DISCARD_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/edit/discard-preserved.xmi"
);

/// E1: fixture F's content in the EMF dialect.
const E1: &str = r#"<sacm:ArgumentPackage xmi:version="2.0" xmlns:xmi="http://www.omg.org/XMI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:p="urn:example:profile" xmi:id="arguments">
  <name content="Arguments"/>
  <argumentElement xsi:type="p:Proposition" xmi:id="c1" open="true"><name content="C1"/></argumentElement>
  <argumentElement xsi:type="p:Situation" xmi:id="x1"><name content="X1"/></argumentElement>
  <argumentElement xsi:type="sacm:AssertedContext" xmi:id="r1" source="//@argumentElement.0" target="x1"><name content="R1"/></argumentElement>
</sacm:ArgumentPackage>"#;

/// K1: the class cases k1 to k12.
const K1: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:p="urn:example:profile" xmi:id="p0">
  <name content="P"/>
  <argumentElement xmi:type="p:Situation" xmi:id="k1"/>
  <argumentElement xmlns:q="urn:q" xsi:type="q:Thing" xmi:id="k2"/>
  <argumentElement xmi:type=" p:Situation&#10;" xmi:id="k3"/>
  <argumentElement xmi:type="sacm:Artifact" xmi:id="k4"/>
  <argumentElement xmi:type="p:Situation" xsi:type="p:Other" xmi:id="k5"/>
  <argumentElement xmi:type="Bare" xmi:id="k6"/>
  <argumentElement xmi:type="u:Thing" xmi:id="k7"/>
  <v:wrap xmlns:v="urn:vendor" xmlns:q="urn:q1" xmi:id="k8">
    <v:inner xsi:type="q:Thing" xmi:id="k9"/>
    <v:inner xmlns:q="urn:q2" xsi:type="q:Thing" xmi:id="k10"/>
    <v:inner xmlns="urn:dflt" xmi:type="Bare" xmi:id="k11"/>
    <v:deeper><v:inner xsi:type="q:Thing" xmi:id="k12"/></v:deeper>
  </v:wrap>
</sacm:ArgumentPackage>"#;

/// I1: the id cases.
const I1: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:emf="http://www.omg.org/XMI" xmlns:v="urn:vendor" xmi:id="p0">
  <name content="P"/>
  <v:a xmi:id="i1"/>
  <v:b emf:id="i2"/>
  <v:c xmi:id="i3" emf:id="i3e"/>
  <v:d xmi:id=""/>
  <v:e><v:f xmi:id="i4"/></v:e>
  <v:g><xmi:Extension><v:h xmi:id="i5"/><v:k emf:id="i6"/></xmi:Extension></v:g>
  <v:m><xmi:Difference><target xmi:id="i7"/></xmi:Difference></v:m>
</sacm:ArgumentPackage>"#;

/// H1: kept elements at three holders and beside the roots; strict refuses
/// it.
const H1: &str = r#"<xmi:XMI xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:v="urn:vendor">
  <sacm:ArgumentPackage xmi:id="p"><name content="P"/>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c"><name content="C"/><v:k2 xmi:id="k2"/>stray</argumentElement>
    <v:k1 xmi:id="k1"/>
  </sacm:ArgumentPackage>
  <xmi:foo xmi:id="f1"/>
  <sacm:ArgumentPackage xmi:id="q"><name content="Q"/><v:k3 xmi:id="k3"/></sacm:ArgumentPackage>
</xmi:XMI>"#;

/// S1: content both modes keep.
const S1: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor" xmi:id="p" v:colour="red"><name content="P"/><v:note xmi:id="n1">kept</v:note></sacm:ArgumentPackage>"#;

/// Ids that are in use but are no kept element's: a name's `xmi:id` (`pn`)
/// and an `xmi:Extension`'s, which is XMI metadata (`ext`); `k` is kept.
const METADATA_IDS: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor" xmi:id="p"><name xmi:id="pn" content="P"/><xmi:Extension xmi:id="ext" extender="t"/><v:kept xmi:id="k"/></sacm:ArgumentPackage>"#;

/// LIB-COMPAT-023's property 7 tolerant document, copied from
/// `properties.rs`: preserved content and XMI metadata at every level.
const TOLERANT_BOUND: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
     xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" xmlns:w=\"urn:w\" w:d=\"1\">\
     <sacm:AssuranceCasePackage xmi:id=\"acp\" xmlns:v=\"urn:v\" v:a=\"1\">\
     <name content=\"Case\"><xmi:Extension extender=\"t\"><e/></xmi:Extension></name>\
     <argumentPackage xmi:id=\"p\" xmlns:u=\"urn:u\" u:b=\"1\"><name content=\"P\"/>\
     <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name content=\"C\"/>\
     <foo><bar xmlns:x=\"urn:x\"/></foo>text</argumentElement><kept/></argumentPackage>\
     <artifactPackage xmi:id=\"a\"><name content=\"A\"/><xmi:Extension extender=\"u\"><f/>\
     </xmi:Extension></artifactPackage><terminologyPackage xmi:id=\"t\"><name content=\"T\"/>\
     <terminologyElement xmi:type=\"sacm:Term\" xmi:id=\"term\" value=\"v\"><name content=\"Term\"/>\
     </terminologyElement></terminologyPackage></sacm:AssuranceCasePackage>\
     <sacm:ArgumentPackage xmi:id=\"q\" xmlns:x=\"urn:x\" x:c=\"1\"><name content=\"Q\"/><y/>\
     </sacm:ArgumentPackage></xmi:XMI>";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Read options in `mode` with `p:Proposition` declared a subclass of Claim.
fn declared(mode: Mode) -> ReadOptions {
    ReadOptions::default()
        .with_mode(mode)
        .with_subclass(PROFILE, "Proposition", ElementKind::Claim)
}

/// Read options in `mode`, with no declaration.
fn plain(mode: Mode) -> ReadOptions {
    ReadOptions::default().with_mode(mode)
}

/// The read of `input` with `options`, which must succeed.
fn read(row: &str, what: &str, input: &str, options: &ReadOptions) -> ReadOutput {
    xmi::read(input.as_bytes(), options)
        .unwrap_or_else(|error| panic!("{row}: setup: {what} does not read: {error}"))
}

/// The document of `input` read with `options`.
fn document(row: &str, what: &str, input: &str, options: &ReadOptions) -> Document {
    read(row, what, input, options).into_document()
}

/// The text of a file.
fn text_of(row: &str, path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{row}: setup: cannot read {}: {error}", path.display()))
}

/// The text of fixture F.
fn fixture_f(row: &str) -> String {
    text_of(row, Path::new(FIXTURE_F))
}

/// Fixture F read in `mode` with the declaration.
fn doc_f(row: &str, mode: Mode) -> Document {
    document(row, "fixture F", &fixture_f(row), &declared(mode))
}

/// The discard fixture read tolerantly with the declaration.
fn doc_discard(row: &str) -> Document {
    let text = text_of(row, Path::new(DISCARD_FIXTURE));
    document(row, "the discard fixture", &text, &declared(Mode::Tolerant))
}

/// The element `id` of `doc`, which must be there.
fn element<'a>(row: &str, doc: &'a Document, id: &str) -> SacmElement<'a> {
    doc.get(id)
        .unwrap_or_else(|| panic!("{row}: setup: the document has no element {id:?}"))
}

/// The kept element `id` of `doc`, which must be found.
fn kept_element<'a>(row: &str, doc: &'a Document, id: &str) -> PreservedElement<'a> {
    doc.preserved_element(id)
        .unwrap_or_else(|| panic!("{row}: preserved_element({id:?}) is None"))
}

/// An expected attribute.
fn a(namespace: Option<&str>, name: &str, value: &str) -> Attr {
    (
        namespace.map(str::to_owned),
        name.to_owned(),
        value.to_owned(),
    )
}

/// An expected class.
fn c(namespace: &str, name: &str) -> Class {
    (namespace.to_owned(), name.to_owned())
}

/// An expected text child.
fn t(text: &str) -> Node {
    Node::Text(text.to_owned())
}

/// An expected kept element with no id, class, attribute or child.
fn k(namespace: Option<&str>, local_name: &str, holder: Option<&str>) -> Kept {
    Kept {
        namespace: namespace.map(str::to_owned),
        local_name: local_name.to_owned(),
        id: None,
        class: None,
        holder: holder.map(str::to_owned),
        attributes: Vec::new(),
        children: Vec::new(),
    }
}

/// Builders of expected kept elements.
trait Expect {
    fn with_id(self, id: &str) -> Self;
    fn with_class(self, namespace: &str, name: &str) -> Self;
    fn with_attributes(self, attributes: Vec<Attr>) -> Self;
    fn with_children(self, children: Vec<Node>) -> Self;
}

impl Expect for Kept {
    fn with_id(mut self, id: &str) -> Self {
        self.id = Some(id.to_owned());
        self
    }
    fn with_class(mut self, namespace: &str, name: &str) -> Self {
        self.class = Some(c(namespace, name));
        self
    }
    fn with_attributes(mut self, attributes: Vec<Attr>) -> Self {
        self.attributes = attributes;
        self
    }
    fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }
}

/// `element`'s preserved attributes as values.
fn attributes_of(element: SacmElement<'_>) -> Vec<Attr> {
    element.preserved_attributes().map(attr).collect()
}

/// `element`'s preserved children as values.
fn children_of(element: SacmElement<'_>) -> Vec<Node> {
    element
        .preserved_children()
        .map(|child| node(&child))
        .collect()
}

/// The ids of `elements`, `None` for one without.
fn ids_of(elements: &[Kept]) -> Vec<Option<&str>> {
    elements
        .iter()
        .map(|element| element.id.as_deref())
        .collect()
}

/// A diagnostic as compared: code, severity, template, affected ids and
/// location.
type Finding = (
    Code,
    Severity,
    &'static str,
    Vec<String>,
    Option<(u32, u32)>,
);

fn findings(output: &ReadOutput) -> Vec<Finding> {
    output
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code(),
                diagnostic.severity(),
                diagnostic.template(),
                diagnostic
                    .affected()
                    .iter()
                    .map(|id| id.as_str().to_owned())
                    .collect(),
                diagnostic
                    .location()
                    .map(|location| (location.line(), location.column())),
            )
        })
        .collect()
}

/// An expected SACM-XMI-003 finding.
fn kept_finding(
    severity: Severity,
    template: &'static str,
    affected: &str,
    at: (u32, u32),
) -> Finding {
    (
        Code::XMI_UNKNOWN_CONTENT,
        severity,
        template,
        vec![affected.to_owned()],
        Some(at),
    )
}

/// `doc` written tolerantly.
fn tolerant_write(row: &str, doc: &Document) -> String {
    xmi::write(doc, &WriteOptions::default().with_mode(Mode::Tolerant))
        .unwrap_or_else(|error| panic!("{row}: the tolerant write refuses: {error}"))
}

/// `text` with every run of white space made one space, so wrapped Markdown
/// compares with its one-line form.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `T` is `Clone`, `Send`, `Sync` and `Debug`.
fn assert_clone_send_sync_debug<T: Clone + Send + Sync + Debug>() {}

/// `T` is `Copy`, `Eq`, `Hash`, `Send`, `Sync` and `Debug`.
fn assert_copy_eq_hash_send_sync_debug<T: Copy + Eq + Hash + Send + Sync + Debug>() {}

/// Naming `<T as AmbiguousIfCopy<_>>::some_item` compiles only when `T` is not
/// `Copy`: for a `Copy` type both impls apply and the call is ambiguous.
trait AmbiguousIfCopy<A> {
    fn some_item() {}
}
impl<T> AmbiguousIfCopy<()> for T {}
/// The marker of the second impl.
struct IsCopy;
impl<T: Copy> AmbiguousIfCopy<IsCopy> for T {}

// ---------------------------------------------------------------------------
// LIB-API-031: an element's preserved attributes
// ---------------------------------------------------------------------------

#[test]
fn lib_api_031_an_element_s_preserved_attributes_are_its_kept_attributes_in_input_order() {
    let output = read(
        API_031,
        "fixture F",
        &fixture_f(API_031),
        &declared(Mode::Tolerant),
    );
    let warning = |template, affected, at| kept_finding(Severity::Warning, template, affected, at);
    assert_eq!(
        findings(&output),
        [
            warning("SACM-XMI-003/subclass-type-kept", "c1", (5, 20)),
            warning("SACM-XMI-003/attribute-kept", "c1", (5, 57)),
            warning("SACM-XMI-003/attribute-kept", "c1", (5, 69)),
            warning("SACM-XMI-003/element-kept", "arguments", (8, 3)),
        ],
        "{API_031}: setup: the tolerant read of fixture F"
    );
    let doc = output.into_document();
    let c1 = element(API_031, &doc, "c1");
    assert_eq!(
        attributes_of(c1),
        [a(None, "open", "true"), a(Some(VENDOR), "colour", "red")],
        "{API_031}: c1's preserved attributes"
    );
    let first = c1.preserved_attributes().next();
    assert_eq!(
        first.map(|attribute| (attribute.namespace(), attribute.name(), attribute.value())),
        Some((None, "open", "true")),
        "{API_031}: the accessors of c1's first preserved attribute"
    );
    for id in ["arguments", "r1"] {
        assert_eq!(
            attributes_of(element(API_031, &doc, id)),
            Vec::<Attr>::new(),
            "{API_031}: {id} keeps no attribute, yet yields some"
        );
    }
}

#[test]
fn lib_api_031_read_attributes_metadata_and_a_declared_subclass_never_appear() {
    // c1 is typed with the declared subclass; c2 is a sacm:Claim. Both carry
    // an xmi:id, XMI metadata, SACM features and a namespace declaration,
    // all of which the read reads. c3, the control, keeps one attribute.
    let input = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:p="urn:example:profile" xmi:id="p"><name content="P"/>
<argumentElement xmi:type="p:Proposition" xmi:id="c1" xmi:uuid="u1" xmi:label="L1" gid="g" isCitation="true" assertionDeclaration="assumed" xmlns:v="urn:vendor"><name content="C1"/></argumentElement>
<argumentElement xmi:type="sacm:Claim" xmi:id="c2" xmi:uuid="u2" xmi:label="L2" gid="g" isCitation="true" assertionDeclaration="assumed" xmlns:v="urn:vendor"><name content="C2"/></argumentElement>
<argumentElement xmi:type="sacm:Claim" xmi:id="c3" xmlns:v="urn:vendor" v:kept="1"><name content="C3"/></argumentElement>
</sacm:ArgumentPackage>"#;
    let doc = document(API_031, "the input", input, &declared(Mode::Tolerant));
    let c1 = element(API_031, &doc, "c1");
    assert_eq!(
        c1.subclass()
            .map(|class| (class.namespace().to_owned(), class.name().to_owned())),
        Some(c(PROFILE, "Proposition")),
        "{API_031}: setup: c1 is not read as the declared subclass"
    );
    assert_eq!(
        (c1.uuid(), c1.label(), c1.gid(), c1.is_citation()),
        (Some("u1"), Some("L1"), Some("g"), true),
        "{API_031}: setup: c1's metadata and features are not read"
    );
    assert_eq!(
        attributes_of(c1),
        Vec::<Attr>::new(),
        "{API_031}: the declared subclass's element yields attributes the read read"
    );
    let c2 = element(API_031, &doc, "c2");
    assert_eq!(
        attributes_of(c2),
        Vec::<Attr>::new(),
        "{API_031}: the sacm:Claim yields attributes the read read"
    );
    assert_eq!(
        children_of(c2),
        Vec::<Node>::new(),
        "{API_031}: the sacm:Claim yields preserved children"
    );
    assert!(
        !c2.has_preserved_content(),
        "{API_031}: the sacm:Claim holds preserved content"
    );
    assert_eq!(
        attributes_of(element(API_031, &doc, "c3")),
        [a(Some(VENDOR), "kept", "1")],
        "{API_031}: the control c3 does not yield its kept attribute"
    );
}

#[test]
fn lib_api_031_a_value_a_tolerant_read_could_not_read_is_given_as_written() {
    let input = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p"><name content="P"/><argumentElement xmi:type="sacm:Claim" xmi:id="c" assertionDeclaration="Assumed"><name content="C"/></argumentElement></sacm:ArgumentPackage>"#;
    let doc = document(API_031, "the input", input, &plain(Mode::Tolerant));
    let claim = element(API_031, &doc, "c");
    assert_eq!(
        claim.assertion_declaration(),
        Some(AssertionDeclaration::Asserted),
        "{API_031}: setup: the claim's declaration is not the default"
    );
    assert_eq!(
        attributes_of(claim),
        [a(None, "assertionDeclaration", "Assumed")],
        "{API_031}: the value the read could not read is not given as written"
    );
}

#[test]
fn lib_api_031_values_are_as_read_after_xml_normalisation() {
    let input = "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                 xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:v=\"urn:vendor\" \
                 xmi:id=\"p\"><name content=\"P\"/><argumentElement xmi:type=\"sacm:Claim\" \
                 xmi:id=\"c\" v:t=\"a&amp;b&#10;c&#9;d\" v:u=\"x\ny\"><name content=\"C\"/>\
                 </argumentElement></sacm:ArgumentPackage>";
    let doc = document(API_031, "the input", input, &plain(Mode::Tolerant));
    assert_eq!(
        attributes_of(element(API_031, &doc, "c")),
        [
            a(Some(VENDOR), "t", "a&b\nc\td"),
            a(Some(VENDOR), "u", "x y"),
        ],
        "{API_031}: the values are not as read after attribute-value normalisation"
    );
}

#[test]
fn lib_api_031_attributes_are_named_by_namespace_not_prefix() {
    let input = |prefix: &str| {
        format!(
            "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
             xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:{prefix}=\"urn:vendor\" \
             xmi:id=\"p\" {prefix}:colour=\"red\"><name content=\"P\"/></sacm:ArgumentPackage>"
        )
    };
    let v = document(API_031, "the v input", &input("v"), &plain(Mode::Tolerant));
    let w = document(API_031, "the w input", &input("w"), &plain(Mode::Tolerant));
    let from_v: Vec<PreservedAttribute<'_>> =
        element(API_031, &v, "p").preserved_attributes().collect();
    let from_w: Vec<PreservedAttribute<'_>> =
        element(API_031, &w, "p").preserved_attributes().collect();
    assert_eq!(
        from_v, from_w,
        "{API_031}: v:colour and w:colour, both in urn:vendor, are not equal"
    );
    assert_eq!(
        from_v.iter().copied().map(attr).collect::<Vec<_>>(),
        [a(Some(VENDOR), "colour", "red")],
        "{API_031}: the attribute"
    );
    let hashed: HashSet<PreservedAttribute<'_>> = from_v.into_iter().chain(from_w).collect();
    assert_eq!(
        hashed.len(),
        1,
        "{API_031}: the two equal attributes hash differently"
    );
}

#[test]
fn lib_api_031_a_kept_type_whose_prefix_the_read_renamed_is_given_renamed() {
    // The default namespace has no prefix to write, so the read names it
    // `ns1` and renames the kept type's value to match.
    let input = "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                 xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                 xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns=\"urn:dflt\" \
                 xsi:type=\"Bar\" xmi:id=\"p\"><name xmlns=\"\" content=\"P\"/>\
                 </sacm:ArgumentPackage>";
    let doc = document(API_031, "the input", input, &plain(Mode::Tolerant));
    assert!(
        attributes_of(element(API_031, &doc, "p")).contains(&a(Some(XSI), "type", "ns1:Bar")),
        "{API_031}: the kept xsi:type is not given with the prefix the read gave urn:dflt: {:?}",
        attributes_of(element(API_031, &doc, "p"))
    );
}

#[test]
fn lib_api_031_an_element_built_by_edits_yields_nothing() {
    let mut doc = Document::new();
    for operation in [
        Operation::from(CreateArgumentPackage::root("Arguments").with_id("p")),
        Operation::from(CreateClaim::new("p", LangString::new("C")).with_id("c")),
    ] {
        if let Err(error) = edit::apply(&mut doc, operation) {
            panic!("{API_031}: setup: an edit is refused: {error}");
        }
    }
    let mut read = doc_f(API_031, Mode::Tolerant);
    if let Err(error) = edit::apply(
        &mut read,
        CreateClaim::new("arguments", LangString::new("New")).with_id("new"),
    ) {
        panic!("{API_031}: setup: the create in fixture F is refused: {error}");
    }
    assert!(
        element(API_031, &read, "c1")
            .preserved_attributes()
            .next()
            .is_some(),
        "{API_031}: the control c1 of fixture F yields no attribute"
    );
    for (what, doc, id) in [
        ("a built package", &doc, "p"),
        ("a built claim", &doc, "c"),
        ("a claim created in fixture F", &read, "new"),
    ] {
        let created = element(API_031, doc, id);
        assert_eq!(
            attributes_of(created),
            Vec::<Attr>::new(),
            "{API_031}: {what} yields attributes"
        );
        assert_eq!(
            children_of(created),
            Vec::<Node>::new(),
            "{API_031}: {what} yields children"
        );
    }
    assert_eq!(
        doc.preserved_elements().count(),
        0,
        "{API_031}: a built document yields kept elements"
    );
}

#[test]
fn lib_api_031_the_attribute_view_is_copy_eq_hash_send_sync_and_debug() {
    assert_copy_eq_hash_send_sync_debug::<PreservedAttribute<'static>>();
    let doc = doc_f(API_031, Mode::Tolerant);
    let Some(open) = element(API_031, &doc, "c1").preserved_attributes().next() else {
        panic!("{API_031}: c1 yields no attribute");
    };
    let copy = open;
    assert_eq!(copy, open, "{API_031}: a copy is not equal");
    assert!(
        format!("{open:?}").contains("open"),
        "{API_031}: the Debug of an attribute does not show its name: {open:?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-API-032: elements kept whole
// ---------------------------------------------------------------------------

/// G1's x1, with everything inside it.
fn g1_x1() -> Kept {
    let holder = Some("arguments");
    let name = k(None, "name", holder).with_attributes(vec![a(None, "content", "X1")]);
    let em = k(Some(VENDOR), "em", holder).with_children(vec![t("braking")]);
    let text = k(Some(PROFILE), "text", holder)
        .with_attributes(vec![a(Some(XML), "lang", "en")])
        .with_children(vec![t("The vehicle's "), Node::Element(em), t(" system.")]);
    k(None, "argumentElement", holder)
        .with_id("x1")
        .with_class(PROFILE, "Situation")
        .with_attributes(vec![
            a(Some(XMI), "type", "p:Situation"),
            a(Some(XMI), "id", "x1"),
            a(Some(PROFILE), "scope", "vehicle"),
        ])
        .with_children(vec![
            t("\n    "),
            Node::Element(name),
            t("\n    "),
            Node::Element(text),
            t("\n  "),
        ])
}

#[test]
fn lib_api_032_an_undeclared_class_is_kept_whole_with_its_class_id_attributes_and_holder() {
    let doc = doc_f(API_032, Mode::Tolerant);
    let c1 = element(API_032, &doc, "c1");
    assert_eq!(
        held(c1).subclass,
        Some(c(PROFILE, "Proposition")),
        "{API_032}: c1's subclass"
    );
    assert_eq!(
        children_of(c1),
        Vec::<Node>::new(),
        "{API_032}: c1's preserved children"
    );
    let arguments = element(API_032, &doc, "arguments");
    let held_by_arguments: Vec<Option<String>> = arguments
        .preserved_children()
        .map(|child| match child {
            PreservedChild::Element(element) => element.id().map(str::to_owned),
            other => panic!("{API_032}: arguments holds {other:?}, not only x1"),
        })
        .collect();
    assert_eq!(
        held_by_arguments,
        [Some("x1".to_owned())],
        "{API_032}: arguments' preserved children"
    );
    let listed: Vec<Kept> = doc.preserved_elements().map(|x| kept(&x)).collect();
    assert_eq!(
        ids_of(&listed),
        [Some("x1")],
        "{API_032}: the document's kept elements"
    );
    let x1 = kept_element(API_032, &doc, "x1");
    assert_eq!(
        (x1.namespace(), x1.local_name()),
        (None, "argumentElement"),
        "{API_032}: x1's name"
    );
    let class: Option<ClassName<'_>> = x1.class();
    assert_eq!(
        class.map(|class| (class.namespace(), class.name())),
        Some((PROFILE, "Situation")),
        "{API_032}: x1's class"
    );
    assert_eq!(x1.id(), Some("x1"), "{API_032}: x1's id");
    assert_eq!(
        x1.holder().map(|holder| holder.id().as_str()),
        Some("arguments"),
        "{API_032}: x1's holder"
    );
    assert_eq!(
        x1.attributes().map(attr).collect::<Vec<_>>(),
        [
            a(Some(XMI), "type", "p:Situation"),
            a(Some(XMI), "id", "x1"),
            a(Some(PROFILE), "scope", "vehicle"),
        ],
        "{API_032}: x1's attributes"
    );
    for id in ["c1", "r1", "arguments", "nope"] {
        assert!(
            doc.preserved_element(id).is_none(),
            "{API_032}: preserved_element({id:?}) is Some"
        );
    }
    for element in every_kept(&doc) {
        if let Some(id) = element.id() {
            assert!(
                doc.is_id_in_use(id) && doc.get(id).is_none(),
                "{API_032}: the kept id {id:?} is not in use, or is get-able"
            );
        }
    }
}

#[test]
fn lib_api_032_owned_elements_and_mixed_text_are_given_in_document_order() {
    let doc = doc_f(API_032, Mode::Tolerant);
    let x1 = kept_element(API_032, &doc, "x1");
    assert_eq!(
        kept(&x1),
        g1_x1(),
        "{API_032}: x1 with its name, p:text and v:em"
    );
}

#[test]
fn lib_api_032_the_class_resolves_the_type_prefix_where_the_element_is_written() {
    let expected: Vec<(String, Option<String>, Option<Class>)> = [
        ("argumentElement", Some("k1"), Some(c(PROFILE, "Situation"))),
        ("argumentElement", Some("k2"), Some(c("urn:q", "Thing"))),
        ("argumentElement", Some("k3"), Some(c(PROFILE, "Situation"))),
        ("argumentElement", Some("k4"), Some(c(SACM, "Artifact"))),
        ("argumentElement", Some("k5"), Some(c(PROFILE, "Situation"))),
        ("argumentElement", Some("k6"), None),
        ("argumentElement", Some("k7"), None),
        ("wrap", Some("k8"), None),
        ("inner", Some("k9"), Some(c("urn:q1", "Thing"))),
        ("inner", Some("k10"), Some(c("urn:q2", "Thing"))),
        ("inner", Some("k11"), Some(c("urn:dflt", "Bare"))),
        ("deeper", None, None),
        ("inner", Some("k12"), Some(c("urn:q1", "Thing"))),
    ]
    .into_iter()
    .map(|(local, id, class)| (local.to_owned(), id.map(str::to_owned), class))
    .collect();
    for (mode, severity) in [
        (Mode::Strict, Severity::Error),
        (Mode::Tolerant, Severity::Warning),
    ] {
        let output = read(API_032, "K1", K1, &plain(mode));
        let kept_findings: Vec<Finding> = (3..=10)
            .map(|line| kept_finding(severity, "SACM-XMI-003/element-kept", "p0", (line, 3)))
            .collect();
        assert_eq!(
            findings(&output),
            kept_findings,
            "{API_032}: setup: the {mode:?} read of K1"
        );
        let doc = output.into_document();
        let found: Vec<(String, Option<String>, Option<Class>)> = every_kept(&doc)
            .iter()
            .map(|element| {
                (
                    element.local_name().to_owned(),
                    element.id().map(str::to_owned),
                    preserved_views::class(element),
                )
            })
            .collect();
        assert_eq!(
            found, expected,
            "{API_032}: the classes of K1's kept elements, {mode:?} read"
        );
        for n in 1..=12 {
            let id = format!("k{n}");
            assert!(
                doc.is_id_in_use(&id) && doc.get(&id).is_none(),
                "{API_032}: {id} is not in use, or is get-able ({mode:?} read)"
            );
        }
    }
}

#[test]
fn lib_api_032_the_id_is_the_one_the_document_s_id_space_holds() {
    let output = read(API_032, "I1", I1, &plain(Mode::Tolerant));
    let empty_ids: Vec<Finding> = findings(&output)
        .into_iter()
        .filter(|finding| finding.0 == Code::ID_INVALID)
        .collect();
    assert_eq!(
        empty_ids,
        [(
            Code::ID_INVALID,
            Severity::Warning,
            "SACM-ID-002/empty-id-of-kept-element",
            vec!["p0".to_owned()],
            Some((6, 3)),
        )],
        "{API_032}: setup: the SACM-ID-002 Warnings of I1"
    );
    let doc = output.into_document();
    let found: Vec<(Option<String>, String, Option<String>)> = every_kept(&doc)
        .iter()
        .map(|element| {
            (
                element.namespace().map(str::to_owned),
                element.local_name().to_owned(),
                element.id().map(str::to_owned),
            )
        })
        .collect();
    let expected: Vec<(Option<String>, String, Option<String>)> = [
        (Some(VENDOR), "a", Some("i1")),
        (Some(VENDOR), "b", Some("i2")),
        (Some(VENDOR), "c", Some("i3")),
        (Some(VENDOR), "d", None),
        (Some(VENDOR), "e", None),
        (Some(VENDOR), "f", Some("i4")),
        (Some(VENDOR), "g", None),
        (Some(XMI), "Extension", None),
        (Some(VENDOR), "h", Some("i5")),
        (Some(VENDOR), "k", None),
        (Some(VENDOR), "m", None),
        (Some(XMI), "Difference", None),
        (None, "target", None),
    ]
    .into_iter()
    .map(|(namespace, local, id)| {
        (
            namespace.map(str::to_owned),
            local.to_owned(),
            id.map(str::to_owned),
        )
    })
    .collect();
    assert_eq!(found, expected, "{API_032}: the ids of I1's kept elements");
    let v_c = every_kept(&doc)
        .into_iter()
        .find(|element| element.local_name() == "c")
        .unwrap_or_else(|| panic!("{API_032}: I1 keeps no v:c"));
    assert!(
        v_c.attributes()
            .map(attr)
            .any(|attribute| attribute == a(Some(EMF), "id", "i3e")),
        "{API_032}: v:c's EMF id is not among its attributes"
    );
    for id in ["i1", "i2", "i3", "i4", "i5"] {
        assert!(
            doc.is_id_in_use(id) && doc.get(id).is_none(),
            "{API_032}: {id} is not in use, or is get-able"
        );
    }
    for id in ["i3e", "i6", "i7"] {
        assert!(!doc.is_id_in_use(id), "{API_032}: setup: {id} is in use");
    }
}

/// The package start of the controls, binding `xmi`, `emf`, `xsi` and `v`.
const CONTROL_START: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:emf="http://www.omg.org/XMI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:v="urn:vendor" xmi:id="p0"><name content="P"/>"#;

/// The tolerant read of a package holding `body`.
fn control(row: &str, body: &str) -> Document {
    let input = format!("{CONTROL_START}{body}</sacm:ArgumentPackage>");
    document(row, "the control", &input, &plain(Mode::Tolerant))
}

#[test]
fn lib_api_032_an_emf_extension_inside_kept_content_is_open_content() {
    let doc = control(
        API_032,
        r#"<v:g><emf:Extension><v:k emf:id="i6" emf:type="v:A" xsi:type="v:B"/><v:h xmi:id="i5"/></emf:Extension></v:g>"#,
    );
    let every = every_kept(&doc);
    let named = |local: &str| {
        every
            .iter()
            .find(|element| element.local_name() == local)
            .unwrap_or_else(|| panic!("{API_032}: setup: no kept v:{local}"))
    };
    let v_k = named("k");
    assert_eq!(
        v_k.id(),
        None,
        "{API_032}: v:k's EMF id in an emf:Extension is its id"
    );
    assert_eq!(
        preserved_views::class(v_k),
        Some(c(VENDOR, "B")),
        "{API_032}: v:k's class in an emf:Extension is not its xsi:type"
    );
    assert!(
        !doc.is_id_in_use("i6"),
        "{API_032}: setup: i6, an EMF id in open content, is in use"
    );
    assert_eq!(
        named("h").id(),
        Some("i5"),
        "{API_032}: v:h's XMI 2.5.1 id in an emf:Extension is not its id"
    );
}

#[test]
fn lib_api_032_the_element_view_s_debug_shows_its_name_id_and_holder_not_its_content() {
    let doc = doc_f(API_032, Mode::Tolerant);
    let x1 = kept_element(API_032, &doc, "x1");
    let shown = format!("{x1:?}");
    assert_eq!(
        shown,
        "PreservedElement { namespace: None, local_name: \"argumentElement\", id: Some(\"x1\"), \
         holder: Some(\"arguments\"), .. }",
        "{API_032}: the Debug of x1"
    );
    assert!(
        !shown.contains("vehicle"),
        "{API_032}: the Debug of x1 shows its content: {shown}"
    );
}

#[test]
fn lib_api_032_the_views_are_send_sync_and_debug() {
    assert_clone_send_sync_debug::<PreservedElement<'static>>();
    assert_clone_send_sync_debug::<PreservedChild<'static>>();
    assert_copy_eq_hash_send_sync_debug::<ClassName<'static>>();
    // Compiles only while PreservedElement is not Copy (see AmbiguousIfCopy).
    let not_copy: fn() = <PreservedElement<'static> as AmbiguousIfCopy<_>>::some_item;
    not_copy();
    let doc = doc_f(API_032, Mode::Tolerant);
    let x1 = kept_element(API_032, &doc, "x1");
    let clone = x1.clone();
    assert_eq!(
        kept(&clone),
        kept(&x1),
        "{API_032}: a clone of x1 is not the same view"
    );
}

// ---------------------------------------------------------------------------
// LIB-API-033: finding preserved elements
// ---------------------------------------------------------------------------

#[test]
fn lib_api_033_document_preserved_elements_lists_every_kept_element_in_holder_order() {
    let doc = document(API_033, "H1", H1, &plain(Mode::Tolerant));
    let listed: Vec<Kept> = doc.preserved_elements().map(|x| kept(&x)).collect();
    assert_eq!(
        ids_of(&listed),
        [Some("f1"), Some("k1"), Some("k2"), Some("k3")],
        "{API_033}: the ids of H1's kept elements"
    );
    assert_eq!(
        listed
            .iter()
            .map(|element| element.holder.as_deref())
            .collect::<Vec<_>>(),
        [None, Some("p"), Some("c"), Some("q")],
        "{API_033}: the holders of H1's kept elements"
    );
    assert_eq!(
        listed
            .iter()
            .map(|element| (element.namespace.as_deref(), element.local_name.as_str()))
            .collect::<Vec<_>>(),
        [
            (Some(XMI), "foo"),
            (Some(VENDOR), "k1"),
            (Some(VENDOR), "k2"),
            (Some(VENDOR), "k3"),
        ],
        "{API_033}: the names of H1's kept elements"
    );
}

#[test]
fn lib_api_033_element_preserved_children_give_kept_elements_and_text_in_held_order() {
    let h1 = document(API_033, "H1", H1, &plain(Mode::Tolerant));
    assert_eq!(
        children_of(element(API_033, &h1, "c")),
        [
            Node::Element(
                k(Some(VENDOR), "k2", Some("c"))
                    .with_id("k2")
                    .with_attributes(vec![a(Some(XMI), "id", "k2")])
            ),
            t("stray"),
        ],
        "{API_033}: H1's c"
    );
    let discard = doc_discard(API_033);
    assert_eq!(
        children_of(element(API_033, &discard, "c1")),
        [
            Node::Element(
                k(Some(VENDOR), "note", Some("c1"))
                    .with_id("n1")
                    .with_attributes(vec![a(Some(XMI), "id", "n1")])
                    .with_children(vec![t("kept")])
            ),
            t("stray"),
        ],
        "{API_033}: the discard fixture's c1"
    );
    for id in ["c2", "c3"] {
        assert_eq!(
            children_of(element(API_033, &discard, id)),
            Vec::<Node>::new(),
            "{API_033}: the discard fixture's {id}"
        );
    }
}

#[test]
fn lib_api_033_preserved_element_finds_a_kept_id_at_any_depth_and_nothing_else() {
    let f = doc_f(API_033, Mode::Tolerant);
    let x1 = kept_element(API_033, &f, "x1");
    assert_eq!(
        (
            x1.local_name(),
            x1.holder().map(|holder| holder.id().as_str())
        ),
        ("argumentElement", Some("arguments")),
        "{API_033}: x1"
    );
    let by_string = f.preserved_element(&String::from("x1"));
    assert_eq!(
        by_string.and_then(|found| found.id()),
        Some("x1"),
        "{API_033}: the lookup by a String"
    );
    let i1 = document(API_033, "I1", I1, &plain(Mode::Tolerant));
    for (id, local) in [("i4", "f"), ("i5", "h")] {
        let found = kept_element(API_033, &i1, id);
        assert_eq!(
            (
                found.local_name(),
                found.id(),
                found.holder().map(|holder| holder.id().as_str())
            ),
            (local, Some(id), Some("p0")),
            "{API_033}: the nested {id}"
        );
    }
    let metadata = document(
        API_033,
        "the metadata input",
        METADATA_IDS,
        &plain(Mode::Tolerant),
    );
    assert_eq!(
        metadata.preserved_element("k").and_then(|found| found.id()),
        Some("k"),
        "{API_033}: the control k is not found"
    );
    for (doc, id, what) in [
        (&f, "c1", "a typed element's id"),
        (&f, "arguments", "a package's id"),
        (&f, "nope", "an unknown id"),
        (&f, "", "the empty id"),
        (&metadata, "pn", "a name's xmi:id"),
        (&metadata, "ext", "an xmi:Extension metadata id"),
        (&i1, "i3e", "an EMF id beside an XMI 2.5.1 one"),
        (&i1, "i6", "an EMF id in open content"),
        (&i1, "i7", "an id in a Difference's target"),
    ] {
        assert!(
            doc.preserved_element(id).is_none(),
            "{API_033}: preserved_element finds {what}, {id:?}"
        );
    }
    for id in ["pn", "ext"] {
        assert!(
            metadata.is_id_in_use(id),
            "{API_033}: setup: {id} is not in use"
        );
    }
}

#[test]
fn lib_api_033_the_lookup_skips_what_the_reader_does_not_read_as_an_id() {
    // Each id is first written where the reader reads no id: in a
    // Difference's target, and as an EMF id in an xmi: or emf:Extension.
    let doc = control(
        API_033,
        r#"<v:m><xmi:Difference><target xmi:id="d1"/></xmi:Difference></v:m><v:a xmi:id="d1"/><v:g><xmi:Extension><v:k emf:id="d2"/></xmi:Extension></v:g><v:b emf:id="d2"/><v:g2><emf:Extension><v:k2 emf:id="d3"/></emf:Extension></v:g2><v:c emf:id="d3"/>"#,
    );
    for (id, local) in [("d1", "a"), ("d2", "b"), ("d3", "c")] {
        let found = kept_element(API_033, &doc, id);
        assert_eq!(
            (found.local_name(), found.id()),
            (local, Some(id)),
            "{API_033}: the lookup of {id} finds an element the reader gave no id"
        );
    }
}

#[test]
fn lib_api_033_has_preserved_content_is_exactly_some_view_being_non_empty() {
    let text = fixture_f(API_033);
    let discard = text_of(API_033, Path::new(DISCARD_FIXTURE));
    for (what, input, options) in [
        ("F, tolerant", text.as_str(), declared(Mode::Tolerant)),
        ("F, strict", text.as_str(), declared(Mode::Strict)),
        ("H1", H1, plain(Mode::Tolerant)),
        (
            "the discard fixture",
            discard.as_str(),
            declared(Mode::Tolerant),
        ),
        ("TOLERANT_BOUND", TOLERANT_BOUND, plain(Mode::Tolerant)),
    ] {
        let doc = document(API_033, what, input, &options);
        let mut holding = 0_usize;
        for element in doc.elements() {
            let viewed = element.subclass().is_some()
                || element.preserved_attributes().next().is_some()
                || element.preserved_children().next().is_some();
            assert_eq!(
                element.has_preserved_content(),
                viewed,
                "{API_033}: {what}: {}: has_preserved_content() and the views disagree",
                element.id()
            );
            holding += usize::from(viewed);
        }
        assert!(
            holding > 0,
            "{API_033}: setup: {what}: no element holds preserved content"
        );
    }
    let f = doc_f(API_033, Mode::Tolerant);
    assert!(
        !element(API_033, &f, "r1").has_preserved_content(),
        "{API_033}: setup: F's r1 holds preserved content"
    );
}

#[test]
fn lib_api_033_kept_elements_beside_the_roots_have_no_holder() {
    let doc = document(API_033, "H1", H1, &plain(Mode::Tolerant));
    let f1 = kept_element(API_033, &doc, "f1");
    assert!(
        f1.holder().is_none(),
        "{API_033}: f1's holder is {:?}",
        f1.holder().map(|holder| holder.id().as_str().to_owned())
    );
    assert_eq!(
        (f1.namespace(), f1.local_name(), f1.id()),
        (Some(XMI), "foo", Some("f1")),
        "{API_033}: f1"
    );
    assert!(
        doc.has_preserved_content(),
        "{API_033}: H1 holds no preserved content"
    );
}

#[test]
fn lib_api_033_the_same_document_gives_the_same_views() {
    let first = doc_f(API_033, Mode::Tolerant);
    let second = doc_f(API_033, Mode::Tolerant);
    let dumped = dump(&first);
    assert!(
        !dumped.kept.is_empty()
            && dumped
                .elements
                .iter()
                .any(|held| !held.attributes.is_empty()),
        "{API_033}: setup: the dump of F is empty"
    );
    assert_eq!(
        dumped,
        dump(&second),
        "{API_033}: two reads of F give other views"
    );
    assert_eq!(
        dumped,
        dump(&first.clone()),
        "{API_033}: a clone of F gives other views"
    );
    // Negative controls: the dump sees an attribute value and a text.
    for (from, to) in [
        ("v:colour=\"red\"", "v:colour=\"blue\""),
        ("<v:em>braking</v:em>", "<v:em>steering</v:em>"),
    ] {
        let text = fixture_f(API_033);
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text, "{API_033}: setup: {from:?} is not in F");
        let other = document(
            API_033,
            "a variant of F",
            &changed,
            &declared(Mode::Tolerant),
        );
        assert_ne!(
            dump(&other),
            dumped,
            "{API_033}: F with {to:?} gives the same views"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-COMPAT-027: the views in strict and tolerant mode
// ---------------------------------------------------------------------------

#[test]
fn lib_compat_027_a_strict_read_keeps_a_declared_class_whole_and_the_views_show_it() {
    let output = read(
        COMPAT_027,
        "fixture F",
        &fixture_f(COMPAT_027),
        &declared(Mode::Strict),
    );
    assert_eq!(
        findings(&output),
        [
            kept_finding(
                Severity::Error,
                "SACM-XMI-003/element-kept",
                "arguments",
                (5, 3)
            ),
            kept_finding(
                Severity::Error,
                "SACM-XMI-003/element-kept",
                "arguments",
                (8, 3)
            ),
        ],
        "{COMPAT_027}: setup: the strict read of fixture F"
    );
    let doc = output.into_document();
    assert!(
        doc.get("c1").is_none(),
        "{COMPAT_027}: setup: the strict read reads c1"
    );
    let arguments = element(COMPAT_027, &doc, "arguments");
    let held_ids: Vec<Option<String>> = arguments
        .preserved_children()
        .map(|child| match child {
            PreservedChild::Element(element) => element.id().map(str::to_owned),
            other => panic!("{COMPAT_027}: arguments holds {other:?}"),
        })
        .collect();
    assert_eq!(
        held_ids,
        [Some("c1".to_owned()), Some("x1".to_owned())],
        "{COMPAT_027}: arguments' preserved children"
    );
    let c1 = kept_element(COMPAT_027, &doc, "c1");
    assert_eq!(
        (
            preserved_views::class(&c1),
            c1.id(),
            c1.holder().map(|holder| holder.id().as_str())
        ),
        (
            Some(c(PROFILE, "Proposition")),
            Some("c1"),
            Some("arguments")
        ),
        "{COMPAT_027}: c1's class, id and holder"
    );
    assert_eq!(
        c1.attributes().map(attr).collect::<Vec<_>>(),
        [
            a(Some(XMI), "type", "p:Proposition"),
            a(Some(XMI), "id", "c1"),
            a(None, "open", "true"),
            a(Some(VENDOR), "colour", "red"),
        ],
        "{COMPAT_027}: c1's attributes"
    );
    let listed: Vec<Kept> = doc.preserved_elements().map(|x| kept(&x)).collect();
    assert_eq!(
        ids_of(&listed),
        [Some("c1"), Some("x1")],
        "{COMPAT_027}: the document's kept elements"
    );
    assert_eq!(
        kept(&kept_element(COMPAT_027, &doc, "x1")),
        g1_x1(),
        "{COMPAT_027}: x1, which both modes keep, differs from the tolerant read's"
    );
}

#[test]
fn lib_compat_027_a_tolerant_read_of_the_emf_dialect_gives_emf_ids_and_xsi_types() {
    let doc = document(COMPAT_027, "E1", E1, &declared(Mode::Tolerant));
    let x1 = kept_element(COMPAT_027, &doc, "x1");
    assert_eq!(
        (
            x1.id(),
            preserved_views::class(&x1),
            x1.holder().map(|holder| holder.id().as_str())
        ),
        (Some("x1"), Some(c(PROFILE, "Situation")), Some("arguments")),
        "{COMPAT_027}: E1's x1"
    );
    assert_eq!(
        x1.attributes().map(attr).collect::<Vec<_>>(),
        [
            a(Some(XSI), "type", "p:Situation"),
            a(Some(EMF), "id", "x1")
        ],
        "{COMPAT_027}: E1's x1's attributes"
    );
    assert_eq!(
        attributes_of(element(COMPAT_027, &doc, "c1")),
        [a(None, "open", "true")],
        "{COMPAT_027}: E1's c1's attributes"
    );
    let r1 = element(COMPAT_027, &doc, "r1");
    assert_eq!(
        (
            r1.sources()
                .iter()
                .map(ElementId::as_str)
                .collect::<Vec<_>>(),
            r1.targets()
                .iter()
                .map(ElementId::as_str)
                .collect::<Vec<_>>()
        ),
        (vec!["c1"], vec!["x1"]),
        "{COMPAT_027}: setup: E1's r1"
    );
}

#[test]
fn lib_compat_027_content_both_modes_keep_gives_the_same_views() {
    let strict = read(COMPAT_027, "S1", S1, &plain(Mode::Strict));
    let tolerant = read(COMPAT_027, "S1", S1, &plain(Mode::Tolerant));
    let without_severity = |output: &ReadOutput| {
        findings(output)
            .into_iter()
            .map(|(code, _, template, affected, at)| (code, template, affected, at))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        without_severity(&strict),
        without_severity(&tolerant),
        "{COMPAT_027}: setup: S1's diagnostics differ in more than severity"
    );
    let severities = |output: &ReadOutput| {
        output
            .diagnostics()
            .iter()
            .map(sacm::diagnostic::Diagnostic::severity)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (severities(&strict), severities(&tolerant)),
        (
            vec![Severity::Error, Severity::Error],
            vec![Severity::Warning, Severity::Warning]
        ),
        "{COMPAT_027}: setup: S1's severities"
    );
    let strict = strict.into_document();
    let tolerant = tolerant.into_document();
    assert_eq!(
        dump(&strict),
        dump(&tolerant),
        "{COMPAT_027}: S1's views differ between the modes"
    );
    let p = element(COMPAT_027, &tolerant, "p");
    assert_eq!(
        (attributes_of(p), children_of(p)),
        (
            vec![a(Some(VENDOR), "colour", "red")],
            vec![Node::Element(
                k(Some(VENDOR), "note", Some("p"))
                    .with_id("n1")
                    .with_attributes(vec![a(Some(XMI), "id", "n1")])
                    .with_children(vec![t("kept")])
            )]
        ),
        "{COMPAT_027}: S1's p"
    );
}

#[test]
fn lib_compat_027_content_outside_the_elements_comes_only_from_a_tolerant_read() {
    match xmi::read(H1.as_bytes(), &plain(Mode::Strict)) {
        Ok(output) => panic!(
            "{COMPAT_027}: the strict read of H1 is accepted, with {:?}",
            output.diagnostics()
        ),
        Err(error) => {
            assert!(
                matches!(error, ReadError::Unsupported { .. }),
                "{COMPAT_027}: the strict read of H1 is refused as {error:?}, not Unsupported"
            );
            assert_eq!(
                (error.code(), error.template()),
                (Code::XMI_UNKNOWN_CONTENT, "SACM-XMI-003/wrapper-element"),
                "{COMPAT_027}: the strict refusal of H1"
            );
        }
    }
    let doc = document(COMPAT_027, "H1", H1, &plain(Mode::Tolerant));
    let f1 = kept_element(COMPAT_027, &doc, "f1");
    assert!(
        f1.holder().is_none(),
        "{COMPAT_027}: the tolerant read's f1 has a holder"
    );
}

// ---------------------------------------------------------------------------
// LIB-EDIT-029: the views follow edits
// ---------------------------------------------------------------------------

/// The discard of `id`'s content under `ScrubReferences`: c2's metaClaim
/// names n1.
fn scrub(id: &str) -> DiscardPreservedContent {
    DiscardPreservedContent::new(id).with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
}

/// A kept child, as a preview's `discarded()` and the views both give it.
#[derive(Debug, PartialEq, Eq)]
enum Shown {
    Element(Option<String>, String),
    Text(String),
    Other(String),
}

/// `content` as attributes and children.
fn from_preview(content: &DiscardedContent) -> (Option<Class>, Vec<Attr>, Vec<Shown>) {
    (
        content
            .subclass()
            .map(|class| (class.namespace().to_owned(), class.name().to_owned())),
        content
            .attributes()
            .iter()
            .map(|attribute| {
                (
                    attribute.namespace().map(str::to_owned),
                    attribute.name().to_owned(),
                    attribute.value().to_owned(),
                )
            })
            .collect(),
        content
            .children()
            .iter()
            .map(|child| match child {
                DiscardedChild::Element {
                    namespace, name, ..
                } => Shown::Element(namespace.clone(), name.clone()),
                DiscardedChild::Text { text, .. } => Shown::Text(text.clone()),
                other => Shown::Other(format!("{other:?}")),
            })
            .collect(),
    )
}

/// `element`'s views as attributes and children.
fn from_views(element: SacmElement<'_>) -> (Option<Class>, Vec<Attr>, Vec<Shown>) {
    (
        held(element).subclass,
        attributes_of(element),
        element
            .preserved_children()
            .map(|child| match child {
                PreservedChild::Element(kept) => Shown::Element(
                    kept.namespace().map(str::to_owned),
                    kept.local_name().to_owned(),
                ),
                PreservedChild::Text(text) => Shown::Text(text.to_owned()),
                other => Shown::Other(format!("{other:?}")),
            })
            .collect(),
    )
}

/// Applies `operation`, which must be accepted, to `doc`.
fn applied(row: &str, doc: &mut Document, operation: impl Into<Operation>) {
    let operation = operation.into();
    if let Err(error) = edit::apply(doc, operation.clone()) {
        panic!("{row}: setup: {operation:?} is refused: {error}");
    }
}

#[test]
fn lib_edit_029_the_views_agree_with_the_discard_preview_and_are_empty_after_it() {
    let mut doc = doc_discard(EDIT_029);
    let operation = Operation::from(scrub("c1"));
    let preview = edit::preview(&doc, &operation)
        .unwrap_or_else(|error| panic!("{EDIT_029}: setup: the preview is refused: {error}"));
    let discarded = preview.mutation().discarded();
    assert_eq!(
        discarded
            .iter()
            .map(|content| content.element().as_str())
            .collect::<Vec<_>>(),
        ["c1"],
        "{EDIT_029}: setup: the preview discards from other elements"
    );
    let c1 = element(EDIT_029, &doc, "c1");
    assert_eq!(
        from_views(c1),
        from_preview(&discarded[0]),
        "{EDIT_029}: c1's views and the preview's discarded()[0] differ"
    );
    assert_eq!(
        from_views(c1),
        (
            Some(c(PROFILE, "Proposition")),
            vec![a(None, "status", "open"), a(Some(VENDOR), "colour", "red")],
            vec![
                Shown::Element(Some(VENDOR.to_owned()), "note".to_owned()),
                Shown::Text("stray".to_owned()),
            ]
        ),
        "{EDIT_029}: c1's views before the discard"
    );
    applied(EDIT_029, &mut doc, operation);
    let c1 = element(EDIT_029, &doc, "c1");
    assert_eq!(
        (attributes_of(c1), children_of(c1), held(c1).subclass),
        (Vec::new(), Vec::new(), None),
        "{EDIT_029}: c1's views after the discard"
    );
    assert!(
        !c1.has_preserved_content(),
        "{EDIT_029}: c1 still holds preserved content"
    );
    assert!(
        doc.preserved_element("n1").is_none(),
        "{EDIT_029}: n1 is found after the discard"
    );
    assert_eq!(
        doc.preserved_elements().count(),
        0,
        "{EDIT_029}: kept elements are listed after the discard"
    );
}

#[test]
fn lib_edit_029_after_a_move_the_holder_and_the_values_are_unchanged() {
    let mut doc = doc_discard(EDIT_029);
    let before = held(element(EDIT_029, &doc, "c1"));
    applied(
        EDIT_029,
        &mut doc,
        CreateArgumentPackage::root("Q").with_id("q"),
    );
    applied(EDIT_029, &mut doc, MoveElement::new("c1", "q"));
    assert_eq!(
        held(element(EDIT_029, &doc, "c1")),
        before,
        "{EDIT_029}: c1's views changed with the move"
    );
    let n1 = kept_element(EDIT_029, &doc, "n1");
    assert_eq!(
        (
            n1.holder().map(|holder| holder.id().as_str()),
            n1.namespace(),
            n1.local_name()
        ),
        (Some("c1"), Some(VENDOR), "note"),
        "{EDIT_029}: n1 after the move"
    );
    // Moving x1's holder under other bindings leaves its class as it was.
    let mut f = doc_f(EDIT_029, Mode::Tolerant);
    let x1 = kept(&kept_element(EDIT_029, &f, "x1"));
    applied(
        EDIT_029,
        &mut f,
        CreateAssuranceCasePackage::root("Case").with_id("case"),
    );
    applied(EDIT_029, &mut f, MoveElement::new("arguments", "case"));
    assert_eq!(
        kept(&kept_element(EDIT_029, &f, "x1")),
        x1,
        "{EDIT_029}: x1 changed when its holder moved"
    );
    // Moving it into a read package that binds p, the prefix of x1's type, to
    // another namespace leaves its class as it was, and a write keeps it.
    let text = text_of(EDIT_029, Path::new(REBOUND_FIXTURE));
    let mut rebound = document(
        EDIT_029,
        "the rebound fixture",
        &text,
        &declared(Mode::Tolerant),
    );
    let x1 = kept(&kept_element(EDIT_029, &rebound, "x1"));
    assert_eq!(
        x1.class,
        Some(c(PROFILE, "Situation")),
        "{EDIT_029}: setup: x1's class in the rebound fixture"
    );
    assert!(
        tolerant_write(EDIT_029, &rebound).contains("xmlns:p=\"urn:other\""),
        "{EDIT_029}: setup: the read package \"case\" does not keep its binding of p"
    );
    applied(
        EDIT_029,
        &mut rebound,
        MoveElement::new("arguments", "case"),
    );
    assert_eq!(
        element(EDIT_029, &rebound, "arguments")
            .parent()
            .map(|parent| parent.id().as_str()),
        Some("case"),
        "{EDIT_029}: setup: \"arguments\" is not under \"case\" after the move"
    );
    assert_eq!(
        kept(&kept_element(EDIT_029, &rebound, "x1")),
        x1,
        "{EDIT_029}: x1 changed when its holder moved under a binding of p to urn:other"
    );
    let written = tolerant_write(EDIT_029, &rebound);
    let back = document(
        EDIT_029,
        "the rebound fixture after the move, written",
        &written,
        &declared(Mode::Tolerant),
    );
    assert_eq!(
        kept(&kept_element(EDIT_029, &back, "x1")),
        x1,
        "{EDIT_029}: x1 read back after its holder moved under a binding of p to urn:other:\n{written}"
    );
}

#[test]
fn lib_edit_029_after_deleting_the_holder_its_kept_elements_are_gone() {
    let mut doc = doc_discard(EDIT_029);
    assert!(
        doc.preserved_element("n1").is_some(),
        "{EDIT_029}: setup: n1 is not found before the delete"
    );
    // c1 holds a kept element, so it is non-empty (PackageDeletePolicy).
    applied(
        EDIT_029,
        &mut doc,
        DeleteElement::new("c1")
            .with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
            .with_package_policy(PackageDeletePolicy::DeleteRecursively),
    );
    assert!(
        doc.preserved_element("n1").is_none(),
        "{EDIT_029}: n1 is found after its holder is deleted"
    );
    assert_eq!(
        doc.preserved_elements().count(),
        0,
        "{EDIT_029}: kept elements are listed after their holder is deleted"
    );
}

#[test]
fn lib_edit_029_a_refused_edit_leaves_the_views_unchanged() {
    let doc = doc_discard(EDIT_029);
    let before = dump(&doc);
    assert!(
        !before.kept.is_empty(),
        "{EDIT_029}: setup: the discard fixture's dump lists no kept element"
    );
    let mut edited = doc.clone();
    match edit::apply(&mut edited, DiscardPreservedContent::new("c1")) {
        Ok(mutation) => panic!("{EDIT_029}: setup: the default discard is accepted: {mutation:?}"),
        Err(error) => assert!(
            matches!(&error, EditError::Referenced { holder, id, .. }
                if holder.as_str() == "c2" && id.as_str() == "n1"),
            "{EDIT_029}: setup: the default discard is refused as {error:?}"
        ),
    }
    assert!(
        edited == doc,
        "{EDIT_029}: the refused discard changed the document"
    );
    assert_eq!(
        dump(&edited),
        before,
        "{EDIT_029}: the refused discard changed the views"
    );
    assert!(
        edit::apply(&mut edited, DeleteElement::new("c1")).is_err(),
        "{EDIT_029}: setup: the default delete of c1 is accepted"
    );
    assert_eq!(
        dump(&edited),
        before,
        "{EDIT_029}: the refused delete changed the views"
    );
}

#[test]
fn lib_edit_029_reading_the_views_changes_nothing() {
    let doc = doc_f(EDIT_029, Mode::Tolerant);
    let before = doc.clone();
    let revision = doc.revision();
    let written = tolerant_write(EDIT_029, &doc);
    // Every view, every accessor, every lookup.
    let dumped = dump(&doc);
    let mut shown = Vec::new();
    for element in every_kept(&doc) {
        shown.push(format!("{element:?}"));
        let _ = element
            .class()
            .map(|class| (class.namespace(), class.name()));
        if let Some(id) = element.id() {
            let _ = doc.preserved_element(id);
        }
    }
    for element in doc.elements() {
        let _ = doc.preserved_element(element.id().as_str());
        shown.extend(
            element
                .preserved_children()
                .map(|child| format!("{child:?}")),
        );
        shown.extend(
            element
                .preserved_attributes()
                .map(|attribute| format!("{attribute:?}")),
        );
    }
    assert!(
        !dumped.kept.is_empty() && !shown.is_empty(),
        "{EDIT_029}: setup: nothing was read"
    );
    assert!(
        doc == before,
        "{EDIT_029}: reading the views changed the document"
    );
    assert_eq!(
        doc.revision(),
        revision,
        "{EDIT_029}: reading the views changed the revision"
    );
    assert_eq!(
        tolerant_write(EDIT_029, &doc),
        written,
        "{EDIT_029}: reading the views changed the tolerant write"
    );
}

// ---------------------------------------------------------------------------
// LIB-RT-007: the invariants on every fixture and fuzz input
// ---------------------------------------------------------------------------

/// The sacm crate's test data.
fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

/// Every `*.xmi` file under `dir`, at any depth, and every file under
/// `tests/data/fuzz/xmi`, sorted.
fn corpus(dir: &Path) -> Vec<PathBuf> {
    let fuzz = dir.join("fuzz").join("xmi");
    let mut pending = vec![dir.to_path_buf()];
    let mut files = Vec::new();
    while let Some(next) = pending.pop() {
        let entries = std::fs::read_dir(&next)
            .unwrap_or_else(|error| panic!("{RT_007}: cannot list {}: {error}", next.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| panic!("{RT_007}: cannot list {}: {error}", next.display()))
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "xmi")
                || path.starts_with(&fuzz)
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn lib_rt_007_the_views_hold_their_invariants_on_every_fixture_and_fuzz_input() {
    let dir = data_dir();
    let files = corpus(&dir);
    assert!(
        files.iter().any(|path| path.starts_with(dir.join("fuzz")))
            && files
                .iter()
                .any(|path| path.ends_with("preserved-reads.xmi")),
        "{RT_007}: setup: the corpus misses the fuzz inputs or fixture F: {files:?}"
    );
    let mut reads = 0_usize;
    let mut kept_ids = 0_usize;
    let mut failures = Vec::new();
    for path in &files {
        let bytes = std::fs::read(path)
            .unwrap_or_else(|error| panic!("{RT_007}: cannot read {}: {error}", path.display()));
        for mode in [Mode::Strict, Mode::Tolerant] {
            let Ok(output) = xmi::read(&bytes, &plain(mode)) else {
                continue;
            };
            reads += 1;
            let doc = output.document();
            kept_ids += every_kept(doc)
                .iter()
                .filter(|element| element.id().is_some())
                .count();
            let what = format!("{} read {mode:?}", path.display());
            if let Err(failure) = invariants(RT_007, &what, doc) {
                failures.push(failure);
            }
        }
    }
    // The inline samples, which are no files.
    let f = fixture_f(RT_007);
    let samples: [(&str, &str, ReadOptions); 9] = [
        ("F, tolerant, declared", &f, declared(Mode::Tolerant)),
        ("F, strict, declared", &f, declared(Mode::Strict)),
        ("E1", E1, declared(Mode::Tolerant)),
        ("K1, strict", K1, plain(Mode::Strict)),
        ("K1, tolerant", K1, plain(Mode::Tolerant)),
        ("I1", I1, plain(Mode::Tolerant)),
        ("H1", H1, plain(Mode::Tolerant)),
        ("S1", S1, plain(Mode::Strict)),
        ("TOLERANT_BOUND", TOLERANT_BOUND, plain(Mode::Tolerant)),
    ];
    for (what, input, options) in samples {
        let doc = document(RT_007, what, input, &options);
        if let Err(failure) = invariants(RT_007, what, &doc) {
            failures.push(failure);
        }
    }
    assert!(
        reads > 0 && kept_ids > 0,
        "{RT_007}: setup: {reads} reads of {} files met {kept_ids} kept ids",
        files.len()
    );
    assert!(
        failures.is_empty(),
        "{RT_007}: {} reads break an invariant:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-036: a deep view drops without recursion
// ---------------------------------------------------------------------------

/// The innermost of 100,000 nested `<y>`, each of which rebinds `a`, so that
/// the view holds a chain of 100,000 scopes. Reached by its id, because
/// walking down by `children` is quadratic in the depth. A recursive drop of
/// the chain overflows the stack, which ends the whole test process.
#[test]
fn lib_sec_036_a_view_under_100000_bindings_drops_on_an_ordinary_stack() {
    const DEPTH: usize = 100_000;
    let mut input = String::from(
        "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:z=\"urn:z\" xmi:id=\"p\">",
    );
    for n in 0..DEPTH {
        input.push_str(if n % 2 == 0 {
            "<y xmlns:a=\"1\">"
        } else {
            "<y xmlns:a=\"2\">"
        });
    }
    input.push_str("<y xmi:id=\"deep\" xmi:type=\"z:C\"/>");
    input.push_str(&"</y>".repeat(DEPTH));
    input.push_str("</sacm:ArgumentPackage>");
    let options = plain(Mode::Tolerant).with_limits(Limits::default().with_max_depth(200_000));
    let worker = std::thread::Builder::new()
        .name("lib_sec_036".to_owned())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            let doc = document(SEC_036, "100,000 nested y", &input, &options);
            let first = kept_element(SEC_036, &doc, "deep");
            let second = first.clone();
            drop(first);
            let class = preserved_views::class(&second);
            drop(second);
            class
        })
        .unwrap_or_else(|error| panic!("{SEC_036}: setup: cannot spawn the thread: {error}"));
    let Ok(class) = worker.join() else {
        panic!("{SEC_036}: the thread panicked");
    };
    assert_eq!(
        class,
        Some(c("urn:z", "C")),
        "{SEC_036}: the class of the second view, after the first is dropped"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-025: the guide, the changelog and the docs
// ---------------------------------------------------------------------------

/// The bullet GUIDE.md gains.
const GUIDE_BULLET: &str = "- **Read what a read kept:** `SacmElement::preserved_attributes` and \
     `preserved_children` give an element's; `Document::preserved_elements` gives every element \
     kept whole, with its holder. Reading them changes nothing.";

/// The end of LIB-EDIT-016's bullet group, which the new bullet follows.
const DISCARD_GROUP_END: &str = "Content the document holds outside its elements cannot be \
     discarded yet; such a document still saves only in tolerant mode.";

/// The usage example of the design brief, which follows the bullet.
const GUIDE_EXAMPLE: &str = r##"```rust
use sacm::model::{ElementKind, PreservedChild};
use sacm::xmi::{self, Mode, ReadOptions};

let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
    xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:p="urn:example:profile"
    xmi:id="arguments">
  <name content="Arguments"/>
  <argumentElement xmi:type="p:Proposition" xmi:id="c1" open="true"><name content="C1"/></argumentElement>
  <argumentElement xmi:type="p:Situation" xmi:id="x1"><p:text>The vehicle</p:text></argumentElement>
</sacm:ArgumentPackage>"#;
let options = ReadOptions::default()
    .with_mode(Mode::Tolerant)
    .with_subclass("urn:example:profile", "Proposition", ElementKind::Claim);
let document = xmi::read(input, &options)?.into_document();

// An attribute SACM 2.3 has no place for, on an element the read read.
let c1 = document.get("c1").expect("c1 is read as a Claim");
let open = c1.preserved_attributes().find(|attribute| attribute.name() == "open");
assert_eq!(open.map(|attribute| attribute.value()), Some("true"));

// An element of a class the read does not know, kept whole by its package.
let x1 = document.preserved_element("x1").expect("x1 is kept");
assert_eq!(x1.class().map(|class| class.name()), Some("Situation"));
assert_eq!(x1.holder().map(|holder| holder.id().as_str()), Some("arguments"));
let Some(PreservedChild::Element(text)) = x1.children().next() else { panic!("x1 holds p:text") };
assert!(matches!(text.children().next(), Some(PreservedChild::Text("The vehicle"))));
# Ok::<(), Box<dyn std::error::Error>>(())
```"##;

/// The CHANGELOG entry under `### Added` of 0.7.1, which released it.
const CHANGELOG_ENTRY: &str = "- Read what a read kept as preserved content, by value: \
     `SacmElement::preserved_attributes` and `preserved_children`, \
     `Document::preserved_elements` and `preserved_element`, with the views \
     `PreservedAttribute`, `PreservedElement`, `PreservedChild` and `ClassName` in \
     `sacm::model`. A kept element gives its class, `xmi:id`, holder, attributes and content. \
     Reads and writes are unchanged [LIB-API-031, LIB-API-032, LIB-API-033].";

/// The row of `src/model.rs`'s "Entry points" table.
const MODEL_ROW: &str = "//! | [`PreservedElement`], [`PreservedAttribute`], [`PreservedChild`], \
     [`ClassName`] | What a read kept as written instead of read: read-only views. |";

/// The threat model's "Values returned as text", before and after.
const THREAT_OLD: &str = "Ids, names, `message()` and argument values";
const THREAT_NEW: &str = "Ids, names, `message()`, argument values, and the names, attribute \
     values and text of preserved content are returned as written; escape them before showing \
     them.";

/// The line of `docs/architecture.md`'s module tree.
const ARCHITECTURE_LINE: &str = "│   ├── preserved_view PreservedAttribute, PreservedElement, \
     PreservedChild, ClassName: read-only views of preserved content (ADR 0044 am. 3)";

/// The part of `text` from the line `start` to the next line starting with
/// `end`, or to its end.
fn section<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let Some(from) = text.find(start) else {
        panic!("{DOC_025}: no section {start:?}");
    };
    let rest = &text[from + start.len()..];
    match rest.find(end) {
        Some(to) => &rest[..to],
        None => rest,
    }
}

#[test]
fn lib_doc_025_the_guide_changelog_and_docs_show_the_preserved_views() {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir.join("../..");
    // GUIDE.md: the bullet, right after LIB-EDIT-016's group, then the example.
    let guide = text_of(DOC_025, &crate_dir.join("GUIDE.md"));
    let guide_section = collapsed(section(&guide, "\n## Strict and tolerant modes\n", "\n## "));
    let expected = collapsed(&format!(
        "{DISCARD_GROUP_END}\n{GUIDE_BULLET}\n\n{GUIDE_EXAMPLE}"
    ));
    assert!(
        guide_section.contains(&expected),
        "{DOC_025}: \"Strict and tolerant modes\" of GUIDE.md does not hold, right after the \
         discard bullets, the bullet and the example:\n{GUIDE_BULLET}\n{GUIDE_EXAMPLE}"
    );
    // CHANGELOG.md: Added of 0.7.1.
    let changelog = text_of(DOC_025, &root.join("CHANGELOG.md"));
    if let Err(failure) = changelog_entry(
        DOC_025,
        &changelog,
        Release::Shipped("0.7.1"),
        "Added",
        CHANGELOG_ENTRY,
    ) {
        panic!("{failure}");
    }
    // src/model.rs: the Entry points table.
    let model_docs = text_of(DOC_025, &crate_dir.join("src/model.rs"));
    let entry_points = section(&model_docs, "//! # Entry points\n", "//! # ");
    assert!(
        entry_points.lines().any(|line| line == MODEL_ROW),
        "{DOC_025}: src/model.rs's Entry points table has no row {MODEL_ROW:?}"
    );
    // docs/threat-model.md: "Values returned as text".
    let threat = collapsed(&text_of(DOC_025, &root.join("docs/threat-model.md")));
    let values = section(&threat, "**Values returned as text.**", "- **");
    assert!(
        values.contains(THREAT_NEW) && !values.contains(THREAT_OLD),
        "{DOC_025}: docs/threat-model.md's \"Values returned as text\" is {values:?}, not \
         {THREAT_NEW:?}"
    );
    // docs/architecture.md: the module tree, under model.
    let architecture = text_of(DOC_025, &root.join("docs/architecture.md"));
    let model_tree = section(&architecture, "├── model ", "├── xmi ");
    assert!(
        model_tree.lines().any(|line| line == ARCHITECTURE_LINE),
        "{DOC_025}: docs/architecture.md's tree under model has no line {ARCHITECTURE_LINE:?}"
    );
}

/// A CHANGELOG with an `[Unreleased]` section and two dated ones.
const SAMPLE_CHANGELOG: &str = "# Changelog\n\n\
     ## [Unreleased]\n\n### Added\n\n- A new entry.\n\n\
     ## [0.2.0] - 2026-12-01\n\n### Added\n\n- A dated entry, wrapped\n  over two lines.\n\n\
     ### Fixed\n\n- A fix.\n\n\
     ## [0.1.0] - 2026-11-01\n\n### Added\n\n- An old entry.\n";

#[test]
fn lib_qa_005_a_pinned_changelog_entry_is_found_in_unreleased_or_the_newest_release() {
    let find = |changelog: &str, release: Release<'_>, kind: &str, entry: &str| {
        changelog_entry(QA_005, changelog, release, kind, entry)
    };
    // In [Unreleased], and in the newest dated section, wrapped or not.
    for entry in ["- A new entry.", "- A dated entry, wrapped over two lines."] {
        assert_eq!(
            find(SAMPLE_CHANGELOG, Release::Next, "Added", entry),
            Ok(()),
            "{QA_005}: {entry:?} is not found"
        );
    }
    // Dating [Unreleased] (step 2 of docs/releasing.md) keeps it found.
    let dated = SAMPLE_CHANGELOG.replace(
        "## [Unreleased]\n",
        "## [Unreleased]\n\n## [0.3.0] - 2026-12-15\n",
    );
    assert_eq!(
        find(&dated, Release::Next, "Added", "- A new entry."),
        Ok(()),
        "{QA_005}: dating [Unreleased] loses its entry"
    );
    // A release heading without a date is no dated section.
    let undated = SAMPLE_CHANGELOG.replace(
        "## [0.2.0] - 2026-12-01\n",
        "## [0.3.0] - YYYY-MM-DD\n\n### Added\n\n- A draft entry.\n\n## [0.2.0] - 2026-12-01\n",
    );
    assert_eq!(
        find(
            &undated,
            Release::Next,
            "Added",
            "- A dated entry, wrapped over two lines."
        ),
        Ok(()),
        "{QA_005}: a heading without a date hides the newest dated section"
    );
    // In neither section, under another heading, or not there: an error
    // that starts with the row and names the entry.
    for (changelog, kind, entry, what) in [
        (
            undated.as_str(),
            "Added",
            "- A draft entry.",
            "in a section without a date",
        ),
        (
            SAMPLE_CHANGELOG,
            "Added",
            "- An old entry.",
            "in an older release",
        ),
        (
            &dated,
            "Added",
            "- A dated entry, wrapped over two lines.",
            "in 0.2.0, no longer the newest",
        ),
        (SAMPLE_CHANGELOG, "Added", "- A fix.", "under Fixed"),
        (
            SAMPLE_CHANGELOG,
            "Fixed",
            "- A new entry.",
            "under Fixed, where it is not",
        ),
        (SAMPLE_CHANGELOG, "Added", "- No such entry.", "nowhere"),
    ] {
        match find(changelog, Release::Next, kind, entry) {
            Ok(()) => panic!("{QA_005}: {entry:?}, {what}, is found under {kind}"),
            Err(failure) => assert!(
                failure.starts_with(QA_005) && failure.contains(entry),
                "{QA_005}: the failure for {entry:?}, {what}, is {failure:?}"
            ),
        }
    }
    // A released entry, in the section of its release only.
    assert_eq!(
        find(
            SAMPLE_CHANGELOG,
            Release::Shipped("0.1.0"),
            "Added",
            "- An old entry."
        ),
        Ok(()),
        "{QA_005}: the 0.1.0 entry is not found in 0.1.0"
    );
    assert!(
        find(
            SAMPLE_CHANGELOG,
            Release::Shipped("0.2.0"),
            "Added",
            "- An old entry."
        )
        .is_err(),
        "{QA_005}: the 0.1.0 entry is found in 0.2.0"
    );
    assert!(
        find(
            SAMPLE_CHANGELOG,
            Release::Shipped("0.3.0"),
            "Added",
            "- A new entry."
        )
        .is_err(),
        "{QA_005}: an entry is found in a release the CHANGELOG does not have"
    );
}

#[test]
fn lib_qa_005_today_s_changelog_entries_are_found_where_they_stand() {
    let find = |changelog: &str, release: Release<'_>, kind: &str, entry: &str| {
        changelog_entry(QA_005, changelog, release, kind, entry)
    };
    // The first entry of the newest dated section is found; LIB-DOC-025's
    // entry, released in 0.7.1, is found there and nowhere else.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let today = text_of(QA_005, &root.join("CHANGELOG.md"));
    let newest = today
        .split("\n## [")
        .skip(1)
        .find(|section| !section.starts_with("Unreleased]"))
        .unwrap_or_else(|| panic!("{QA_005}: setup: CHANGELOG.md has no dated section"));
    let (kind, first) = newest
        .split("\n### ")
        .nth(1)
        .and_then(|part| {
            let (kind, rest) = part.split_once('\n')?;
            let first = rest.lines().find(|line| line.starts_with("- "))?;
            Some((kind, first))
        })
        .unwrap_or_else(|| panic!("{QA_005}: setup: the newest dated section has no entry"));
    assert_eq!(
        find(&today, Release::Next, kind, first),
        Ok(()),
        "{QA_005}: the first entry of CHANGELOG.md's newest dated section is not found"
    );
    assert_eq!(
        find(&today, Release::Shipped("0.7.1"), "Added", CHANGELOG_ENTRY),
        Ok(()),
        "{QA_005}: LIB-DOC-025's entry is not found in 0.7.1"
    );
    assert!(
        find(&today, Release::Next, "Added", CHANGELOG_ENTRY).is_err(),
        "{QA_005}: LIB-DOC-025's entry, released in 0.7.1, is found in [Unreleased] or the \
         newest dated section"
    );
}
