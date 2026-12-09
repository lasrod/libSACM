//! Tests that validation allocates within its output limit (LIB-SEC-012).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! Two small inputs whose findings each repeat one long id (measured in the
//! slice 0110 design, and again before the limit existed, 2026-12-07):
//!
//! | Recipe | Input | Findings | Unlimited, live | Unlimited, total |
//! |---|---|---|---|---|
//! | **holder**: an `ArgumentPackageInterface` with a 65,536-byte id holding 2,000 Claims that are no citations | 246,721 B | 2,000 SACM-PKG-001 | 525,371,780 B | 657,793,036 B |
//! | **dangling**: an `AssertedInference` with a 16,384-byte id whose `source` names 4,000 ids of no element | 39,567 B | 4,000 SACM-REF-001, 1 SACM-REF-002 | 265,551,839 B | 401,656,883 B |
//!
//! For each validation the test measures, with the result kept:
//! - **live**: the live bytes after it less those before it;
//! - **total**: the bytes allocated during it, freed or not. This bound also
//!   fails an implementation that builds every finding and then drops those
//!   past the limit.
//!
//! Under a limit of 1 MiB each recipe holds at most 4 MiB live and allocates
//! at most 16 MiB in total; under the default limit (64 MiB) the holder
//! recipe holds at most 160 MiB and allocates at most 320 MiB. Each result
//! ends with SACM-SEC-004.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;

use cap::Cap;
use sacm::diagnostic::{self, ArgumentValue, Code, Diagnostic};
use sacm::model::Document;
use sacm::validation::{self, ValidateOptions};
use sacm::xmi::{self, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-012";

const MIB: usize = 1024 * 1024;

const NS: &str = " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                  xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"";

/// The holder recipe: package `p` holding an `ArgumentPackageInterface` with
/// a 65,536-byte id, which holds 2,000 named Claims `c0`… that are no
/// citations (246,721 bytes).
fn holder() -> String {
    let id = "h".repeat(65_536);
    let mut input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:ArgumentPackageInterface\" xmi:id=\"{id}\" \
         implements=\"p\"><name content=\"i\"/>"
    );
    for n in 0..2_000 {
        input.push_str("<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c");
        input.push_str(&n.to_string());
        input.push_str("\"><name content=\"c\"/></argumentElement>");
    }
    input.push_str("</argumentElement></sacm:ArgumentPackage>");
    input
}

/// The dangling recipe: package `p` holding an `AssertedInference` with a
/// 16,384-byte id, `target` `p` and a `source` of `t0` to `t3999`, which name
/// no element (39,567 bytes).
fn dangling() -> String {
    let id = "h".repeat(16_384);
    let source: Vec<String> = (0..4_000).map(|n| format!("t{n}")).collect();
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"{id}\" target=\"p\" \
         source=\"{}\"><name content=\"i\"/></argumentElement></sacm:ArgumentPackage>",
        source.join(" ")
    )
}

/// `input` read strictly under the default limits, which must succeed.
fn strict(what: &str, input: &str) -> Document {
    match xmi::read(input.as_bytes(), &ReadOptions::default()) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: setup: the {what} recipe does not read strictly: {error}"),
    }
}

/// What `finding` counts against the limit: 512 plus the bytes of its
/// message, of its Text and Prose arguments and of its affected ids.
fn cost(finding: &Diagnostic) -> usize {
    let arguments: usize = finding
        .arguments()
        .iter()
        .map(|argument| match argument.value() {
            ArgumentValue::Text(text) | ArgumentValue::Prose(text) => text.len(),
            _ => 0,
        })
        .sum();
    let affected: usize = finding.affected().iter().map(|id| id.as_str().len()).sum();
    512 + finding.message().len() + arguments + affected
}

