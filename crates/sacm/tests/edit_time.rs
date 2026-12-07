//! Tests that an edit's time is linear in a kept attribute's ids and in an
//! element's referrers (LIB-SEC-013), in the style of LIB-SEC-011's
//! linearity test (`proxy_chain_time.rs`).
//!
//! Two edits released ids one at a time, each with a search of a list:
//! - **A kept reference-end attribute.** A tolerant read keeps a
//!   single-valued end given several ids as an attribute, with every id it
//!   names. Setting that end replaces the attribute and releases its ids.
//! - **An element's referrers.** An element is listed once per occurrence
//!   that names it. Replacing an end, deleting the holder, or deleting the
//!   element named while its holders stay, releases the holder's
//!   occurrences.
//!
//! With hundreds of thousands of ids a release that searches per id takes
//! minutes; a linear one takes seconds. Fuzzing's small inputs cannot show
//! the difference, so three tests run the edits against a deadline, and
//! three pin what the edits leave in the document.

// The time tests report how long they took, so a passing run shows it too.
#![allow(clippy::print_stdout)]

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::edit::{self, DeleteElement, PackageDeletePolicy, ReferenceDeletePolicy, SetReferences};
use sacm::model::{Document, ReferenceEnd};
use sacm::xmi::{self, Limits, Mode, ReadOptions, WriteOptions};

const ROW: &str = "LIB-SEC-013";

const MIB: usize = 1024 * 1024;

/// How long the read and the edits of one test may take: a guard against
/// quadratic work, not a measure of speed. Below the 120 s at which the
/// mutants nextest profile terminates a test.
const DEADLINE: Duration = Duration::from_secs(60);

const NS: &str = " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                  xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"";

/// Runs `job` on a worker thread of a 2 MiB stack, which must return within
/// [`DEADLINE`]. Gives what it returned and how long it took.
fn within_deadline<T: Send + 'static>(
    what: &str,
    job: impl FnOnce() -> T + Send + 'static,
) -> (T, Duration) {
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("lib_sec_013_worker".to_owned())
        .stack_size(2 * MIB)
        .spawn(move || {
            let result = job();
            // The receiver is gone only after the deadline has already failed the test.
            let _ = sender.send((result, started.elapsed()));
        })
        .unwrap_or_else(|error| panic!("{ROW}: {what}: setup: cannot spawn the worker: {error}"));
    match receiver.recv_timeout(DEADLINE) {
        Ok(timed) => timed,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: {what}: the edits did not return within {DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: {what}: the worker panicked"),
    }
}

/// `input` read in `mode` under the default limits, or the refusal's text.
fn read(input: &[u8], mode: Mode) -> Result<Document, String> {
    xmi::read(input, &ReadOptions::default().with_mode(mode))
        .map(xmi::ReadOutput::into_document)
        .map_err(|error| error.to_string())
}

/// `document` written in `mode`, which must succeed.
fn write(what: &str, document: &Document, mode: Mode) -> String {
    match xmi::write(document, &WriteOptions::default().with_mode(mode)) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: the {mode:?} write is refused: {error}"),
    }
}

/// `length` is below the default size limit.
fn assert_below_the_size_limit(what: &str, length: usize) {
    let length = u64::try_from(length).unwrap_or(u64::MAX);
    let max = Limits::default().max_input_bytes();
    assert!(
        length < max,
        "{ROW}: {what}: setup: the input of {length} bytes is not below the default size limit \
         of {max}"
    );
}

/// The ids of the holders of the references to `id`, one per occurrence,
/// sorted.
fn holders(document: &Document, id: &str) -> Vec<String> {
    let mut holders: Vec<String> = document
        .referrers(id)
        .into_iter()
        .map(|referrer| referrer.holder().id().as_str().to_owned())
        .collect();
    holders.sort();
    holders
}

/// `count` ids `<prefix>0`, `<prefix>1`, …, separated by spaces.
fn tokens(prefix: &str, count: usize) -> String {
    let mut list = String::new();
    for n in 0..count {
        if n > 0 {
            list.push(' ');
        }
        list.push_str(prefix);
        list.push_str(&n.to_string());
    }
    list
}

