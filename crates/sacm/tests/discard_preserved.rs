//! Tests for LIB-EDIT-016: discarding an element's preserved content (slice
//! 0122; ADR 0044 amendment 2; ADR 0033; D-PRESERVE).
//!
//! No SACM clause governs editing. formal/23-05-08 §2.4 (p. 4): "Software
//! that conforms to the specification at the Assurance Case Model compliance
//! point shall be able to import and export XMI documents that conform with
//! the SACM XML Schema". A tolerant read keeps what is not SACM 2.3 as
//! preserved content, and a strict write refuses it (SACM-XMI-006); project
//! policy D-PRESERVE drops it only on explicit request. So:
//!
//! - **`edit::DiscardPreservedContent`** removes all of one element's
//!   preserved content (its subclass, and the attributes and children a read
//!   kept) and keeps the element: kind, id, features, references, children.
//! - **It reports what it removed** in `Mutation::discarded`, so `preview`
//!   shows what goes before it goes.
//! - **Freed ids leave the id space.** A typed reference to one is a
//!   reference the edit would leave dangling: refused by default
//!   (`EditError::Referenced`, SACM-CMD-002), scrubbed or its relationship
//!   deleted under the other `ReferenceDeletePolicy`s; XMI metadata naming one
//!   is `EditError::MetadataReference` (SACM-REF-001).
//! - **One element only.** Its package's and its children's content stay.
//!
//! Fixture A is `tests/data/edit/discard-preserved.xmi`; fixture B and the
//! variants are built from it here. The corpus check (files 12 and 13) is
//! `xtask/tests/corpus.rs`.

use std::path::Path;

use sacm::compare::{Difference, semantic_compare};
use sacm::diagnostic::{Code, Severity};
use sacm::edit::{
    self, BatchError, CreateArgumentPackage, CreateClaim, DeleteElement, DiscardPreservedContent,
    DiscardedAttribute, DiscardedChild, DiscardedContent, EditError, Mutation, Operation, Preview,
    ReferenceDeletePolicy, SetAssertionDeclaration, SetName, SetReferences,
};
use sacm::model::{
    AssertionDeclaration, Document, ElementId, ElementKind, LangString, ReferenceEnd, SacmElement,
};
use sacm::validation;
use sacm::xmi::{self, Mode, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-EDIT-016";

/// The application's profile, whose `Proposition` the tests declare a
/// subclass of Claim.
const PROFILE: &str = "urn:example:profile";

/// The vendor namespace of fixture A's kept attribute and child.
const VENDOR: &str = "urn:vendor";

/// Fixture A of the slice brief.
const FIXTURE_A: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/data/edit/discard-preserved.xmi"
);

/// The strict write of fixture A after c1's content is discarded under
/// `ScrubReferences` (the slice brief's golden output).
const GOLDEN_A: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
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
"#;

/// Fixture B's addition after c3: an `AssertedInference` whose sources are
/// the freed id `n1` and c2.
const INFERENCE: &str = "  <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i\" \
                         source=\"n1 c2\" target=\"c3\"><name content=\"I\"/></argumentElement>\n";

/// The catalog of diagnostic codes, relative to the repository root.
const CATALOG: &str = "docs/sacm/diagnostics.md";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The text of fixture A.
fn fixture_a() -> String {
    std::fs::read_to_string(FIXTURE_A)
        .unwrap_or_else(|error| panic!("{ROW}: setup: cannot read {FIXTURE_A}: {error}"))
}

/// `text` with its first `from` replaced by `to`, which must change it.
fn variant(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(
        changed, text,
        "{ROW}: setup: {from:?} is not in the fixture"
    );
    changed
}

/// Fixture B: fixture A with the `AssertedInference` `i` after c3.
fn fixture_b() -> String {
    let c3 = "<name content=\"C3\"/>\n  </argumentElement>\n";
    variant(&fixture_a(), c3, &format!("{c3}{INFERENCE}"))
}

/// Tolerant mode, with `p:Proposition` declared a subclass of Claim.
fn options() -> ReadOptions {
    ReadOptions::default()
        .with_mode(Mode::Tolerant)
        .with_subclass(PROFILE, "Proposition", ElementKind::Claim)
}

/// The read of `text` with [`options`], which must succeed.
fn read(what: &str, text: &str) -> ReadOutput {
    xmi::read(text.as_bytes(), &options())
        .unwrap_or_else(|error| panic!("{ROW}: setup: {what} does not read: {error}"))
}

/// The document of `text`, read with [`options`].
fn document(what: &str, text: &str) -> Document {
    read(what, text).into_document()
}

/// Fixture A's document.
fn doc_a() -> Document {
    document("fixture A", &fixture_a())
}

/// The discard of `element`'s content under `ScrubReferences`.
fn scrub(element: &str) -> DiscardPreservedContent {
    DiscardPreservedContent::new(element)
        .with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
}

/// `ids` as strings.
fn ids(ids: &[ElementId]) -> Vec<String> {
    ids.iter().map(|id| id.as_str().to_owned()).collect()
}

/// Applies `operation`, which must be accepted, to `doc`.
fn applied(doc: &mut Document, operation: impl Into<Operation>) -> Mutation {
    let operation = operation.into();
    edit::apply(doc, operation.clone())
        .unwrap_or_else(|error| panic!("{ROW}: {operation:?} was refused: {error}"))
}

/// Applies `operation`, which must be refused, to a clone of `doc`.
fn refused(doc: &Document, operation: impl Into<Operation>) -> EditError {
    let operation = operation.into();
    match edit::apply(&mut doc.clone(), operation.clone()) {
        Ok(mutation) => panic!("{ROW}: {operation:?} was accepted: {mutation:?}"),
        Err(error) => error,
    }
}

/// The preview of `operation`, which must be accepted, on `doc`.
fn previewed(doc: &Document, operation: impl Into<Operation>) -> Preview {
    let operation = operation.into();
    edit::preview(doc, &operation)
        .unwrap_or_else(|error| panic!("{ROW}: the preview of {operation:?} was refused: {error}"))
}

/// The id a Claim created in `p` without an id would be given.
fn next_claim_id(doc: &Document) -> String {
    let mut copy = doc.clone();
    let mutation = applied(&mut copy, CreateClaim::new("p", LangString::new("Next")));
    match mutation.created_ids() {
        [id] => id.as_str().to_owned(),
        other => panic!("{ROW}: setup: a Claim create created {other:?}"),
    }
}

/// `doc` written in `mode`, which must succeed.
fn written(doc: &Document, mode: Mode) -> String {
    xmi::write(doc, &WriteOptions::default().with_mode(mode))
        .unwrap_or_else(|error| panic!("{ROW}: the {mode:?} write refuses it: {error}"))
}

/// What a `Referenced` refusal names: holder, end and id.
fn referenced(error: &EditError) -> Option<(String, &'static str, String)> {
    match error {
        EditError::Referenced {
            holder, end, id, ..
        } => Some((holder.as_str().to_owned(), end, id.as_str().to_owned())),
        _ => None,
    }
}

/// The `Referenced` refusal of fixture A's default discard of c1.
fn c2_names_n1() -> (String, &'static str, String) {
    ("c2".to_owned(), "metaClaim", "n1".to_owned())
}

/// What a `MetadataReference` refusal names: holder, element, attribute and
/// id.
fn metadata(error: &EditError) -> Option<(Option<String>, String, String, String)> {
    match error {
        EditError::MetadataReference {
            holder,
            element,
            attribute,
            id,
            ..
        } => Some((
            holder.as_ref().map(|holder| holder.as_str().to_owned()),
            element.clone(),
            attribute.clone(),
            id.as_str().to_owned(),
        )),
        _ => None,
    }
}

