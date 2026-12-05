//! What the large-cases benchmark measures (LIB-PERF-002).
//!
//! [`measure`] builds a document of root `ArgumentPackage`s, each of 100
//! Claims and 10 `AssertedInference`s (111 elements, as in
//! `tests/snapshot_memory.rs`), and a separate document of one package with
//! `wide` Claims, then returns one [`Figure`] per entry of [`OPERATIONS`], in
//! that order. Timings are the best of `runs` wall-clock runs, in
//! milliseconds; memory figures are bytes counted by the global allocator, in
//! megabytes (10^6 bytes).
//!
//! `main.rs` runs it at Assurance Forge's sizes; `tests/large_cases_smoke.rs`
//! runs its smallest case in the normal gate.

use std::hint::black_box;
use std::time::{Duration, Instant};

use sacm::edit::{self, CreateArgumentPackage, CreateAssertedInference, CreateClaim};
use sacm::edit::{DeleteElement, Operation};
use sacm::model::Document;
use sacm::validation;
use sacm::xmi::{self, ReadOptions, WriteOptions};

/// The elements of one package: itself, 100 Claims and 10 inferences.
pub(crate) const PER_PACKAGE: usize = 111;

/// What [`measure`] reports, in order: the name of each figure.
pub(crate) const OPERATIONS: &[&str] = &[
    "read",
    "write",
    "validate",
    "== clone",
    "clone",
    "add claim",
    "delete claim",
    "read peak",
    "read total",
    "wide add",
    "wide add, clone kept",
];

/// The process's allocation counters, read from the global allocator of the
/// binary that runs the benchmark.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Meter {
    /// The bytes live now.
    pub(crate) allocated: fn() -> usize,
    /// The most bytes live at once since the process started.
    pub(crate) max_allocated: fn() -> usize,
    /// The bytes allocated since the process started, freed or not.
    pub(crate) total_allocated: fn() -> usize,
}

/// One measured figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Figure {
    /// The entry of [`OPERATIONS`] it measures.
    pub(crate) operation: &'static str,
    /// `"ms"` for a timing, `"MB"` for memory.
    pub(crate) unit: &'static str,
    /// The best time, or the bytes, in `unit`.
    pub(crate) value: f64,
}

