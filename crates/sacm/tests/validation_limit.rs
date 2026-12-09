//! Validation output is bounded (LIB-SEC-012; ADR 0018 amendment 2).
//!
//! `validation::validate_with(document, &ValidateOptions)` makes findings in
//! walk order and keeps them while the bytes they count stay within
//! `max_output_bytes`. The first that would pass the limit is left out with
//! every one after it, and one SACM-SEC-004 Error, "the marker" below, is
//! added (LIB-SEC-028; before it, the finding that reached the limit was
//! kept).
//!
//! - **What a finding counts.** 512, plus the bytes of its message, of its
//!   Text and Prose arguments and of its affected ids: [`cost`].
//! - **The small document.** A named `ArgumentPackage` `p` holding nameless
//!   Claims: each Claim gives exactly one finding, `Claim "c1" has no name
//!   (name:LangString[1])`, which counts 512 + 43 + 22 + 2 = 579.
//! - **Walk order, not result order.** The findings kept are the first the
//!   walk makes; the result is still sorted.
//!
//! SACM 2.3 and XMI 2.5.1 set no resource limit: the bound is the library's.

use std::fmt::Debug;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use sacm::diagnostic::{self, ArgumentValue, Code, Diagnostic, Severity};
use sacm::model::Document;
use sacm::validation::{self, ValidateOptions};
use sacm::xmi::{self, Mode, ReadOptions, WriteError, WriteOptions};

const ROW: &str = "LIB-SEC-012";

/// The default limit: 64 MiB.
const DEFAULT_MAX: u64 = 67_108_864;

/// What a nameless Claim with a two-byte id counts: 512, a message of 43
/// bytes, arguments of 22 (`Claim`, the id, `name`, `LangString`, `1`) and
/// an affected id of 2.
const NAMELESS_COST: u64 = 579;

/// What a repeated `metaClaim` `x` on a Claim with a two-byte id counts: 512,
/// a message of 100 bytes, Text arguments of 17 (`Claim`, the id, `x`,
/// `metaClaim`) and affected ids of 3. Its Count argument counts nothing.
const REPEAT_COST: u64 = 632;

const NS: &str = " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                  xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"";

/// A named `ArgumentPackage` `p` holding one nameless Claim per id of
/// `claims`, in that order.
fn nameless_claims(claims: &[&str]) -> String {
    let mut input = format!("<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>");
    for id in claims {
        input.push_str("<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"");
        input.push_str(id);
        input.push_str("\"/>");
    }
    input.push_str("</sacm:ArgumentPackage>");
    input
}

/// `input` read strictly under the default limits, which must succeed.
fn strict(what: &str, input: &str) -> Document {
    match xmi::read(input.as_bytes(), &ReadOptions::default()) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: setup: {what} does not read strictly: {error}"),
    }
}

/// The options with the limit `max`.
fn limited(max: u64) -> ValidateOptions {
    ValidateOptions::default().with_max_output_bytes(max)
}

/// What `finding` counts against the limit: 512 plus the bytes of its
/// message, of its Text and Prose arguments and of its affected ids.
fn cost(finding: &Diagnostic) -> u64 {
    let arguments: usize = finding
        .arguments()
        .iter()
        .map(|argument| match argument.value() {
            ArgumentValue::Text(text) | ArgumentValue::Prose(text) => text.len(),
            _ => 0,
        })
        .sum();
    let affected: usize = finding.affected().iter().map(|id| id.as_str().len()).sum();
    let bytes = 512 + finding.message().len() + arguments + affected;
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

/// The code and affected ids of each of `found`, in order.
fn outline(found: &[Diagnostic]) -> Vec<(&'static str, Vec<&str>)> {
    found
        .iter()
        .map(|finding| {
            (
                finding.code().as_str(),
                finding
                    .affected()
                    .iter()
                    .map(sacm::model::ElementId::as_str)
                    .collect(),
            )
        })
        .collect()
}

/// The outline of the missing-name findings of `claims`, then of the marker
/// if `marker`.
fn expected_outline<'a>(claims: &[&'a str], marker: bool) -> Vec<(&'static str, Vec<&'a str>)> {
    let mut expected: Vec<(&'static str, Vec<&'a str>)> = claims
        .iter()
        .map(|id| ("SACM-MULT-001", vec![*id]))
        .collect();
    if marker {
        expected.push(("SACM-SEC-004", Vec::new()));
    }
    expected
}

