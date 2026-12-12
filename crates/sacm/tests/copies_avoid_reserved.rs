//! Tests that a copy can avoid reserved ids (LIB-EDIT-031; ADR 0019
//! amendment 7; GitHub issue #183).
//!
//! Issue #183: an application reserves the ids a review names
//! (`Document::reserve_ids`). A pattern copied into the case with
//! `CopyElements` keeps an element's id that is free in the target, reserved
//! or not, so the review would read the pattern's element as the one it
//! names. SACM 2.3 is silent on ids; XMI 2.5.1 §7.6.1 requires only that an
//! `xmi:id` is unique within the file. So:
//!
//! - `CopyElements::avoiding_reserved(self) -> Self` treats every id reserved
//!   in the target as taken, for the copied elements' ids and their parts'
//!   ids: a reserved element id gets a generated id, which references within
//!   the copy follow, and a reserved part id is dropped.
//! - **Preserved content and XMI metadata** keep their ids, reserved or not
//!   (ADR 0042 D5, D6), and a reference in them to an id the copy changes or
//!   drops, a reserved one included, refuses the copy with `DuplicateId`
//!   (SACM-CMD-004).
//! - **Default unchanged.** Without the switch a copy keeps a reserved id that
//!   is free in the target, so cut and paste keeps an element's id (ADR 0019
//!   amendment 6).
//! - **The switch is part of the operation value**: `==`, `check`, `preview`,
//!   `apply_preview` and batches carry it.
//!
//! Every target starts from the ArgumentPackage root `p`.

use sacm::diagnostic::Code;
use sacm::edit::{
    self, CopyElements, CreateArgumentPackage, CreateAssertedInference, CreateClaim, DeleteElement,
    EditError, Mutation, Operation,
};
use sacm::model::{Document, ElementId, LangString, SacmElement};
use sacm::xmi::{self, Mode, ReadOptions, WriteOptions};

const ROW: &str = "LIB-EDIT-031";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn en(content: &str) -> LangString {
    LangString::new(content).with_lang("en")
}

fn id(value: &str) -> ElementId {
    ElementId::from(value)
}

fn ids(values: &[&str]) -> Vec<ElementId> {
    values.iter().copied().map(ElementId::from).collect()
}

/// Applies `operation`, which must be accepted, to `doc`, and asserts that
/// `check` accepts it and that `preview` gives the same Mutation.
fn apply(what: &str, doc: &mut Document, operation: impl Into<Operation>) -> Mutation {
    let operation = operation.into();
    assert_eq!(
        edit::check(doc, &operation),
        Ok(()),
        "{ROW}: {what}: check refuses {operation:?}"
    );
    let preview = match edit::preview(doc, &operation) {
        Ok(preview) => preview,
        Err(error) => panic!("{ROW}: {what}: the preview of {operation:?} was refused: {error}"),
    };
    match edit::apply(doc, operation.clone()) {
        Ok(mutation) => {
            assert_eq!(
                mutation.created_ids(),
                preview.mutation().created_ids(),
                "{ROW}: {what}: preview and apply create the same ids"
            );
            mutation
        }
        Err(error) => panic!("{ROW}: {what}: {operation:?} was refused: {error} ({error:?})"),
    }
}

/// Refuses `copy` on `doc` with `apply`, `check` and `preview`, which must
/// agree, and asserts that the document is `==` to before, with the same
/// revision and the same next generated Claim id. Returns the refusal.
fn refused(what: &str, doc: &Document, copy: CopyElements) -> EditError {
    let operation = Operation::from(copy);
    let mut after = doc.clone();
    let revision = after.revision();
    let error = match edit::apply(&mut after, operation.clone()) {
        Ok(mutation) => panic!("{ROW}: {what}: {operation:?} was accepted: {mutation:?}"),
        Err(error) => error,
    };
    assert!(
        after == *doc,
        "{ROW}: {what}: after the refusal {error:?} the target is not == to before"
    );
    assert!(
        after.revision() == revision,
        "{ROW}: {what}: the refusal {error:?} changed the revision"
    );
    assert_eq!(
        next_claim(what, &after),
        next_claim(what, doc),
        "{ROW}: {what}: the refusal {error:?} changed the next generated id"
    );
    assert_eq!(
        edit::check(doc, &operation),
        Err(error.clone()),
        "{ROW}: {what}: check answers otherwise than apply"
    );
    assert_eq!(
        edit::preview(doc, &operation).map(|preview| preview.mutation().clone()),
        Err(error.clone()),
        "{ROW}: {what}: preview answers otherwise than apply"
    );
    error
}