#[test]
fn lib_sec_013_setting_an_end_kept_with_400_000_ids_is_linear() {
    let what = "an inference whose reasoning and target each name 400,000 ids";
    // Measured before the release was linear (2026-12-07, test profile): at
    // 200,000 ids per end the read took 2.4 s and the two edits 84 s and
    // 25 s; twice the ids take at least four times that, far over the
    // deadline.
    // `reasoning` and `target` each take one id, so a tolerant read keeps
    // each as an attribute, with all the ids it names; `reasoning` comes
    // first, so releasing the ids of `target` passes those of `reasoning`.
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name content=\"c\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:ArgumentReasoning\" xmi:id=\"r\"><name content=\"r\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i\" source=\"c\" \
         reasoning=\"{}\" target=\"{}\"><name content=\"i\"/></argumentElement>\
         </sacm:ArgumentPackage>",
        tokens("t", 400_000),
        tokens("u", 400_000)
    );
    assert_below_the_size_limit(what, input.len());
    assert!(
        input.len() > 6_000_000,
        "{ROW}: {what}: setup: the input is {} bytes, not about 6 MB",
        input.len()
    );

    let ((before, after, edits), elapsed) = within_deadline(what, move || {
        let before = read(input.as_bytes(), Mode::Tolerant);
        let mut after = before.clone();
        let mut edits = Vec::new();
        if let Ok(document) = &mut after {
            for (end, id) in [(ReferenceEnd::Reasoning, "r"), (ReferenceEnd::Target, "c")] {
                let result = edit::apply(document, SetReferences::new("i", end, [id]));
                edits.push((end, result.map_err(|error| error.to_string())));
            }
        }
        (before, after, edits)
    });
    println!("{ROW}: {what}: the tolerant read and the two edits took {elapsed:?}");

    let before = before
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the tolerant read refuses it: {error}"));
    let Some(inference) = before.get("i") else {
        panic!("{ROW}: {what}: setup: the document read has no i");
    };
    assert!(
        inference.has_preserved_content(),
        "{ROW}: {what}: setup: the tolerant read keeps the two ends of i as preserved content"
    );
    assert_eq!(
        edits.len(),
        2,
        "{ROW}: {what}: both edits were applied: {edits:?}"
    );
    for (end, result) in &edits {
        let mutation = result
            .as_ref()
            .unwrap_or_else(|error| panic!("{ROW}: {what}: setting {end:?} is refused: {error}"));
        let changed: Vec<&str> = mutation
            .changed_ids()
            .iter()
            .map(sacm::model::ElementId::as_str)
            .collect();
        assert_eq!(
            changed,
            ["i"],
            "{ROW}: {what}: setting {end:?} changes i alone"
        );
    }
    let after =
        after.unwrap_or_else(|error| panic!("{ROW}: {what}: the tolerant read refuses: {error}"));
    let Some(inference) = after.get("i") else {
        panic!("{ROW}: {what}: the edited document has no i");
    };
    assert!(
        !inference.has_preserved_content() && !after.has_preserved_content(),
        "{ROW}: {what}: after both ends are set, neither i nor the document keeps preserved \
         content"
    );
    assert_eq!(
        (holders(&after, "r"), holders(&after, "c")),
        (vec!["i".to_owned()], vec!["i".to_owned(), "i".to_owned()]),
        "{ROW}: {what}: i names r once (reasoning) and c twice (source and target)"
    );
    let written = write(what, &after, Mode::Tolerant);
    let left = attribute_tokens(&written)
        .into_iter()
        .filter(|token| !["p", "c", "r", "i"].contains(token))
        .filter(|token| token.starts_with('t') || token.starts_with('u'))
        .count();
    assert_eq!(
        left,
        0,
        "{ROW}: {what}: the tolerant write of {} bytes still names {left} released ids",
        written.len()
    );
    let back = read(written.as_bytes(), Mode::Tolerant).unwrap_or_else(|error| {
        panic!("{ROW}: {what}: the tolerant write does not read back: {error}")
    });
    assert!(
        back == after,
        "{ROW}: {what}: the tolerant write does not read back == to the edited document"
    );
}