/// `marker` is the SACM-SEC-004 diagnostic of the limit `max`, field by
/// field.
fn assert_marker(what: &str, marker: &Diagnostic, max: u64) {
    assert_marker_of(ROW, what, marker, max);
}

/// [`assert_marker`], its messages starting with `row`.
fn assert_marker_of(row: &str, what: &str, marker: &Diagnostic, max: u64) {
    assert_eq!(
        marker.code(),
        Code::VALIDATION_OUTPUT_LIMIT,
        "{row}: {what}: the marker's code"
    );
    assert_eq!(
        marker.code().as_str(),
        "SACM-SEC-004",
        "{row}: {what}: the text of Code::VALIDATION_OUTPUT_LIMIT"
    );
    assert_eq!(
        marker.severity(),
        Severity::Error,
        "{row}: {what}: the marker's severity"
    );
    assert_eq!(
        marker.requirement_id(),
        "LIB-SEC-012",
        "{row}: {what}: the marker's requirement"
    );
    assert_eq!(
        (marker.clause(), marker.specification(), marker.location()),
        (None, None, None),
        "{row}: {what}: the marker has no clause, specification or location"
    );
    assert!(
        marker.affected().is_empty(),
        "{row}: {what}: the marker affects {:?}, not nothing",
        marker.affected()
    );
    assert_eq!(
        marker.template(),
        "SACM-SEC-004/findings-left-out",
        "{row}: {what}: the marker's template"
    );
    let arguments: Vec<(&str, ArgumentValue)> = marker
        .arguments()
        .iter()
        .map(|argument| (argument.name(), argument.value().clone()))
        .collect();
    assert_eq!(
        arguments,
        [("max", ArgumentValue::Count(max))],
        "{row}: {what}: the marker's arguments"
    );
    assert_eq!(
        marker.message(),
        format!(
            "validation stopped at its output limit of {max} bytes, so the document has \
             findings that are not listed"
        ),
        "{row}: {what}: the marker's message"
    );
    assert_eq!(
        marker.to_string(),
        format!(
            "error SACM-SEC-004 [LIB-SEC-012]: validation stopped at its output limit of {max} \
             bytes, so the document has findings that are not listed"
        ),
        "{row}: {what}: the marker's Display"
    );
}

/// Every `.xmi` file under `directory` and its subdirectories.
fn xmi_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{ROW}: setup: {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("{ROW}: setup: {}: {error}", directory.display()))
            .path();
        if path.is_dir() {
            xmi_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "xmi") {
            files.push(path);
        }
    }
}

/// `ValidateOptions` has the traits a caller stores and shares it by.
fn assert_option_traits<T: Copy + Send + Sync + Eq + Hash + Debug + Default>() {}

#[test]
fn lib_sec_012_the_output_limit_has_its_default_and_setter() {
    assert_option_traits::<ValidateOptions>();
    let default = ValidateOptions::default();
    assert_eq!(
        default.max_output_bytes(),
        DEFAULT_MAX,
        "{ROW}: the default limit is 64 MiB"
    );
    assert_eq!(
        DEFAULT_MAX,
        64 * 1024 * 1024,
        "{ROW}: setup: 67,108,864 is 64 MiB"
    );
    let seven = default.with_max_output_bytes(7);
    assert_eq!(
        seven.max_output_bytes(),
        7,
        "{ROW}: with_max_output_bytes(7) gives a limit of 7"
    );
    assert_eq!(
        default.max_output_bytes(),
        DEFAULT_MAX,
        "{ROW}: the setter returns new options; the ones it was called on are a copy"
    );
    assert_eq!(
        seven,
        ValidateOptions::default().with_max_output_bytes(7),
        "{ROW}: options of the same limit are equal"
    );
    assert_ne!(
        seven, default,
        "{ROW}: options of different limits are not equal"
    );
    for max in [0, u64::MAX] {
        assert_eq!(
            limited(max).max_output_bytes(),
            max,
            "{ROW}: with_max_output_bytes({max}) is kept as given"
        );
    }
}