/// A document holding only the ArgumentPackage root `p`, built by an edit.
fn start() -> Document {
    let mut doc = Document::new();
    apply(
        "setup: the root p",
        &mut doc,
        CreateArgumentPackage::root(en("P")).with_id("p"),
    );
    doc
}

/// [`start`] with Claims under `p` with the ids `claims`, in order.
fn target(claims: &[&str]) -> Document {
    let mut doc = start();
    for claim in claims {
        apply(
            "setup: a target Claim",
            &mut doc,
            CreateClaim::new("p", en("A target claim")).with_id(*claim),
        );
    }
    doc
}

/// A pattern: the ArgumentPackage root `d` holding Claims with the ids
/// `claims`, in order, then, if `inference` is `(source, target)`, the
/// AssertedInference `i1` from `source` to `target`.
fn draft(claims: &[&str], inference: Option<(&str, &str)>) -> Document {
    let mut doc = Document::new();
    apply(
        "setup: the draft root d",
        &mut doc,
        CreateArgumentPackage::root(en("Draft")).with_id("d"),
    );
    for claim in claims {
        apply(
            "setup: a draft Claim",
            &mut doc,
            CreateClaim::new("d", en("A draft claim")).with_id(*claim),
        );
    }
    if let Some((source, target)) = inference {
        apply(
            "setup: the draft AssertedInference i1",
            &mut doc,
            CreateAssertedInference::new("d", en("I"), [source], target).with_id("i1"),
        );
    }
    doc
}

/// Reads `input` in tolerant mode.
fn read_tolerant(what: &str, input: &str) -> Document {
    match xmi::read(
        input.as_bytes(),
        &ReadOptions::default().with_mode(Mode::Tolerant),
    ) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: setup: {what} does not read: {error}"),
    }
}

/// An ArgumentPackage `id` holding `body`, in a document of its own.
fn package_of(id: &str, body: &str) -> String {
    format!(
        r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="{id}"><name content="{id}"/>{body}</sacm:ArgumentPackage>"#
    )
}

/// `CopyElements::new` under `parent`, which must succeed.
fn copy_of(what: &str, source: &Document, elements: &[&str], parent: &str) -> CopyElements {
    match CopyElements::new(source, elements.iter().copied(), parent) {
        Ok(copy) => copy,
        Err(error) => panic!("{ROW}: {what}: CopyElements::new refused {elements:?}: {error}"),
    }
}

/// The id the next Claim created under `p` without an id gets, observed on a
/// clone so that `doc` is unchanged.
fn next_claim(what: &str, doc: &Document) -> String {
    let mut probe = doc.clone();
    match edit::apply(&mut probe, CreateClaim::new("p", en("Probe"))) {
        Ok(mutation) => match mutation.created_ids() {
            [only] => only.as_str().to_owned(),
            other => panic!("{ROW}: {what}: the probe created {other:?}"),
        },
        Err(error) => panic!("{ROW}: {what}: the probe was refused: {error}"),
    }
}

/// The element `value` of `doc`, which must hold it.
fn get<'d>(doc: &'d Document, value: &str) -> SacmElement<'d> {
    match doc.get(value) {
        Some(found) => found,
        None => panic!("{ROW}: the document has no {value:?}"),
    }
}

/// Writes `doc` strictly, which must succeed.
fn write(what: &str, doc: &Document) -> String {
    match xmi::write(doc, &WriteOptions::default()) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: the write was refused: {error}"),
    }
}