#[test]
fn lib_sec_013_deleting_the_holders_of_2_000_000_references_to_one_element_is_linear() {
    let what = "1,000 inferences that each name x 2,000 times";
    let source = vec!["x"; 2_000].join(" ");
    let mut input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"a\"><name content=\"a\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"x\"><name content=\"x\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"y\"><name content=\"y\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"h\"><name content=\"h\"/>"
    );
    for n in 0..1_000 {
        input.push_str("<argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i");
        input.push_str(&n.to_string());
        input.push_str("\" source=\"");
        input.push_str(&source);
        input.push_str("\" target=\"y\"><name content=\"i\"/></argumentElement>");
    }
    input.push_str("</argumentElement></sacm:ArgumentPackage>");
    assert_below_the_size_limit(what, input.len());
    assert!(
        input.len() > 4_000_000,
        "{ROW}: {what}: setup: the input is {} bytes, not about 4.1 MB",
        input.len()
    );

    let ((before, after, result), elapsed) = within_deadline(what, move || {
        let before = read(input.as_bytes(), Mode::Strict);
        let mut after = before.clone();
        let result = after.as_mut().ok().map(|document| {
            let delete =
                DeleteElement::new("h").with_package_policy(PackageDeletePolicy::DeleteRecursively);
            edit::apply(document, delete).map_err(|error| error.to_string())
        });
        (before, after, result)
    });
    println!("{ROW}: {what}: the strict read and the recursive delete took {elapsed:?}");

    let before =
        before.unwrap_or_else(|error| panic!("{ROW}: {what}: the strict read refuses it: {error}"));
    let after =
        after.unwrap_or_else(|error| panic!("{ROW}: {what}: the strict read refuses it: {error}"));
    assert_eq!(
        (before.referrers("x").len(), before.element_count()),
        (2_000_000, 1_004),
        "{ROW}: {what}: setup: the references to x and the elements of the document read"
    );
    let mutation = match result {
        Some(Ok(mutation)) => mutation,
        Some(Err(error)) => panic!("{ROW}: {what}: the recursive delete of h is refused: {error}"),
        None => panic!("{ROW}: {what}: the delete was not applied"),
    };
    assert_eq!(
        mutation.deleted_ids().len(),
        1_001,
        "{ROW}: {what}: the delete removes h and its 1,000 inferences"
    );
    assert_eq!(
        (
            holders(&after, "x"),
            holders(&after, "y"),
            after.element_count()
        ),
        (Vec::new(), Vec::new(), 3),
        "{ROW}: {what}: after the delete, x and y have no referrers and a, x and y are left"
    );
    let written = write(what, &after, Mode::Strict);
    let back = read(written.as_bytes(), Mode::Strict)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the write does not read back: {error}"));
    assert!(
        back == after,
        "{ROW}: {what}: the write does not read back == to the edited document"
    );
}

