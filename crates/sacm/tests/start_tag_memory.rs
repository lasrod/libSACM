//! Tests that a kept element is charged before it is copied (LIB-SEC-034; ADR 0041
//! amendment 7).
//!
//! Each attribute that preserved content keeps holds its own copy of its
//! namespace URI. The budget counts those bytes (LIB-SEC-023), but only bounds
//! memory if it does so before the copies are made: one element of 250
//! attributes under a URI of 1,000,000 bytes copies 250 MB from 1 MB of input.
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;
use std::fmt::Write as _;

use cap::Cap;
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-034";

/// The highest peak a read may reach above the live bytes before it, the input
/// among them: 16 MiB.
const PEAK_BOUND: usize = 16 * 1024 * 1024;

/// The bytes of the namespace URI.
const URI: usize = 1_000_000;

#[test]
fn lib_sec_034_a_kept_start_tag_is_charged_before_it_is_copied() {
    let mut input = String::with_capacity(1_002_561);
    input.push_str(
        "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"p\" xmlns:v=\"",
    );
    input.push_str("urn:");
    input.extend(std::iter::repeat_n('a', URI - 4));
    input.push_str("\"><x");
    for n in 0..250 {
        let _ = write!(input, " v:a{n}=\"\"");
    }
    input.push_str("/></sacm:ArgumentPackage>");
    assert_eq!(
        (input.len(), input.find("<x ")),
        (1_002_561, Some(1_000_144)),
        "{ROW}: setup: the input's size and the place of <x>"
    );
    let limits =
        Limits::default().with_max_namespace_uri_bytes(u64::try_from(URI).unwrap_or(u64::MAX));
    for mode in [Mode::Strict, Mode::Tolerant] {
        let options = ReadOptions::default().with_mode(mode).with_limits(limits);
        let before = ALLOCATOR.allocated();
        let result = xmi::read(input.as_bytes(), &options);
        let peak = ALLOCATOR.max_allocated().saturating_sub(before);
        println!("{ROW}: {mode:?}: peak {peak} bytes");
        let error = match result {
            Ok(output) => panic!(
                "{ROW}: {mode:?}: the read returns a document, with {} diagnostics",
                output.diagnostics().len()
            ),
            Err(error) => error,
        };
        assert!(
            matches!(
                error,
                ReadError::LimitExceeded {
                    limit: Limit::InputBytes,
                    max: 33_554_432,
                    ..
                }
            ),
            "{ROW}: {mode:?}: not LimitExceeded for the size: {}",
            error.template()
        );
        assert_eq!(
            (
                error.template(),
                error.location().map(|at| (at.line(), at.column()))
            ),
            ("SACM-SEC-003/kept-content", Some((1, 1_000_145))),
            "{ROW}: {mode:?}: the template and location"
        );
        assert!(
            peak <= PEAK_BOUND,
            "{ROW}: {mode:?}: the read peaks at {peak} bytes, over the bound of {PEAK_BOUND} \
             bytes (16 MiB): it copies what it keeps before it counts it"
        );
    }
}