/// The id `DuplicateId` refuses with, or a panic naming the other refusal.
fn duplicate_id(what: &str, error: &EditError) -> String {
    match error {
        EditError::DuplicateId { id, .. } => id.as_str().to_owned(),
        other => panic!("{ROW}: {what}: refused with {other:?}, not DuplicateId"),
    }
}

// ---------------------------------------------------------------------------
// Acceptance 1 to 3: element ids, references and part ids
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_031_a_reserved_element_id_gets_a_generated_id() {
    let mut doc = start();
    doc.reserve_ids(["h1", "claim_1"]);
    let copy = copy_of(
        "h1, h2 of the draft",
        &draft(&["h1", "h2"], None),
        &["h1", "h2"],
        "p",
    )
    .avoiding_reserved();
    let source_ids = copy.source_ids().to_vec();
    let mutation = apply("the copy avoiding reserved ids", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_2", "h2"]),
        "{ROW}: the reserved h1 gets a generated id that skips the reserved claim_1; h2 is kept"
    );
    let pairs: Vec<(&str, &str)> = source_ids
        .iter()
        .zip(mutation.created_ids())
        .map(|(source, created)| (source.as_str(), created.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [("h1", "claim_2"), ("h2", "h2")],
        "{ROW}: the i-th created id is the copy of source_ids()[i]"
    );
    assert!(
        !doc.contains("h1") && doc.is_id_free("h1"),
        "{ROW}: the copy keeps no reserved id: h1 stays free"
    );
    assert!(
        doc.is_id_reserved("h1") && doc.is_id_reserved("claim_1"),
        "{ROW}: h1 and claim_1 stay reserved after the copy"
    );
    assert_eq!(
        get(&doc, "claim_2")
            .parent()
            .map(|parent| parent.id().as_str().to_owned()),
        Some("p".to_owned()),
        "{ROW}: the copy of h1 is under p"
    );
    assert_eq!(
        next_claim("after the copy", &doc),
        "claim_3",
        "{ROW}: the next generated Claim id continues after claim_2"
    );
}

#[test]
fn lib_edit_031_references_within_the_copy_follow_the_new_id() {
    let pattern = draft(&["h1", "top"], Some(("h1", "top")));

    // (a) Both ends are copied, and both are reserved.
    let mut doc = start();
    doc.reserve_ids(["h1", "top"]);
    let copy = copy_of("h1, top, i1", &pattern, &["h1", "top", "i1"], "p").avoiding_reserved();
    let mutation = apply("the copy of h1, top and i1", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_1", "claim_2", "i1"]),
        "{ROW}: the reserved h1 and top get generated ids; i1 is kept"
    );
    assert_eq!(
        get(&doc, "i1").sources(),
        ids(&["claim_1"]),
        "{ROW}: i1's source follows the copy of h1"
    );
    assert_eq!(
        get(&doc, "i1").target(),
        Some(&id("claim_2")),
        "{ROW}: i1's target follows the copy of top"
    );

    // (b) The target is not copied: the reference is kept as written.
    let mut doc = target(&["top"]);
    doc.reserve_ids(["h1", "top"]);
    let copy = copy_of("h1, i1", &pattern, &["h1", "i1"], "p").avoiding_reserved();
    let mutation = apply("the copy of h1 and i1", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_1", "i1"]),
        "{ROW}: the reserved h1 gets a generated id; i1 is kept"
    );
    assert_eq!(
        get(&doc, "i1").sources(),
        ids(&["claim_1"]),
        "{ROW}: i1's source follows the copy of h1"
    );
    assert_eq!(
        get(&doc, "i1").target(),
        Some(&id("top")),
        "{ROW}: a reference to an element not copied is kept as written, reserved or not"
    );
}

#[test]
fn lib_edit_031_a_reserved_part_id_is_dropped() {
    let source = read_tolerant(
        "the source",
        &package_of(
            "s",
            r#"<argumentElement xmi:type="sacm:Claim" xmi:id="k"><name xmi:id="k_name" content="K"/><description xmi:id="k_d"><content xmi:id="k_d_content"><value xmi:id="k_d_v" lang="en" content="Why"/></content></description></argumentElement>"#,
        ),
    );
    let mut doc = start();
    doc.reserve_ids(["k_name", "k_d_v"]);
    let mut control = doc.clone();

    let copy = copy_of("k", &source, &["k"], "p").avoiding_reserved();
    let mutation = apply("the copy of k avoiding reserved ids", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["k", "k_d"]),
        "{ROW}: the element ids k and k_d, not reserved, are kept"
    );
    assert_eq!(
        get(&doc, "k").name_id(),
        None,
        "{ROW}: the name whose xmi:id k_name is reserved is copied without one"
    );
    assert_eq!(
        get(&doc, "k").name().and_then(LangString::content),
        Some("K"),
        "{ROW}: the name is still copied, content K"
    );
    assert_eq!(
        get(&doc, "k_d").content_id(),
        Some(&id("k_d_content")),
        "{ROW}: the content id k_d_content, not reserved, is kept"
    );
    assert_eq!(
        get(&doc, "k_d").content_value_ids(),
        [None],
        "{ROW}: the value whose xmi:id k_d_v is reserved is copied without one"
    );
    assert_eq!(
        get(&doc, "k_d").content().map(|content| content
            .values()
            .iter()
            .map(|value| (value.lang(), value.content()))
            .collect::<Vec<_>>()),
        Some(vec![(Some("en"), Some("Why"))]),
        "{ROW}: the value is still copied, lang en and content Why"
    );
    assert!(
        doc.is_id_free("k_name") && doc.is_id_free("k_d_v"),
        "{ROW}: the reserved part ids k_name and k_d_v stay free"
    );

    // Without the switch, the reserved part ids are kept.
    let copy = copy_of("k", &source, &["k"], "p");
    let mutation = apply("the plain copy of k", &mut control, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["k", "k_d"]),
        "{ROW}: control: the plain copy keeps k and k_d"
    );
    assert_eq!(
        get(&control, "k").name_id(),
        Some(&id("k_name")),
        "{ROW}: control: without the switch the reserved name id k_name is kept"
    );
    assert_eq!(
        get(&control, "k_d").content_id(),
        Some(&id("k_d_content")),
        "{ROW}: control: without the switch the content id k_d_content is kept"
    );
    assert_eq!(
        get(&control, "k_d").content_value_ids(),
        [Some(id("k_d_v"))],
        "{ROW}: control: without the switch the reserved value id k_d_v is kept"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 4 and 5: the default is unchanged
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_031_without_the_switch_a_copy_keeps_a_reserved_id() {
    // (a) Acceptance 1's copy without the switch.
    let mut doc = start();
    doc.reserve_ids(["h1", "claim_1"]);
    let copy = copy_of(
        "h1, h2 of the draft",
        &draft(&["h1", "h2"], None),
        &["h1", "h2"],
        "p",
    );
    let mutation = apply("the plain copy", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["h1", "h2"]),
        "{ROW}: without the switch the reserved h1, free in the target, is kept"
    );

    // (b) Cut and paste of a reserved element.
    let mut doc = target(&["claim_5"]);
    doc.reserve_ids(["claim_5"]);
    let source = doc.clone();
    let cut = copy_of("the cut claim_5", &source, &["claim_5"], "p");
    apply(
        "the cut of claim_5",
        &mut doc,
        DeleteElement::new("claim_5"),
    );
    let mut plain = doc.clone();
    let mutation = apply("the plain paste", &mut plain, cut.clone());
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_5"]),
        "{ROW}: a plain paste keeps the reserved claim_5"
    );
    let mut avoiding = doc.clone();
    let mutation = apply(
        "the paste avoiding reserved ids",
        &mut avoiding,
        cut.avoiding_reserved(),
    );
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_1"]),
        "{ROW}: the same paste with the switch gets a generated id"
    );
    assert!(
        plain.is_id_reserved("claim_5") && avoiding.is_id_reserved("claim_5"),
        "{ROW}: claim_5 stays reserved after either paste"
    );
}