#[test]
fn lib_sec_013_deleting_an_element_named_by_100_000_surviving_holders_is_linear() {
    let what = "100,000 Claims that each name x eight times as a metaClaim";
    // The deadline bounds the delete alone: the strict read of 100,002
    // elements, which is not what this test is about, takes longer than the
    // linear delete and runs before it.
    //
    // Measured before the release was linear (2026-12-08, test profile): the
    // delete took 5.0 s for 20,000 holders of four occurrences each, 18.8 s
    // for 40,000 of four and 74 s for 20,000 of sixteen, so its time grows
    // with the square of the occurrences: about 460 s for these 800,000,
    // over seven times the deadline. With one occurrence per holder it
    // would be about 15 s to 27 s, within the deadline.
    let mut input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"x\"><name content=\"x\"/>\
         </argumentElement>"
    );
    for n in 0..100_000 {
        input.push_str("<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"h");
        input.push_str(&n.to_string());
        input.push_str("\" metaClaim=\"x x x x x x x x\"><name content=\"h\"/></argumentElement>");
    }
    input.push_str("</sacm:ArgumentPackage>");
    assert_below_the_size_limit(what, input.len());
    assert!(
        input.len() > 11_000_000,
        "{ROW}: {what}: setup: the input is {} bytes, not about 11.1 MB",
        input.len()
    );
    let before = read(input.as_bytes(), Mode::Strict).unwrap_or_else(|error| {
        panic!("{ROW}: {what}: setup: the strict read refuses it: {error}")
    });
    assert_eq!(
        (before.referrers("x").len(), before.element_count()),
        (800_000, 100_002),
        "{ROW}: {what}: setup: the references to x and the elements of the document read"
    );

    let mut after = before.clone();
    let ((after, result), elapsed) = within_deadline(what, move || {
        let delete =
            DeleteElement::new("x").with_reference_policy(ReferenceDeletePolicy::ScrubReferences);
        let result = edit::apply(&mut after, delete).map_err(|error| error.to_string());
        (after, result)
    });
    println!("{ROW}: {what}: the delete of x took {elapsed:?}");

    let mutation = match result {
        Ok(mutation) => mutation,
        Err(error) => panic!("{ROW}: {what}: the delete of x is refused: {error}"),
    };
    let deleted: Vec<&str> = mutation
        .deleted_ids()
        .iter()
        .map(sacm::model::ElementId::as_str)
        .collect();
    assert_eq!(
        (deleted, mutation.changed_ids().len()),
        (vec!["x"], 100_000),
        "{ROW}: {what}: the delete removes x alone and changes each of its 100,000 holders"
    );
    let naming = after
        .elements()
        .filter(|element| !element.meta_claims().is_empty())
        .count();
    assert_eq!(
        (
            after.contains("x"),
            holders(&after, "x"),
            after.is_id_referenced("x"),
            naming,
            after.element_count()
        ),
        (false, Vec::new(), false, 0, 100_001),
        "{ROW}: {what}: after the delete there is no x, nothing refers to it or names it as a \
         metaClaim, and p and the 100,000 holders are left"
    );
    let written = write(what, &after, Mode::Strict);
    let back = read(written.as_bytes(), Mode::Strict)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the write does not read back: {error}"));
    assert!(
        back == after,
        "{ROW}: {what}: the write does not read back == to the edited document"
    );
}

#[test]
fn lib_sec_013_a_partial_release_leaves_exact_referrers() {
    let what = "x named three times by a and twice by b";
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"x\"><name content=\"x\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"y\"><name content=\"y\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"a\" source=\"x x x\" \
         target=\"y\"><name content=\"a\"/></argumentElement>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"b\" source=\"x x\" \
         target=\"y\"><name content=\"b\"/></argumentElement>\
         </sacm:ArgumentPackage>"
    );
    let mut document = read(input.as_bytes(), Mode::Strict)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: setup: the strict read refuses: {error}"));
    assert_eq!(
        (holders(&document, "x"), holders(&document, "y")),
        (
            vec!["a", "a", "a", "b", "b"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
            vec!["a".to_owned(), "b".to_owned()]
        ),
        "{ROW}: {what}: setup: the referrers of x and of y as read"
    );

    if let Err(error) = edit::apply(
        &mut document,
        SetReferences::new("a", ReferenceEnd::Source, ["x"]),
    ) {
        panic!("{ROW}: {what}: setting the source of a to x once is refused: {error}");
    }
    assert_eq!(
        holders(&document, "x"),
        ["a", "b", "b"],
        "{ROW}: {what}: after a names x once, the referrers of x are a once and b twice"
    );
    let positions: Vec<(String, ReferenceEnd, usize)> = {
        let mut positions: Vec<(String, ReferenceEnd, usize)> = document
            .referrers("x")
            .into_iter()
            .map(|referrer| {
                (
                    referrer.holder().id().as_str().to_owned(),
                    referrer.end(),
                    referrer.position(),
                )
            })
            .collect();
        positions.sort_by(|left, right| (&left.0, left.2).cmp(&(&right.0, right.2)));
        positions
    };
    assert_eq!(
        positions,
        [
            ("a".to_owned(), ReferenceEnd::Source, 0),
            ("b".to_owned(), ReferenceEnd::Source, 0),
            ("b".to_owned(), ReferenceEnd::Source, 1),
        ],
        "{ROW}: {what}: after a names x once, each referrer of x, its end and position"
    );
    assert_eq!(
        holders(&document, "y"),
        ["a", "b"],
        "{ROW}: {what}: the referrers of y are untouched by the edit of a's source"
    );

    if let Err(error) = edit::apply(&mut document, DeleteElement::new("b")) {
        panic!("{ROW}: {what}: deleting b is refused: {error}");
    }
    assert_eq!(
        (holders(&document, "x"), holders(&document, "y")),
        (vec!["a".to_owned()], vec!["a".to_owned()]),
        "{ROW}: {what}: after b is deleted, the referrers of x and of y are a once each"
    );

    // What the referrers say is what a fresh read of the written document says.
    let written = write(what, &document, Mode::Strict);
    let back = read(written.as_bytes(), Mode::Strict)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the write does not read back: {error}"));
    assert!(
        back == document,
        "{ROW}: {what}: the write does not read back == to the edited document"
    );
    assert_eq!(
        holders(&back, "x"),
        ["a"],
        "{ROW}: {what}: the referrers of x in the document read back"
    );

    // Releasing the last occurrence leaves none, and x can then be deleted.
    if let Err(error) = edit::apply(
        &mut document,
        SetReferences::new("a", ReferenceEnd::Source, ["y"]),
    ) {
        panic!("{ROW}: {what}: setting the source of a to y is refused: {error}");
    }
    assert_eq!(
        (holders(&document, "x"), holders(&document, "y")),
        (Vec::new(), vec!["a".to_owned(), "a".to_owned()]),
        "{ROW}: {what}: after a names y alone, x has no referrers and y has a twice"
    );
    if let Err(error) = edit::apply(&mut document, DeleteElement::new("x")) {
        panic!("{ROW}: {what}: deleting x, which nothing names, is refused: {error}");
    }
}

