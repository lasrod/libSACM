//! Tests that reading an Event's `occurece` children is linear in their number
//! (LIB-SEC-040), in the style of `preserved_bindings_time.rs`.
//!
//! A tolerant read takes `occurece` as `date`, unless the Event gives `date` too,
//! as an attribute or an element before or after it (SACM23-XMI-009). Looking for a
//! `date` among all the children once per `occurece` costs the square of their number.
//! The shape is that of the security review of 2026-12-26, R7.
//!
//! The other tests pin what is read: `date` anywhere makes each spelling the repeat,
//! and what one Event gives says nothing about another.

// The time test reports how long the read took, so a passing run shows it too.
#![allow(clippy::print_stdout)]

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::diagnostic::{Code, Severity};
use sacm::model::Document;
use sacm::xmi::{self, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-SEC-040";

/// The `occurece` children of the time test's Event.
const CHILDREN: usize = 200_000;

/// How long the read of the time test may take: a guard against work quadratic in
/// the children, not a measure of speed. Below the 120 s at which the mutants
/// nextest profile terminates a test.
const DEADLINE: Duration = Duration::from_secs(60);

const MIB: usize = 1024 * 1024;

/// The ArtifactPackage root `pkg` holding `events`.
fn package(events: &str) -> String {
    format!(
        "<sacm:ArtifactPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"pkg\">\
         <name content=\"Pkg\"/>{events}</sacm:ArtifactPackage>"
    )
}

/// The Event `id` with `attributes`, holding `content` after its name.
fn event(id: &str, attributes: &str, content: &str) -> String {
    format!(
        "<artifactElement xmi:type=\"sacm:Event\" xmi:id=\"{id}\"{attributes}>\
         <name content=\"E\"/>{content}</artifactElement>"
    )
}

/// The tolerant read of `input`, which must succeed.
fn read(what: &str, input: &str) -> ReadOutput {
    let options = ReadOptions::default().with_mode(Mode::Tolerant);
    xmi::read(input.as_bytes(), &options)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the tolerant read refuses it: {error}"))
}

/// A diagnostic as compared: its code and severity, the byte offset it is located
/// at in a one-line ASCII input, and the ids it affects.
type Reported = (Code, Severity, Option<usize>, Vec<String>);

/// The diagnostics of `output`, in order.
fn reported(output: &ReadOutput) -> Vec<Reported> {
    output
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let at = diagnostic.location().map(|location| {
                assert_eq!(location.line(), 1, "{ROW}: setup: the input is one line");
                usize::try_from(location.column()).unwrap_or(usize::MAX) - 1
            });
            let affected = diagnostic
                .affected()
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect();
            (diagnostic.code(), diagnostic.severity(), at, affected)
        })
        .collect()
}

/// The Warning of `code` at byte `at`, affecting the Event `id`.
fn warning(code: Code, at: usize, id: &str) -> Reported {
    (code, Severity::Warning, Some(at), vec![id.to_owned()])
}

/// The byte offset of each `occurece` in `input` that a diagnostic is located at, in
/// order: the name of an attribute, or the `<` of a start tag.
fn spellings(input: &str) -> Vec<usize> {
    let attributes = input.match_indices(" occurece=").map(|(at, _)| at + 1);
    let elements = input.match_indices("<occurece").map(|(at, _)| at);
    let mut found: Vec<usize> = attributes.chain(elements).collect();
    found.sort_unstable();
    found
}

/// The `date` of the Event `id` and the number of its preserved children.
fn date_and_kept<'a>(what: &str, document: &'a Document, id: &str) -> (Option<&'a str>, usize) {
    let element = document
        .get(id)
        .unwrap_or_else(|| panic!("{ROW}: {what}: the document holds no element {id:?}"));
    (element.date(), element.preserved_children().count())
}

/// The tolerant write of `document`, which must succeed.
fn write(what: &str, document: &Document) -> String {
    xmi::write(document, &WriteOptions::default().with_mode(Mode::Tolerant))
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the tolerant write refuses it: {error}"))
}

#[test]
fn lib_sec_040_many_occurece_children_read_in_time() {
    let input = package(&event("ev", "", &"<occurece/>".repeat(CHILDREN)));
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel::<Result<ReadOutput, ReadError>>();
    thread::Builder::new()
        .name(ROW.to_owned())
        .stack_size(2 * MIB)
        .spawn(move || {
            // At the default size limit the read budget refuses the children part
            // way; under this one the read reaches the last.
            let limits = Limits::default().with_max_input_bytes(1 << 30);
            let options = ReadOptions::default()
                .with_mode(Mode::Tolerant)
                .with_limits(limits);
            // The receiver is gone only after the deadline has already failed the test.
            let _ = sender.send(xmi::read(input.as_bytes(), &options));
        })
        .unwrap_or_else(|error| panic!("{ROW}: setup: cannot spawn the reader: {error}"));
    let result = match receiver.recv_timeout(DEADLINE) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: the read of {CHILDREN} occurece did not return within {DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: the read panicked"),
    };
    println!("{ROW}: {CHILDREN} occurece read in {:?}", started.elapsed());
    let output = result.unwrap_or_else(|error| panic!("{ROW}: the read refuses it: {error}"));
    // The first is the date, and nothing else is lost: each other is kept.
    assert_eq!(
        date_and_kept("many", output.document(), "ev"),
        (Some(""), CHILDREN - 1),
        "{ROW}: the first occurece is not the date, or another is not kept"
    );
    assert_eq!(
        output.diagnostics().len(),
        CHILDREN,
        "{ROW}: not one diagnostic for each occurece"
    );
}

