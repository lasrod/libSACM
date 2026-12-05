//! Tests that opening a file takes memory in proportion to the document it
//! returns (LIB-PERF-001).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! The test writes documents of 1,110 and 4,440 elements (root packages of 100
//! Claims and 10 inferences, built as in `tests/snapshot_memory.rs`), drops
//! each, and reads its text strictly with the default options, smallest
//! first. For each read it measures, with the document kept:
//! - **document**: the live bytes after the read less those before it;
//! - **peak**: the process's highest live bytes after the read less the live
//!   bytes before it. This is an upper bound on the read's own peak: it
//!   includes any earlier peak of the process above the live bytes before the
//!   read. So each size is built, written and read before the next is built:
//!   building the larger document first would leave an earlier peak of about
//!   4 times the smaller document, above what its read takes;
//! - **total**: the bytes allocated during the read, freed or not.
//!
//! Each peak is at most 3.5 times, and each total at most 6 times, the
//! document's bytes. The bounds are not raised: a read over one copies or
//! allocates more than the document it returns needs.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;

use cap::Cap;
use sacm::edit::{self, CreateArgumentPackage, CreateAssertedInference, CreateClaim, Operation};
use sacm::model::Document;
use sacm::xmi::{self, ReadOptions, WriteOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-PERF-001";

/// Packages of the small document: 1,110 elements.
const SMALL: usize = 10;
/// Packages of the large document: 4,440 elements.
const LARGE: usize = 40;
/// The elements of one package: itself, 100 Claims and 10 inferences.
const PER_PACKAGE: usize = 111;
/// The peak a read may reach, in halves of the document's bytes (3.5 times).
const PEAK_HALVES: usize = 7;
/// The bytes a read may allocate in total, in multiples of the document's bytes.
const TOTAL_FACTOR: usize = 6;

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
    doc
}

/// The strict XMI text of a document of `packages` packages, written with
/// the default options. The document is dropped before this returns.
fn text(packages: usize) -> String {
    let doc = build(packages);
    let elements = doc.element_count();
    assert_eq!(
        elements,
        packages * PER_PACKAGE,
        "{ROW}: setup: the document of {packages} packages has {} elements",
        packages * PER_PACKAGE
    );
    match xmi::write(&doc, &WriteOptions::default()) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: setup: writing {elements} elements was refused: {error}"),
    }
}

/// `part / whole` as a decimal with two places, in integers.
fn ratio(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "inf".to_owned();
    }
    let hundredths = part.saturating_mul(100) / whole;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// Reads `text` strictly, keeping the document, and asserts the bounds on
/// what the read took.
fn assert_read_in_proportion(text: &str, elements: usize) {
    let before = ALLOCATOR.allocated();
    let total_before = ALLOCATOR.total_allocated();
    let earlier = ALLOCATOR.max_allocated().saturating_sub(before);
    let doc = match xmi::read(text.as_bytes(), &ReadOptions::default()) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: {elements} elements: the strict read was refused: {error}"),
    };
    let document = ALLOCATOR.allocated().saturating_sub(before);
    let peak = ALLOCATOR.max_allocated().saturating_sub(before);
    let total = ALLOCATOR.total_allocated().saturating_sub(total_before);

    assert_eq!(
        doc.element_count(),
        elements,
        "{ROW}: {elements} elements: the read returns every element"
    );
    println!(
        "{ROW}: {elements} elements: document {document} bytes, peak {peak} bytes ({}x), \
         total {total} bytes ({}x); earlier process peak {earlier} bytes above the live bytes \
         before the read",
        ratio(peak, document),
        ratio(total, document)
    );
    assert!(
        document > 0,
        "{ROW}: {elements} elements: the document's bytes are counted (document {document} bytes)"
    );
    assert!(
        2 * peak <= PEAK_HALVES * document,
        "{ROW}: {elements} elements: the read's peak is {}x the document, over the bound of \
         3.5x: peak {peak} bytes, document {document} bytes, total {total} bytes",
        ratio(peak, document)
    );
    assert!(
        total <= TOTAL_FACTOR * document,
        "{ROW}: {elements} elements: the read allocates {}x the document in total, over the \
         bound of {TOTAL_FACTOR}x: total {total} bytes, document {document} bytes, peak {peak} \
         bytes",
        ratio(total, document)
    );
    drop(doc);
}

#[test]
fn lib_perf_001_opening_a_file_takes_memory_in_proportion_to_the_document() {
    // Smallest first, each built, written and dropped just before its read, so
    // no earlier peak of a larger document is counted in a smaller read's.
    for packages in [SMALL, LARGE] {
        let text = text(packages);
        assert_read_in_proportion(&text, packages * PER_PACKAGE);
    }
}