/// The inference `i` of package `p`, beside Claims `c` and `s`, with the
/// `target` attribute `target`.
fn inference_with_target(target: &str) -> String {
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name content=\"c\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"s\"><name content=\"s\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i\" source=\"s\" \
         target=\"{target}\"><name content=\"i\"/></argumentElement>\
         </sacm:ArgumentPackage>"
    )
}

/// The whitespace-separated tokens of every attribute value of `xml`.
fn attribute_tokens(xml: &str) -> Vec<&str> {
    xml.split('"')
        .skip(1)
        .step_by(2)
        .flat_map(str::split_whitespace)
        .collect()
}

#[test]
fn lib_sec_013_a_replaced_kept_attribute_releases_each_id_once() {
    let what = "an inference kept with target=\"k k m\"";
    let input = inference_with_target("k k m");
    let mut document = read(input.as_bytes(), Mode::Tolerant)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: setup: the tolerant read refuses: {error}"));
    let Some(inference) = document.get("i") else {
        panic!("{ROW}: {what}: setup: the document read has no i");
    };
    assert!(
        inference.has_preserved_content(),
        "{ROW}: {what}: setup: the tolerant read keeps the target of i as preserved content"
    );
    let kept = write(what, &document, Mode::Tolerant);
    let kept_tokens = attribute_tokens(&kept);
    assert_eq!(
        (
            kept_tokens.iter().filter(|token| **token == "k").count(),
            kept_tokens.iter().filter(|token| **token == "m").count()
        ),
        (2, 1),
        "{ROW}: {what}: setup: the tolerant write of the document read names k twice and m \
         once: {kept}"
    );

    let mutation = match edit::apply(
        &mut document,
        SetReferences::new("i", ReferenceEnd::Target, ["c"]),
    ) {
        Ok(mutation) => mutation,
        Err(error) => panic!("{ROW}: {what}: setting the target of i to c is refused: {error}"),
    };
    let changed: Vec<&str> = mutation
        .changed_ids()
        .iter()
        .map(sacm::model::ElementId::as_str)
        .collect();
    assert_eq!(
        changed,
        ["i"],
        "{ROW}: {what}: setting the target changes i alone"
    );
    assert!(
        !document.has_preserved_content(),
        "{ROW}: {what}: after the target is set, the document keeps no preserved content"
    );
    assert_eq!(
        (
            holders(&document, "c"),
            holders(&document, "k"),
            holders(&document, "m")
        ),
        (vec!["i".to_owned()], Vec::new(), Vec::new()),
        "{ROW}: {what}: after the target is set, i names c once and nothing names k or m"
    );
    let written = write(what, &document, Mode::Tolerant);
    let left: Vec<&str> = attribute_tokens(&written)
        .into_iter()
        .filter(|token| *token == "k" || *token == "m")
        .collect();
    assert!(
        left.is_empty(),
        "{ROW}: {what}: the tolerant write still names {left:?}: {written}"
    );

    // The twin: the same input written with the new target.
    let twin_input = inference_with_target("c");
    let twin = read(twin_input.as_bytes(), Mode::Tolerant)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: setup: the twin does not read: {error}"));
    let back = read(written.as_bytes(), Mode::Tolerant).unwrap_or_else(|error| {
        panic!("{ROW}: {what}: the tolerant write does not read back: {error}")
    });
    assert!(
        back == twin,
        "{ROW}: {what}: the tolerant write does not read back == to the read of the same input \
         written with target=\"c\": {written}"
    );
    assert!(
        document == twin,
        "{ROW}: {what}: the edited document is not == to the read of the same input written \
         with target=\"c\""
    );
    assert_eq!(
        write(what, &twin, Mode::Tolerant),
        written,
        "{ROW}: {what}: the edited document and its twin write different bytes"
    );
    // Nothing of k or m is left to release: a second replacement, and a
    // delete of i, leave the referrers exact.
    if let Err(error) = edit::apply(
        &mut document,
        SetReferences::new("i", ReferenceEnd::Target, ["s"]),
    ) {
        panic!("{ROW}: {what}: setting the target of i to s is refused: {error}");
    }
    assert_eq!(
        (holders(&document, "c"), holders(&document, "s")),
        (Vec::new(), vec!["i".to_owned(), "i".to_owned()]),
        "{ROW}: {what}: after the target is set to s, c has no referrers and s has i twice"
    );
}

