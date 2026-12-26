//! Tests that an id the caller reserves is never generated (LIB-EDIT-030;
//! ADR 0019 amendment 6; GitHub issue #179).
//!
//! Issue #179: an application that names elements by id outside the document
//! (a review that records `claim_1`) must not see that id handed out again to
//! an unrelated element after an undo, which restores earlier counters, or a
//! reopen, which recomputes them. XMI 2.5.1 §7.6.1 leaves generation to the
//! tool: "the exact algorithm to be used is not specified in this
//! International Standard. However it is important, to be a valid XML
//! document, that the value for xmi:id is unique across all elements within
//! the file". So:
//!
//! - `Document::reserve_ids(ids)` adds to the reserved set (cumulative, any
//!   id, no un-reserve) and `Document::is_id_reserved(id)` answers for one.
//! - **Only generation changes.** A create without `with_id` and a
//!   `CopyElements` that needs a new id skip a reserved id; `is_id_free`
//!   ignores reservations, a create `with_id` may give a reserved id, and a
//!   copy keeps a reserved original id that is free in the target.
//! - **The set is the value's, not SACM content.** `Clone` copies it; `==`,
//!   `semantic_compare` and `changes` ignore it; `xmi::write` does not write
//!   it and `xmi::read` reserves nothing.
//! - **A new reservation renews the revision**, so a preview taken before it
//!   expires. Edits never change the set.
//!
//! Every test starts from the ArgumentPackage root `p`, built by edits.

use std::panic::{AssertUnwindSafe, catch_unwind};

use sacm::compare::{changes, semantic_compare};
use sacm::edit::{
    self, BatchError, CopyElements, CreateArgumentPackage, CreateClaim, DeleteElement, EditError,
    Mutation, Operation,
};
use sacm::model::{Document, ElementId, LangString};
use sacm::xmi::{self, ReadOptions, WriteOptions};

const ROW: &str = "LIB-EDIT-030";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn en(content: &str) -> LangString {
    LangString::new(content).with_lang("en")
}

fn ids(values: &[&str]) -> Vec<ElementId> {
    values.iter().copied().map(ElementId::from).collect()
}

/// Applies `operation`, which must be accepted, to `doc`.
fn apply(what: &str, doc: &mut Document, operation: impl Into<Operation>) -> Mutation {
    let operation = operation.into();
    match edit::apply(doc, operation.clone()) {
        Ok(mutation) => mutation,
        Err(error) => panic!("{ROW}: {what}: {operation:?} was refused: {error} ({error:?})"),
    }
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

/// Creates a Claim under `p` without an id and returns the id it was given.
fn create_claim(what: &str, doc: &mut Document) -> String {
    let mutation = apply(what, doc, CreateClaim::new("p", en("A claim")));
    match mutation.created_ids() {
        [only] => only.as_str().to_owned(),
        other => panic!("{ROW}: {what}: a CreateClaim created {other:?}"),
    }
}

/// The id the next Claim created under `p` without an id gets, observed on a
/// clone so that `doc` is unchanged.
fn next_claim(what: &str, doc: &Document) -> String {
    let mut probe = doc.clone();
    create_claim(&format!("{what} (probe on a clone)"), &mut probe)
}

/// `CopyElements::new`, which must succeed.
fn copy_of(what: &str, source: &Document, elements: &[&str], parent: &str) -> CopyElements {
    match CopyElements::new(source, elements.iter().copied(), parent) {
        Ok(copy) => copy,
        Err(error) => panic!("{ROW}: {what}: CopyElements::new refused {elements:?}: {error}"),
    }
}

/// A scratch document: the ArgumentPackage root `d` holding Claims with the
/// ids `claims`, in order.
fn draft(claims: &[&str]) -> Document {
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

/// Writes `doc` strictly, which must succeed.
fn write(what: &str, doc: &Document) -> String {
    match xmi::write(doc, &WriteOptions::default()) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: the write was refused: {error}"),
    }
}

/// Reads `text` strictly, which must succeed.
fn read(what: &str, text: &str) -> Document {
    match xmi::read(text.as_bytes(), &ReadOptions::default()) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: {what}: the read was refused: {error}\n{text}"),
    }
}