#[test]
fn lib_sec_040_a_date_anywhere_makes_each_occurece_the_repeat() {
    let two = "<occurece>a</occurece><occurece>b</occurece>";
    let date = "<date>d</date>";
    for (what, attributes, content) in [
        ("date as an attribute", " date=\"d\"", two.to_owned()),
        ("date before the occurece", "", format!("{date}{two}")),
        ("date after the occurece", "", format!("{two}{date}")),
        (
            "date between the occurece",
            "",
            format!("<occurece>a</occurece>{date}<occurece>b</occurece>"),
        ),
        (
            "date after an occurece attribute and elements",
            " occurece=\"c\"",
            format!("{two}{date}"),
        ),
    ] {
        let input = package(&event("ev", attributes, &content));
        let output = read(what, &input);
        let expected: Vec<Reported> = spellings(&input)
            .into_iter()
            .map(|at| warning(Code::MULTIPLICITY_VIOLATION, at, "ev"))
            .collect();
        assert_eq!(
            reported(&output),
            expected,
            "{ROW}: {what}: not one SACM-MULT-001 Warning at each occurece and nothing else"
        );
        assert_eq!(
            date_and_kept(what, output.document(), "ev"),
            (Some("d"), 2),
            "{ROW}: {what}: date is not read, or an occurece is not kept"
        );
        let written = write(what, output.document());
        assert_eq!(
            written.contains(" occurece=\"c\""),
            attributes.contains("occurece"),
            "{ROW}: {what}: the write lost the occurece attribute:\n{written}"
        );
        for kept in [">a</occurece>", ">b</occurece>"] {
            assert!(
                written.contains(kept),
                "{ROW}: {what}: the write lost {kept:?}:\n{written}"
            );
        }
    }
    assert_an_older_occurence_beside_a_date_is_kept();
}

/// An older revision's `occurence` attribute asks the same question
/// (LIB-COMPAT-004): beside a `date` after it, it is kept, not read.
fn assert_an_older_occurence_beside_a_date_is_kept() {
    let what = "date after an older occurence attribute";
    let input = package(&event("ev", " occurence=\"c\"", "<date>d</date>"))
        .replace("/SACM/20220301", "/SACM/20210218");
    let output = read(what, &input);
    let at = input.find("occurence=").unwrap_or_default();
    assert_eq!(
        reported(&output),
        [
            warning(Code::XMI_OTHER_REVISION, 0, "pkg"),
            warning(Code::XMI_UNKNOWN_CONTENT, at, "ev"),
        ],
        "{ROW}: {what}: not the revision's Warning and one SACM-XMI-003 at occurence"
    );
    assert_eq!(
        date_and_kept(what, output.document(), "ev"),
        (Some("d"), 0),
        "{ROW}: {what}: date is not read"
    );
}

#[test]
fn lib_sec_040_the_answer_belongs_to_one_event() {
    // The date stands after the occurece, so only a look ahead finds it.
    let dated = event("dated", "", "<occurece>a</occurece><date>d</date>");
    let undated = event("undated", "", "<occurece>b</occurece>");
    let repeat = |at| warning(Code::MULTIPLICITY_VIOLATION, at, "dated");
    let spelled = |at| warning(Code::XMI_SPELLING_VARIANT, at, "undated");
    for (what, input, dated_first) in [
        (
            "the dated Event first",
            package(&format!("{dated}{undated}")),
            true,
        ),
        (
            "the dated Event last",
            package(&format!("{undated}{dated}")),
            false,
        ),
    ] {
        let at = spellings(&input);
        assert_eq!(at.len(), 2, "{ROW}: setup: {what}: two occurece");
        let expected = if dated_first {
            [repeat(at[0]), spelled(at[1])]
        } else {
            [spelled(at[0]), repeat(at[1])]
        };
        let output = read(what, &input);
        assert_eq!(
            reported(&output),
            expected,
            "{ROW}: {what}: not a SACM-MULT-001 for the dated Event and a SACM-XMI-013 for the other"
        );
        assert_eq!(
            (
                date_and_kept(what, output.document(), "dated"),
                date_and_kept(what, output.document(), "undated")
            ),
            ((Some("d"), 1), (Some("b"), 0)),
            "{ROW}: {what}: an Event is read by what the other gives"
        );
    }
}

#[test]
fn lib_sec_040_two_occurece_without_a_date_are_read_as_before() {
    let what = "two occurece";
    let input = package(&event(
        "ev",
        "",
        "<occurece>a</occurece><occurece>b</occurece>",
    ));
    let at = spellings(&input);
    let output = read(what, &input);
    assert_eq!(
        reported(&output),
        [
            warning(Code::XMI_SPELLING_VARIANT, at[0], "ev"),
            warning(Code::MULTIPLICITY_VIOLATION, at[1], "ev"),
        ],
        "{ROW}: {what}: not a SACM-XMI-013 at the first and a SACM-MULT-001 at the second"
    );
    assert_eq!(
        date_and_kept(what, output.document(), "ev"),
        (Some("a"), 1),
        "{ROW}: {what}: the first is not the date, or the second is not kept"
    );
    let written = write(what, output.document());
    assert!(
        written.contains(">b</occurece>") && !written.contains(">a</occurece>"),
        "{ROW}: {what}: the write does not hold the second alone as occurece:\n{written}"
    );
}