/// The inference `i` of package `p`, beside Claims `c` and `s` and the
/// `ArgumentReasoning` `r`, with the attributes `reasoning` and `target`, in
/// that order.
fn inference_with_ends(reasoning: &str, target: &str) -> String {
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name content=\"c\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"s\"><name content=\"s\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:ArgumentReasoning\" xmi:id=\"r\"><name content=\"r\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i\" source=\"s\" \
         reasoning=\"{reasoning}\" target=\"{target}\"><name content=\"i\"/></argumentElement>\
         </sacm:ArgumentPackage>"
    )
}

/// How often each of `ids` is a token of an attribute value of `xml`.
fn token_counts<const N: usize>(xml: &str, ids: [&str; N]) -> [usize; N] {
    let tokens = attribute_tokens(xml);
    ids.map(|id| tokens.iter().filter(|token| **token == id).count())
}

/// The tolerant read of [`inference_with_ends`], which must succeed.
fn read_tolerant(what: &str, reasoning: &str, target: &str) -> Document {
    let input = inference_with_ends(reasoning, target);
    read(input.as_bytes(), Mode::Tolerant)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the tolerant read refuses: {error}"))
}

/// Whether something in `document` may name each of `ids`.
fn referenced<const N: usize>(document: &Document, ids: [&str; N]) -> [bool; N] {
    ids.map(|id| document.is_id_referenced(id))
}