#[test]
fn lib_sec_012_findings_past_the_limit_are_left_out_and_reported() {
    let claims = ["c1", "c2", "c3"];
    let document = strict("three nameless Claims", &nameless_claims(&claims));
    let all = validation::validate(&document);
    assert_eq!(
        outline(&all),
        expected_outline(&claims, false),
        "{ROW}: setup: validate finds one missing name per Claim and nothing else"
    );
    for finding in &all {
        assert_eq!(
            (
                finding.message().len(),
                cost(finding),
                finding.severity(),
                finding.template()
            ),
            (43, NAMELESS_COST, Severity::Error, "SACM-MULT-001/missing"),
            "{ROW}: setup: {finding} counts 512 + 43 + 22 + 2 = 579"
        );
    }

    // (limit, the Claims whose finding is kept, whether the marker follows).
    // A finding is kept only while the count stays within the limit
    // (LIB-SEC-028): 579, 1158 and 1737 are the counts after one, two and
    // three findings.
    let table: [(u64, &[&str], bool); 7] = [
        (0, &[], true),
        (1, &[], true),
        (579, &["c1"], true),
        (580, &["c1"], true),
        (1158, &["c1", "c2"], true),
        (1736, &["c1", "c2"], true),
        (1737, &["c1", "c2", "c3"], false),
    ];
    for (max, kept, marker) in table {
        let what = format!("a limit of {max}");
        let found = validation::validate_with(&document, &limited(max));
        assert_eq!(
            outline(&found),
            expected_outline(kept, marker),
            "{ROW}: {what}: the findings kept, then the marker: {found:?}"
        );
        assert_eq!(
            found.get(..kept.len()),
            all.get(..kept.len()),
            "{ROW}: {what}: the findings kept are exactly those validate makes, every field"
        );
        if marker {
            let Some(last) = found.last() else {
                panic!("{ROW}: {what}: the result is empty");
            };
            assert_marker(&what, last, max);
            assert!(
                diagnostic::has_errors(&found),
                "{ROW}: {what}: a cut result has an Error"
            );
            assert!(
                diagnostic::has_errors(std::slice::from_ref(last)),
                "{ROW}: {what}: the marker alone is an Error, so a cut result never reads as \
                 \"no errors\""
            );
        } else {
            assert_eq!(
                found, all,
                "{ROW}: {what}: a result that is not cut equals validate's"
            );
        }
    }

    let unlimited = validation::validate_with(&document, &limited(u64::MAX));
    assert_eq!(
        unlimited, all,
        "{ROW}: a limit of u64::MAX gives what validate gives"
    );

    // A document without findings has nothing left out, whatever the limit.
    let clean = strict(
        "a named package",
        &format!(
            "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/></sacm:ArgumentPackage>"
        ),
    );
    assert_eq!(
        validation::validate(&clean),
        [],
        "{ROW}: setup: a named package has no finding"
    );
    assert_eq!(
        validation::validate_with(&clean, &limited(0)),
        [],
        "{ROW}: a limit of 0 on a document without findings leaves nothing out, so no marker"
    );
}

