//! Tests that a read whose preserved content fills the budget peaks within
//! 160 MiB (LIB-SEC-023; ADR 0041 amendment 5).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! The test reads, at the default limits, the largest inputs of two shapes
//! of preserved content that the budget admits (`preserved_budget.rs`): a
//! root ArgumentPackage `p` holding 1,342 preserved `x` of 256 attributes
//! each (1,342 SACM-XMI-003 diagnostics), then one holding one preserved `x`
//! of 99,863 `<y a=""/>` each followed by `t` (one diagnostic), each
//! strictly and then tolerantly. The process's highest live bytes never
//! decrease, so the input with the lower peak is read first. Each input is built before the bytes
//! live before the read are taken, and each output is dropped before the
//! next read. For each read it measures:
//! - **document**: the live bytes after the read less those before it, the
//!   output and its diagnostics;
//! - **peak**: the process's highest live bytes after the read less the live
//!   bytes before it, an upper bound on the read's own peak;
//! - **total**: the bytes allocated during the read, freed or not.
//!
//! Each peak is at most 160 MiB (167,772,160 bytes). The bound is not raised:
//! a read over it keeps preserved content that the budget does not count.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;
use std::fmt::Write as _;

use cap::Cap;
use sacm::xmi::{self, Mode, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-023";

/// The highest peak a read may reach above the live bytes before it: 160 MiB.
const PEAK_BOUND: usize = 167_772_160;

/// The start tag of a root ArgumentPackage `p`: 133 bytes.
const ROOT_START: &str = concat!(
    "<sacm:ArgumentPackage",
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmi:id=\"p\">",
);

const ROOT_END: &str = "</sacm:ArgumentPackage>";

/// A root ArgumentPackage `p` holding one preserved `x` of 99,863
/// `<y a=""/>t`: 998,793 bytes.
fn elements_and_text() -> String {
    let input = format!(
        "{ROOT_START}<x>{}</x>{ROOT_END}",
        "<y a=\"\"/>t".repeat(99_863)
    );
    assert_eq!(
        input.len(),
        998_793,
        "{ROW}: setup: the size of 99,863 <y a=\"\"/>t"
    );
    input
}

/// A root ArgumentPackage `p` holding 1,342 preserved `x`, each with the 256
/// attributes `aa` to `eV` (the first 256 of `xy`, `x` and `y` over `a` to
/// `z` then `A` to `Z`), each with an empty value: 2,066,836 bytes.
fn elements_of_256_attributes() -> String {
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
    let mut element = String::from("<x");
    for (x, y) in letters
        .iter()
        .flat_map(|x| letters.iter().map(move |y| (x, y)))
        .take(256)
    {
        let _ = write!(element, " {x}{y}=\"\"");
    }
    element.push_str("/>");
    let input = format!("{ROOT_START}{}{ROOT_END}", element.repeat(1_342));
    assert_eq!(
        input.len(),
        2_066_836,
        "{ROW}: setup: the size of 1,342 <x> of 256 attributes"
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
         {PEAK_BOUND} bytes (160 MiB): document {document} bytes, total {total} bytes",
        mib(peak)
    );
    drop(output);
}

#[test]
fn lib_sec_023_reads_whose_preserved_content_fills_the_budget_peak_within_160_mib() {
    let elements = elements_of_256_attributes();
    for mode in [Mode::Strict, Mode::Tolerant] {
        assert_read_within_the_bound(
            "1,342 preserved <x> of 256 attributes",
            &elements,
            mode,
            1_342,
        );
    }
    drop(elements);
    let text = elements_and_text();
    for mode in [Mode::Strict, Mode::Tolerant] {
        assert_read_within_the_bound("one <x> of 99,863 preserved <y a=\"\"/>t", &text, mode, 1);
    }
}
