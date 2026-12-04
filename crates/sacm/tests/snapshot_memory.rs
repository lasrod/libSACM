//! Tests that a history of document clones holds memory in proportion to what
//! its steps changed, not a copy of the document per step (LIB-EDIT-027;
//! ADR 0037 amendment 1).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! The test builds documents of 1,110 and 4,440 elements and keeps 100 clones
//! by the LIB-EDIT-011 recipe while it edits:
//! - **text steps** (`SetName`), each held to at most 16 times the bytes an
//!   element takes;
//! - **structural steps** (create, delete with `ScrubReferences`,
//!   `SetReferences`, move), each held to at most 48 times.
//!
//! What 100 steps hold must not grow with the document: at four times the
//! elements, at most 1.5 times (text) and 2.5 times (structure). The bounds
//! are not raised: a step over one is a defect of the sharing.

use std::alloc::System;

use cap::Cap;
use sacm::edit::ReferenceDeletePolicy::ScrubReferences;
use sacm::edit::{
    self, CreateArgumentPackage, CreateAssertedInference, CreateClaim, DeleteElement, MoveElement,
    Operation, SetName, SetReferences,
};
use sacm::model::{Document, ReferenceEnd};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-EDIT-027";

/// Packages of the small document: 1,110 elements.
const SMALL: usize = 10;
/// Packages of the large document: 4,440 elements.
const LARGE: usize = 40;
/// The elements of one package: itself, 100 Claims and 10 inferences.
const PER_PACKAGE: usize = 111;
/// The steps of each phase, and so the clones its history keeps.
const STEPS: usize = 100;
/// What one text step may hold, in bytes per element of the document.
const TEXT_FACTOR: usize = 16;
/// What one structural step may hold, in bytes per element of the document.
const STRUCTURE_FACTOR: usize = 48;

/// The bytes live in the process now.
fn live() -> usize {
    ALLOCATOR.allocated()
}

/// The name of Claim `i` of package `j` as built.
fn claim_name(j: usize, i: usize) -> String {
    format!("Claim {j}.{i}: the braking function is acceptably safe")
}

/// A document of `packages` root `ArgumentPackage`s `p{j}`, each built by one
/// `edit::apply_all`: 100 Claims `p{j}_c{i}` and 10 `AssertedInference`s
/// `p{j}_i{k}` from `p{j}_c{10k+1}` to `p{j}_c{10k+9}` to `p{j}_c{10k}`.
fn build(packages: usize) -> Document {
    let mut doc = Document::new();
    for j in 0..packages {
        let package = format!("p{j}");
        let mut operations: Vec<Operation> = Vec::with_capacity(PER_PACKAGE);
        operations.push(
            CreateArgumentPackage::root(format!("Package {j}"))
                .with_id(package.as_str())
                .into(),
        );
        for i in 0..100 {
            operations.push(
                CreateClaim::new(package.as_str(), claim_name(j, i))
                    .with_id(format!("p{j}_c{i}"))
                    .into(),
            );
        }
        for k in 0..10 {
            let sources = (10 * k + 1..=10 * k + 9).map(|i| format!("p{j}_c{i}"));
            operations.push(
                CreateAssertedInference::new(
                    package.as_str(),
                    format!("Inference {j}.{k}"),
                    sources,
                    format!("p{j}_c{}", 10 * k),
                )
                .with_id(format!("p{j}_i{k}"))
                .into(),
            );
        }
        if let Err(error) = edit::apply_all(&mut doc, operations) {
            panic!("{ROW}: setup: building package p{j} was refused: {error}");
        }
    }
    doc
}

/// A document as built, with what it takes.
struct Built {
    doc: Document,
    elements: usize,
    document_bytes: usize,
    per_element: usize,
}

fn measured_build(packages: usize) -> Built {
    let before = live();
    let doc = build(packages);
    let document_bytes = live().saturating_sub(before);
    let elements = doc.element_count();
    assert_eq!(
        elements,
        packages * PER_PACKAGE,
        "{ROW}: setup: the document of {packages} packages has {} elements",
        packages * PER_PACKAGE
    );
    Built {
        doc,
        elements,
        document_bytes,
        per_element: document_bytes / elements,
    }
}

/// Asserts what a phase must leave: 100 clones, a document of a plausible
/// size, and the first clone holding the name of `p0_c0` as built.
fn assert_sane(phase: &str, packages: usize, built: &Built, history: &[Document]) {
    assert_eq!(
        history.len(),
        STEPS,
        "{ROW}: {phase}, {packages} packages: the history holds a clone per step"
    );
    assert!(
        built.document_bytes >= built.elements * 200,
        "{ROW}: {phase}, {packages} packages: the document as built takes at least 200 bytes \
         per element (document_bytes {}, elements {}): the allocator counts it",
        built.document_bytes,
        built.elements
    );
    let first = history
        .first()
        .and_then(|doc| doc.get("p0_c0"))
        .and_then(sacm::model::SacmElement::name)
        .and_then(|name| name.content())
        .map(str::to_owned);
    assert_eq!(
        first,
        Some(claim_name(0, 0)),
        "{ROW}: {phase}, {packages} packages: the first clone holds the name of p0_c0 as built"
    );
}

