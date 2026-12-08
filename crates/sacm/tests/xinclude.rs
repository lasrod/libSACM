//! Tests that `xmi::read` has no `XInclude` processing (LIB-SEC-021).
//!
//! An `xi:include` element inside a SACM element is content that is not SACM
//! 2.3 where it stands: kept as written and reported with SACM-XMI-003. Its
//! `href` target is never read. As a document root it is refused with
//! SACM-XMI-001. No behaviour is new: the tests pin what the reader does.
//!
//! Source: OWASP XML External Entity Prevention Cheat Sheet, "General
//! Guidance", fetched 2026-12-08, quoted below.

// "Keep XInclude disabled unless explicitly required; it can load resources
// independently of DTDs."

use std::path::Path;

use sacm::compare::semantic_compare;
use sacm::diagnostic::{Code, Severity, SourceLocation};
use sacm::model::{Document, ElementId};
use sacm::xmi::{self, Mode, ReadError, ReadOptions, ReadOutput, WriteError, WriteOptions};

const ROW: &str = "LIB-SEC-021";

/// The file both `xi:include` elements name, relative to the crate, which is
/// the directory the tests run in: an existing SACM package whose id is
/// `arg_1`.
const TARGET: &str = "tests/data/sacm23/xmi/argument-package-root-valid.sacm.xmi";

/// What only the target holds: its package's id.
const TARGET_CONTENT: &str = "arg_1";

/// The package `p` holding two `xi:include` elements that name `TARGET`, one
/// to parse as XML and one as text.
fn package_with_includes() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
         xmlns:xi=\"http://www.w3.org/2001/XInclude\" xmi:id=\"p\"><name content=\"P\"/>\
         <xi:include href=\"{TARGET}\" parse=\"xml\"/>\
         <xi:include href=\"{TARGET}\" parse=\"text\"/></sacm:ArgumentPackage>\n"
    )
}

/// An `xi:include` element as the document root.
fn include_root() -> String {
    format!("<xi:include xmlns:xi=\"http://www.w3.org/2001/XInclude\" href=\"{TARGET}\"/>")
}

fn read(mode: Mode, input: &str) -> Result<ReadOutput, ReadError> {
    xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode))
}

/// The location of each `needle` in `text`, whose lines end at LF.
fn positions_of(text: &str, needle: &str) -> Vec<Option<SourceLocation>> {
    text.match_indices(needle)
        .map(|(offset, _)| {
            let before = &text[..offset];
            let line = before.matches('\n').count() + 1;
            let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
            let (Ok(line), Ok(column)) = (u32::try_from(line), u32::try_from(column)) else {
                panic!("{ROW}: setup: the input is too large");
            };
            Some(
                SourceLocation::new(line, column)
                    .unwrap_or_else(|| panic!("{ROW}: setup: no location {line}:{column}")),
            )
        })
        .collect()
}

/// Asserts that the include target exists where the `href` points, and holds
/// `TARGET_CONTENT`: a reader that followed the `href` would find it.
fn assert_target_exists() {
    for path in [
        Path::new(TARGET).to_path_buf(),
        Path::new(env!("CARGO_MANIFEST_DIR")).join(TARGET),
    ] {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{ROW}: setup: the include target {} cannot be read: {e}",
                path.display()
            )
        });
        assert!(
            text.contains(TARGET_CONTENT),
            "{ROW}: setup: the include target {} does not hold `{TARGET_CONTENT}`",
            path.display()
        );
    }
}