/// A preview's dangling references: holder, end, id, crosses a package.
fn dangling(preview: &Preview) -> Vec<(String, ReferenceEnd, String, bool)> {
    preview
        .dangling_references()
        .iter()
        .map(|reference| {
            (
                reference.holder().as_str().to_owned(),
                reference.end(),
                reference.id().as_str().to_owned(),
                reference.crosses_package(),
            )
        })
        .collect()
}

/// One kept child, as the tests compare it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Child {
    /// An element: its namespace and local name.
    Element(Option<String>, String),
    /// Text, trimmed.
    Text(String),
    /// A variant this test does not know, by its `Debug`.
    Other(String),
}

/// One `DiscardedContent`, as the tests compare it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    element: String,
    /// The subclass: namespace and name.
    subclass: Option<(String, String)>,
    /// Each attribute: namespace, name and value.
    attributes: Vec<(Option<String>, String, String)>,
    children: Vec<Child>,
}

/// `attribute` as the tests compare it.
fn attribute(attribute: &DiscardedAttribute) -> (Option<String>, String, String) {
    (
        attribute.namespace().map(str::to_owned),
        attribute.name().to_owned(),
        attribute.value().to_owned(),
    )
}

/// `child` as the tests compare it.
fn child(child: &DiscardedChild) -> Child {
    match child {
        DiscardedChild::Element {
            namespace, name, ..
        } => Child::Element(namespace.clone(), name.clone()),
        DiscardedChild::Text { text, .. } => Child::Text(text.clone()),
        other => Child::Other(format!("{other:?}")),
    }
}

/// `content` as the tests compare it.
fn entry(content: &DiscardedContent) -> Entry {
    Entry {
        element: content.element().as_str().to_owned(),
        subclass: content
            .subclass()
            .map(|class| (class.namespace().to_owned(), class.name().to_owned())),
        attributes: content.attributes().iter().map(attribute).collect(),
        children: content.children().iter().map(child).collect(),
    }
}

/// The entries of `mutation`.
fn entries(mutation: &Mutation) -> Vec<Entry> {
    mutation.discarded().iter().map(entry).collect()
}

/// What the discard of c1 in fixture A removes: the subclass, `status` and
/// `v:colour` in input order, then `v:note` and the text, in held order.
fn entry_a() -> Entry {
    Entry {
        element: "c1".to_owned(),
        subclass: Some((PROFILE.to_owned(), "Proposition".to_owned())),
        attributes: vec![
            (None, "status".to_owned(), "open".to_owned()),
            (
                Some(VENDOR.to_owned()),
                "colour".to_owned(),
                "red".to_owned(),
            ),
        ],
        children: vec![
            Child::Element(Some(VENDOR.to_owned()), "note".to_owned()),
            Child::Text("stray".to_owned()),
        ],
    }
}

/// `doc` is `==` to `before`, with its revision and its next generated id.
fn assert_unchanged(what: &str, doc: &Document, before: &Document) {
    assert!(doc == before, "{ROW}: {what}: the document changed");
    assert_eq!(
        doc.revision(),
        before.revision(),
        "{ROW}: {what}: the revision changed"
    );
    assert_eq!(
        next_claim_id(doc),
        next_claim_id(before),
        "{ROW}: {what}: the next generated id changed"
    );
}

// ---------------------------------------------------------------------------
// The operation
// ---------------------------------------------------------------------------

fn assert_traits<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync + 'static>() {}
fn assert_hash<T: std::hash::Hash>() {}

#[test]
fn lib_edit_016_the_discard_refuses_references_by_default_and_names_itself() {
    let discard = DiscardPreservedContent::new("c1");
    assert_eq!(
        discard.element().as_str(),
        "c1",
        "{ROW}: the element of new(\"c1\")"
    );
    assert_eq!(
        discard.reference_policy(),
        ReferenceDeletePolicy::RejectIfReferenced,
        "{ROW}: new's reference policy is not RejectIfReferenced"
    );
    let scrubbing = discard
        .clone()
        .with_reference_policy(ReferenceDeletePolicy::ScrubReferences);
    assert_eq!(
        scrubbing.reference_policy(),
        ReferenceDeletePolicy::ScrubReferences,
        "{ROW}: with_reference_policy does not set the policy"
    );
    assert_ne!(scrubbing, discard, "{ROW}: the policy is not compared");
    let operation = Operation::from(discard);
    assert_eq!(
        operation.operation_name(),
        "DiscardPreservedContent",
        "{ROW}: the operation name"
    );
    assert_traits::<DiscardPreservedContent>();
    assert_traits::<DiscardedContent>();
    assert_traits::<DiscardedAttribute>();
    assert_traits::<DiscardedChild>();
    assert_hash::<DiscardedAttribute>();
    assert_hash::<DiscardedChild>();
}

// ---------------------------------------------------------------------------
// 1. The read
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_fixture_a_reads_with_five_warnings_on_c1_and_one_preserved_target_on_c2() {
    let output = read("fixture A", &fixture_a());
    let mut found: Vec<(Code, Severity, &str, Vec<String>)> = output
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code(),
                diagnostic.severity(),
                diagnostic.template(),
                ids(diagnostic.affected()),
            )
        })
        .collect();
    found.sort_by_key(|finding| finding.2);
    let warning = |template| {
        (
            Code::XMI_UNKNOWN_CONTENT,
            Severity::Warning,
            template,
            vec!["c1".to_owned()],
        )
    };
    assert_eq!(
        found,
        [
            warning("SACM-XMI-003/attribute-kept"),
            warning("SACM-XMI-003/attribute-kept"),
            warning("SACM-XMI-003/element-kept"),
            warning("SACM-XMI-003/subclass-type-kept"),
            warning("SACM-XMI-003/text-kept"),
        ],
        "{ROW}: the tolerant read of fixture A"
    );
    let preserved_targets: Vec<(Severity, Vec<String>)> = validation::validate(output.document())
        .iter()
        .filter(|diagnostic| diagnostic.code() == Code::REF_PRESERVED_TARGET)
        .map(|diagnostic| (diagnostic.severity(), ids(diagnostic.affected())))
        .collect();
    assert_eq!(
        preserved_targets,
        [(Severity::Warning, vec!["c2".to_owned(), "n1".to_owned()])],
        "{ROW}: validate does not give exactly one SACM-REF-003, on c2 naming n1"
    );
}