#[test]
fn lib_edit_031_without_a_reserved_id_in_the_copy_the_switch_changes_nothing() {
    let pattern = draft(&["h1", "top"], Some(("h1", "top")));
    let cases: [(&str, &[&str], [&str; 3]); 2] = [
        ("no reservation", &[], ["claim_1", "top", "i1"]),
        (
            "claim_1 and x9 reserved",
            &["claim_1", "x9"],
            ["claim_2", "top", "i1"],
        ),
    ];
    for (what, reserved, expected) in cases {
        let mut doc = target(&["h1"]);
        doc.reserve_ids(reserved.iter().copied());
        let copy = copy_of(what, &pattern, &["h1", "top", "i1"], "p");
        let mut plain = doc.clone();
        let plain_mutation = apply(what, &mut plain, copy.clone());
        let mut avoiding = doc.clone();
        let avoiding_mutation = apply(what, &mut avoiding, copy.avoiding_reserved());
        assert_eq!(
            plain_mutation.created_ids(),
            ids(&expected),
            "{ROW}: {what}: the plain copy's ids"
        );
        assert_eq!(
            avoiding_mutation.created_ids(),
            ids(&expected),
            "{ROW}: {what}: the switch changes no id when no copied id is reserved"
        );
        assert!(
            plain == avoiding,
            "{ROW}: {what}: the documents with and without the switch are not =="
        );
        assert_eq!(
            write(what, &plain),
            write(what, &avoiding),
            "{ROW}: {what}: the XMI with and without the switch differs"
        );
    }
}

