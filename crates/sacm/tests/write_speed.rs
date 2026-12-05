//! Property tests that pin what a write and a validation return while their
//! per-element work is cut (LIB-PERF-004).
//!
//! Two properties, each against a reference written here, not taken from the
//! crate:
//!
//! 1. A Claim's name content is written as its `content` attribute escaped
//!    one character at a time: `&`, `<`, `>`, `"`, TAB, LF and CR replaced,
//!    everything else kept. A strict read of the output gives the string back.
//! 2. `validation::validate` reports SACM-ID-002 for a Claim's id exactly when
//!    the id is not an XML 1.0 `NCName` (productions [4] and [4a] without
//!    `:`).
//!
//! # Reproducibility
//!
//! Each property has a fixed case count and seed ([`config`]), so every run
//! draws the same cases. `PROPTEST_CASES` and `PROPTEST_RNG_SEED` override
//! them, as in `properties.rs`. Failures are not persisted to files.

use std::fmt::Debug;

use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, Strategy, prop_assert, prop_assert_eq, prop_oneof};
use proptest::sample::select;
use proptest::test_runner::{RngSeed, TestCaseError, TestRunner};
use sacm::diagnostic::{Code, Severity};
use sacm::edit::{self, CreateArgumentPackage, CreateClaim};
use sacm::model::{Document, ElementId, ElementKind, InsertError, LangString, SacmElement};
use sacm::validation;
use sacm::xmi::{self, Mode, ReadOptions, WriteError, WriteOptions};

const PERF_004: &str = "LIB-PERF-004";

/// The proptest configuration of a property: `cases` cases from the fixed
/// `seed`, unless `PROPTEST_CASES` or `PROPTEST_RNG_SEED` overrides them.
fn config(cases: u32, seed: u64) -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = cases;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(seed);
    }
    config.failure_persistence = None;
    config
}

/// Runs `test` over `strategy` under [`config`]`(cases, seed)`, failing with
/// the shrunk case.
fn run<S>(cases: u32, seed: u64, strategy: &S, test: impl Fn(S::Value) -> Result<(), TestCaseError>)
where
    S: Strategy,
    S::Value: Debug,
{
    let mut runner = TestRunner::new(config(cases, seed));
    if let Err(error) = runner.run(strategy, test) {
        panic!("{PERF_004}: {error}");
    }
}

// --- Escaping ----------------------------------------------------------------

/// 0 to 40 characters: the seven escaped characters, `'`, ASCII letters,
/// digits and spaces, and characters XML 1.0's `Char` allows above ASCII, in
/// the BMP (both of its ranges) and the supplementary planes.
fn attribute_text() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        4 => select(vec!['&', '<', '>', '"', '\t', '\n', '\r', '\'']),
        4 => proptest::char::range('a', 'z'),
        1 => proptest::char::range('A', 'Z'),
        1 => proptest::char::range('0', '9'),
        2 => select(vec![' ']),
        1 => select(vec!['é', '中', '😀', '\u{80}', '\u{FFFD}', '\u{10FFFF}']),
        1 => proptest::char::range('\u{80}', '\u{D7FF}'),
        1 => proptest::char::range('\u{E000}', '\u{FFFD}'),
        1 => proptest::char::range('\u{10000}', '\u{10FFFF}'),
    ];
    vec(part, 0..=40).prop_map(|chars| chars.into_iter().collect())
}

/// The reference escape of an attribute value: one character at a time,
/// `&`, `<`, `>`, `"`, TAB, LF and CR replaced, everything else kept.
fn reference_escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            other => out.push(other),
        }
    }
    out
}

/// The value of the `content` attribute of the `name` element written in the
/// element whose `xmi:id` is `id`, or `None` if the output has none.
///
/// The escaped value holds no raw `"`, so it ends at the first one.
fn written_name_content<'o>(output: &'o str, id: &str) -> Option<&'o str> {
    let owner = output.find(&format!(" xmi:id=\"{id}\""))?;
    let after_owner = &output[owner..];
    let name = after_owner.find("<name ")?;
    let after_name = &after_owner[name..];
    let tag_end = after_name.find('>')?;
    let tag = &after_name[..tag_end];
    let start = tag.find(" content=\"")? + " content=\"".len();
    let value = &tag[start..];
    let end = value.find('"')?;
    Some(&value[..end])
}

/// A Claim named `content`, in a package, built through the editing API, and
/// the Claim's id.
fn claim_named(content: &str) -> Result<(Document, ElementId), TestCaseError> {
    let mut document = Document::new();
    let package = edit::apply(
        &mut document,
        CreateArgumentPackage::root(LangString::new("Arguments")).with_id("arguments"),
    )
    .map_err(|error| TestCaseError::fail(format!("{PERF_004}: the package is refused: {error}")))?;
    prop_assert_eq!(
        package.created_ids(),
        [ElementId::from("arguments")],
        "{}: the package is not created as `arguments`",
        PERF_004
    );
    edit::apply(
        &mut document,
        CreateClaim::new("arguments", LangString::new(content)).with_id("claim"),
    )
    .map_err(|error| TestCaseError::fail(format!("{PERF_004}: the Claim is refused: {error}")))?;
    Ok((document, ElementId::from("claim")))
}