#[test]
fn lib_sec_013_a_removed_kept_end_releases_only_its_own_occurrences() {
    let what = "an inference kept with reasoning=\"k a\" and target=\"b k\"";
    // Both ends take one id, so a tolerant read keeps each as an attribute
    // with the ids it names: k is kept twice, once by each end, and the
    // occurrence of `reasoning` comes first.
    let mut document = read_tolerant("setup: the input", "k a", "b k");
    let kept = write(what, &document, Mode::Tolerant);
    assert_eq!(
        (
            token_counts(&kept, ["k", "a", "b"]),
            referenced(&document, ["k", "a", "b"]),
            holders(&document, "k"),
        ),
        ([2, 1, 1], [true, true, true], Vec::new()),
        "{ROW}: {what}: setup: the tolerant write of the document read names k twice, a and b \
         once; each is referenced, and k by no typed end: {kept}"
    );

    // The first end goes: its k and its a, and nothing of `target`.
    let mutation = match edit::apply(
        &mut document,
        SetReferences::new("i", ReferenceEnd::Reasoning, ["r"]),
    ) {
        Ok(mutation) => mutation,
        Err(error) => panic!("{ROW}: {what}: setting the reasoning of i to r is refused: {error}"),
    };
    let changed: Vec<&str> = mutation
        .changed_ids()
        .iter()
        .map(sacm::model::ElementId::as_str)
        .collect();
    assert_eq!(
        changed,
        ["i"],
        "{ROW}: {what}: setting the reasoning changes i alone"
    );
    let Some(inference) = document.get("i") else {
        panic!("{ROW}: {what}: the edited document has no i");
    };
    assert!(
        inference.has_preserved_content(),
        "{ROW}: {what}: after the reasoning is set, i still keeps its target as preserved content"
    );
    assert_eq!(
        (
            referenced(&document, ["k", "a", "b"]),
            holders(&document, "r"),
            holders(&document, "k"),
        ),
        ([true, false, true], vec!["i".to_owned()], Vec::new()),
        "{ROW}: {what}: after the reasoning is set, the kept target still names k and b, \
         nothing names a, and i names r once"
    );
    let written = write(what, &document, Mode::Tolerant);
    assert_eq!(
        token_counts(&written, ["k", "a", "b"]),
        [1, 0, 1],
        "{ROW}: {what}: after the reasoning is set, the tolerant write names k and b once and \
         a not at all: {written}"
    );
    // The twin: the same input written with the new reasoning. Its kept
    // content names b, then k; the edited document's must too, so the k
    // that went is the first, that of `reasoning`.
    let twin = read_tolerant("setup: the twin with reasoning=\"r\"", "r", "b k");
    assert!(
        document == twin,
        "{ROW}: {what}: after the reasoning is set, the document is not == to the read of the \
         same input written with reasoning=\"r\""
    );
    assert_eq!(
        write(what, &twin, Mode::Tolerant),
        written,
        "{ROW}: {what}: after the reasoning is set, the document and its twin write different \
         bytes"
    );
    let back = read(written.as_bytes(), Mode::Tolerant).unwrap_or_else(|error| {
        panic!("{ROW}: {what}: the tolerant write does not read back: {error}")
    });
    assert!(
        back == document,
        "{ROW}: {what}: after the reasoning is set, the tolerant write does not read back == \
         to the edited document"
    );

    // The other end goes: the k and the b that were left, and no more.
    if let Err(error) = edit::apply(
        &mut document,
        SetReferences::new("i", ReferenceEnd::Target, ["c"]),
    ) {
        panic!("{ROW}: {what}: setting the target of i to c is refused: {error}");
    }
    assert_both_kept_ends_are_released(what, &document);
}

/// The end of `lib_sec_013_a_removed_kept_end_releases_only_its_own_occurrences`:
/// what `document` holds once both kept ends are set.
fn assert_both_kept_ends_are_released(what: &str, document: &Document) {
    assert!(
        !document.has_preserved_content(),
        "{ROW}: {what}: after both ends are set, the document keeps no preserved content"
    );
    assert_eq!(
        (
            referenced(document, ["k", "a", "b"]),
            ["k", "a", "b"].map(|id| document.is_id_free(id)),
            holders(document, "r"),
            holders(document, "c"),
        ),
        (
            [false, false, false],
            [true, true, true],
            vec!["i".to_owned()],
            vec!["i".to_owned()]
        ),
        "{ROW}: {what}: after both ends are set, nothing names k, a or b, which are free, and \
         i names r and c once each"
    );
    let twin = read_tolerant("setup: the twin with both ends set", "r", "c");
    assert!(
        *document == twin,
        "{ROW}: {what}: after both ends are set, the document is not == to the read of the \
         same input written with reasoning=\"r\" and target=\"c\""
    );
    assert_eq!(
        write(what, &twin, Mode::Tolerant),
        write(what, document, Mode::Tolerant),
        "{ROW}: {what}: after both ends are set, the document and its twin write different bytes"
    );
}
