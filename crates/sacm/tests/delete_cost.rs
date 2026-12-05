//! A test that a delete costs what it removes, not the document
//! (LIB-PERF-005).
//!
//! The global allocator counts the bytes allocated by the whole process,
//! every thread included, so this file holds exactly one test: another test
//! running beside it would be counted too.
//!
//! Two documents are built with `edit::apply_all` as the large-cases
//! benchmark builds them (`benches/large_cases/cases.rs`): SMALL of 2 root
//! `ArgumentPackage`s and LARGE of 32, each of 100 Claims and 10
//! `AssertedInference`s. Both get the same additions: under `p0`, a nested
//! `ArgumentPackage` `p0_sub` holding the Claims `s1`, `s2` and the
//! `AssertedInference` `s_i` from `s1` to `s2`; and `p1_c0`'s `metaClaim` set
//! to `p0_c1`, a reference across packages.
//!
//! Each scenario deletes the same element of a freshly built SMALL and LARGE
//! under the same policies. For each, the outcome is checked first; then:
//! - **walks**: `Document::take_walks_started()` after the `edit::apply`
//!   (reset before it) is 0: the delete walks none of the document's elements;
//! - **allocation**: the bytes allocated during the `edit::apply` in LARGE,
//!   freed or not, are at most those in SMALL plus 256: nothing is allocated
//!   in proportion to the document.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;

use cap::Cap;
use sacm::edit::{
    self, CreateArgumentPackage, CreateAssertedInference, CreateClaim, CrossPackageReferencePolicy,
    DeleteElement, EditError, Mutation, Operation, PackageDeletePolicy, ReferenceDeletePolicy,
    SetReferences,
};
use sacm::model::{Document, ElementId, ReferenceEnd};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-PERF-005";

/// Root packages of SMALL.
const SMALL: usize = 2;
/// Root packages of LARGE.
const LARGE: usize = 32;
/// The elements of one root package: itself, 100 Claims and 10 inferences.
const PER_PACKAGE: usize = 111;
/// The elements the additions bring: `p0_sub`, `s1`, `s2` and `s_i`.
const ADDED: usize = 4;
/// The bytes LARGE's delete may allocate above SMALL's.
const SLACK: usize = 256;

/// A document of `packages` root `ArgumentPackage`s `p{j}`, each built by one
/// `edit::apply_all`: 100 Claims `p{j}_c{i}` and 10 `AssertedInference`s
/// `p{j}_i{k}` from `p{j}_c{10k+1}` to `p{j}_c{10k+9}` to `p{j}_c{10k}`;
/// then the additions: `p0_sub` under `p0` with `s1`, `s2` and `s_i`, and
/// `p1_c0`'s `metaClaim` set to `p0_c1`.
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
                CreateClaim::new(
                    package.as_str(),
                    format!("Claim {j}.{i}: the braking function is acceptably safe"),
                )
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
    let additions: Vec<Operation> = vec![
        CreateArgumentPackage::new("p0", "Sub-package")
            .with_id("p0_sub")
            .into(),
        CreateClaim::new("p0_sub", "Sub-claim 1")
            .with_id("s1")
            .into(),
        CreateClaim::new("p0_sub", "Sub-claim 2")
            .with_id("s2")
            .into(),
        CreateAssertedInference::new("p0_sub", "Sub-inference", ["s1"], "s2")
            .with_id("s_i")
            .into(),
        SetReferences::new("p1_c0", ReferenceEnd::MetaClaim, ["p0_c1"]).into(),
    ];
    if let Err(error) = edit::apply_all(&mut doc, additions) {
        panic!("{ROW}: setup: the additions to {packages} packages were refused: {error}");
    }
    assert_eq!(
        doc.element_count(),
        packages * PER_PACKAGE + ADDED,
        "{ROW}: setup: the document of {packages} packages has {} elements",
        packages * PER_PACKAGE + ADDED
    );
    doc
}