#[test]
fn lib_perf_004_attribute_values_are_escaped_exactly_as_before() {
    let strict_write = WriteOptions::default().with_mode(Mode::Strict);
    let strict_read = ReadOptions::default().with_mode(Mode::Strict);
    // The reference is the acceptance's escape, so the property is checked
    // against the right thing.
    assert_eq!(
        reference_escape("a&b<c>d\"e\tf\ng\rh'i j0é中😀"),
        "a&amp;b&lt;c&gt;d&quot;e&#9;f&#10;g&#13;h'i j0é中😀",
        "{PERF_004}: the reference escape is not the acceptance's"
    );
    run(512, 40_421, &attribute_text(), |text| {
        let (document, claim) = claim_named(&text)?;
        let output = xmi::write(&document, &strict_write).map_err(|error| {
            TestCaseError::fail(format!(
                "{PERF_004}: a strict write of {text:?} is refused: {error}"
            ))
        })?;

        let written = written_name_content(&output, claim.as_str());
        let expected = reference_escape(&text);
        prop_assert_eq!(
            written,
            Some(expected.as_str()),
            "{}: the Claim's name content {:?} is not written as its reference escape in\n{}",
            PERF_004,
            text,
            output
        );

        let read = xmi::read(output.as_bytes(), &strict_read).map_err(|error| {
            TestCaseError::fail(format!(
                "{PERF_004}: a strict read of the write of {text:?} is refused: {error}"
            ))
        })?;
        let back = read
            .document()
            .get(&claim)
            .and_then(SacmElement::name)
            .and_then(LangString::content);
        prop_assert_eq!(
            back,
            Some(text.as_str()),
            "{}: a strict read does not give the Claim's name content back",
            PERF_004
        );
        Ok(())
    });
}

// --- Ids -----------------------------------------------------------------------

/// 0 to 8 characters: ASCII name start and name characters, digits, `-`,
/// `.`, `:`, space and other ASCII, non-ASCII name start characters, non-ASCII
/// name characters that cannot start a name, and other non-ASCII characters,
/// each picked at and around the ends of the productions' ranges.
fn id_text() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        6 => proptest::char::range('a', 'z'),
        2 => proptest::char::range('A', 'Z'),
        2 => select(vec!['_']),
        3 => proptest::char::range('0', '9'),
        3 => select(vec!['-', '.', ':']),
        2 => select(vec![' ', '#', '/', '@', '$', '\t', '\u{7F}', '\u{1}', '`', '[', '^', '{']),
        2 => select(vec![
            '\u{C0}', '\u{D6}', '\u{D8}', '\u{F6}', '\u{F8}', '\u{2FF}', '\u{370}', '\u{37D}',
            '\u{37F}', '\u{1FFF}', '\u{200C}', '\u{200D}', '\u{2070}', '\u{218F}', '\u{2C00}',
            '\u{2FEF}', '\u{3001}', '\u{D7FF}', '\u{F900}', '\u{FDCF}', '\u{FDF0}', '\u{FFFD}',
            '\u{10000}', '\u{EFFFF}', 'é', '中',
        ]),
        2 => select(vec![
            '\u{B7}', '\u{300}', '\u{36F}', '\u{203F}', '\u{2040}',
        ]),
        2 => select(vec![
            '\u{80}', '\u{BF}', '\u{D7}', '\u{F7}', '\u{37E}', '\u{2000}', '\u{200B}',
            '\u{200E}', '\u{203E}', '\u{2041}', '\u{206F}', '\u{2190}', '\u{2BFF}', '\u{2FF0}',
            '\u{3000}', '\u{E000}', '\u{F8FF}', '\u{FDD0}', '\u{FDEF}', '\u{FFFE}', '\u{FFFF}',
            '\u{F0000}', '\u{10FFFF}', '😀',
        ]),
        1 => proptest::char::range('\u{80}', '\u{10FFFF}'),
    ];
    vec(part, 0..=8).prop_map(|chars| chars.into_iter().collect())
}

/// XML 1.0 production [4] `NameStartChar`, without `:`.
fn reference_is_name_start_char(c: char) -> bool {
    matches!(c,
        'A'..='Z'
        | '_'
        | 'a'..='z'
        | '\u{C0}'..='\u{D6}'
        | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}'
        | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}'
        | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}'
        | '\u{FDF0}'..='\u{FFFD}'
        | '\u{10000}'..='\u{EFFFF}'
    )
}

/// XML 1.0 production [4a] `NameChar`, without `:`.
fn reference_is_name_char(c: char) -> bool {
    reference_is_name_start_char(c)
        || matches!(c,
            '-'
            | '.'
            | '0'..='9'
            | '\u{B7}'
            | '\u{300}'..='\u{36F}'
            | '\u{203F}'..='\u{2040}'
        )
}

/// Whether `value` is an XML `NCName`: a `NameStartChar` then `NameChar`s,
/// with no `:`.
fn reference_is_ncname(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|first| {
        reference_is_name_start_char(first) && chars.all(reference_is_name_char)
    })
}