#[test]
fn lib_sec_012_the_kept_findings_are_the_first_of_the_walk() {
    let document = strict(
        "nameless Claims zz then aa",
        &nameless_claims(&["zz", "aa"]),
    );
    let walk: Vec<&str> = document
        .elements()
        .map(|element| element.id().as_str())
        .collect();
    assert_eq!(
        walk,
        ["p", "zz", "aa"],
        "{ROW}: setup: the document's elements, in walk order"
    );
    // The control: unlimited, the result is sorted, `aa` before `zz`, so the
    // first of the result is not the first of the walk.
    let all = validation::validate(&document);
    assert_eq!(
        outline(&all),
        expected_outline(&["aa", "zz"], false),
        "{ROW}: setup: validate lists the finding of aa before that of zz"
    );
    for finding in &all {
        assert_eq!(
            cost(finding),
            NAMELESS_COST,
            "{ROW}: setup: {finding} counts 512 + 43 + 22 + 2 = 579"
        );
    }
    // The first finding made is that of `zz`. It counts 579, so a limit of
    // 579 keeps it, and any limit below 1158 leaves the finding of `aa` out
    // (LIB-SEC-028).
    for max in [NAMELESS_COST, 2 * NAMELESS_COST - 1] {
        let found = validation::validate_with(&document, &limited(max));
        assert_eq!(
            outline(&found),
            expected_outline(&["zz"], true),
            "{ROW}: a limit of {max}: the finding kept is that of zz, the first Claim walked, \
             not that of aa, the first in the sorted result: {found:?}"
        );
        let Some(last) = found.last() else {
            panic!("{ROW}: a limit of {max}: the result is empty");
        };
        assert_marker(&format!("a limit of {max}"), last, max);
    }
    // One byte more: the two findings count 1158, within it, so nothing is
    // left out, and the result is sorted.
    let found = validation::validate_with(&document, &limited(2 * NAMELESS_COST));
    assert_eq!(
        outline(&found),
        expected_outline(&["aa", "zz"], false),
        "{ROW}: a limit of 1158: both findings and no marker: {found:?}"
    );
    assert_eq!(
        found, all,
        "{ROW}: a limit of 1158: the result equals validate's"
    );
}

#[test]
fn lib_sec_012_a_count_argument_counts_nothing() {
    // A named Claim `x`, and two named Claims that each hold it twice as
    // `metaClaim`: one repeat finding each, with the Count argument `count`.
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"x\"><name content=\"x\"/>\
         </argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\" metaClaim=\"x x\">\
         <name content=\"c\"/></argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c2\" metaClaim=\"x x\">\
         <name content=\"c\"/></argumentElement></sacm:ArgumentPackage>"
    );
    let document = strict("two Claims that repeat a metaClaim", &input);
    let all = validation::validate(&document);
    assert_eq!(
        outline(&all),
        [
            ("SACM-MULT-001", vec!["c1", "x"]),
            ("SACM-MULT-001", vec!["c2", "x"])
        ],
        "{ROW}: setup: validate finds one repeated metaClaim per Claim and nothing else: {all:?}"
    );
    for finding in &all {
        let counts: Vec<(&str, u64)> = finding
            .arguments()
            .iter()
            .filter_map(|argument| match argument.value() {
                ArgumentValue::Count(count) => Some((argument.name(), *count)),
                _ => None,
            })
            .collect();
        assert_eq!(
            counts,
            [("count", 2)],
            "{ROW}: setup: {finding} holds the Count argument count = 2"
        );
        // 512, a message of 100 bytes, Text arguments of 17 (`Claim`, the
        // id, `x`, `metaClaim`; the Count `count` counts nothing) and
        // affected ids of 3 (the Claim's and `x`).
        assert_eq!(
            (
                finding.message().len(),
                cost(finding),
                finding.severity(),
                finding.template()
            ),
            (
                100,
                REPEAT_COST,
                Severity::Warning,
                "SACM-MULT-001/repeated-reference"
            ),
            "{ROW}: setup: {finding} counts 512 + 100 + 17 + 3 = 632: {:?}",
            finding.arguments()
        );
    }

    // The finding of `c1` counts 632, so a limit of 632 keeps it and leaves
    // the finding of `c2` out. Were the Count argument counted at all, the
    // finding of `c1` would pass a limit of 632 and be left out too, and two
    // findings would pass a limit of 1264.
    let found = validation::validate_with(&document, &limited(REPEAT_COST));
    assert_eq!(
        outline(&found),
        [
            ("SACM-MULT-001", vec!["c1", "x"]),
            ("SACM-SEC-004", Vec::new())
        ],
        "{ROW}: a limit of 632: the finding of c1, then the marker: {found:?}"
    );
    assert_eq!(
        found.first(),
        all.first(),
        "{ROW}: a limit of 632: the finding kept is exactly the one validate makes"
    );
    let Some(marker) = found.last() else {
        panic!("{ROW}: a limit of 632: the result is empty");
    };
    assert_marker("a limit of 632", marker, REPEAT_COST);

    let found = validation::validate_with(&document, &limited(2 * REPEAT_COST));
    assert_eq!(
        outline(&found),
        [
            ("SACM-MULT-001", vec!["c1", "x"]),
            ("SACM-MULT-001", vec!["c2", "x"])
        ],
        "{ROW}: a limit of 1264: the two findings count 1264, within it, so both and no \
         marker: a Count argument counts nothing: {found:?}"
    );
    assert_eq!(
        found, all,
        "{ROW}: a limit of 1264: the result equals validate's"
    );
}

