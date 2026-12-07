//! Tests that a delete holds a holder's id once, however many of its
//! references dangle (LIB-SEC-017).
//!
//! The global allocator counts the bytes live in the whole process, every
//! thread included, so this file holds exactly one test: another test running
//! beside it would be counted too.
//!
//! One small input (257,794 bytes): an `AssertedInference` with a 65,536-byte
//! id whose `source` names the 2,000 Claims of a nested package, which is then
//! deleted (`DeleteRecursively`, `ApplyReferencePolicy`). Measured in the
//! slice 0111 design, 2026-12-08, before the fix:
//!
//! | Step | Live | Total |
//! |---|---|---|
//! | `preview`, `ScrubReferences` | 131,315,366 B | 265,226,287 B |
//! | `preview`, the default reference policy (refused) | | 132,252,028 B |
//! | `apply`, `ScrubReferences` | | 135,529,287 B |
//!
//! With a 16-byte id the same steps hold 209,846 B and allocate 3,015,247 B,
//! 1,146,508 B and 4,227,207 B.
//!
//! For each step the test measures, with the result kept:
//! - **live**: the live bytes after it less those before it;
//! - **total**: the bytes allocated during it, freed or not. This bound also
//!   fails an implementation that builds a copy per reference and drops it.

// The test reports its figures on stdout, so a passing run shows them too.
#![allow(clippy::print_stdout)]

use std::alloc::System;
use std::fmt::Write as _;

use cap::Cap;
use sacm::diagnostic::Code;
use sacm::edit::{
    self, CrossPackageReferencePolicy, DeleteElement, EditError, Operation, PackageDeletePolicy,
    ReferenceDeletePolicy,
};
use sacm::model::{Document, ElementId, ReferenceEnd};
use sacm::xmi::{self, ReadOptions};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-SEC-017";

const MIB: usize = 1024 * 1024;

/// The length of the holder's id.
const ID_BYTES: usize = 65_536;

/// How many Claims the holder's `source` names.
const REFERENCES: usize = 2_000;

/// The holder's id: 65,536 × `L`.
fn long_id() -> String {
    "L".repeat(ID_BYTES)
}

/// The recipe: `ArgumentPackage` `a` holding Claim `y`; an
/// `AssertedInference` with the long id, `target` `y` and a `source` of `c0`
/// to `c1999`; and a nested `ArgumentPackage` `h` holding Claims `c0` to
/// `c1999` (257,794 bytes).
fn input() -> String {
    let long = long_id();
    let mut text = String::from(
        "<sacm:ArgumentPackage xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
         xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" xmi:id=\"a\">\
         <name content=\"a\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"y\"><name content=\"y\"/>\
         </argumentElement>",
    );
    let _ = write!(
        text,
        "<argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"{long}\" target=\"y\" \
         source=\""
    );
    for n in 0..REFERENCES {
        let _ = write!(text, "c{n} ");
    }
    text.push_str(
        "\"><name content=\"i\"/></argumentElement>\
         <argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"h\"><name content=\"h\"/>",
    );
    for n in 0..REFERENCES {
        let _ = write!(
            text,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n}\"><name content=\"c\"/>\
             </argumentElement>"
        );
    }
    text.push_str("</argumentElement></sacm:ArgumentPackage>");
    text
}

/// The delete of package `h` with all it holds, under `policy` for the
/// references it would leave dangling.
fn delete(policy: ReferenceDeletePolicy) -> Operation {
    Operation::from(
        DeleteElement::new("h")
            .with_package_policy(PackageDeletePolicy::DeleteRecursively)
            .with_cross_package_policy(CrossPackageReferencePolicy::ApplyReferencePolicy)
            .with_reference_policy(policy),
    )
}