/// A package holding a Claim with the id `id`, made with the `test-support`
/// seam `Document::insert`, which holds any non-empty id as given. The
/// package's id is one `id` is not, and an `NCName`.
fn holding_claim(id: &ElementId) -> Result<Document, InsertError> {
    let package = if id.as_str() == "arguments" {
        ElementId::from("arguments_2")
    } else {
        ElementId::from("arguments")
    };
    let mut document = Document::new();
    document.insert(
        None,
        ElementKind::ArgumentPackage,
        package.clone(),
        Some(LangString::new("Arguments")),
    )?;
    document.insert(
        Some(&package),
        ElementKind::Claim,
        id.clone(),
        Some(LangString::new("A claim")),
    )?;
    Ok(document)
}

#[test]
fn lib_perf_004_an_id_is_checked_as_an_xml_name_exactly_as_before() {
    // The reference is XML 1.0's NCName at the boundaries, so the property
    // is checked against the right thing.
    for good in [
        "a",
        "_",
        "Z9",
        "a-b.c",
        "x\u{B7}y",
        "é中",
        "\u{10000}",
        "a\u{300}",
    ] {
        assert!(
            reference_is_ncname(good),
            "{PERF_004}: the reference check refuses {good:?}"
        );
    }
    for bad in [
        "",
        "-a",
        ".a",
        "9a",
        "a:b",
        ":a",
        "a b",
        "\u{B7}",
        "\u{300}",
        "\u{F0000}",
        "\u{D7}",
    ] {
        assert!(
            !reference_is_ncname(bad),
            "{PERF_004}: the reference check accepts {bad:?}"
        );
    }
    run(1024, 40_422, &id_text(), |text| {
        let id = ElementId::from(text.as_str());
        let expected_invalid = !reference_is_ncname(&text);
        let document = match holding_claim(&id) {
            Ok(document) => document,
            // An empty id cannot be held (D-ID); it is not an NCName either.
            Err(InsertError::EmptyId) => {
                prop_assert!(
                    text.is_empty() && expected_invalid,
                    "{}: {:?} is refused as empty",
                    PERF_004,
                    text
                );
                return Ok(());
            }
            Err(error) => {
                return Err(TestCaseError::fail(format!(
                    "{PERF_004}: a Claim with the id {text:?} cannot be held: {error}"
                )));
            }
        };
        prop_assert!(!text.is_empty(), "{}: the empty id is held", PERF_004);

        let diagnostics = validation::validate(&document);
        let invalid_ids: Vec<_> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code() == Code::ID_INVALID)
            .collect();
        let expected = usize::from(expected_invalid);
        prop_assert_eq!(
            invalid_ids.len(),
            expected,
            "{}: {:?}: {} SACM-ID-002 diagnostics, expected {} (reference NCName check: {}): {:?}",
            PERF_004,
            text,
            invalid_ids.len(),
            expected,
            !expected_invalid,
            invalid_ids
        );
        for diagnostic in invalid_ids {
            prop_assert_eq!(
                diagnostic.severity(),
                Severity::Error,
                "{}: {:?}: SACM-ID-002 is not an Error",
                PERF_004,
                text
            );
            prop_assert_eq!(
                diagnostic.affected(),
                std::slice::from_ref(&id),
                "{}: {:?}: SACM-ID-002 does not affect the Claim alone",
                PERF_004,
                text
            );
        }
        Ok(())
    });
}

// --- Unwritten references ----------------------------------------------------

/// The namespace declarations of a bare root: `sacm` and `xmi`.
const NS: &str = concat!(
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
);

/// An id an end holds twice, and that the output does not write, is one
/// SACM-REF-001 of a strict write, as before: once per distinct id.
#[test]
fn lib_perf_004_a_strict_write_reports_a_repeated_unwritten_id_once() {
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"arguments\">\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\"/>\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i1\" \
         source=\"gone gone\" target=\"c1\"/>\
         </sacm:ArgumentPackage>"
    );
    let read = xmi::read(
        input.as_bytes(),
        &ReadOptions::default().with_mode(Mode::Tolerant),
    )
    .unwrap_or_else(|error| panic!("{PERF_004}: setup: a tolerant read is refused: {error}"));

    let error = match xmi::write(
        read.document(),
        &WriteOptions::default().with_mode(Mode::Strict),
    ) {
        Ok(text) => panic!("{PERF_004}: a strict write accepted `source=\"gone gone\"`:\n{text}"),
        Err(error) => error,
    };
    assert!(
        matches!(error, WriteError::Invalid { .. }),
        "{PERF_004}: the strict write is not Invalid: {error:?}"
    );
    let found: Vec<_> = error
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code(),
                diagnostic.severity(),
                diagnostic
                    .affected()
                    .iter()
                    .map(|id| id.as_str().to_owned())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [(
            Code::REF_DANGLING,
            Severity::Error,
            vec!["i1".to_owned(), "gone".to_owned()]
        )],
        "{PERF_004}: not one SACM-REF-001 Error affecting [i1, gone]"
    );
}