/// Validates `document` under the limit `max`, keeps the result, and asserts
/// that it is cut, that it kept findings up to the limit, and the bounds on
/// what the validation holds and allocated.
fn assert_within(
    what: &str,
    document: &Document,
    max: usize,
    live_bound: usize,
    total_bound: usize,
) {
    let options =
        ValidateOptions::default().with_max_output_bytes(u64::try_from(max).unwrap_or(u64::MAX));
    let before = ALLOCATOR.allocated();
    let total_before = ALLOCATOR.total_allocated();
    let found = validation::validate_with(document, &options);
    let live = ALLOCATOR.allocated().saturating_sub(before);
    let total = ALLOCATOR.total_allocated().saturating_sub(total_before);

    println!(
        "{ROW}: {what}, limit {max}: {} diagnostics, live {live} bytes, total {total} bytes",
        found.len()
    );
    let markers = found
        .iter()
        .filter(|finding| finding.code() == Code::VALIDATION_OUTPUT_LIMIT)
        .count();
    assert_eq!(
        markers,
        1,
        "{ROW}: {what}, limit {max}: the result of {} diagnostics holds {markers} SACM-SEC-004, \
         not one",
        found.len()
    );
    assert!(
        diagnostic::has_errors(&found),
        "{ROW}: {what}, limit {max}: the cut result has an Error"
    );
    // The findings kept reach the limit, and without the last they do not:
    // the bound is met by stopping at the limit, not by keeping nothing.
    let kept: Vec<usize> = found
        .iter()
        .filter(|finding| finding.code() != Code::VALIDATION_OUTPUT_LIMIT)
        .map(cost)
        .collect();
    let counted: usize = kept.iter().sum();
    let largest = kept.iter().copied().max().unwrap_or(0);
    assert!(
        counted <= max && max - counted < largest,
        "{ROW}: {what}, limit {max}: the {} findings kept count {counted} bytes (the largest \
         {largest}), not the most that stay within the limit (LIB-SEC-028: findings are kept \
         while their count stays within the limit)",
        kept.len()
    );
    assert!(
        live <= live_bound,
        "{ROW}: {what}, limit {max}: validation holds {live} bytes, over the bound of \
         {live_bound} (total {total} bytes, {} diagnostics)",
        found.len()
    );
    assert!(
        total <= total_bound,
        "{ROW}: {what}, limit {max}: validation allocated {total} bytes in total, over the \
         bound of {total_bound} (live {live} bytes, {} diagnostics)",
        found.len()
    );
    drop(found);
}

#[test]
fn lib_sec_012_validation_allocates_within_its_limit() {
    let default = usize::try_from(ValidateOptions::default().max_output_bytes())
        .unwrap_or_else(|_| panic!("{ROW}: setup: the default limit fits a usize"));
    assert_eq!(default, 64 * MIB, "{ROW}: the default limit is 64 MiB");

    // Smallest results first, each document dropped before the next is read.
    let text = dangling();
    assert_eq!(
        text.len(),
        39_567,
        "{ROW}: setup: the dangling recipe's size"
    );
    let document = strict("dangling", &text);
    drop(text);
    assert_within("the dangling recipe", &document, MIB, 4 * MIB, 16 * MIB);
    drop(document);

    let text = holder();
    assert_eq!(
        text.len(),
        246_721,
        "{ROW}: setup: the holder recipe's size"
    );
    let document = strict("holder", &text);
    drop(text);
    assert_within("the holder recipe", &document, MIB, 4 * MIB, 16 * MIB);
    assert_within(
        "the holder recipe",
        &document,
        default,
        160 * MIB,
        320 * MIB,
    );

    // Plain `validate` is limited too: the same bounds, with no options.
    let before = ALLOCATOR.allocated();
    let total_before = ALLOCATOR.total_allocated();
    let found = validation::validate(&document);
    let live = ALLOCATOR.allocated().saturating_sub(before);
    let total = ALLOCATOR.total_allocated().saturating_sub(total_before);
    println!(
        "{ROW}: the holder recipe, validate: {} diagnostics, live {live} bytes, total {total} \
         bytes",
        found.len()
    );
    assert!(
        found
            .iter()
            .any(|finding| finding.code() == Code::VALIDATION_OUTPUT_LIMIT),
        "{ROW}: the holder recipe: validate's {} diagnostics hold no SACM-SEC-004",
        found.len()
    );
    assert!(
        live <= 160 * MIB && total <= 320 * MIB,
        "{ROW}: the holder recipe: validate holds {live} bytes (bound {}) and allocated {total} \
         in total (bound {})",
        160 * MIB,
        320 * MIB
    );
}