/// What `step` holds when it returns and what it allocated in total, with
/// its result.
fn measured<T>(step: impl FnOnce() -> T) -> (T, usize, usize) {
    let before = ALLOCATOR.allocated();
    let total_before = ALLOCATOR.total_allocated();
    let result = step();
    let live = ALLOCATOR.allocated().saturating_sub(before);
    let total = ALLOCATOR.total_allocated().saturating_sub(total_before);
    (result, live, total)
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the file holds one test, because the allocator counts the whole process"
)]
fn lib_sec_017_a_delete_holds_a_holders_id_once() {
    let text = input();
    assert_eq!(text.len(), 257_794, "{ROW}: setup: the recipe's size");
    let document: Document = match xmi::read(text.as_bytes(), &ReadOptions::default()) {
        Ok(output) => {
            assert!(
                output.diagnostics().is_empty(),
                "{ROW}: setup: the recipe reads with {} diagnostics",
                output.diagnostics().len()
            );
            output.into_document()
        }
        Err(error) => panic!("{ROW}: setup: the recipe does not read strictly: {error}"),
    };
    drop(text);
    let holder = ElementId::from(long_id().as_str());
    assert!(
        document.get(&holder).is_some() && document.get(&ElementId::from("c1999")).is_some(),
        "{ROW}: setup: the document lacks the holder or the Claim c1999"
    );

    // The preview that scrubs: 2,000 dangling references, one copy of the id.
    let scrub = delete(ReferenceDeletePolicy::ScrubReferences);
    let (preview, live, total) = measured(|| edit::preview(&document, &scrub));
    println!("{ROW}: preview, ScrubReferences: live {live} bytes, total {total} bytes");
    let preview = match preview {
        Ok(preview) => preview,
        Err(error) => panic!(
            "{ROW}: preview, ScrubReferences: refused with {}",
            error.code()
        ),
    };
    let dangling = preview.dangling_references();
    assert_eq!(
        dangling.len(),
        REFERENCES,
        "{ROW}: preview, ScrubReferences: the number of dangling references"
    );
    let wrong = dangling
        .iter()
        .filter(|reference| {
            reference.holder() != &holder
                || reference.end() != ReferenceEnd::Source
                || !reference.crosses_package()
        })
        .count();
    assert_eq!(
        wrong, 0,
        "{ROW}: preview, ScrubReferences: {wrong} dangling references are not a source of the \
         holder that crosses a package boundary"
    );
    let mut named: Vec<String> = dangling
        .iter()
        .map(|reference| reference.id().as_str().to_owned())
        .collect();
    named.sort_unstable();
    named.dedup();
    assert!(
        named.len() == REFERENCES
            && named.iter().any(|id| id == "c0")
            && named.iter().any(|id| id == "c1999"),
        "{ROW}: preview, ScrubReferences: the dangling references name {} different ids, not \
         c0 to c1999",
        named.len()
    );
    assert!(
        live <= 4 * MIB,
        "{ROW}: preview, ScrubReferences: the preview holds {live} bytes, over the bound of {} \
         (total {total} bytes)",
        4 * MIB
    );
    assert!(
        total <= 16 * MIB,
        "{ROW}: preview, ScrubReferences: the preview allocated {total} bytes in total, over \
         the bound of {} (live {live} bytes)",
        16 * MIB
    );
    drop(preview);

    // The default reference policy refuses, and pays no more for it.
    let refuse = delete(ReferenceDeletePolicy::default());
    let (refused, live, total) = measured(|| edit::preview(&document, &refuse));
    println!("{ROW}: preview, the default policy: live {live} bytes, total {total} bytes");
    match &refused {
        Err(
            error @ EditError::Referenced {
                holder: by,
                end,
                id,
                ..
            },
        ) => {
            assert_eq!(
                error.code(),
                Code::CMD_DELETE_REFERENCED,
                "{ROW}: preview, the default policy: the refusal's code"
            );
            assert!(
                by == &holder && *end == "source",
                "{ROW}: preview, the default policy: the refusal names the {end} of an element \
                 whose id is {} bytes long, not the source of the holder",
                by.as_str().len()
            );
            assert!(
                named.iter().any(|name| name == id.as_str()),
                "{ROW}: preview, the default policy: the refusal names {:?}, not a Claim of h",
                id.as_str()
            );
        }
        Err(error) => panic!(
            "{ROW}: preview, the default policy: refused with {}, not SACM-CMD-002 Referenced",
            error.code()
        ),
        Ok(_) => panic!("{ROW}: preview, the default policy: not refused"),
    }
    assert!(
        total <= 8 * MIB,
        "{ROW}: preview, the default policy: the refused delete allocated {total} bytes in \
         total, over the bound of {} (live {live} bytes)",
        8 * MIB
    );
    drop(refused);

    // The applied delete, on a clone made before the measurement. The holder
    // loses every source, so the scrub deletes it too (§11.13: source [1..*]).
    let mut copy = document.clone();
    let (applied, live, total) = measured(|| edit::apply(&mut copy, scrub));
    println!("{ROW}: apply, ScrubReferences: live {live} bytes, total {total} bytes");
    match &applied {
        Ok(_) => {}
        Err(error) => panic!(
            "{ROW}: apply, ScrubReferences: refused with {}",
            error.code()
        ),
    }
    assert!(
        copy.get(&ElementId::from("h")).is_none()
            && copy.get(&ElementId::from("c0")).is_none()
            && copy.get(&ElementId::from("c1999")).is_none()
            && copy.get(&holder).is_none()
            && copy.get(&ElementId::from("y")).is_some()
            && copy.get(&ElementId::from("a")).is_some(),
        "{ROW}: apply, ScrubReferences: the delete did not remove h, its Claims and the \
         holder, which is left with no source, and nothing else"
    );
    assert!(
        total <= 16 * MIB,
        "{ROW}: apply, ScrubReferences: the delete allocated {total} bytes in total, over the \
         bound of {} (live {live} bytes)",
        16 * MIB
    );
}