/// Measures every operation of [`OPERATIONS`] on a document of `elements`
/// elements (rounded down to whole packages of [`PER_PACKAGE`], at least
/// one), and the two wide adds on a separate document of one package with
/// `wide` Claims, taking the best of `runs` runs (at least one) of each
/// timing.
///
/// - **read**: `xmi::read`, strict with the default options, of the
///   document's strict default `xmi::write` output;
/// - **write**: `xmi::write` with the default options;
/// - **validate**: `validation::validate`;
/// - **== clone**: `==` of the document and a clone of it;
/// - **clone**: `Document::clone`;
/// - **add claim**: one `CreateClaim` with `edit::apply`, a fresh id each run;
/// - **delete claim**: one `DeleteElement` of a Claim the add runs created;
/// - **read peak**: the process's highest live bytes during one read less the
///   live bytes before it. It is an upper bound: it includes any earlier peak
///   of the process above those live bytes, so it is measured first, and the
///   benchmark runs its sizes smallest first;
/// - **read total**: the bytes one read allocates, freed or not;
/// - **wide add**: one `CreateClaim` under the wide package;
/// - **wide add, clone kept**: the same with a clone of the wide document
///   taken before each run and kept until the last run.
///
/// # Panics
///
/// If the library refuses to build, write or read the benchmark's own
/// documents, or an edit the benchmark makes: each is a defect.
pub(crate) fn measure(elements: usize, wide: usize, runs: usize, meter: &Meter) -> Vec<Figure> {
    let runs = runs.max(1);
    let doc = build((elements / PER_PACKAGE).max(1));
    let text = xmi::write(&doc, &WriteOptions::default())
        .expect("the benchmark's document is written strictly");

    // Memory first: the peak counter cannot be reset, so nothing the timings
    // allocate may come before it.
    let before = (meter.allocated)();
    let total_before = (meter.total_allocated)();
    let read = xmi::read(black_box(text.as_bytes()), &ReadOptions::default())
        .expect("the benchmark's text is read strictly");
    let peak = (meter.max_allocated)().saturating_sub(before);
    let total = (meter.total_allocated)().saturating_sub(total_before);
    drop(black_box(read));

    let read = best(runs, |_| {
        let start = Instant::now();
        let output = black_box(xmi::read(
            black_box(text.as_bytes()),
            &ReadOptions::default(),
        ));
        let elapsed = start.elapsed();
        drop(output.expect("the benchmark's text is read strictly"));
        elapsed
    });
    let write = best(runs, |_| {
        let start = Instant::now();
        let output = black_box(xmi::write(black_box(&doc), &WriteOptions::default()));
        let elapsed = start.elapsed();
        drop(output);
        elapsed
    });
    let validate = best(runs, |_| {
        let start = Instant::now();
        let diagnostics = black_box(validation::validate(black_box(&doc)));
        let elapsed = start.elapsed();
        drop(diagnostics);
        elapsed
    });
    let copy = doc.clone();
    let equal = best(runs, |_| {
        let start = Instant::now();
        black_box(black_box(&doc) == black_box(&copy));
        start.elapsed()
    });
    drop(copy);
    let clone = best(runs, |_| {
        let start = Instant::now();
        let copy = black_box(black_box(&doc).clone());
        let elapsed = start.elapsed();
        drop(copy);
        elapsed
    });

    let mut doc = doc;
    let add = best(runs, |run| {
        let operation = added("p0", format!("added_{run}"));
        time_edit(&mut doc, operation)
    });
    let delete = best(runs, |run| {
        let operation = DeleteElement::new(format!("added_{run}")).into();
        time_edit(&mut doc, operation)
    });
    drop(doc);

    let mut wide_doc = build_wide(wide);
    let wide_add = best(runs, |run| {
        let operation = added("wide", format!("wide_added_{run}"));
        time_edit(&mut wide_doc, operation)
    });
    let mut kept = Vec::with_capacity(runs);
    let wide_kept = best(runs, |run| {
        kept.push(wide_doc.clone());
        let operation = added("wide", format!("wide_kept_{run}"));
        time_edit(&mut wide_doc, operation)
    });
    drop(kept);

    let values = [
        read,
        write,
        validate,
        equal,
        clone,
        add,
        delete,
        megabytes(peak),
        megabytes(total),
        wide_add,
        wide_kept,
    ];
    OPERATIONS
        .iter()
        .zip(values)
        .map(|(&operation, value)| Figure {
            operation,
            unit: if operation.starts_with("read ") {
                "MB"
            } else {
                "ms"
            },
            value,
        })
        .collect()
}

/// The best of `runs` durations `run` returns for runs `0..runs`, in
/// milliseconds.
fn best(runs: usize, mut run: impl FnMut(usize) -> Duration) -> f64 {
    (0..runs)
        .map(&mut run)
        .min()
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

/// How long `edit::apply` takes to apply `operation` to `doc`.
fn time_edit(doc: &mut Document, operation: Operation) -> Duration {
    let start = Instant::now();
    let mutation = black_box(edit::apply(black_box(doc), operation));
    let elapsed = start.elapsed();
    mutation.expect("the benchmark's edit is accepted");
    elapsed
}

/// A `CreateClaim` of a Claim `id` under `package`.
fn added(package: &str, id: String) -> Operation {
    CreateClaim::new(
        package,
        "An added claim: the braking function is acceptably safe",
    )
    .with_id(id)
    .into()
}

/// `bytes` in megabytes (10^6 bytes).
#[allow(clippy::cast_precision_loss)] // A figure to read, not to compute with.
fn megabytes(bytes: usize) -> f64 {
    bytes as f64 / 1_000_000.0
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
        edit::apply_all(&mut doc, operations).expect("the benchmark's package is built");
    }
    doc
}

/// A document of one root `ArgumentPackage` `wide` with `claims` Claims
/// `w{i}`, built by one `edit::apply_all`.
fn build_wide(claims: usize) -> Document {
    let mut doc = Document::new();
    let mut operations: Vec<Operation> = Vec::with_capacity(claims + 1);
    operations.push(
        CreateArgumentPackage::root("Wide package")
            .with_id("wide")
            .into(),
    );
    operations.extend((0..claims).map(|i| {
        CreateClaim::new(
            "wide",
            format!("Claim {i}: the braking function is acceptably safe"),
        )
        .with_id(format!("w{i}"))
        .into()
    }));
    edit::apply_all(&mut doc, operations).expect("the benchmark's wide package is built");
    doc
}
