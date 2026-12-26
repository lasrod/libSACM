//! Tests that the parser reserves memory in proportion to the input (LIB-SEC-038;
//! ADR 0005 amendment 4).
//!
//! roxmltree 0.21.2 reserves a node for every `<` and an attribute for every `=`
//! in the input, wherever they stand, so a comment of them takes about 70 times
//! its size. 0.21.3 caps the reservation.
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;

use cap::Cap;
use sacm::xmi::{self, Mode, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-038";

/// The highest peak a read may reach above the live bytes before it: 256 MiB.
const PEAK_BOUND: usize = 256 * 1024 * 1024;

/// The markup characters in the comment.
const COUNT: usize = 8_000_000;

#[test]
fn lib_sec_038_a_comment_of_8_mb_of_markup_characters_peaks_within_256_mib() {
    for character in ["<", "="] {
        let input = format!(
            "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
             xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"p\"><!--{}-->\
             </sacm:ArgumentPackage>",
            character.repeat(COUNT)
        );
        for mode in [Mode::Strict, Mode::Tolerant] {
            let before = ALLOCATOR.allocated();
            let result = xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode));
            let peak = ALLOCATOR.max_allocated().saturating_sub(before);
            println!("{ROW}: {character:?}, {mode:?}: peak {peak} bytes");
            match result {
                Ok(output) => assert!(
                    output.document().get("p").is_some(),
                    "{ROW}: {character:?}, {mode:?}: the document has no p"
                ),
                Err(error) => panic!("{ROW}: {character:?}, {mode:?}: refused: {error}"),
            }
            assert!(
                peak <= PEAK_BOUND,
                "{ROW}: {character:?}, {mode:?}: the read peaks at {peak} bytes, over the bound \
                 of {PEAK_BOUND} bytes (256 MiB)"
            );
        }
    }
}