/// 100 `SetName` steps, each after a kept clone. Returns the bytes the
/// history and the edits hold after the last step.
fn text_phase(packages: usize) -> usize {
    let Built {
        mut doc,
        elements,
        document_bytes,
        per_element,
    } = measured_build(packages);
    let mut history: Vec<Document> = Vec::with_capacity(STEPS);
    let base = live();
    let mut held = 0;
    for step in 0..STEPS {
        history.push(doc.clone());
        let (j, i) = (step * 7 % packages, step * 13 % 100);
        let name = format!("Edited {step}: the braking function is acceptably safe");
        if let Err(error) = edit::apply(&mut doc, SetName::new(format!("p{j}_c{i}"), name)) {
            panic!("{ROW}: text phase, {packages} packages, step {step}: refused: {error}");
        }
        held = live().saturating_sub(base);
        let bound = (step + 1) * TEXT_FACTOR * per_element;
        assert!(
            held <= bound,
            "{ROW}: text phase, {packages} packages, step {step}: held {held} bytes > bound \
             {bound} ((step+1) x {TEXT_FACTOR} x per_element); document_bytes {document_bytes}, \
             per_element {per_element}"
        );
    }
    let built = Built {
        doc,
        elements,
        document_bytes,
        per_element,
    };
    assert_sane("text phase", packages, &built, &history);
    held
}

/// 100 structural steps, each after a kept clone. Returns the bytes the
/// history and the edits hold after the last step.
fn structure_phase(packages: usize) -> usize {
    let Built {
        mut doc,
        elements,
        document_bytes,
        per_element,
    } = measured_build(packages);
    let mut history: Vec<Document> = Vec::with_capacity(STEPS);
    let base = live();
    let mut held = 0;
    for step in 0..STEPS {
        history.push(doc.clone());
        let (j, n) = (step * 7 % packages, step / 4);
        let outcome = match step % 4 {
            0 => edit::apply(
                &mut doc,
                CreateClaim::new(
                    format!("p{j}"),
                    "Added claim: the braking function is acceptably safe",
                )
                .with_id(format!("added_{step}")),
            ),
            1 => edit::apply(
                &mut doc,
                DeleteElement::new(format!("p{}_c{}", n % packages, 1 + n / packages))
                    .with_reference_policy(ScrubReferences),
            ),
            2 => {
                let m = n % 10;
                edit::apply(
                    &mut doc,
                    SetReferences::new(
                        format!("p{j}_i{m}"),
                        ReferenceEnd::Target,
                        [format!("p{j}_c{}", 10 * ((m + 1) % 10))],
                    ),
                )
            }
            _ => edit::apply(
                &mut doc,
                MoveElement::new(
                    format!("added_{}", step - 3),
                    format!("p{}", (j + 1) % packages),
                )
                .with_position(0),
            ),
        };
        if let Err(error) = outcome {
            panic!("{ROW}: structure phase, {packages} packages, step {step}: refused: {error}");
        }
        held = live().saturating_sub(base);
        let bound = (step + 1) * STRUCTURE_FACTOR * per_element;
        assert!(
            held <= bound,
            "{ROW}: structure phase, {packages} packages, step {step}: held {held} bytes > bound \
             {bound} ((step+1) x {STRUCTURE_FACTOR} x per_element); document_bytes \
             {document_bytes}, per_element {per_element}"
        );
    }
    let built = Built {
        doc,
        elements,
        document_bytes,
        per_element,
    };
    assert_sane("structure phase", packages, &built, &history);
    held
}

#[test]
fn lib_edit_027_a_history_of_clones_holds_memory_in_proportion_to_what_its_steps_changed() {
    // Warm up: the first document of the process allocates what later ones reuse.
    drop(build(1));

    let text_small = text_phase(SMALL);
    let structure_small = structure_phase(SMALL);
    let text_large = text_phase(LARGE);
    let structure_large = structure_phase(LARGE);

    assert!(
        text_large * 2 <= text_small * 3,
        "{ROW}: 100 text steps hold at most 1.5 times as much at {} elements as at {}: \
         held {text_large} against {text_small} bytes",
        LARGE * PER_PACKAGE,
        SMALL * PER_PACKAGE
    );
    assert!(
        structure_large * 2 <= structure_small * 5,
        "{ROW}: 100 structural steps hold at most 2.5 times as much at {} elements as at {}: \
         held {structure_large} against {structure_small} bytes",
        LARGE * PER_PACKAGE,
        SMALL * PER_PACKAGE
    );
}