/// `claim_1` to `claim_<last>`.
fn claim_run(last: u32) -> Vec<String> {
    (1..=last).map(|n| format!("claim_{n}")).collect()
}

// ---------------------------------------------------------------------------
// Acceptance 1 and 2: creates and copies skip reserved ids
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_a_reserved_id_is_not_generated() {
    // Items as `&str`.
    let mut doc = start();
    let free_before = (doc.is_id_free("claim_1"), doc.is_id_free("p"));
    doc.reserve_ids(["claim_1"]);
    assert_eq!(
        (doc.is_id_free("claim_1"), doc.is_id_free("p")),
        free_before,
        "{ROW}: is_id_free answers as before the reservation"
    );
    assert!(
        doc.is_id_free("claim_1"),
        "{ROW}: a reserved id no element holds is still free"
    );
    assert!(doc.is_id_reserved("claim_1"), "{ROW}: claim_1 is reserved");
    assert!(
        !doc.is_id_reserved("claim_2"),
        "{ROW}: claim_2 was not reserved"
    );
    assert_eq!(
        create_claim("the first create", &mut doc),
        "claim_2",
        "{ROW}: the first create skips the reserved claim_1"
    );
    assert_eq!(
        create_claim("the second create", &mut doc),
        "claim_3",
        "{ROW}: the second create continues after claim_2"
    );
    assert!(
        !doc.is_id_reserved("claim_2") && !doc.is_id_reserved("claim_3"),
        "{ROW}: a generated id is not reserved by being generated"
    );
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: claim_1 stays reserved after the creates"
    );
    let package = apply(
        "a generated ArgumentPackage",
        &mut doc,
        CreateArgumentPackage::root(en("Q")),
    );
    assert_eq!(
        package.created_ids(),
        ids(&["argument_package_1"]),
        "{ROW}: a reserved Claim id does not affect another kind's ids"
    );
    doc.reserve_ids(["claim_9"]);
    assert!(
        doc.is_id_reserved("claim_1") && doc.is_id_reserved("claim_9"),
        "{ROW}: a second reserve_ids adds to the reserved ids and keeps claim_1"
    );

    // Items as `ElementId`.
    let mut by_id = start();
    by_id.reserve_ids([ElementId::from("claim_1")]);
    assert!(
        by_id.is_id_reserved("claim_1"),
        "{ROW}: claim_1 given as an ElementId is reserved"
    );
    assert!(
        by_id.is_id_reserved(&ElementId::from("claim_1")),
        "{ROW}: is_id_reserved takes an ElementId too"
    );
    assert_eq!(
        create_claim("a create after reserving an ElementId", &mut by_id),
        "claim_2",
        "{ROW}: an ElementId reservation is skipped as a &str one is"
    );
}

#[test]
fn lib_edit_030_a_run_of_reserved_ids_longer_than_the_document_is_skipped() {
    let run = claim_run(1000);

    // A create.
    let mut doc = start();
    doc.reserve_ids(run.clone());
    for reserved in &run {
        assert!(
            doc.is_id_reserved(reserved.as_str()),
            "{ROW}: {reserved} is reserved"
        );
    }
    assert!(
        !doc.is_id_reserved("claim_1001"),
        "{ROW}: claim_1001 was not reserved"
    );
    assert_eq!(
        create_claim("a create past 1000 reserved ids", &mut doc),
        "claim_1001",
        "{ROW}: a create skips a run of reserved ids longer than the document"
    );

    // A copy whose Claim clashes with a target id.
    let mut target = target(&["h1"]);
    target.reserve_ids(run.iter().map(String::as_str));
    let copy = copy_of("h1 of the draft", &draft(&["h1"]), &["h1"], "p");
    let mutation = apply("the copy of h1 under p", &mut target, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_1001"]),
        "{ROW}: a copy skips a run of reserved ids longer than the document"
    );
}