#[test]
fn lib_sec_012_within_an_element_the_rules_run_in_table_order() {
    // One nameless Claim whose `metaClaim` names no element: the name rule
    // and the dangling-reference rule both report it, the name rule first.
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\" metaClaim=\"ghost\"/>\
         </sacm:ArgumentPackage>"
    );
    let document = strict("a nameless Claim with a dangling metaClaim", &input);
    let all = validation::validate(&document);
    let templates: Vec<&str> = all.iter().map(Diagnostic::template).collect();
    assert_eq!(
        (outline(&all), templates),
        (
            vec![
                ("SACM-MULT-001", vec!["c1"]),
                ("SACM-REF-001", vec!["c1", "ghost"])
            ],
            vec!["SACM-MULT-001/missing", "SACM-REF-001/dangling"]
        ),
        "{ROW}: setup: validate finds the missing name and the dangling metaClaim of c1, and \
         nothing else: {all:?}"
    );

    // A limit of 579 keeps the first finding made, the missing name, which
    // counts 579, and leaves out every finding after it (LIB-SEC-028).
    let found = validation::validate_with(&document, &limited(NAMELESS_COST));
    let templates: Vec<&str> = found.iter().map(Diagnostic::template).collect();
    assert_eq!(
        (outline(&found), templates),
        (
            vec![("SACM-MULT-001", vec!["c1"]), ("SACM-SEC-004", Vec::new())],
            vec!["SACM-MULT-001/missing", "SACM-SEC-004/findings-left-out"]
        ),
        "{ROW}: a limit of 579: the finding kept is the missing name, that of the first rule \
         to check the element, not the dangling metaClaim of a later rule: {found:?}"
    );
    assert_eq!(
        found.first(),
        all.first(),
        "{ROW}: a limit of 579: the finding kept is exactly the one validate makes"
    );
    let Some(marker) = found.last() else {
        panic!("{ROW}: a limit of 579: the result is empty");
    };
    assert_marker("a limit of 579", marker, NAMELESS_COST);
}