#[test]
fn lib_sec_021_an_xinclude_element_is_kept_as_written_and_its_target_is_never_read() {
    assert_target_exists();
    let input = package_with_includes();
    let includes = positions_of(&input, "<xi:include");
    assert_eq!(
        includes.len(),
        2,
        "{ROW}: setup: the input holds two `xi:include` elements"
    );
    let holder = vec![ElementId::from("p")];

    for (mode, severity) in [
        (Mode::Tolerant, Severity::Warning),
        (Mode::Strict, Severity::Error),
    ] {
        let output = match read(mode, &input) {
            Ok(output) => output,
            Err(error) => panic!(
                "{ROW}: a {mode:?} read of a package holding `xi:include` must return the \
                 document; it refused: {error:?} ({error})"
            ),
        };
        let reported: Vec<_> = output
            .diagnostics()
            .iter()
            .map(|found| {
                (
                    found.code(),
                    found.severity(),
                    found.location(),
                    found.affected().to_vec(),
                )
            })
            .collect();
        let expected: Vec<_> = includes
            .iter()
            .map(|&location| {
                (
                    Code::XMI_UNKNOWN_CONTENT,
                    severity,
                    location,
                    holder.clone(),
                )
            })
            .collect();
        assert_eq!(
            reported, expected,
            "{ROW}: a {mode:?} read must report each `xi:include` once with SACM-XMI-003, as \
             {severity:?}, at the element, affecting `p`, and nothing else"
        );

        let document = output.into_document();
        let elements: Vec<String> = document
            .elements()
            .map(|element| element.id().as_str().to_owned())
            .collect();
        assert_eq!(
            elements,
            ["p"],
            "{ROW}: a {mode:?} read must hold the package `p` alone: nothing of the include \
             target (`{TARGET_CONTENT}`) may become an element"
        );
        let holders: Vec<String> = document
            .elements()
            .filter(|element| element.has_preserved_content())
            .map(|element| element.id().as_str().to_owned())
            .collect();
        assert_eq!(
            holders,
            ["p"],
            "{ROW}: a {mode:?} read must keep the `xi:include` elements as preserved content \
             of `p`"
        );
        assert_writes_keep_the_includes(mode, &document, &holder);
    }
}

/// Asserts that a tolerant write of `document`, the `mode` read of the
/// package, holds both `xi:include` elements as written and nothing of their
/// target, and reads back equal; and that a strict write refuses, naming
/// `holder`.
fn assert_writes_keep_the_includes(mode: Mode, document: &Document, holder: &[ElementId]) {
    {
        let written = match xmi::write(document, &WriteOptions::default().with_mode(Mode::Tolerant))
        {
            Ok(text) => text,
            Err(error) => panic!(
                "{ROW}: a tolerant write of the {mode:?} read must write the `xi:include` \
                 elements back; it refused: {error:?} ({error})"
            ),
        };
        assert_eq!(
            written.matches("<xi:include").count(),
            2,
            "{ROW}: a tolerant write of the {mode:?} read must hold both `xi:include` \
             elements\n{written}"
        );
        assert_eq!(
            written.matches(TARGET).count(),
            2,
            "{ROW}: a tolerant write of the {mode:?} read must hold both `href` values as \
             written\n{written}"
        );
        for kept in ["parse=\"xml\"", "parse=\"text\""] {
            assert_eq!(
                written.matches(kept).count(),
                1,
                "{ROW}: a tolerant write of the {mode:?} read must hold `{kept}` once\n{written}"
            );
        }
        assert!(
            !written.contains(TARGET_CONTENT),
            "{ROW}: a tolerant write of the {mode:?} read must hold nothing of the include \
             target (`{TARGET_CONTENT}`)\n{written}"
        );
        let back = match read(Mode::Tolerant, &written) {
            Ok(output) => output.into_document(),
            Err(error) => panic!(
                "{ROW}: the tolerant output of the {mode:?} read must read back; it was \
                 refused: {error:?} ({error})\n{written}"
            ),
        };
        assert_eq!(
            semantic_compare(document, &back),
            [],
            "{ROW}: the tolerant output of the {mode:?} read must read back equal\n{written}"
        );
        assert!(
            back == *document,
            "{ROW}: the tolerant output of the {mode:?} read must read back `==`\n{written}"
        );

        match xmi::write(document, &WriteOptions::default().with_mode(Mode::Strict)) {
            Err(WriteError::PreservedContent { elements, .. }) if elements == holder => {}
            other => panic!(
                "{ROW}: a strict write of the {mode:?} read must refuse with \
                 `PreservedContent` naming `p`; found {other:?}"
            ),
        }
    }
}

#[test]
fn lib_sec_021_an_xinclude_root_is_refused_as_no_sacm_package() {
    assert_target_exists();
    let input = include_root();
    for mode in [Mode::Tolerant, Mode::Strict] {
        match read(mode, &input) {
            Err(error @ ReadError::InvalidRoot { .. }) => {
                assert_eq!(
                    error.code(),
                    Code::XMI_INVALID_ROOT,
                    "{ROW}: a {mode:?} read of an `xi:include` root must be refused with \
                     SACM-XMI-001"
                );
                assert_eq!(
                    error.code().as_str(),
                    "SACM-XMI-001",
                    "{ROW}: the code of the refusal of an `xi:include` root, as text"
                );
            }
            other => panic!(
                "{ROW}: a {mode:?} read of an `xi:include` root must be refused as \
                 `ReadError::InvalidRoot` (SACM-XMI-001); found {other:?}"
            ),
        }
    }
}