#[test]
fn lib_edit_030_copies_skip_reserved_ids() {
    let mut target = target(&["h1", "h2"]);
    target.reserve_ids(["claim_1", "claim_3"]);
    let copy = copy_of(
        "h1 and h2 of the draft",
        &draft(&["h1", "h2"]),
        &["h1", "h2"],
        "p",
    );
    let mutation = apply("the copy of h1 and h2 under p", &mut target, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_2", "claim_4"]),
        "{ROW}: the clashing copies skip the reserved claim_1 and claim_3, in pre-order"
    );
    assert!(
        target.is_id_reserved("claim_1") && target.is_id_reserved("claim_3"),
        "{ROW}: the copy keeps the reservations"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 3: generation only
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_a_caller_id_may_name_a_reserved_id() {
    let mut doc = start();
    doc.reserve_ids(["claim_1"]);
    let mutation = match edit::apply(
        &mut doc,
        CreateClaim::new("p", en("Named by the caller")).with_id("claim_1"),
    ) {
        Ok(mutation) => mutation,
        Err(error) => panic!(
            "{ROW}: a create with_id(\"claim_1\") was refused although only generation skips \
             a reserved id: {error} ({error:?})"
        ),
    };
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_1"]),
        "{ROW}: the caller's id is given"
    );
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: claim_1 stays reserved once an element holds it"
    );
    assert_eq!(
        next_claim("after the caller's claim_1", &doc),
        "claim_2",
        "{ROW}: the next generated id"
    );
}

#[test]
fn lib_edit_030_a_copy_keeps_a_reserved_original_id() {
    let mut doc = target(&["claim_5"]);
    doc.reserve_ids(["claim_5"]);
    let source = doc.clone();
    let copy = copy_of("claim_5 of a clone", &source, &["claim_5"], "p");
    apply(
        "the cut of claim_5",
        &mut doc,
        DeleteElement::new("claim_5"),
    );
    assert!(
        doc.is_id_free("claim_5"),
        "{ROW}: setup: claim_5 is free after the cut"
    );
    let mutation = apply("the paste of claim_5 under p", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_5"]),
        "{ROW}: a copy keeps a reserved original id that is free in the target"
    );
    assert!(
        doc.is_id_reserved("claim_5"),
        "{ROW}: claim_5 stays reserved after the paste"
    );
}

