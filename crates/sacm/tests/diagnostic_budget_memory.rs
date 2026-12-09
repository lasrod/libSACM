//! Tests that a read whose diagnostics fill the budget peaks within 320 MiB
//! (LIB-SEC-022; ADR 0041 amendment 4).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! The test reads, at the default limits, the most diagnostics-heavy inputs
//! of two shapes that the budget admits (`diagnostic_budget.rs`): a root
//! ArgumentPackage `p` holding 487 Claims of 254 unknown attributes each
//! (123,698 SACM-XMI-003 diagnostics), then one holding 80,273 preserved
//! `<x/>` (80,273 diagnostics), each strictly and then tolerantly. Since
//! slice 0121 each kept attribute and element counts too (LIB-SEC-023, ADR
//! 0041 amendment 5), so the budget admits fewer of each than the 754 Claims
//! and 188,508 `<x/>` of slice 0117. Each
//! input is built before the bytes live before the read are taken, and each
//! output is dropped before the next read. For each read it measures:
//! - **document**: the live bytes after the read less those before it, the
//!   output and its diagnostics;
//! - **peak**: the process's highest live bytes after the read less the live
//!   bytes before it, an upper bound on the read's own peak;
//! - **total**: the bytes allocated during the read, freed or not.
//!
//! Each peak is at most 320 MiB (335,544,320 bytes). The bound is not raised:
//! a read over it keeps diagnostics that the budget does not count.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;
use std::fmt::Write as _;

use cap::Cap;
use sacm::xmi::{self, Mode, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-022";

/// The highest peak a read may reach above the live bytes before it: 320 MiB.
const PEAK_BOUND: usize = 335_544_320;

/// The start tag of a root ArgumentPackage `p`: 133 bytes.
const ROOT_START: &str = concat!(
    "<sacm:ArgumentPackage",
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmi:id=\"p\">",
);

const ROOT_END: &str = "</sacm:ArgumentPackage>";

/// A root ArgumentPackage `p` holding 487 Claims `c000` to `c486`, each with
/// the 254 attributes `aa` to `eT` (the first 254 of `xy`, `x` and `y` over
/// `a` to `z` then `A` to `Z`), none of them SACM 2.3, each with an empty
/// value: 768,642 bytes.
fn claims_of_unknown_attributes() -> String {
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
    let mut attributes = String::new();
    for (x, y) in letters
        .iter()
        .flat_map(|x| letters.iter().map(move |y| (x, y)))
        .take(254)
    {
        let _ = write!(attributes, " {x}{y}=\"\"");
    }
    let mut input = String::from(ROOT_START);
    for n in 0..487 {
        let _ = write!(
            input,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n:03}\"{attributes}/>"
        );
    }
    input.push_str(ROOT_END);
    assert_eq!(input.len(), 768_642, "{ROW}: setup: the size of 487 Claims");
    input
}

/// A root ArgumentPackage `p` holding 80,273 preserved `<x/>`: 321,248 bytes.
fn empty_elements() -> String {
    let input = format!("{ROOT_START}{}{ROOT_END}", "<x/>".repeat(80_273));
    assert_eq!(
        input.len(),
        321_248,
        "{ROW}: setup: the size of 80,273 <x/>"
    );
    input
}

/// `bytes` in MiB with two places, in integers.
fn mib(bytes: usize) -> String {
    let hundredths = bytes.saturating_mul(100) / (1 << 20);
    format!("{}.{:02} MiB", hundredths / 100, hundredths % 100)
}

/// Reads `input` at the defaults in `mode`, keeping the output, asserts that
/// it keeps `count` diagnostics, and asserts the bound on the read's peak.
fn assert_read_within_the_bound(what: &str, input: &str, mode: Mode, count: usize) {
    let before = ALLOCATOR.allocated();
    let total_before = ALLOCATOR.total_allocated();
    let earlier = ALLOCATOR.max_allocated().saturating_sub(before);
    let output = match xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode)) {
        Ok(output) => output,
        Err(error) => panic!("{ROW}: {what}: the {mode:?} read is refused: {error}"),
    };
    let document = ALLOCATOR.allocated().saturating_sub(before);
    let peak = ALLOCATOR.max_allocated().saturating_sub(before);
    let total = ALLOCATOR.total_allocated().saturating_sub(total_before);

    assert_eq!(
        output.diagnostics().len(),
        count,
        "{ROW}: {what}: a {mode:?} read keeps another number of diagnostics"
    );
    println!(
        "{ROW}: {what}, {mode:?}: input {} bytes; document {document} bytes ({}), peak {peak} \
         bytes ({}), total {total} bytes ({}); earlier process peak {earlier} bytes above the \
         live bytes before the read",
        input.len(),
        mib(document),
        mib(peak),
        mib(total)
    );
    assert!(
        peak <= PEAK_BOUND,
        "{ROW}: {what}: a {mode:?} read peaks at {peak} bytes ({}), over the bound of \
         {PEAK_BOUND} bytes (320 MiB): document {document} bytes, total {total} bytes",
        mib(peak)
    );
    drop(output);
}

#[test]
fn lib_sec_022_reads_whose_diagnostics_fill_the_budget_peak_within_320_mib() {
    let claims = claims_of_unknown_attributes();
    for mode in [Mode::Strict, Mode::Tolerant] {
        assert_read_within_the_bound(
            "487 Claims of 254 unknown attributes",
            &claims,
            mode,
            123_698,
        );
    }
    drop(claims);
    let elements = empty_elements();
    for mode in [Mode::Strict, Mode::Tolerant] {
        assert_read_within_the_bound("80,273 preserved <x/>", &elements, mode, 80_273);
    }
}