// ---------------------------------------------------------------------------
// Acceptance 6: preserved content and XMI metadata
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_031_preserved_content_naming_a_reserved_copied_element_is_refused() {
    let source = read_tolerant(
        "the source",
        &package_of(
            "s",
            r#"<argumentElement xmi:type="sacm:Claim" xmi:id="k"><name content="K"/></argumentElement><argumentElement xmi:type="sacm:Claim" xmi:id="m"><name content="M"/><v:ref xmlns:v="urn:v" xmi:idref="k"/></argumentElement><argumentElement xmi:type="sacm:Claim" xmi:id="n"><name content="N"/><xmi:Extension><xmi:Add addition="k"/></xmi:Extension></argumentElement>"#,
        ),
    );
    let mut doc = read_tolerant("the target", &package_of("p", ""));
    doc.reserve_ids(["k"]);

    let error = refused(
        "k and m, whose preserved xmi:idref names k",
        &doc,
        copy_of("k, m", &source, &["k", "m"], "p").avoiding_reserved(),
    );
    assert_eq!(
        duplicate_id("k and m", &error),
        "k",
        "{ROW}: a preserved xmi:idref naming the reserved, changed k refuses with DuplicateId of k"
    );
    assert_eq!(
        error.code(),
        Code::CMD_DUPLICATE_ID,
        "{ROW}: the refusal is SACM-CMD-004"
    );

    let error = refused(
        "k and n, whose xmi:Add addition names k",
        &doc,
        copy_of("k, n", &source, &["k", "n"], "p").avoiding_reserved(),
    );
    assert_eq!(
        duplicate_id("k and n", &error),
        "k",
        "{ROW}: an xmi:Add addition naming the reserved, changed k refuses with DuplicateId of k"
    );
    assert_eq!(
        error.code(),
        Code::CMD_DUPLICATE_ID,
        "{ROW}: the refusal is SACM-CMD-004"
    );

    let mut plain = doc.clone();
    let mutation = apply(
        "the plain copy of k and m",
        &mut plain,
        copy_of("k, m", &source, &["k", "m"], "p"),
    );
    assert_eq!(
        mutation.created_ids(),
        ids(&["k", "m"]),
        "{ROW}: without the switch k is kept, so the preserved reference is accepted"
    );

    let mut alone = doc.clone();
    let mutation = apply(
        "the copy of m alone",
        &mut alone,
        copy_of("m", &source, &["m"], "p").avoiding_reserved(),
    );
    assert_eq!(
        mutation.created_ids(),
        ids(&["m"]),
        "{ROW}: copying the referencing element alone changes no id it names: accepted"
    );
}