#[test]
fn lib_edit_030_a_copy_from_another_document_keeps_a_reserved_original_id() {
    let mut doc = start();
    doc.reserve_ids(["claim_5"]);
    assert!(
        !doc.contains("claim_5") && doc.is_id_free("claim_5"),
        "{ROW}: setup: the target never had claim_5"
    );
    let copy = copy_of(
        "claim_5 of the draft",
        &draft(&["claim_5"]),
        &["claim_5"],
        "p",
    );
    let mutation = apply("the copy of claim_5 under p", &mut doc, copy);
    assert_eq!(
        mutation.created_ids(),
        ids(&["claim_5"]),
        "{ROW}: a copy from another document keeps a reserved original id that is free in \
         the target"
    );
    assert!(
        doc.is_id_reserved("claim_5"),
        "{ROW}: claim_5 stays reserved after the copy"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 4 and 5: undo, reopen, clones and comparison
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_an_id_freed_by_an_undo_is_not_generated_again_once_reserved() {
    // (a) The reservation is made after the snapshot.
    let mut doc = start();
    let snapshot = doc.clone();
    assert_eq!(
        create_claim("the create to undo", &mut doc),
        "claim_1",
        "{ROW}: setup: the first create"
    );
    doc.reserve_ids(["claim_1"]);
    assert!(doc.is_id_reserved("claim_1"), "{ROW}: claim_1 is reserved");
    doc = snapshot;
    assert!(
        !doc.is_id_reserved("claim_1"),
        "{ROW}: a snapshot taken before a reservation does not hold it"
    );
    assert_eq!(
        next_claim("after the undo, before reserving again", &doc),
        "claim_1",
        "{ROW}: without the reservation the undone id is generated again"
    );
    doc.reserve_ids(["claim_1"]);
    assert_eq!(
        create_claim("after the undo and reserving again", &mut doc),
        "claim_2",
        "{ROW}: reserved again after the restore, the undone id is skipped"
    );

    // (b) The reservation is made before the snapshot.
    let mut doc = start();
    doc.reserve_ids(["claim_1"]);
    let snapshot = doc.clone();
    assert_eq!(
        create_claim("the create to undo", &mut doc),
        "claim_2",
        "{ROW}: setup: the first create skips claim_1"
    );
    doc = snapshot;
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a snapshot taken after a reservation holds it"
    );
    assert_eq!(
        create_claim("after the undo", &mut doc),
        "claim_2",
        "{ROW}: the restored snapshot still skips claim_1 with no new reservation"
    );
}

#[test]
fn lib_edit_030_an_id_freed_before_a_save_is_not_generated_after_a_reopen_once_reserved() {
    let mut doc = start();
    for expected in ["claim_1", "claim_2", "claim_3"] {
        assert_eq!(
            create_claim("setup", &mut doc),
            expected,
            "{ROW}: setup: the creates"
        );
    }
    doc.reserve_ids(["claim_2"]);
    apply(
        "the delete of claim_2",
        &mut doc,
        DeleteElement::new("claim_2"),
    );
    let text = write("the document without claim_2", &doc);
    let mut reopened = read("the reopened document", &text);
    assert!(
        !reopened.contains("claim_2"),
        "{ROW}: setup: the reopened document lacks claim_2"
    );
    assert!(
        !reopened.is_id_reserved("claim_2"),
        "{ROW}: a read document reserves nothing"
    );
    assert_eq!(
        next_claim("after the reopen, before reserving again", &reopened),
        "claim_2",
        "{ROW}: without the reservation the freed id is generated again after a reopen"
    );
    reopened.reserve_ids(["claim_2"]);
    assert_eq!(
        create_claim("after the reopen and reserving again", &mut reopened),
        "claim_4",
        "{ROW}: reserved again after the reopen, the freed id is skipped"
    );
}

#[test]
fn lib_edit_030_a_clone_keeps_the_reservations_and_compare_ignores_them() {
    let mut a = target(&["c"]);
    a.reserve_ids(["claim_1"]);
    let mut b = a.clone();
    assert!(
        b.is_id_reserved("claim_1"),
        "{ROW}: a clone keeps the reservations"
    );
    a.reserve_ids(["claim_9"]);
    assert!(
        !b.is_id_reserved("claim_9"),
        "{ROW}: a reservation on the original does not reach the clone"
    );
    b.reserve_ids(["claim_8"]);
    assert!(
        !a.is_id_reserved("claim_8"),
        "{ROW}: a reservation on the clone does not reach the original"
    );
    assert!(
        a.is_id_reserved("claim_9") && b.is_id_reserved("claim_8"),
        "{ROW}: each side keeps its own reservation"
    );

    let c = target(&["c"]);
    assert!(
        !c.is_id_reserved("claim_1"),
        "{ROW}: setup: c reserves nothing"
    );
    assert_eq!(
        a, c,
        "{ROW}: a document with reservations is == to the same one without"
    );
    assert_eq!(
        semantic_compare(&a, &c),
        [],
        "{ROW}: semantic_compare ignores the reservations"
    );
    let found = changes(&c, &a);
    assert!(
        found.created_ids().is_empty()
            && found.changed_ids().is_empty()
            && found.deleted_ids().is_empty()
            && !found.document_changed(),
        "{ROW}: changes ignores the reservations: {found:?}"
    );
}

#[test]
fn lib_edit_030_reservations_are_not_written_or_read() {
    let reserved = ["claim_1", "p", "c", "not an NCName", "argument_package_7"];
    let plain = target(&["c"]);
    let mut doc = plain.clone();
    doc.reserve_ids(reserved);
    let with = write("the document with reservations", &doc);
    let without = write("the document without reservations", &plain);
    assert_eq!(
        with, without,
        "{ROW}: xmi::write gives the same bytes with and without reservations"
    );
    let reread = read("the written document", &with);
    assert_eq!(
        write("the read document", &reread),
        with,
        "{ROW}: reading and writing again gives the same bytes"
    );
    for id in reserved {
        assert!(
            !reread.is_id_reserved(id),
            "{ROW}: the read document reserves {id:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Acceptance 6: revision
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_reserving_a_new_id_renews_the_revision() {
    let mut doc = start();
    let r0 = doc.revision();
    doc.reserve_ids(Vec::<ElementId>::new());
    assert_eq!(
        doc.revision(),
        r0,
        "{ROW}: reserving no ids keeps the revision"
    );
    doc.reserve_ids(["claim_1"]);
    let r1 = doc.revision();
    assert_ne!(r1, r0, "{ROW}: reserving a new id renews the revision");
    doc.reserve_ids(["claim_1"]);
    assert_eq!(
        doc.revision(),
        r1,
        "{ROW}: reserving only an id already reserved keeps the revision"
    );
    doc.reserve_ids(["claim_1", "p"]);
    let r2 = doc.revision();
    assert_ne!(
        r2, r1,
        "{ROW}: reserving a new id in use (p) renews the revision"
    );
    assert_ne!(r2, r0, "{ROW}: the revision is fresh");

    // A preview taken before a reservation expires.
    let mut doc = start();
    let operation: Operation = CreateClaim::new("p", en("Previewed")).into();
    let preview = match edit::preview(&doc, &operation) {
        Ok(preview) => preview,
        Err(error) => panic!("{ROW}: setup: the preview was refused: {error}"),
    };
    assert_eq!(
        preview.mutation().created_ids(),
        ids(&["claim_1"]),
        "{ROW}: setup: the preview shows claim_1"
    );
    doc.reserve_ids(["claim_1"]);
    let before = doc.clone();
    match edit::apply_preview(&mut doc, &preview) {
        Err(EditError::PreviewExpired { .. }) => {}
        other => panic!(
            "{ROW}: a preview taken before a reservation applied as {other:?}, not \
             PreviewExpired"
        ),
    }
    assert_eq!(
        doc, before,
        "{ROW}: the refused preview changed the document"
    );
    assert!(
        !doc.contains("claim_1") && doc.is_id_reserved("claim_1"),
        "{ROW}: the refused preview created nothing and kept the reservation"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 7: edits keep the set
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_edits_keep_the_reservations() {
    let mut doc = start();
    doc.reserve_ids(["claim_1"]);

    // A refused create.
    match edit::apply(
        &mut doc,
        CreateClaim::new("p", en("Clashes with p")).with_id("p"),
    ) {
        Err(EditError::DuplicateId { .. }) => {}
        other => panic!("{ROW}: a create with_id(\"p\") gave {other:?}, not DuplicateId"),
    }
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a refused create keeps the reservation"
    );
    assert!(
        !doc.is_id_reserved("p"),
        "{ROW}: a refused create reserves no id"
    );
    assert_eq!(
        next_claim("after a refused create", &doc),
        "claim_2",
        "{ROW}: a refused create leaves the next generated id"
    );

    // A refused batch.
    let refused = edit::batch(&mut doc, |tx| -> Result<(), &'static str> {
        tx.apply(CreateClaim::new("p", en("Rolled back")))
            .map_err(|_| "setup: the create in the batch was refused")?;
        Err("abandoned")
    });
    assert_eq!(
        refused.map(|_| ()),
        Err("abandoned"),
        "{ROW}: setup: the batch is refused"
    );
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a refused batch keeps the reservation"
    );
    assert_eq!(
        next_claim("after a refused batch", &doc),
        "claim_2",
        "{ROW}: a refused batch leaves the next generated id"
    );

    // A successful create, delete and batch.
    assert_eq!(
        create_claim("a successful create", &mut doc),
        "claim_2",
        "{ROW}: setup: the create"
    );
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a successful create keeps the reservation"
    );
    assert!(
        !doc.is_id_reserved("claim_2"),
        "{ROW}: a successful create reserves no id"
    );
    apply(
        "a successful delete",
        &mut doc,
        DeleteElement::new("claim_2"),
    );
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a successful delete keeps the reservation"
    );
    assert!(
        !doc.is_id_reserved("claim_2"),
        "{ROW}: a successful delete reserves no id, not even the one it deletes"
    );
    let committed = edit::batch(&mut doc, |tx| -> Result<(), BatchError> {
        tx.apply(CreateClaim::new("p", en("Committed")))?;
        Ok(())
    });
    match committed {
        Ok(batch) => assert_eq!(
            batch.created_ids(),
            ids(&["claim_3"]),
            "{ROW}: setup: the batch skips claim_1 and continues after claim_2"
        ),
        Err(error) => panic!("{ROW}: setup: the batch was refused: {error}"),
    }
    assert!(
        doc.is_id_reserved("claim_1"),
        "{ROW}: a successful batch keeps the reservation"
    );
    assert!(
        !doc.is_id_reserved("claim_3"),
        "{ROW}: a successful batch reserves no id"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 8: determinism
// ---------------------------------------------------------------------------

#[test]
fn lib_edit_030_equal_documents_with_equal_reservations_generate_equal_ids() {
    let mut x = start();
    x.reserve_ids(["claim_3", "claim_1"]);
    let mut y = start();
    y.reserve_ids(["claim_3"]);
    y.reserve_ids(["claim_1"]);
    let expected = ["claim_2", "claim_4", "claim_5", "claim_6"];
    for (name, doc) in [("x", &mut x), ("y", &mut y)] {
        let generated: Vec<String> = (0..4)
            .map(|_| create_claim(&format!("a create on {name}"), doc))
            .collect();
        assert_eq!(
            generated, expected,
            "{ROW}: {name}: the same reserved ids, in any order and over any number of calls, \
             give the same ids"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-SEC-037: a panic of the caller's iterator
// ---------------------------------------------------------------------------

const SEC_037: &str = "LIB-SEC-037";

/// Reserves `first`, then lets the iterator panic, and catches the panic.
fn reserve_then_panic(what: &str, doc: &mut Document, first: &'static [&'static str]) {
    let iterator = first
        .iter()
        .copied()
        .map(Some)
        .chain(std::iter::once(None))
        .map(|id| id.unwrap_or_else(|| panic!("the caller's iterator panics")));
    let outcome = catch_unwind(AssertUnwindSafe(|| doc.reserve_ids(iterator)));
    assert!(
        outcome.is_err(),
        "{SEC_037}: {what}: setup: the iterator's panic did not reach the caller"
    );
}

#[test]
fn lib_sec_037_a_panicking_iterator_leaves_a_fresh_revision() {
    let mut doc = start();
    let revision = doc.revision();
    let operation: Operation = CreateClaim::new("p", en("Previewed")).into();
    let preview = edit::preview(&doc, &operation)
        .unwrap_or_else(|error| panic!("{SEC_037}: setup: the preview was refused: {error}"));
    assert_eq!(
        preview.mutation().created_ids(),
        ids(&["claim_1"]),
        "{SEC_037}: setup: the preview shows claim_1"
    );

    // A panic before any new id leaves nothing reserved, so nothing changes.
    reserve_then_panic("no id", &mut doc, &[]);
    assert_eq!(
        doc.revision(),
        revision,
        "{SEC_037}: a panic before any id keeps the revision"
    );

    // A panic after a new id: the id stays reserved, under a fresh revision.
    reserve_then_panic("claim_1", &mut doc, &["claim_1"]);
    assert!(
        doc.is_id_reserved("claim_1"),
        "{SEC_037}: the id given before the panic is reserved"
    );
    let after = doc.revision();
    assert_ne!(
        after, revision,
        "{SEC_037}: claim_1 is reserved under the revision from before the reservation"
    );
    match edit::apply_preview(&mut doc, &preview) {
        Err(EditError::PreviewExpired { .. }) => {}
        other => panic!(
            "{SEC_037}: a preview from before the reservation applied as {other:?}, not \
             PreviewExpired"
        ),
    }
    assert!(
        !doc.contains("claim_1"),
        "{SEC_037}: the refused preview created claim_1"
    );

    // A panic after an id reserved before is before any new id.
    reserve_then_panic("claim_1 again", &mut doc, &["claim_1"]);
    assert_eq!(
        doc.revision(),
        after,
        "{SEC_037}: a panic after only an id already reserved keeps the revision"
    );
}