#[test]
fn lib_sec_012_a_result_under_the_limit_is_unchanged() {
    let mut files = Vec::new();
    xmi_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        &mut files,
    );
    files.sort();
    let tolerant = ReadOptions::default().with_mode(Mode::Tolerant);
    let default = ValidateOptions::default();
    let mut compared = 0_usize;
    let mut findings = 0_usize;
    for file in &files {
        let input = std::fs::read(file)
            .unwrap_or_else(|error| panic!("{ROW}: setup: {}: {error}", file.display()));
        let Ok(output) = xmi::read(&input, &tolerant) else {
            continue;
        };
        let document = output.into_document();
        let plain = validation::validate(&document);
        assert_eq!(
            plain,
            validation::validate_with(&document, &default),
            "{ROW}: validate differs from validate_with under the default options on {}",
            file.display()
        );
        assert_eq!(
            plain,
            validation::validate_rule_by_rule(&document),
            "{ROW}: validate differs from the rules one by one on {}",
            file.display()
        );
        assert!(
            plain
                .iter()
                .all(|finding| finding.code() != Code::VALIDATION_OUTPUT_LIMIT),
            "{ROW}: validate reports SACM-SEC-004 on {}",
            file.display()
        );
        let counted: u64 = plain.iter().map(cost).sum();
        assert!(
            counted < DEFAULT_MAX,
            "{ROW}: setup: the findings of {} count {counted}, not under the default limit",
            file.display()
        );
        findings += plain.len();
        compared += 1;
    }
    assert!(
        compared >= 50,
        "{ROW}: only {compared} of {} .xmi files under tests/ were compared, not at least 50",
        files.len()
    );
    assert!(
        findings > 0,
        "{ROW}: setup: the {compared} documents compared have no finding at all"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one refusal, checked from its first schema error to its arguments"
)]
fn lib_sec_012_a_strict_write_lists_schema_errors_up_to_the_limit() {
    // 400 dangling tokens of equal length on an element with a 65,536-byte
    // id: each schema error holds the id three times (message, argument,
    // affected), so fewer than 400 reach 64 MiB.
    let id = "h".repeat(65_536);
    let source: Vec<String> = (0..400).map(|n| format!("t{n:03}")).collect();
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"{id}\" target=\"p\" \
         source=\"{}\"><name content=\"i\"/></argumentElement></sacm:ArgumentPackage>",
        source.join(" ")
    );
    let document = strict("the inference with 400 dangling sources", &input);
    let error = match xmi::write(&document, &WriteOptions::default()) {
        Ok(text) => panic!(
            "{ROW}: a strict write writes {} bytes of a document with dangling references",
            text.len()
        ),
        Err(error) => error,
    };
    assert!(
        matches!(error, WriteError::Invalid { .. }),
        "{ROW}: the refusal is not Invalid: its code is {}",
        error.code()
    );
    let listed = error.diagnostics();
    let Some(first) = listed.first() else {
        panic!("{ROW}: the Invalid refusal lists no diagnostic");
    };
    assert_eq!(
        (
            first.code(),
            first.severity(),
            first
                .affected()
                .iter()
                .map(sacm::model::ElementId::as_str)
                .collect::<Vec<_>>()
        ),
        (
            Code::REF_DANGLING,
            Severity::Error,
            vec![id.as_str(), "t000"]
        ),
        "{ROW}: the first schema error is the dangling t000"
    );
    let each = cost(first);
    assert!(
        each > 3 * 65_536,
        "{ROW}: setup: a schema error counts {each}, not over three times its holder's id"
    );
    // The most schema errors that count within the limit (LIB-SEC-028).
    let n = DEFAULT_MAX / each;
    assert!(
        (1..400).contains(&n),
        "{ROW}: setup: {n} schema errors of {each} bytes count within the limit, not fewer \
         than the 400 the document has"
    );
    let n = usize::try_from(n).unwrap_or(usize::MAX);
    assert_eq!(
        listed.len(),
        n + 1,
        "{ROW}: the refusal lists {n} schema errors of {each} bytes each, the most that count \
         within {DEFAULT_MAX}, and the marker"
    );
    let (errors, marker) = listed.split_at(n);
    for (index, listed) in errors.iter().enumerate() {
        assert_eq!(
            (listed.code(), cost(listed)),
            (Code::REF_DANGLING, each),
            "{ROW}: schema error {index} is a SACM-REF-001 of {each} bytes"
        );
        let dangling = format!("t{index:03}");
        assert_eq!(
            listed.affected().last().map(sacm::model::ElementId::as_str),
            Some(dangling.as_str()),
            "{ROW}: schema error {index} is that of {dangling}: the first {n} of the walk"
        );
    }
    let [marker] = marker else {
        panic!(
            "{ROW}: {} diagnostics follow the {n} schema errors, not the marker alone",
            marker.len()
        );
    };
    assert_marker("the strict write", marker, DEFAULT_MAX);

    assert_eq!(
        (error.code().as_str(), error.template()),
        ("SACM-XMI-016", "SACM-XMI-016/schema-errors"),
        "{ROW}: the refusal's code and template"
    );
    let arguments: Vec<(&str, ArgumentValue)> = error
        .arguments()
        .iter()
        .map(|argument| (argument.name(), argument.value().clone()))
        .collect();
    assert_eq!(
        arguments,
        [
            (
                "count",
                ArgumentValue::Count(u64::try_from(n + 1).unwrap_or(u64::MAX))
            ),
            ("first_code", ArgumentValue::Text("SACM-REF-001".to_owned())),
            ("first_id", ArgumentValue::Text(id.clone())),
        ],
        "{ROW}: the refusal's count is {n} schema errors and the marker; its first code is \
         SACM-REF-001 on the inference"
    );
}