#[test]
fn lib_edit_031_preserved_ids_ignore_reservations_and_may_not_name_a_dropped_part() {
    let source = read_tolerant(
        "the source",
        &package_of(
            "s",
            r#"<argumentElement xmi:type="sacm:Claim" xmi:id="c9"><name content="C9"/><v:extra xmlns:v="urn:v" xmi:id="x1"/><xmi:Extension xmi:id="x2"/></argumentElement><argumentElement xmi:type="sacm:Claim" xmi:id="k"><name xmi:id="kn" content="K"/></argumentElement><argumentElement xmi:type="sacm:Claim" xmi:id="m"><name content="M"/><v:ref xmlns:v="urn:v" xmi:idref="kn"/></argumentElement>"#,
        ),
    );

    // (a) Preserved and XMI metadata ids are copied although reserved.
    let mut doc = start();
    doc.reserve_ids(["x1", "x2"]);
    let mutation = apply(
        "the copy of c9 avoiding reserved ids",
        &mut doc,
        copy_of("c9", &source, &["c9"], "p").avoiding_reserved(),
    );
    assert_eq!(mutation.created_ids(), ids(&["c9"]), "{ROW}: c9 is copied");
    assert!(
        doc.is_id_in_use("x1"),
        "{ROW}: the preserved id x1 is copied although reserved"
    );
    assert!(
        doc.is_id_in_use("x2"),
        "{ROW}: the xmi:Extension id x2 is copied although reserved"
    );
    assert!(
        get(&doc, "c9").has_preserved_content(),
        "{ROW}: c9 keeps its preserved content"
    );
    assert!(
        doc.is_id_reserved("x1") && doc.is_id_reserved("x2"),
        "{ROW}: x1 and x2 stay reserved"
    );

    // (b) A preserved reference to a reserved, dropped name id.
    let mut doc = start();
    doc.reserve_ids(["kn"]);
    let error = refused(
        "k and m, whose preserved xmi:idref names k's reserved name id kn",
        &doc,
        copy_of("k, m", &source, &["k", "m"], "p").avoiding_reserved(),
    );
    assert_eq!(
        duplicate_id("k and m", &error),
        "kn",
        "{ROW}: a preserved reference to the reserved, dropped name id kn refuses with \
         DuplicateId of kn"
    );
    assert_eq!(
        error.code(),
        Code::CMD_DUPLICATE_ID,
        "{ROW}: the refusal is SACM-CMD-004"
    );
    let mutation = apply(
        "the plain copy of k and m",
        &mut doc,
        copy_of("k, m", &source, &["k", "m"], "p"),
    );
    assert_eq!(
        mutation.created_ids(),
        ids(&["k", "m"]),
        "{ROW}: without the switch kn is kept, so the preserved reference is accepted"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 7 and 8: the operation value, previews, batches, determinism
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_031_previews_and_batches_carry_the_switch() {
    let mut doc = start();
    doc.reserve_ids(["h1"]);
    let copy = copy_of("h1 of the draft", &draft(&["h1"], None), &["h1"], "p");
    let avoiding = copy.clone().avoiding_reserved();

    assert_ne!(
        copy, avoiding,
        "{ROW}: a copy with and without the switch are unequal"
    );
    assert_eq!(
        avoiding.clone(),
        avoiding,
        "{ROW}: a clone keeps the switch"
    );
    assert_eq!(
        avoiding.clone().avoiding_reserved(),
        avoiding,
        "{ROW}: the switch given twice is the switch given once"
    );
    let shown = format!("{avoiding:?}");
    assert!(
        shown.contains("avoid_reserved: true"),
        "{ROW}: the Debug of a copy avoiding reserved ids shows it: {shown}"
    );
    let shown = format!("{copy:?}");
    assert!(
        shown.contains("avoid_reserved: false"),
        "{ROW}: the Debug of a plain copy shows it: {shown}"
    );

    let op = Operation::from(avoiding);
    assert_eq!(
        edit::check(&doc, &op),
        Ok(()),
        "{ROW}: check accepts the copy"
    );
    let preview = match edit::preview(&doc, &op) {
        Ok(preview) => preview,
        Err(error) => panic!("{ROW}: the preview was refused: {error}"),
    };
    assert_eq!(
        preview.mutation().created_ids(),
        ids(&["claim_1"]),
        "{ROW}: the preview avoids the reserved h1"
    );
    assert_eq!(
        preview.operation(),
        &op,
        "{ROW}: the preview holds the operation"
    );
    let mut applied = doc.clone();
    match edit::apply_preview(&mut applied, &preview) {
        Ok(mutation) => assert_eq!(
            mutation.created_ids(),
            ids(&["claim_1"]),
            "{ROW}: apply_preview avoids the reserved h1"
        ),
        Err(error) => panic!("{ROW}: apply_preview was refused: {error}"),
    }
    match edit::preview(&doc, &Operation::from(copy)) {
        Ok(plain) => assert_eq!(
            plain.mutation().created_ids(),
            ids(&["h1"]),
            "{ROW}: the plain preview keeps the reserved h1"
        ),
        Err(error) => panic!("{ROW}: the plain preview was refused: {error}"),
    }

    let mut batched = doc.clone();
    let operations = [
        op.clone(),
        Operation::from(CreateClaim::new("p", en("Next"))),
    ];
    match edit::apply_all(&mut batched, operations) {
        Ok(batch) => assert_eq!(
            batch.created_ids(),
            ids(&["claim_1", "claim_2"]),
            "{ROW}: in a batch the copy avoids h1, then the create continues after claim_1"
        ),
        Err(error) => panic!("{ROW}: the batch was refused: {error}"),
    }

    // A reservation after the preview expires it.
    let mut expired = doc.clone();
    let preview = match edit::preview(&expired, &op) {
        Ok(preview) => preview,
        Err(error) => panic!("{ROW}: the second preview was refused: {error}"),
    };
    expired.reserve_ids(["claim_1"]);
    let before = expired.clone();
    match edit::apply_preview(&mut expired, &preview) {
        Err(EditError::PreviewExpired { .. }) => {}
        other => panic!(
            "{ROW}: a preview taken before a reservation applied with {other:?}, not \
             PreviewExpired"
        ),
    }
    assert!(
        expired == before && expired.revision() == before.revision(),
        "{ROW}: the expired preview changes nothing"
    );
}

#[test]
fn lib_edit_031_the_ids_are_deterministic() {
    let copy = copy_of(
        "h1, h2, h3 of the draft",
        &draft(&["h1", "h2", "h3"], None),
        &["h1", "h2", "h3"],
        "p",
    )
    .avoiding_reserved();
    let mut a = start();
    a.reserve_ids(["h2", "h1", "claim_1"]);
    let mut again = a.clone();
    let mut b = start();
    b.reserve_ids(["claim_1"]);
    b.reserve_ids(["h1"]);
    b.reserve_ids(["h2", "h1"]);

    let expected = ids(&["claim_2", "claim_3", "h3"]);
    for (what, doc) in [("A", &mut a), ("B", &mut b), ("A again", &mut again)] {
        let mutation = apply(what, doc, copy.clone());
        assert_eq!(
            mutation.created_ids(),
            expected,
            "{ROW}: {what}: the same reserved ids, given in any order and over any number of \
             calls, give the same ids"
        );
    }
    assert!(
        a == b && a == again,
        "{ROW}: the three targets are not == after the same copy"
    );
    let text = write("A", &a);
    assert_eq!(text, write("B", &b), "{ROW}: A and B write different XMI");
    assert_eq!(
        text,
        write("A again", &again),
        "{ROW}: A and its clone write different XMI"
    );
}