/// What a scenario's delete must give.
#[derive(Debug)]
enum Expected {
    /// Accepted, with these deleted and changed ids, in order.
    Accepted {
        deleted: &'static [&'static str],
        changed: &'static [&'static str],
    },
    /// Refused with [`EditError::Referenced`].
    Referenced {
        holder: &'static str,
        end: &'static str,
        id: &'static str,
    },
    /// Refused with [`EditError::CrossPackageReference`].
    CrossPackage {
        holder: &'static str,
        end: &'static str,
        id: &'static str,
    },
}

/// One scenario: an optional edit before the delete, the delete, and its
/// outcome.
struct Scenario {
    name: &'static str,
    before: Option<fn() -> Operation>,
    delete: fn() -> DeleteElement,
    expected: Expected,
}

/// The scenarios S1 to S7.
fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "S1 (delete the just-created Claim `added`)",
            before: Some(|| CreateClaim::new("p0", "Added").with_id("added").into()),
            delete: || DeleteElement::new("added"),
            expected: Expected::Accepted {
                deleted: &["added"],
                changed: &[],
            },
        },
        Scenario {
            name: "S2 (delete `p0_c11`, referenced)",
            before: None,
            delete: || DeleteElement::new("p0_c11"),
            expected: Expected::Referenced {
                holder: "p0_i1",
                end: "source",
                id: "p0_c11",
            },
        },
        Scenario {
            name: "S3 (delete `p0_c11` with its referencing relationships)",
            before: None,
            delete: || {
                DeleteElement::new("p0_c11")
                    .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships)
            },
            expected: Expected::Accepted {
                deleted: &["p0_c11", "p0_i1"],
                changed: &[],
            },
        },
        Scenario {
            name: "S4 (delete `p0_c11`, scrubbing references)",
            before: None,
            delete: || {
                DeleteElement::new("p0_c11")
                    .with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
            },
            expected: Expected::Accepted {
                deleted: &["p0_c11"],
                changed: &["p0_i1"],
            },
        },
        Scenario {
            name: "S5 (delete the package `p0_sub` recursively)",
            before: None,
            delete: || {
                DeleteElement::new("p0_sub")
                    .with_package_policy(PackageDeletePolicy::DeleteRecursively)
            },
            expected: Expected::Accepted {
                deleted: &["p0_sub", "s1", "s2", "s_i"],
                changed: &[],
            },
        },
        // Under the default reference policy the first dangling reference,
        // `p0_i0`'s `source` in `p0_c1`'s own package, refuses first
        // (`Referenced`). Scrubbing lets that one pass, so the default
        // cross-package policy refuses `p1_c0`'s `metaClaim`.
        Scenario {
            name: "S6 (delete `p0_c1` scrubbing references, referenced across packages)",
            before: None,
            delete: || {
                DeleteElement::new("p0_c1")
                    .with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
            },
            expected: Expected::CrossPackage {
                holder: "p1_c0",
                end: "metaClaim",
                id: "p0_c1",
            },
        },
        Scenario {
            name: "S7 (delete `p0_c1`, scrubbing references across packages)",
            before: None,
            delete: || {
                DeleteElement::new("p0_c1")
                    .with_reference_policy(ReferenceDeletePolicy::ScrubReferences)
                    .with_cross_package_policy(CrossPackageReferencePolicy::ApplyReferencePolicy)
            },
            expected: Expected::Accepted {
                deleted: &["p0_c1"],
                changed: &["p0_i0", "p1_c0"],
            },
        },
    ]
}

/// The ids as text.
fn texts(ids: &[ElementId]) -> Vec<&str> {
    ids.iter().map(ElementId::as_str).collect()
}