// --- LIB-SEC-028: one finding cannot pass the limit --------------------------------------

const ROW_028: &str = "LIB-SEC-028";

/// A nameless Claim id of 10,000 characters: its missing-name finding holds
/// the id three times (message, argument, affected id), so it alone counts
/// over 30,000, far past a limit of 4,096.
fn long_id() -> String {
    "b".repeat(10_000)
}

/// The findings of `found` but SACM-SEC-004, and what they count.
fn counted_without_marker(found: &[Diagnostic]) -> u64 {
    found
        .iter()
        .filter(|finding| finding.code() != Code::VALIDATION_OUTPUT_LIMIT)
        .map(cost)
        .sum()
}

#[test]
fn lib_sec_028_a_first_finding_over_the_limit_gives_the_marker_alone() {
    let long = long_id();
    let document = strict(
        "a nameless Claim with a 10,000-character id, then c2",
        &nameless_claims(&[long.as_str(), "c2"]),
    );
    let all = validation::validate(&document);
    assert_eq!(
        outline(&all),
        expected_outline(&[long.as_str(), "c2"], false),
        "{ROW_028}: setup: validate finds one missing name per Claim and nothing else"
    );
    let Some(first) = all.iter().find(|finding| {
        finding
            .affected()
            .first()
            .map(sacm::model::ElementId::as_str)
            == Some(&long)
    }) else {
        panic!("{ROW_028}: setup: no finding of the long id");
    };
    let first_cost = cost(first);
    assert!(
        first_cost > 3 * 10_000,
        "{ROW_028}: setup: the first finding counts {first_cost}, not over three times its id"
    );

    let max = 4_096;
    let found = validation::validate_with(&document, &limited(max));
    assert_eq!(
        outline(&found),
        [("SACM-SEC-004", Vec::<&str>::new())],
        "{ROW_028}: a limit of {max}: the first finding made counts {first_cost}, past the \
         limit, so it is left out with every finding after it, and the marker stands alone: \
         {:?}",
        outline(&found)
    );
    let [marker] = found.as_slice() else {
        panic!(
            "{ROW_028}: a limit of {max}: {} diagnostics, not the marker alone",
            found.len()
        );
    };
    assert_marker_of(ROW_028, &format!("a limit of {max}"), marker, max);
    assert_eq!(
        counted_without_marker(&found),
        0,
        "{ROW_028}: a limit of {max}: the findings kept count nothing"
    );
    assert!(
        diagnostic::has_errors(&found),
        "{ROW_028}: a limit of {max}: the marker alone is an Error, so the result never reads \
         as \"no errors\""
    );

    // The same at a limit one byte below the first finding's count, and the
    // first finding alone kept at its count exactly.
    let below = validation::validate_with(&document, &limited(first_cost - 1));
    assert_eq!(
        outline(&below),
        [("SACM-SEC-004", Vec::<&str>::new())],
        "{ROW_028}: a limit of {}: the first finding passes it by one byte: {:?}",
        first_cost - 1,
        outline(&below)
    );
    let at = validation::validate_with(&document, &limited(first_cost));
    assert_eq!(
        outline(&at),
        [
            ("SACM-MULT-001", vec![long.as_str()]),
            ("SACM-SEC-004", Vec::new())
        ],
        "{ROW_028}: a limit of {first_cost}: the first finding counts exactly the limit, so it \
         is kept, and the finding of c2 is left out: {:?}",
        outline(&at)
    );
    assert_eq!(
        at.first(),
        Some(first),
        "{ROW_028}: a limit of {first_cost}: the finding kept is exactly the one validate makes"
    );
}