// ---------------------------------------------------------------------------
// 2. The default policy refuses
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_the_default_policy_refuses_a_discard_whose_freed_id_is_referenced() {
    let mut doc = doc_a();
    let before = doc.clone();
    let operation = Operation::from(DiscardPreservedContent::new("c1"));
    let refusals = [
        (
            "check",
            edit::check(&doc, &operation).expect_err("LIB-EDIT-016: check accepted it"),
        ),
        (
            "preview",
            edit::preview(&doc, &operation)
                .map(|preview| preview.mutation().clone())
                .expect_err("LIB-EDIT-016: preview accepted it"),
        ),
        (
            "apply",
            edit::apply(&mut doc, operation.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
        ),
    ];
    for (what, error) in &refusals {
        assert_eq!(
            referenced(error),
            Some(c2_names_n1()),
            "{ROW}: {what}: not Referenced by c2's metaClaim of n1: {error:?}"
        );
        assert_eq!(
            error.code(),
            Code::CMD_DELETE_REFERENCED,
            "{ROW}: {what}: the code"
        );
        assert_eq!(
            error.to_string(),
            "the metaClaim of \"c2\" names \"n1\", and the edit would leave it dangling",
            "{ROW}: {what}: the Display"
        );
    }
    assert_unchanged("the refused apply", &doc, &before);
    assert!(
        doc.get("c1")
            .is_some_and(SacmElement::has_preserved_content),
        "{ROW}: the refused apply removed c1's content"
    );
}

#[test]
fn lib_edit_016_a_delete_s_referenced_refusal_says_the_edit_would_leave_it_dangling() {
    // EditError::Referenced is shared with DeleteElement (LIB-EDIT-005): its
    // Display now names "the edit".
    let mut doc = Document::new();
    applied(
        &mut doc,
        CreateArgumentPackage::root(LangString::new("Arguments")).with_id("p"),
    );
    applied(
        &mut doc,
        CreateClaim::new("p", LangString::new("C1")).with_id("c1"),
    );
    applied(
        &mut doc,
        CreateClaim::new("p", LangString::new("C2")).with_id("c2"),
    );
    applied(
        &mut doc,
        SetReferences::new("c2", ReferenceEnd::MetaClaim, ["c1"]),
    );
    let error = refused(&doc, DeleteElement::new("c1"));
    assert_eq!(
        error.to_string(),
        "the metaClaim of \"c2\" names \"c1\", and the edit would leave it dangling",
        "{ROW}: the Display of a delete's Referenced"
    );
}

// ---------------------------------------------------------------------------
// 3. The preview reports what goes
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_the_preview_reports_what_goes_and_apply_preview_gives_its_mutation() {
    let mut doc = doc_a();
    let before = doc.clone();
    let preview = previewed(&doc, scrub("c1"));
    assert_unchanged("the preview", &doc, &before);
    let mutation = preview.mutation();
    assert_eq!(
        (
            ids(mutation.created_ids()),
            ids(mutation.changed_ids()),
            ids(mutation.deleted_ids()),
        ),
        (vec![], vec!["c1".to_owned(), "c2".to_owned()], vec![]),
        "{ROW}: the preview's created, changed and deleted ids"
    );
    assert_eq!(
        entries(mutation),
        [entry_a()],
        "{ROW}: the preview's discarded content"
    );
    assert_eq!(
        dangling(&preview),
        [(
            "c2".to_owned(),
            ReferenceEnd::MetaClaim,
            "n1".to_owned(),
            false
        )],
        "{ROW}: the preview's dangling references"
    );
    // The subclass is reported as the element held it.
    let held = before.get("c1").and_then(SacmElement::subclass);
    assert_eq!(
        mutation
            .discarded()
            .first()
            .and_then(DiscardedContent::subclass),
        held,
        "{ROW}: the reported subclass is not the one c1 held"
    );
    let applied_mutation = edit::apply_preview(&mut doc, &preview)
        .unwrap_or_else(|error| panic!("{ROW}: apply_preview refused it: {error}"));
    assert_eq!(
        &applied_mutation,
        preview.mutation(),
        "{ROW}: apply_preview's mutation is not the preview's"
    );
}

// ---------------------------------------------------------------------------
// 4. After the apply
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_after_the_discard_the_element_stays_and_the_document_saves_strictly() {
    let mut doc = doc_a();
    applied(&mut doc, scrub("c1"));
    let Some(c1) = doc.get("c1") else {
        panic!("{ROW}: c1 is gone");
    };
    assert_eq!(c1.kind(), ElementKind::Claim, "{ROW}: c1's kind");
    assert_eq!(
        c1.name().and_then(LangString::content),
        Some("C1"),
        "{ROW}: c1's name"
    );
    assert_eq!(c1.subclass(), None, "{ROW}: c1 keeps its subclass");
    assert!(
        !c1.has_preserved_content(),
        "{ROW}: c1 keeps preserved content"
    );
    assert!(
        doc.get("c2").is_some_and(|c2| c2.meta_claims().is_empty()),
        "{ROW}: c2 keeps its metaClaim of the freed n1"
    );
    assert!(
        !doc.has_preserved_content(),
        "{ROW}: the document still holds preserved content"
    );
    let strict = written(&doc, Mode::Strict);
    assert_eq!(strict, GOLDEN_A, "{ROW}: the strict write");
    assert_eq!(
        written(&doc, Mode::Tolerant),
        strict,
        "{ROW}: the tolerant write differs from the strict one"
    );
    let back = xmi::read(strict.as_bytes(), &ReadOptions::default())
        .unwrap_or_else(|error| panic!("{ROW}: the strict read refuses the output: {error}"));
    assert_eq!(
        back.diagnostics(),
        [],
        "{ROW}: the strict read of the output has diagnostics"
    );
    assert_eq!(
        semantic_compare(&doc, back.document()),
        [],
        "{ROW}: the output reads back with differences"
    );
}

// ---------------------------------------------------------------------------
// 5. Freed ids
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_the_freed_id_can_be_created_again() {
    let mut doc = doc_a();
    let create = || CreateClaim::new("p", LangString::new("N")).with_id("n1");
    assert!(!doc.is_id_free("n1"), "{ROW}: setup: n1 is free before");
    let error = refused(&doc, create());
    assert!(
        matches!(&error, EditError::DuplicateId { id, .. } if id.as_str() == "n1"),
        "{ROW}: a create with the preserved id n1 is not DuplicateId: {error:?}"
    );
    assert_eq!(error.code(), Code::CMD_DUPLICATE_ID, "{ROW}: the code");
    applied(&mut doc, scrub("c1"));
    assert!(
        doc.is_id_free("n1"),
        "{ROW}: n1 is not free after the discard"
    );
    let mutation = applied(&mut doc, create());
    assert_eq!(
        ids(mutation.created_ids()),
        ["n1"],
        "{ROW}: the create of n1 after the discard"
    );
}

// ---------------------------------------------------------------------------
// 6. Edges: nothing to discard, an unknown element
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_an_element_without_preserved_content_gives_an_empty_mutation() {
    let mut doc = doc_a();
    let before = doc.clone();
    let mutation = applied(&mut doc, DiscardPreservedContent::new("c3"));
    assert!(
        mutation.is_empty(),
        "{ROW}: the mutation is not empty: {mutation:?}"
    );
    assert!(
        mutation.discarded().is_empty(),
        "{ROW}: c3 reports discarded content"
    );
    assert!(
        doc == before,
        "{ROW}: the discard of c3 changed the document"
    );
    assert_ne!(
        doc.revision(),
        before.revision(),
        "{ROW}: an accepted discard gives no new revision"
    );
}

#[test]
fn lib_edit_016_an_unknown_element_is_element_not_found() {
    let mut doc = doc_a();
    let before = doc.clone();
    let operation = Operation::from(DiscardPreservedContent::new("nowhere"));
    let refusals = [
        edit::check(&doc, &operation).expect_err("LIB-EDIT-016: check accepted it"),
        edit::preview(&doc, &operation)
            .map(|preview| preview.mutation().clone())
            .expect_err("LIB-EDIT-016: preview accepted it"),
        edit::apply(&mut doc, operation.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
    ];
    for error in &refusals {
        assert!(
            matches!(error, EditError::ElementNotFound { element, .. } if element.as_str() == "nowhere"),
            "{ROW}: not ElementNotFound for nowhere: {error:?}"
        );
        assert_eq!(error.code(), Code::CMD_TARGET_NOT_FOUND, "{ROW}: the code");
    }
    assert_unchanged("the refused apply", &doc, &before);
}

// ---------------------------------------------------------------------------
// 7. One element only
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_only_the_element_s_own_content_goes() {
    // p holds v:colour, and c1's Description d1 holds the child v:extra.
    let text = variant(
        &fixture_a(),
        "xmlns:v=\"urn:vendor\" xmi:id=\"p\">",
        "xmlns:v=\"urn:vendor\" xmi:id=\"p\" v:colour=\"red\">",
    );
    let text = variant(
        &text,
        "<name content=\"C1\"/>",
        "<name content=\"C1\"/>\n    <description xmi:id=\"d1\"><content><value content=\"D\"/></content><v:extra/></description>",
    );
    let mut doc = document("fixture A with p's and d1's content", &text);
    let held =
        |doc: &Document, id: &str| doc.get(id).is_some_and(SacmElement::has_preserved_content);
    assert!(
        held(&doc, "p") && held(&doc, "d1"),
        "{ROW}: setup: p and d1 hold no preserved content"
    );
    let before = doc.clone();
    let mutation = applied(&mut doc, scrub("c1"));
    assert_eq!(
        entries(&mutation),
        [entry_a()],
        "{ROW}: the discard of c1 reports more than c1's own content"
    );
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c1", "c2"],
        "{ROW}: the changed ids"
    );
    assert!(held(&doc, "p"), "{ROW}: p's content went with c1's");
    assert!(held(&doc, "d1"), "{ROW}: d1's content went with c1's");
    assert!(!held(&doc, "c1"), "{ROW}: c1 keeps preserved content");
    assert!(
        doc.get("d1")
            .and_then(SacmElement::parent)
            .is_some_and(|parent| parent.id().as_str() == "c1"),
        "{ROW}: d1 is no longer c1's"
    );
    let differences = semantic_compare(&before, &doc);
    for id in ["p", "d1"] {
        assert!(
            !differences.contains(&Difference::PreservedContent {
                id: ElementId::from(id)
            }),
            "{ROW}: {id}'s preserved content differs: {differences:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 8. XMI metadata naming a freed id
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_xmi_metadata_naming_a_freed_id_is_a_metadata_reference() {
    let text = variant(
        &fixture_a(),
        "<name content=\"C3\"/>",
        "<name content=\"C3\"/>\n    <xmi:Extension xmi:idref=\"n1\"/>",
    );
    let mut doc = document("fixture A with c3's xmi:Extension", &text);
    let before = doc.clone();
    let scrubbing = Operation::from(scrub("c1"));
    let refusals = [
        edit::check(&doc, &scrubbing).expect_err("LIB-EDIT-016: check accepted it"),
        edit::preview(&doc, &scrubbing)
            .map(|preview| preview.mutation().clone())
            .expect_err("LIB-EDIT-016: preview accepted it"),
        edit::apply(&mut doc, scrubbing.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
    ];
    for error in &refusals {
        assert_eq!(
            metadata(error),
            Some((
                Some("c3".to_owned()),
                "xmi:Extension".to_owned(),
                "xmi:idref".to_owned(),
                "n1".to_owned()
            )),
            "{ROW}: not MetadataReference by c3's xmi:Extension: {error:?}"
        );
        assert_eq!(error.code(), Code::REF_DANGLING, "{ROW}: the code");
    }
    assert_unchanged("the refused apply", &doc, &before);
    // Under the default policy, c2's metaClaim is refused first.
    let error = refused(&doc, DiscardPreservedContent::new("c1"));
    assert_eq!(
        referenced(&error),
        Some(c2_names_n1()),
        "{ROW}: the default policy does not refuse Referenced first: {error:?}"
    );
}

// ---------------------------------------------------------------------------
// 9. The other policies
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_scrub_and_delete_referencing_relationships_on_fixture_b() {
    let doc = document("fixture B", &fixture_b());
    let both = [
        (
            "c2".to_owned(),
            ReferenceEnd::MetaClaim,
            "n1".to_owned(),
            false,
        ),
        ("i".to_owned(), ReferenceEnd::Source, "n1".to_owned(), false),
    ];
    for (policy, changed, deleted) in [
        (
            ReferenceDeletePolicy::ScrubReferences,
            &["c1", "c2", "i"][..],
            &[][..],
        ),
        (
            ReferenceDeletePolicy::DeleteReferencingRelationships,
            &["c1", "c2"][..],
            &["i"][..],
        ),
    ] {
        let discard = DiscardPreservedContent::new("c1").with_reference_policy(policy);
        let preview = previewed(&doc, discard.clone());
        let mutation = preview.mutation();
        assert_eq!(
            (ids(mutation.changed_ids()), ids(mutation.deleted_ids())),
            (
                changed
                    .iter()
                    .map(|id| (*id).to_owned())
                    .collect::<Vec<_>>(),
                deleted
                    .iter()
                    .map(|id| (*id).to_owned())
                    .collect::<Vec<_>>()
            ),
            "{ROW}: {policy:?}: the changed and deleted ids"
        );
        assert!(
            mutation.created_ids().is_empty(),
            "{ROW}: {policy:?}: created ids"
        );
        assert_eq!(
            dangling(&preview),
            both,
            "{ROW}: {policy:?}: the dangling references"
        );
        assert_eq!(
            entries(mutation),
            [entry_a()],
            "{ROW}: {policy:?}: the discarded content"
        );
        let mut after = doc.clone();
        let applied_mutation = applied(&mut after, discard);
        assert_eq!(
            &applied_mutation, mutation,
            "{ROW}: {policy:?}: apply differs from preview"
        );
        assert!(
            after
                .get("c2")
                .is_some_and(|c2| c2.meta_claims().is_empty()),
            "{ROW}: {policy:?}: c2 keeps its metaClaim of n1"
        );
        let sources = after.get("i").map(|i| ids(i.sources()));
        let expected = if deleted.is_empty() {
            Some(vec!["c2".to_owned()])
        } else {
            None
        };
        assert_eq!(sources, expected, "{ROW}: {policy:?}: i's sources after");
    }
}

// ---------------------------------------------------------------------------
// Check order, rows 3 and 4
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_an_interface_the_policy_deletes_for_its_bound_that_holds_a_claim_is_not_empty() {
    // Fixture A plus, after c3, an interface whose only `implements` is the
    // freed id n1, and which holds the Claim c4.
    let c3 = "<name content=\"C3\"/>\n  </argumentElement>\n";
    let interface = "  <argumentElement xmi:type=\"sacm:ArgumentPackageInterface\" \
                     xmi:id=\"api\" implements=\"n1\"><name content=\"API\"/>\
                     <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c4\">\
                     <name content=\"C4\"/></argumentElement></argumentElement>\n";
    let text = variant(&fixture_a(), c3, &format!("{c3}{interface}"));
    let mut doc = document("fixture A with the interface api", &text);
    let before = doc.clone();
    for policy in [
        ReferenceDeletePolicy::ScrubReferences,
        ReferenceDeletePolicy::DeleteReferencingRelationships,
    ] {
        let discard =
            Operation::from(DiscardPreservedContent::new("c1").with_reference_policy(policy));
        let refusals = [
            edit::check(&doc, &discard).expect_err("LIB-EDIT-016: check accepted it"),
            edit::preview(&doc, &discard)
                .map(|preview| preview.mutation().clone())
                .expect_err("LIB-EDIT-016: preview accepted it"),
            edit::apply(&mut doc, discard.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
        ];
        for error in &refusals {
            let named = match error {
                EditError::NotEmpty {
                    element, contained, ..
                } => Some((element.as_str().to_owned(), *contained)),
                _ => None,
            };
            assert_eq!(
                named,
                Some(("api".to_owned(), 1)),
                "{ROW}: {policy:?}: not NotEmpty naming api with one element: {error:?}"
            );
            assert_eq!(
                error.code(),
                Code::CMD_PACKAGE_NOT_EMPTY,
                "{ROW}: {policy:?}: the code"
            );
        }
        assert_unchanged(&format!("the refused {policy:?} apply"), &doc, &before);
    }
    // Under the default policy, c2's metaClaim is refused first.
    let error = refused(&doc, DiscardPreservedContent::new("c1"));
    assert_eq!(
        referenced(&error),
        Some(c2_names_n1()),
        "{ROW}: the default policy does not refuse Referenced first: {error:?}"
    );
}

#[test]
fn lib_edit_016_a_name_of_a_relationship_the_policy_deletes_that_a_remaining_end_names_is_a_part_reference()
 {
    // Fixture B with an `xmi:id` on i's name, which c3 cites.
    let text = variant(
        &fixture_b(),
        "<name content=\"I\"/>",
        "<name xmi:id=\"iname\" content=\"I\"/>",
    );
    let text = variant(
        &text,
        "xmi:id=\"c3\">",
        "xmi:id=\"c3\" isCitation=\"true\" citedElement=\"iname\">",
    );
    let mut doc = document("fixture B with c3 citing i's name", &text);
    let before = doc.clone();
    let discard = Operation::from(
        DiscardPreservedContent::new("c1")
            .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships),
    );
    let refusals = [
        edit::check(&doc, &discard).expect_err("LIB-EDIT-016: check accepted it"),
        edit::preview(&doc, &discard)
            .map(|preview| preview.mutation().clone())
            .expect_err("LIB-EDIT-016: preview accepted it"),
        edit::apply(&mut doc, discard.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
    ];
    for error in &refusals {
        let named = match error {
            EditError::PartReference {
                holder, end, id, ..
            } => Some((holder.as_str().to_owned(), *end, id.as_str().to_owned())),
            _ => None,
        };
        assert_eq!(
            named,
            Some(("c3".to_owned(), "citedElement", "iname".to_owned())),
            "{ROW}: not PartReference by c3's citedElement of iname: {error:?}"
        );
        assert_eq!(error.code(), Code::REF_DANGLING, "{ROW}: the code");
    }
    assert_unchanged("the refused apply", &doc, &before);
    // Under ScrubReferences i keeps the source c2 and stays, with its name.
    let mut scrubbed = doc.clone();
    let mutation = applied(&mut scrubbed, scrub("c1"));
    assert!(
        mutation.deleted_ids().is_empty() && scrubbed.contains("i"),
        "{ROW}: ScrubReferences deleted i: {mutation:?}"
    );
}

// ---------------------------------------------------------------------------
// What the discard frees and takes with it
// ---------------------------------------------------------------------------

/// An ArgumentPackage `p` holding `content`, with the namespaces of fixture A.
fn package_holding(content: &str) -> String {
    format!(
        r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor" xmi:id="p">
  <name content="P"/>
  {content}
</sacm:ArgumentPackage>
"#
    )
}

#[test]
fn lib_edit_016_a_policy_that_deletes_the_element_takes_its_content_with_it() {
    // i's only source is the id of its own preserved child: freeing it leaves
    // i below its source's lower bound, so ScrubReferences deletes i.
    let text = package_holding(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\"><name content=\"C1\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i\" source=\"n1\" target=\"c1\">         <name content=\"I\"/><v:note xmi:id=\"n1\"/></argumentElement>",
    );
    let mut doc = document("p with i holding its own source n1", &text);
    assert!(
        doc.get("i").is_some_and(SacmElement::has_preserved_content),
        "{ROW}: setup: i holds no preserved content"
    );
    let preview = previewed(&doc, scrub("i"));
    let mutation = applied(&mut doc, scrub("i"));
    assert_eq!(
        &mutation,
        preview.mutation(),
        "{ROW}: apply differs from preview"
    );
    assert_eq!(
        ids(mutation.deleted_ids()),
        ["i"],
        "{ROW}: the policy does not delete i"
    );
    assert!(
        mutation.changed_ids().is_empty() && mutation.created_ids().is_empty(),
        "{ROW}: a deleted element is listed changed, or something created: {mutation:?}"
    );
    assert_eq!(
        entries(&mutation),
        [Entry {
            element: "i".to_owned(),
            subclass: None,
            attributes: Vec::new(),
            children: vec![Child::Element(Some(VENDOR.to_owned()), "note".to_owned())],
        }],
        "{ROW}: the content of the deleted element is not reported"
    );
    assert_eq!(
        dangling(&preview),
        [("i".to_owned(), ReferenceEnd::Source, "n1".to_owned(), false)],
        "{ROW}: the dangling references"
    );
    assert!(!doc.contains("i"), "{ROW}: i is still in the document");
    assert!(
        doc.contains("c1") && doc.contains("p"),
        "{ROW}: an element the policy does not delete went"
    );
    assert!(
        doc.is_id_free("n1"),
        "{ROW}: n1 is not free after the discard"
    );
    assert!(
        !doc.has_preserved_content(),
        "{ROW}: the document still holds preserved content"
    );
    written(&doc, Mode::Strict);
}

#[test]
fn lib_edit_016_a_discard_releases_the_ids_its_content_names() {
    // c1 keeps `target`, which a Claim lacks, as preserved content; an
    // attribute named after a reference end counts as naming its value.
    let text = package_holding(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\" v:ref=\"x\" target=\"ghost\">         <name content=\"C1\"/></argumentElement>",
    );
    let mut doc = document("p with c1 keeping target=\"ghost\"", &text);
    assert!(
        doc.is_id_referenced("ghost") && !doc.is_id_free("ghost"),
        "{ROW}: setup: the kept attribute target does not name ghost"
    );
    let mutation = applied(&mut doc, DiscardPreservedContent::new("c1"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c1"],
        "{ROW}: the changed ids"
    );
    assert!(
        !doc.is_id_referenced("ghost") && doc.is_id_free("ghost"),
        "{ROW}: ghost is still named after the content that named it went"
    );
    let created = applied(
        &mut doc,
        CreateClaim::new("p", LangString::new("G")).with_id("ghost"),
    );
    assert_eq!(
        ids(created.created_ids()),
        ["ghost"],
        "{ROW}: the id the content named cannot be created"
    );
}

/// `doc`'s preview and apply of `discard`, which must agree.
fn previewed_and_applied(
    doc: &mut Document,
    discard: DiscardPreservedContent,
) -> (Preview, Mutation) {
    let preview = previewed(doc, discard.clone());
    let mutation = applied(doc, discard);
    assert_eq!(
        &mutation,
        preview.mutation(),
        "{ROW}: apply differs from preview"
    );
    (preview, mutation)
}

#[test]
fn lib_edit_016_a_relationship_that_keeps_another_source_stays_when_the_policy_deletes_the_element()
{
    // i1's only source is the id of its own preserved child, so freeing it
    // deletes i1; x loses n1 once and keeps c2. Each freed id counts once
    // against x's sources, though i1 goes too.
    let text = package_holding(
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c2\"><name content=\"C2\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c3\"><name content=\"C3\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i1\" source=\"n1\" target=\"c3\">         <name content=\"I1\"/><v:note xmi:id=\"n1\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"x\" source=\"n1 c2\" target=\"c3\">         <name content=\"X\"/></argumentElement>",
    );
    let mut doc = document("p with i1 holding its own source n1, and x", &text);
    let (preview, mutation) = previewed_and_applied(&mut doc, scrub("i1"));
    assert_eq!(
        (ids(mutation.deleted_ids()), ids(mutation.changed_ids())),
        (vec!["i1".to_owned()], vec!["x".to_owned()]),
        "{ROW}: the deleted and changed ids"
    );
    assert_eq!(
        dangling(&preview),
        [
            (
                "i1".to_owned(),
                ReferenceEnd::Source,
                "n1".to_owned(),
                false
            ),
            ("x".to_owned(), ReferenceEnd::Source, "n1".to_owned(), false),
        ],
        "{ROW}: the dangling references"
    );
    assert_eq!(
        doc.get("x").map(|x| ids(x.sources())),
        Some(vec!["c2".to_owned()]),
        "{ROW}: x's sources after"
    );
    written(&doc, Mode::Strict);
}

#[test]
fn lib_edit_016_a_binding_that_keeps_two_participants_stays_when_the_policy_deletes_the_element() {
    // The bound end participantPackage under DeleteReferencingRelationships:
    // i1 goes for its source n1, and the binding b loses n1 once and keeps
    // two distinct participants, pa and pb.
    let text = package_holding(
        "<argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"pa\"><name content=\"PA\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"pb\"><name content=\"PB\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c3\"><name content=\"C3\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i1\" source=\"n1\" target=\"c3\">         <name content=\"I1\"/><v:note xmi:id=\"n1\"/></argumentElement>
           <argumentElement xmi:type=\"sacm:ArgumentPackageBinding\" xmi:id=\"b\" participantPackage=\"n1 pa pb\">         <name content=\"B\"/></argumentElement>",
    );
    let mut doc = document(
        "p with i1 holding its own source n1, and the binding b",
        &text,
    );
    let discard = DiscardPreservedContent::new("i1")
        .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships);
    let (preview, mutation) = previewed_and_applied(&mut doc, discard);
    assert_eq!(
        (ids(mutation.deleted_ids()), ids(mutation.changed_ids())),
        (vec!["i1".to_owned()], vec!["b".to_owned()]),
        "{ROW}: the deleted and changed ids"
    );
    assert_eq!(
        dangling(&preview)
            .into_iter()
            .map(|(holder, end, id, _)| (holder, end, id))
            .collect::<Vec<_>>(),
        [
            ("i1".to_owned(), ReferenceEnd::Source, "n1".to_owned()),
            (
                "b".to_owned(),
                ReferenceEnd::ParticipantPackage,
                "n1".to_owned()
            ),
        ],
        "{ROW}: the dangling references"
    );
    assert_eq!(
        doc.get("b")
            .map(|b| ids(b.references(ReferenceEnd::ParticipantPackage))),
        Some(vec!["pa".to_owned(), "pb".to_owned()]),
        "{ROW}: b's participants after"
    );
}

#[test]
fn lib_edit_016_xmi_metadata_of_the_element_itself_naming_a_freed_id_is_a_metadata_reference() {
    // Check 5, the element's own metadata: an xmi:Extension inside c1 names
    // the id n1 of c1's preserved child.
    let text = variant(
        &fixture_a(),
        "<name content=\"C1\"/>",
        "<name content=\"C1\"/>
    <xmi:Extension xmi:idref=\"n1\"/>",
    );
    let mut doc = document("fixture A with c1's xmi:Extension", &text);
    let before = doc.clone();
    let scrubbing = Operation::from(scrub("c1"));
    let refusals = [
        edit::check(&doc, &scrubbing).expect_err("LIB-EDIT-016: check accepted it"),
        edit::preview(&doc, &scrubbing)
            .map(|preview| preview.mutation().clone())
            .expect_err("LIB-EDIT-016: preview accepted it"),
        edit::apply(&mut doc, scrubbing.clone()).expect_err("LIB-EDIT-016: apply accepted it"),
    ];
    for error in &refusals {
        assert_eq!(
            metadata(error),
            Some((
                Some("c1".to_owned()),
                "xmi:Extension".to_owned(),
                "xmi:idref".to_owned(),
                "n1".to_owned()
            )),
            "{ROW}: not MetadataReference by c1's own xmi:Extension: {error:?}"
        );
        assert_eq!(error.code(), Code::REF_DANGLING, "{ROW}: the code");
    }
    assert_unchanged("the refused apply", &doc, &before);
}

// ---------------------------------------------------------------------------
// 10. Batches and undo
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_a_discard_in_a_batch_is_one_step_and_a_snapshot_restores_it() {
    let mut doc = doc_a();
    let unchanged = doc.clone();
    let bytes_before = written(&doc, Mode::Tolerant);
    let next_before = next_claim_id(&doc);
    let expected = previewed(&doc, scrub("c1")).mutation().discarded().to_vec();

    let snapshot = doc.clone();
    let batch = edit::batch(&mut doc, |tx| -> Result<(), BatchError> {
        tx.apply(SetAssertionDeclaration::new(
            "c1",
            AssertionDeclaration::NeedsSupport,
        ))?;
        tx.apply(scrub("c1"))?;
        Ok(())
    })
    .unwrap_or_else(|error| panic!("{ROW}: the batch was refused: {error}"));
    assert_eq!(batch.mutations().len(), 2, "{ROW}: the batch's mutations");
    assert_eq!(
        batch.mutations().get(1).map(Mutation::discarded),
        Some(&expected[..]),
        "{ROW}: the batch's discard does not report the preview's content"
    );
    assert_eq!(
        ids(batch.changed_ids()),
        ["c1", "c2"],
        "{ROW}: the batch's changed ids"
    );
    assert!(
        doc.is_id_free("n1"),
        "{ROW}: setup: n1 is not free after the batch"
    );

    // Undo: restore the snapshot.
    doc = snapshot;
    assert!(
        doc == unchanged,
        "{ROW}: the restored snapshot is not the document before"
    );
    assert_eq!(
        written(&doc, Mode::Tolerant),
        bytes_before,
        "{ROW}: the restored snapshot writes other bytes"
    );
    let error = refused(
        &doc,
        CreateClaim::new("p", LangString::new("N")).with_id("n1"),
    );
    assert!(
        matches!(&error, EditError::DuplicateId { id, .. } if id.as_str() == "n1"),
        "{ROW}: n1 is not in use again after the undo: {error:?}"
    );
    assert_eq!(
        next_claim_id(&doc),
        next_before,
        "{ROW}: the next generated id after the undo"
    );
}

#[test]
fn lib_edit_016_a_refused_discard_in_a_batch_leaves_the_document_unchanged() {
    let mut doc = doc_a();
    let before = doc.clone();
    let operations = [
        Operation::from(SetName::new("c3", LangString::new("Renamed"))),
        Operation::from(DiscardPreservedContent::new("c1")),
    ];
    let error =
        edit::apply_all(&mut doc, operations).expect_err("LIB-EDIT-016: the batch was accepted");
    assert_eq!(error.index(), 1, "{ROW}: the refused index");
    assert_eq!(
        referenced(error.error()),
        Some(c2_names_n1()),
        "{ROW}: the batch's refusal: {error:?}"
    );
    assert_unchanged("the refused batch", &doc, &before);
}

// ---------------------------------------------------------------------------
// 11. Report forms
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_a_kept_literal_is_reported_as_read_and_the_declaration_stays_asserted() {
    let text = variant(
        &fixture_a(),
        "xmi:id=\"c3\">",
        "xmi:id=\"c3\" assertionDeclaration=\"Assumed\">",
    );
    let output = read("fixture A with c3's Assumed", &text);
    assert!(
        output
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == Code::ENUM_INVALID_LITERAL
                && diagnostic.severity() == Severity::Warning),
        "{ROW}: setup: no SACM-ENUM-001 Warning for Assumed"
    );
    let mut doc = output.into_document();
    let mutation = applied(&mut doc, DiscardPreservedContent::new("c3"));
    assert_eq!(
        entries(&mutation),
        [Entry {
            element: "c3".to_owned(),
            subclass: None,
            attributes: vec![(
                None,
                "assertionDeclaration".to_owned(),
                "Assumed".to_owned()
            )],
            children: vec![],
        }],
        "{ROW}: the discard of c3's kept assertionDeclaration"
    );
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c3"],
        "{ROW}: the changed ids"
    );
    assert_eq!(
        doc.get("c3").and_then(SacmElement::assertion_declaration),
        Some(AssertionDeclaration::Asserted),
        "{ROW}: c3's declaration is not asserted after the discard"
    );
}

#[test]
fn lib_edit_016_attributes_are_reported_in_input_order_and_children_in_held_order() {
    // Fixture A with c1's attributes swapped and its text before its child.
    let text = variant(
        &fixture_a(),
        "status=\"open\" v:colour=\"red\"",
        "v:colour=\"red\" status=\"open\"",
    );
    let text = variant(
        &text,
        "    <name content=\"C1\"/>\n    <v:note xmi:id=\"n1\">kept</v:note>\n    stray\n",
        "    stray\n    <name content=\"C1\"/>\n    <v:note xmi:id=\"n1\">kept</v:note>\n",
    );
    let doc = document("fixture A reordered", &text);
    let preview = previewed(&doc, scrub("c1"));
    assert_eq!(
        entries(preview.mutation()),
        [Entry {
            element: "c1".to_owned(),
            subclass: Some((PROFILE.to_owned(), "Proposition".to_owned())),
            attributes: vec![
                (
                    Some(VENDOR.to_owned()),
                    "colour".to_owned(),
                    "red".to_owned()
                ),
                (None, "status".to_owned(), "open".to_owned()),
            ],
            children: vec![
                Child::Text("stray".to_owned()),
                Child::Element(Some(VENDOR.to_owned()), "note".to_owned()),
            ],
        }],
        "{ROW}: the reordered discard"
    );
}

// ---------------------------------------------------------------------------
// 12. A subclass only
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_016_a_subclass_only_discard_differs_only_in_preserved_content() {
    let text = variant(&fixture_a(), " status=\"open\" v:colour=\"red\"", "");
    let text = variant(
        &text,
        "    <v:note xmi:id=\"n1\">kept</v:note>\n    stray\n",
        "",
    );
    let text = variant(&text, " metaClaim=\"n1\"", "");
    let before = document("fixture A with c1's subclass only", &text);
    let mut doc = before.clone();
    let mutation = applied(&mut doc, DiscardPreservedContent::new("c1"));
    assert_eq!(
        entries(&mutation),
        [Entry {
            element: "c1".to_owned(),
            subclass: Some((PROFILE.to_owned(), "Proposition".to_owned())),
            attributes: vec![],
            children: vec![],
        }],
        "{ROW}: the subclass-only discard"
    );
    let differences = semantic_compare(&before, &doc);
    assert_eq!(
        differences,
        [Difference::PreservedContent {
            id: ElementId::from("c1")
        }],
        "{ROW}: semantic_compare of the subclass-only discard"
    );
    let differing: Vec<ElementId> = differences
        .iter()
        .filter_map(|difference| difference.element_id().cloned())
        .collect();
    assert_eq!(
        mutation.changed_ids(),
        &differing[..],
        "{ROW}: changed_ids is not what semantic_compare reports"
    );
}

// ---------------------------------------------------------------------------
// 13. Serde
// ---------------------------------------------------------------------------

/// `DiscardPreservedContent::new("c1")` as an `Operation`, compact.
#[cfg(feature = "serde")]
const DISCARD_JSON: &str =
    r#"{"type":"DiscardPreservedContent","element":"c1","reference_policy":"RejectIfReferenced"}"#;

/// The mutation of fixture A's scrubbing discard of c1, compact.
#[cfg(feature = "serde")]
const MUTATION_A_JSON: &str = concat!(
    r#"{"operation":{"type":"DiscardPreservedContent","element":"c1","reference_policy":"ScrubReferences"},"#,
    r#""created_ids":[],"changed_ids":["c1","c2"],"deleted_ids":[],"#,
    r#""discarded":[{"element":"c1","#,
    r#""subclass":{"namespace":"urn:example:profile","name":"Proposition"},"#,
    r#""attributes":[{"namespace":null,"name":"status","value":"open"},"#,
    r#"{"namespace":"urn:vendor","name":"colour","value":"red"}],"#,
    r#""children":[{"type":"Element","namespace":"urn:vendor","name":"note"},"#,
    r#"{"type":"Text","text":"stray"}]}]}"#,
);

/// `value` as compact JSON.
#[cfg(feature = "serde")]
fn to_json<T: serde::Serialize + std::fmt::Debug>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|error| panic!("{ROW}: {value:?} does not serialize: {error}"))
}

/// `text` read as a `T`, which it must be.
#[cfg(feature = "serde")]
fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> T {
    serde_json::from_str(text)
        .unwrap_or_else(|error| panic!("{ROW}: {text} does not read: {error}"))
}

/// `valid` reads as a `T`, and `valid` with its first `from` replaced by
/// `to` is refused as data.
#[cfg(feature = "serde")]
fn assert_refused<T: serde::de::DeserializeOwned + std::fmt::Debug>(
    what: &str,
    valid: &str,
    from: &str,
    to: &str,
) {
    let invalid = valid.replacen(from, to, 1);
    assert_ne!(
        invalid, valid,
        "{ROW}: setup: {what}: {from:?} is not in {valid}"
    );
    if let Err(error) = serde_json::from_str::<T>(valid) {
        panic!("{ROW}: setup: {what}: the valid twin does not read: {error}");
    }
    match serde_json::from_str::<T>(&invalid) {
        Ok(value) => panic!("{ROW}: {what}: {invalid} was read, as {value:?}"),
        Err(error) => assert!(
            error.is_data(),
            "{ROW}: {what}: refused as malformed JSON, not as data: {error}"
        ),
    }
}

#[cfg(feature = "serde")]
fn assert_serde<T: serde::Serialize + serde::de::DeserializeOwned>() {}

#[cfg(feature = "serde")]
#[test]
fn lib_edit_016_the_discard_round_trips_as_json_and_defaults_its_policy() {
    assert_serde::<DiscardPreservedContent>();
    assert_serde::<DiscardedContent>();
    assert_serde::<DiscardedAttribute>();
    assert_serde::<DiscardedChild>();
    let discard = DiscardPreservedContent::new("c1");
    let operation = Operation::from(discard.clone());
    assert_eq!(
        to_json(&operation),
        DISCARD_JSON,
        "{ROW}: the operation's JSON"
    );
    assert_eq!(
        from_json::<Operation>(DISCARD_JSON),
        operation,
        "{ROW}: the operation's JSON does not read back"
    );
    let bare = r#"{"element":"c1","reference_policy":"RejectIfReferenced"}"#;
    assert_eq!(to_json(&discard), bare, "{ROW}: the bare struct's JSON");
    assert_eq!(
        from_json::<DiscardPreservedContent>(bare),
        discard,
        "{ROW}: the bare struct's JSON does not read back"
    );
    for (policy, name) in [
        (ReferenceDeletePolicy::ScrubReferences, "ScrubReferences"),
        (
            ReferenceDeletePolicy::DeleteReferencingRelationships,
            "DeleteReferencingRelationships",
        ),
    ] {
        let operation = Operation::from(discard.clone().with_reference_policy(policy));
        let json = DISCARD_JSON.replace("RejectIfReferenced", name);
        assert_eq!(to_json(&operation), json, "{ROW}: {name}: the JSON");
        assert_eq!(
            from_json::<Operation>(&json),
            operation,
            "{ROW}: {name}: read back"
        );
    }
    assert_eq!(
        from_json::<Operation>(r#"{"type":"DiscardPreservedContent","element":"c1"}"#),
        operation,
        "{ROW}: a missing reference_policy does not read as RejectIfReferenced"
    );
    assert_refused::<Operation>(
        "a delete's package_policy on a discard",
        DISCARD_JSON,
        r#""reference_policy""#,
        r#""package_policy":"RejectIfNonEmpty","reference_policy""#,
    );
    assert_refused::<Operation>(
        "a discard without element",
        DISCARD_JSON,
        r#""element":"c1","#,
        "",
    );
    assert_refused::<Operation>(
        "an unknown policy",
        DISCARD_JSON,
        "RejectIfReferenced",
        "RejectIfNonEmpty",
    );
}

#[cfg(feature = "serde")]
#[test]
fn lib_edit_016_every_mutation_writes_discarded_after_deleted_ids() {
    let mut doc = doc_a();
    let renamed = applied(&mut doc.clone(), SetName::new("c3", LangString::new("C3!")));
    assert!(
        to_json(&renamed).ends_with(r#""changed_ids":["c3"],"deleted_ids":[],"discarded":[]}"#),
        "{ROW}: another operation's mutation does not end with \"discarded\":[]: {}",
        to_json(&renamed)
    );
    let mutation = applied(&mut doc, scrub("c1"));
    assert_eq!(
        to_json(&mutation),
        MUTATION_A_JSON,
        "{ROW}: the discard's mutation JSON"
    );
    assert_eq!(
        from_json::<Mutation>(MUTATION_A_JSON),
        mutation,
        "{ROW}: the discard's mutation JSON does not read back"
    );
    // A missing "discarded" reads as none.
    let written = to_json(&renamed);
    let without = written.replacen(r#","discarded":[]"#, "", 1);
    assert_ne!(without, written, "{ROW}: setup: no \"discarded\" key");
    let read: Mutation = from_json(&without);
    assert_eq!(
        read, renamed,
        "{ROW}: a missing \"discarded\" does not read as []"
    );
    assert!(
        read.discarded().is_empty(),
        "{ROW}: a missing \"discarded\" is not empty"
    );
}

#[cfg(feature = "serde")]
#[test]
fn lib_edit_016_a_discarded_entry_with_an_unknown_or_a_missing_key_is_refused() {
    let refuse = |what: &str, from: &str, to: &str| {
        assert_refused::<Mutation>(what, MUTATION_A_JSON, from, to);
    };
    refuse(
        "an unknown key in a DiscardedContent",
        r#""discarded":[{"element":"c1","#,
        r#""discarded":[{"holder":"c1","element":"c1","#,
    );
    refuse(
        "an unknown key in a subclass",
        r#""name":"Proposition"}"#,
        r#""name":"Proposition","prefix":"p"}"#,
    );
    refuse(
        "an unknown key in a DiscardedAttribute",
        r#""value":"open"}"#,
        r#""value":"open","prefix":null}"#,
    );
    refuse(
        "an unknown key in an element child",
        r#""name":"note"}"#,
        r#""name":"note","id":"n1"}"#,
    );
    refuse(
        "an unknown key in a text child",
        r#""text":"stray"}"#,
        r#""text":"stray","trimmed":true}"#,
    );
    refuse(
        "an unknown child type",
        r#""type":"Text""#,
        r#""type":"Comment""#,
    );
    // Every key of an entry is required (ADR 0030 R3: no builder sets one).
    for (what, key) in [
        ("element", r#""discarded":[{"element":"c1","#),
        (
            "subclass",
            r#""subclass":{"namespace":"urn:example:profile","name":"Proposition"},"#,
        ),
        (
            "attributes",
            r#""attributes":[{"namespace":null,"name":"status","value":"open"},{"namespace":"urn:vendor","name":"colour","value":"red"}],"#,
        ),
        ("an attribute's namespace", r#""namespace":null,"#),
        ("an attribute's value", r#","value":"open""#),
        ("a child's type", r#""type":"Element","#),
        ("a text's text", r#","text":"stray""#),
    ] {
        let to = if key.starts_with(r#""discarded""#) {
            r#""discarded":[{"#
        } else {
            ""
        };
        refuse(&format!("a DiscardedContent without {what}"), key, to);
    }
}

#[cfg(feature = "serde")]
#[test]
fn lib_edit_016_the_preview_writes_the_golden_json() {
    let preview = previewed(&doc_a(), scrub("c1"));
    let written = to_json(&preview);
    let Some(rest) = written.strip_prefix(r#"{"revision":"#) else {
        panic!("{ROW}: the preview does not start with its revision: {written}");
    };
    let digits = rest.split(',').next().unwrap_or_default();
    assert!(
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()),
        "{ROW}: the revision is not a number: {written}"
    );
    let masked = format!(r#"{{"revision":0{}"#, &rest[digits.len()..]);
    let expected = format!(
        r#"{{"revision":0,"mutation":{MUTATION_A_JSON},"dangling_references":[{{"holder":"c2","end":"metaClaim","id":"n1","crosses_package":false}}]}}"#
    );
    assert_eq!(masked, expected, "{ROW}: the preview's JSON");
}

// ---------------------------------------------------------------------------
// 14. The docs
// ---------------------------------------------------------------------------

/// The text of `relative`, from the crate's directory.
fn text_of(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{ROW}: setup: cannot read {}: {error}", path.display()))
}

/// The cells of the catalog row of `code`, which must be the only one.
fn catalog_row(code: &str) -> String {
    let catalog = text_of(&format!("../../{CATALOG}"));
    let rows: Vec<&str> = catalog
        .lines()
        .filter(|line| line.starts_with(&format!("| {code} |")))
        .collect();
    match rows.as_slice() {
        [row] => (*row).to_owned(),
        other => panic!(
            "{ROW}: {CATALOG} has {} rows for {code}, not one",
            other.len()
        ),
    }
}

/// The `///` doc comment of the item on the line `line` of `source`: the
/// run of `///` lines above it, attributes skipped, joined by spaces.
fn doc_of(source: &str, line: &str, file: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let Some(at) = lines.iter().position(|candidate| *candidate == line) else {
        panic!("{ROW}: setup: {file} has no line {line:?}");
    };
    let mut doc: Vec<&str> = lines[..at]
        .iter()
        .rev()
        .copied()
        .map(str::trim_start)
        .skip_while(|line| line.starts_with("#["))
        .take_while(|line| line.starts_with("///"))
        .map(|line| line.trim_start_matches('/').trim())
        .collect();
    doc.reverse();
    doc.join(" ")
}

/// `text` with every run of white space one space.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The old fix advice, which the discard replaces.
const DELETE_THE_HOLDERS: &str = "delete the elements that hold";

#[test]
fn lib_edit_016_the_strict_save_refusal_s_fix_names_the_discard() {
    let row = catalog_row("SACM-XMI-006");
    assert!(
        row.contains("`edit::DiscardPreservedContent`"),
        "{ROW}: the SACM-XMI-006 row does not name `edit::DiscardPreservedContent`: {row}"
    );
    assert!(
        !row.contains(DELETE_THE_HOLDERS),
        "{ROW}: the SACM-XMI-006 row still says to delete the holders: {row}"
    );
    for (file, line) in [
        (
            "src/diagnostic.rs",
            "    pub const XMI_STRICT_SAVE_REFUSED: Code = Code::from_static(\"SACM-XMI-006\");",
        ),
        ("src/xmi.rs", "    PreservedContent {"),
    ] {
        let doc = collapsed(&doc_of(&text_of(file), line, file));
        assert!(
            doc.contains("DiscardPreservedContent"),
            "{ROW}: the doc of {line:?} in {file} does not name the discard: {doc}"
        );
        assert!(
            !doc.contains(DELETE_THE_HOLDERS),
            "{ROW}: the doc of {line:?} in {file} still says to delete the holders: {doc}"
        );
    }
}

#[test]
fn lib_edit_016_the_referenced_row_covers_the_discard() {
    let row = catalog_row("SACM-CMD-002");
    assert!(
        row.contains("DiscardPreservedContent"),
        "{ROW}: the SACM-CMD-002 row does not cover the discard: {row}"
    );
    assert!(
        row.contains("LIB-EDIT-016"),
        "{ROW}: the SACM-CMD-002 row does not name LIB-EDIT-016: {row}"
    );
}

#[test]
fn lib_edit_016_the_guide_and_the_module_docs_show_the_discard() {
    let guide = collapsed(&text_of("GUIDE.md"));
    let bullet = "- **Save as SACM 2.3 what a tolerant read kept:** discard it, element by \
                  element, with `edit::DiscardPreservedContent`; preview first to see what goes.";
    assert!(
        guide.contains(bullet),
        "{ROW}: GUIDE.md does not hold the bullet {bullet:?}"
    );
    let edit = text_of("src/edit.rs");
    let heading = |title: &str| {
        edit.lines()
            .position(|line| line == format!("//! # {title}"))
            .unwrap_or_else(|| panic!("{ROW}: src/edit.rs has no module-docs section {title:?}"))
    };
    let deleting = heading("Deleting an element");
    let discarding = heading("Discarding preserved content");
    let moving = heading("Moving and copying elements");
    assert!(
        deleting < discarding && discarding < moving,
        "{ROW}: \"Discarding preserved content\" is not right after \"Deleting an element\""
    );
}