/// Asserts that `outcome` is what `scenario` expects.
fn assert_outcome(scenario: &Scenario, size: &str, outcome: &Result<Mutation, EditError>) {
    let name = scenario.name;
    match (&scenario.expected, outcome) {
        (Expected::Accepted { deleted, changed }, Ok(mutation)) => {
            assert_eq!(
                texts(mutation.deleted_ids()),
                *deleted,
                "{ROW}: {name} in {size}: the deleted ids"
            );
            assert_eq!(
                texts(mutation.changed_ids()),
                *changed,
                "{ROW}: {name} in {size}: the changed ids"
            );
            assert!(
                mutation.created_ids().is_empty(),
                "{ROW}: {name} in {size}: a delete creates nothing, not {:?}",
                mutation.created_ids()
            );
        }
        (
            Expected::Referenced { holder, end, id },
            Err(EditError::Referenced {
                holder: found_holder,
                end: found_end,
                id: found_id,
                ..
            }),
        )
        | (
            Expected::CrossPackage { holder, end, id },
            Err(EditError::CrossPackageReference {
                holder: found_holder,
                end: found_end,
                id: found_id,
                ..
            }),
        ) => {
            assert_eq!(
                (found_holder.as_str(), *found_end, found_id.as_str()),
                (*holder, *end, *id),
                "{ROW}: {name} in {size}: the refusal's holder, end and id"
            );
        }
        (expected, found) => {
            panic!("{ROW}: {name} in {size}: expected {expected:?}, found {found:?}")
        }
    }
}

/// What one delete took.
#[derive(Clone, Copy, Debug)]
struct Cost {
    /// Walks of the document's elements started during the `edit::apply`.
    walks: usize,
    /// Bytes allocated during the `edit::apply`, freed or not.
    allocated: usize,
}

/// Builds a document of `packages` packages, applies the scenario's edit
/// before the delete, then measures the delete's `edit::apply` and checks its
/// outcome.
fn measure(scenario: &Scenario, packages: usize, size: &str) -> Cost {
    let mut doc = build(packages);
    if let Some(before) = scenario.before {
        let operation = before();
        if let Err(error) = edit::apply(&mut doc, operation.clone()) {
            panic!(
                "{ROW}: setup: {} in {size}: {operation:?} was refused: {error}",
                scenario.name
            );
        }
    }
    let operation: Operation = (scenario.delete)().into();

    let _ = Document::take_walks_started();
    let total_before = ALLOCATOR.total_allocated();
    let outcome = edit::apply(&mut doc, operation);
    let allocated = ALLOCATOR.total_allocated().saturating_sub(total_before);
    let walks = Document::take_walks_started();

    assert_outcome(scenario, size, &outcome);
    drop(outcome);
    drop(doc);
    Cost { walks, allocated }
}

#[test]
fn lib_perf_005_a_delete_costs_what_it_removes_not_the_document() {
    // A throwaway delete first, so that whatever a first delete sets up on
    // this thread is not counted in a scenario.
    {
        let mut doc = build(SMALL);
        if let Err(error) = edit::apply(&mut doc, DeleteElement::new("s_i")) {
            panic!("{ROW}: setup: the warm-up delete was refused: {error}");
        }
        let _ = Document::take_walks_started();
    }

    // Every scenario's outcome first, then its figures: a failure below is
    // the cost, not the setup.
    let mut figures = Vec::new();
    for scenario in scenarios() {
        let small = measure(&scenario, SMALL, "SMALL");
        let large = measure(&scenario, LARGE, "LARGE");
        println!(
            "{ROW}: {}: walks SMALL {} LARGE {}; allocated SMALL {} bytes, LARGE {} bytes",
            scenario.name, small.walks, large.walks, small.allocated, large.allocated
        );
        figures.push((scenario.name, small, large));
    }

    for (name, small, large) in figures {
        assert!(
            small.walks == 0 && large.walks == 0,
            "{ROW}: {name}: the delete walks the document's elements: {} walks in SMALL \
             ({} elements), {} in LARGE ({} elements), not 0",
            small.walks,
            SMALL * PER_PACKAGE + ADDED,
            large.walks,
            LARGE * PER_PACKAGE + ADDED
        );
        assert!(
            large.allocated <= small.allocated + SLACK,
            "{ROW}: {name}: the delete allocates in proportion to the document: \
             {} bytes in LARGE ({} elements), {} bytes in SMALL ({} elements), \
             over SMALL's plus {SLACK}",
            large.allocated,
            LARGE * PER_PACKAGE + ADDED,
            small.allocated,
            SMALL * PER_PACKAGE + ADDED
        );
    }
}