#[test]
fn lib_sec_028_findings_stop_at_the_first_that_passes_the_limit() {
    // c1 counts 579 and fits a limit of 4,096; the long Claim's finding
    // passes it; c3's would fit after c1's, but nothing is kept after the
    // first finding left out: the result is a prefix of the walk.
    let long = long_id();
    let claims = ["c1", long.as_str(), "c3"];
    let document = strict(
        "c1, a nameless Claim with a 10,000-character id, then c3",
        &nameless_claims(&claims),
    );
    let all = validation::validate(&document);
    assert_eq!(
        all.len(),
        3,
        "{ROW_028}: setup: validate finds one missing name per Claim: {:?}",
        outline(&all)
    );
    let long_cost: u64 = all
        .iter()
        .filter(|finding| {
            finding
                .affected()
                .first()
                .map(sacm::model::ElementId::as_str)
                == Some(&long)
        })
        .map(cost)
        .sum();
    assert!(
        long_cost > 4_096,
        "{ROW_028}: setup: the long Claim's finding counts {long_cost}, not over 4,096"
    );

    for max in [4_096, NAMELESS_COST, NAMELESS_COST + long_cost - 1] {
        let what = format!("a limit of {max}");
        let found = validation::validate_with(&document, &limited(max));
        assert_eq!(
            outline(&found),
            [("SACM-MULT-001", vec!["c1"]), ("SACM-SEC-004", Vec::new())],
            "{ROW_028}: {what}: the finding of c1, then the marker; the long Claim's finding \
             passes the limit, so it and c3's after it are left out: {:?}",
            outline(&found)
        );
        let counted = counted_without_marker(&found);
        assert!(
            counted <= max,
            "{ROW_028}: {what}: the findings kept count {counted}, past the limit"
        );
        let Some(marker) = found.last() else {
            panic!("{ROW_028}: {what}: the result is empty");
        };
        assert_marker_of(ROW_028, &what, marker, max);
    }

    // At c1's and the long finding's count together, both are kept and c3's
    // is left out; at all three's count, nothing is.
    let both = NAMELESS_COST + long_cost;
    let found = validation::validate_with(&document, &limited(both));
    assert_eq!(
        outline(&found),
        [
            ("SACM-MULT-001", vec![long.as_str()]),
            ("SACM-MULT-001", vec!["c1"]),
            ("SACM-SEC-004", Vec::new())
        ],
        "{ROW_028}: a limit of {both}: c1's and the long Claim's findings, sorted, then the \
         marker: {:?}",
        outline(&found)
    );
    assert_eq!(
        counted_without_marker(&found),
        both,
        "{ROW_028}: a limit of {both}: the findings kept count the limit exactly"
    );
    let every = both + NAMELESS_COST;
    assert_eq!(
        validation::validate_with(&document, &limited(every)),
        all,
        "{ROW_028}: a limit of {every}, what all three count: the result equals validate's"
    );
}
