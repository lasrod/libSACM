//! `Display` of a diagnostic or refusal writes no control or format
//! character (LIB-SEC-014; ADR 0011 amendment 6).
//!
//! - **The rule.** Every character that `char::escape_debug` escapes is
//!   written in that escaped form, except `"`, `'` and `\`, which messages
//!   quote with and which are written unchanged: [`escaped`].
//! - **So** a tab, any other C0 or C1 control, DEL, a bidi or other format
//!   character, a line or paragraph separator and a no-break space are never
//!   written raw, and a line is one line.
//! - **Not the values.** `message()`, `arguments()`, `requirement_id()`,
//!   `clause()` and the serialized forms keep the text as given.
//!
//! Expectations are computed with `char::escape_debug`, whose table is the
//! standard library's; only the well-known literals are pinned.

#[cfg(feature = "serde")]
use std::fmt::Debug;

use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, Strategy, any, prop_assert, prop_assert_eq, prop_oneof};
use proptest::sample::select;
use proptest::test_runner::{RngSeed, TestCaseError, TestRunner};
use sacm::diagnostic::{Code, Diagnostic, Severity};

const ROW: &str = "LIB-SEC-014";

/// The characters `Display` writes unchanged although `escape_debug` escapes
/// them: messages quote with them.
const QUOTING: [char; 3] = ['"', '\'', '\\'];

/// The characters that break a line.
const LINE_BREAKS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];

/// Well-known control and format characters, each with the form `Display`
/// writes it in.
const WELL_KNOWN: [(char, &str); 18] = [
    ('\u{0}', r"\0"),
    ('\t', r"\t"),
    ('\n', r"\n"),
    ('\r', r"\r"),
    ('\u{1b}', r"\u{1b}"),
    ('\u{7f}', r"\u{7f}"),
    ('\u{85}', r"\u{85}"),
    ('\u{9b}', r"\u{9b}"),
    ('\u{a0}', r"\u{a0}"),
    ('\u{61c}', r"\u{61c}"),
    ('\u{200b}', r"\u{200b}"),
    ('\u{200f}', r"\u{200f}"),
    ('\u{2028}', r"\u{2028}"),
    ('\u{2029}', r"\u{2029}"),
    ('\u{202e}', r"\u{202e}"),
    ('\u{2066}', r"\u{2066}"),
    ('\u{2069}', r"\u{2069}"),
    ('\u{feff}', r"\u{feff}"),
];

/// Whether `Display` must not write `character` raw: `escape_debug` escapes
/// it, and it is none of [`QUOTING`].
fn is_escaped(character: char) -> bool {
    !QUOTING.contains(&character) && character.escape_debug().count() > 1
}

/// `text` as `Display` writes it: each character `escape_debug` escapes in
/// that form, but for [`QUOTING`].
fn escaped(text: &str) -> String {
    let mut shown = String::new();
    for character in text.chars() {
        if is_escaped(character) {
            shown.extend(character.escape_debug());
        } else {
            shown.push(character);
        }
    }
    shown
}

/// `shown`, a `Display`, holds no character the rule escapes and no line
/// break.
fn assert_safe_line(what: &str, shown: &str) {
    assert_safe_line_of(ROW, what, shown);
}

/// [`assert_safe_line`], its messages starting with `row`.
fn assert_safe_line_of(row: &str, what: &str, shown: &str) {
    let raw: Vec<String> = shown
        .chars()
        .filter(|character| is_escaped(*character))
        .map(|character| format!("U+{:04X}", u32::from(character)))
        .collect();
    assert!(
        raw.is_empty(),
        "{row}: {what}: Display writes {raw:?} raw: {shown:?}"
    );
    assert!(
        !shown.contains(LINE_BREAKS),
        "{row}: {what}: Display holds a line break: {shown:?}"
    );
}

#[test]
fn lib_sec_014_a_diagnostic_displays_control_and_format_characters_escaped() {
    // The pinned literals are what `escape_debug` gives, and it escapes each.
    for (character, literal) in WELL_KNOWN {
        assert_eq!(
            character.escape_debug().to_string(),
            literal,
            "{ROW}: setup: escape_debug of U+{:04X}",
            u32::from(character)
        );
        assert!(
            is_escaped(character),
            "{ROW}: setup: U+{:04X} is a character the rule escapes",
            u32::from(character)
        );
    }
    // ... and it leaves these alone.
    for character in ['§', 'é', ' ', 'a', '[', '中', '😀'] {
        assert!(
            !is_escaped(character),
            "{ROW}: setup: {character:?} is a character the rule leaves unchanged"
        );
    }

    // ESC, NUL, tab, DEL, a C1 control (CSI), RIGHT-TO-LEFT OVERRIDE,
    // LEFT-TO-RIGHT ISOLATE, a byte order mark and a line feed; then the two
    // quotes, a backslash and two non-ASCII letters.
    let message =
        "a\u{1b}[2Jb\u{0}c\td\u{7f}e\u{9b}f\u{202e}g\u{2066}h\u{feff}i\nj \"q\" 'r' \\ § é";
    let diagnostic = Diagnostic::new(Code::new("C"), Severity::Warning, "ROW-1", message);
    let shown = diagnostic.to_string();
    assert_eq!(
        shown,
        r#"warning C [ROW-1]: a\u{1b}[2Jb\0c\td\u{7f}e\u{9b}f\u{202e}g\u{2066}h\u{feff}i\nj "q" 'r' \ § é"#,
        "{ROW}: Display of a message holding control and format characters"
    );
    assert_eq!(
        shown,
        format!("warning C [ROW-1]: {}", escaped(message)),
        "{ROW}: Display writes each character as escape_debug does, but for the quotes and the \
         backslash"
    );
    assert_safe_line("the message", &shown);
    for character in message.chars().filter(|character| is_escaped(*character)) {
        let form = character.escape_debug().to_string();
        assert!(
            shown.contains(&form),
            "{ROW}: Display does not write U+{:04X} as {form}: {shown:?}",
            u32::from(character)
        );
    }
    assert_eq!(
        diagnostic.message(),
        message,
        "{ROW}: message() returns the text as given"
    );

    // Each well-known character alone, between two letters.
    for (character, literal) in WELL_KNOWN {
        let message = format!("x{character}y");
        let diagnostic = Diagnostic::new(Code::new("C"), Severity::Info, "ROW-1", message.as_str());
        assert_eq!(
            diagnostic.to_string(),
            format!("info C [ROW-1]: x{literal}y"),
            "{ROW}: Display of a message holding U+{:04X}",
            u32::from(character)
        );
        assert_eq!(
            diagnostic.message(),
            message,
            "{ROW}: message() of a message holding U+{:04X}",
            u32::from(character)
        );
    }

    // The rule is idempotent: a line already escaped is written unchanged.
    let again = Diagnostic::new(
        Code::new("C"),
        Severity::Warning,
        "ROW-1",
        escaped(message).as_str(),
    );
    assert_eq!(
        again.to_string(),
        format!("warning C [ROW-1]: {}", escaped(message)),
        "{ROW}: Display of an escaped message escapes nothing again"
    );
}

/// `json` read as a `T`, which it must be.
#[cfg(feature = "serde")]
fn from_json<T: serde::de::DeserializeOwned>(what: &str, json: &str) -> T {
    serde_json::from_str(json)
        .unwrap_or_else(|error| panic!("{ROW}: setup: {what}: {json} does not read: {error}"))
}

/// `value` serializes as the JSON value of `json`: the serialized form
/// keeps the text as given.
#[cfg(feature = "serde")]
fn assert_serializes_as<T: serde::Serialize + Debug>(what: &str, value: &T, json: &str) {
    let written = serde_json::to_value(value)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: {value:?} does not serialize: {error}"));
    let given: serde_json::Value = from_json(what, json);
    assert_eq!(
        written, given,
        "{ROW}: {what}: the serialized form is the record as given"
    );
}

/// `hostile` and `plain` are one record but for the text `token` of `plain`,
/// where `hostile` holds `raw` (as JSON text, `raw_json`). The `Display` of
/// `hostile` is that of `plain` with `token` replaced by `raw` escaped: it
/// holds `escape`, and nothing raw.
#[cfg(feature = "serde")]
fn assert_displays_escaped<T>(
    what: &str,
    plain: &str,
    token: &str,
    raw_json: &str,
    raw: &str,
    escape: &str,
) where
    T: serde::de::DeserializeOwned + serde::Serialize + std::fmt::Display + Debug,
{
    assert_eq!(
        plain.matches(token).count(),
        1,
        "{ROW}: setup: {what}: the record names {token} once"
    );
    let hostile_json = plain.replacen(token, raw_json, 1);
    let twin: T = from_json(what, plain);
    let hostile: T = from_json(what, &hostile_json);
    let twin_shown = twin.to_string();
    assert_eq!(
        twin_shown.matches(token).count(),
        1,
        "{ROW}: setup: {what}: Display of the plain record writes {token} once: {twin_shown:?}"
    );
    assert_safe_line(&format!("{what}, the plain record"), &twin_shown);
    let shown = hostile.to_string();
    for character in raw.chars().filter(|character| is_escaped(*character)) {
        assert!(
            !shown.contains(character),
            "{ROW}: {what}: Display writes U+{:04X} raw: {shown:?}",
            u32::from(character)
        );
    }
    assert!(
        shown.contains(escape),
        "{ROW}: {what}: Display does not write {escape}: {shown:?}"
    );
    assert_eq!(
        shown,
        twin_shown.replacen(token, &escaped(raw), 1),
        "{ROW}: {what}: Display is the plain record's with the text escaped"
    );
    assert_safe_line(what, &shown);
    assert_serializes_as(what, &hostile, &hostile_json);
}

#[cfg(feature = "serde")]
#[test]
fn lib_sec_014_requirement_id_and_clause_are_escaped() {
    // A record in the 0.1.0 form: its message is taken as given.
    let json = r#"{"code":"SACM-MULT-001","severity":"error","requirement_id":"R\u001b[2J","clause":"8\n2","affected":["c1"],"location":{"line":3,"column":7},"message":"Claim \"c1\" has no \u202ename"}"#;
    let diagnostic: Diagnostic = from_json("a diagnostic", json);
    assert_eq!(
        (
            diagnostic.requirement_id(),
            diagnostic.clause(),
            diagnostic.message()
        ),
        (
            "R\u{1b}[2J",
            Some("8\n2"),
            "Claim \"c1\" has no \u{202e}name"
        ),
        "{ROW}: requirement_id(), clause() and message() return the text as given"
    );
    let shown = diagnostic.to_string();
    for raw in ['\u{1b}', '\n', '\u{202e}'] {
        assert!(
            !shown.contains(raw),
            "{ROW}: Display writes U+{:04X} raw: {shown:?}",
            u32::from(raw)
        );
    }
    for escape in [r"\u{1b}", r"\n", r"\u{202e}"] {
        assert!(
            shown.contains(escape),
            "{ROW}: Display does not write {escape}: {shown:?}"
        );
    }
    assert_eq!(
        shown,
        r#"error SACM-MULT-001 [R\u{1b}[2J, clause 8\n2] at line 3, column 7: Claim "c1" has no \u{202e}name"#,
        "{ROW}: Display of a diagnostic whose requirement_id, clause and message hold control \
         and format characters"
    );
    assert_eq!(
        shown.lines().count(),
        1,
        "{ROW}: Display is one line: {shown:?}"
    );
    assert_safe_line("a diagnostic read from JSON", &shown);

    // The serialized form keeps the text as given.
    let written = serde_json::to_value(&diagnostic)
        .unwrap_or_else(|error| panic!("{ROW}: the diagnostic does not serialize: {error}"));
    for (key, given) in [
        ("requirement_id", "R\u{1b}[2J"),
        ("clause", "8\n2"),
        ("message", "Claim \"c1\" has no \u{202e}name"),
    ] {
        assert_eq!(
            written.get(key).and_then(serde_json::Value::as_str),
            Some(given),
            "{ROW}: the serialized {key} is the text as given"
        );
    }
}

#[cfg(feature = "serde")]
#[test]
fn lib_sec_014_refusals_display_escaped() {
    use sacm::edit::{BatchError, EditError};
    use sacm::xmi::{ReadError, WriteError};

    // A ReadError whose raw `{revision}` placeholder holds ESC.
    let read = r#"{"type":"Unsupported","code":"SACM-XMI-008","template":"SACM-XMI-008/other-revision-root","arguments":{"element":"sacm:ArgumentPackage","namespace":"http://www.omg.org/spec/SACM/2.2/argumentation","revision":"REVISION","row":"LIB-COMPAT-004"},"location":{"line":1,"column":1},"reason":"the root element \"sacm:ArgumentPackage\" is in the namespace \"http://www.omg.org/spec/SACM/2.2/argumentation\" of SACM 2.2, not the SACM 2.3 namespace \"http://www.omg.org/spec/SACM/20220301\" (strict mode never reads it; LIB-COMPAT-004 reads it in tolerant mode)"}"#;
    assert_displays_escaped::<ReadError>(
        "a ReadError with ESC in its revision",
        read,
        "REVISION",
        r"2.0\u001b[31m",
        "2.0\u{1b}[31m",
        r"\u{1b}",
    );

    // A WriteError whose Prose `{attribute}` holds RIGHT-TO-LEFT OVERRIDE.
    let write = r#"{"type":"UnrepresentableCharacter","code":"SACM-XML-003","template":"SACM-XML-003/unrepresentable-character","arguments":{"element":"arguments","attribute":"PROSE","code_point":1},"element":"arguments","character":"\u0001","attribute":"NameContent","position":null}"#;
    assert_displays_escaped::<WriteError>(
        "a WriteError with U+202E in its attribute",
        write,
        "PROSE",
        r"name's\u202e content",
        "name's\u{202e} content",
        r"\u{202e}",
    );

    // An EditError whose `{attribute}` holds a byte order mark, which an XML
    // name can hold.
    let edit = r#"{"type":"KeptRootType","code":"SACM-CMD-005","element":"a","attribute":"ATTRIBUTE","value":"p:Bundle"}"#;
    assert_displays_escaped::<EditError>(
        "an EditError::KeptRootType with U+FEFF in its attribute",
        edit,
        "ATTRIBUTE",
        r"xsi\ufeff:type",
        "xsi\u{feff}:type",
        r"\u{feff}",
    );
    let hostile: EditError = from_json(
        "KeptRootType",
        &edit.replacen("ATTRIBUTE", r"xsi\ufeff:type", 1),
    );
    assert!(
        matches!(&hostile, EditError::KeptRootType { attribute, .. } if attribute == "xsi\u{feff}:type"),
        "{ROW}: the record reads as KeptRootType with the attribute as given: {hostile:?}"
    );
    assert_eq!(
        hostile.to_string(),
        r#"element "a" keeps the type attribute xsi\u{feff}:type="p:Bundle", which only a root can carry, so it cannot be a child"#,
        "{ROW}: Display of KeptRootType with U+FEFF in its attribute"
    );

    // The same refusal inside a BatchError.
    let batch = format!(
        r#"{{"index":0,"operation":{{"type":"MoveElement","element":"a","parent":"case","position":null}},"error":{edit}}}"#
    );
    assert_displays_escaped::<BatchError>(
        "a BatchError of KeptRootType with U+FEFF in its attribute",
        &batch,
        "ATTRIBUTE",
        r"xsi\ufeff:type",
        "xsi\u{feff}:type",
        r"\u{feff}",
    );
}

/// The proptest configuration: `cases` cases from the fixed `seed`, unless
/// `PROPTEST_CASES` or `PROPTEST_RNG_SEED` overrides them.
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

/// 0 to 40 characters: any character at all, the well-known control and
/// format characters, the three quoting characters, and letters.
fn any_text() -> impl Strategy<Value = String> {
    let well_known: Vec<char> = WELL_KNOWN.iter().map(|(character, _)| *character).collect();
    let part = prop_oneof![
        4 => any::<char>(),
        4 => select(well_known),
        2 => select(QUOTING.to_vec()),
        2 => proptest::char::range('\u{0}', '\u{9f}'),
        1 => proptest::char::range('\u{2000}', '\u{206f}'),
        2 => proptest::char::range('a', 'z'),
        1 => select(vec![' ', '§', 'é', '中', '😀']),
    ];
    vec(part, 0..=40).prop_map(|characters| characters.into_iter().collect())
}

#[test]
fn lib_sec_014_display_never_writes_a_character_debug_would_escape() {
    let mut runner = TestRunner::new(config(256, 0x5ec_014));
    let outcome = runner.run(&any_text(), |message| {
        let diagnostic =
            Diagnostic::new(Code::new("C"), Severity::Warning, "ROW-1", message.as_str());
        let shown = diagnostic.to_string();
        for character in shown.chars() {
            prop_assert!(
                !is_escaped(character),
                "Display of {:?} writes U+{:04X} raw: {:?}",
                message,
                u32::from(character),
                shown
            );
        }
        prop_assert!(
            !shown.contains(LINE_BREAKS),
            "Display of {:?} holds a line break: {:?}",
            message,
            shown
        );
        prop_assert_eq!(
            &shown,
            &format!("warning C [ROW-1]: {}", escaped(&message)),
            "Display of {:?} is not the message escaped",
            message
        );
        prop_assert_eq!(
            diagnostic.message(),
            message.as_str(),
            "message() is not the text as given"
        );
        Ok::<(), TestCaseError>(())
    });
    if let Err(error) = outcome {
        panic!("{ROW}: {error}");
    }
}

// --- LIB-SEC-026: a difference displays document text escaped -----------------------------

const ROW_026: &str = "LIB-SEC-026";

/// An id, string, lang or content from an untrusted file: RIGHT-TO-LEFT
/// OVERRIDE, BEL and CSI between letters.
const BAD: &str = "a\u{202e}b\u{7}c\u{9b}d";

/// An href from an untrusted file: `Href::new` refuses U+0007, which XML 1.0
/// cannot represent, so it holds the other two.
const BAD_HREF: &str = "o.xmi#a\u{202e}b\u{9b}c";

/// The 53 variants of `compare::Difference`, in declaration order.
const DIFFERENCE_VARIANTS: [&str; 53] = [
    "RootOrder",
    "LeftOnly",
    "RightOnly",
    "Kind",
    "Parent",
    "Gid",
    "IsCitation",
    "IsAbstract",
    "IsCounter",
    "CitedElement",
    "AbstractForm",
    "MetaClaims",
    "Reasoning",
    "Sources",
    "Target",
    "Structure",
    "ReferencedArtifactElements",
    "GroupMembers",
    "ArtifactGroupMembers",
    "ArtifactSources",
    "ArtifactTargets",
    "Categories",
    "ExpressionElements",
    "Origin",
    "TerminologyGroupMembers",
    "Interfaces",
    "Implements",
    "ParticipantPackages",
    "Hrefs",
    "Proxies",
    "Name",
    "NameId",
    "Content",
    "ContentId",
    "ContentValueIds",
    "Key",
    "KeyId",
    "KeyValueIds",
    "Version",
    "Date",
    "Location",
    "LocationId",
    "LocationValueIds",
    "StartTime",
    "EndTime",
    "Value",
    "ExternalReference",
    "AssertionDeclaration",
    "ChildOrder",
    "Metadata",
    "PreservedContent",
    "DocumentMetadata",
    "DocumentPreservedContent",
];

/// The variant names `pub enum Difference` declares in `src/compare.rs`, in
/// order: each line of its body indented four spaces that starts with a
/// capital letter.
fn declared_difference_variants() -> Vec<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/compare.rs");
    let source = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{ROW_026}: setup: cannot read {path}: {error}"));
    let mut lines = source.lines();
    assert!(
        lines.any(|line| line == "pub enum Difference {"),
        "{ROW_026}: setup: {path} declares no `pub enum Difference {{`"
    );
    lines
        .take_while(|line| *line != "}")
        .filter_map(|line| line.strip_prefix("    "))
        .filter(|line| line.starts_with(|first: char| first.is_ascii_uppercase()))
        .map(|line| {
            line.chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<String>()
        })
        .collect()
}

/// The variant name of `difference`, from its `Debug`.
fn variant_name(difference: &sacm::compare::Difference) -> String {
    format!("{difference:?}")
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

/// Every `Difference` variant, each carrying [`BAD`] in every id, string,
/// lang and content it holds and [`BAD_HREF`] in every href, with whether
/// it carries `BAD` and whether it carries `BAD_HREF`.
#[expect(
    clippy::too_many_lines,
    reason = "one value per variant reads best as one list"
)]
fn every_difference() -> Vec<(sacm::compare::Difference, bool, bool)> {
    use sacm::compare::Difference as D;
    use sacm::model::{
        AssertionDeclaration, ElementId, ElementKind, Href, LangString, MultiLangString,
        ReferenceEnd,
    };
    use sacm::xmi::{self, ReadOptions};

    let id = || ElementId::from(BAD);
    let ids = || vec![ElementId::from(BAD), ElementId::from("plain")];
    let some = || Some(ElementId::from(BAD));
    let string = || Some(BAD.to_owned());
    let value_ids = || vec![None, Some(ElementId::from(BAD))];
    let text = || Some(MultiLangString::from(LangString::new(BAD).with_lang(BAD)));
    let href = Href::new(BAD_HREF)
        .unwrap_or_else(|error| panic!("{ROW_026}: setup: Href::new({BAD_HREF:?}): {error}"));
    let case = "<sacm:AssuranceCasePackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"a\">\
                <name content=\"a\"/><argumentPackage href=\"o.xmi#a&#x202E;b&#x9B;c\"/>\
                </sacm:AssuranceCasePackage>";
    let proxies = match xmi::read(case.as_bytes(), &ReadOptions::default()) {
        Ok(output) => output
            .document()
            .get("a")
            .map(|case| case.proxies().to_vec())
            .unwrap_or_default(),
        Err(error) => panic!("{ROW_026}: setup: the proxy does not read: {error}"),
    };
    assert_eq!(
        proxies
            .iter()
            .map(|proxy| proxy.href().as_str())
            .collect::<Vec<_>>(),
        [BAD_HREF],
        "{ROW_026}: setup: the case holds one proxy of the hostile href"
    );

    vec![
        (
            D::RootOrder {
                left: ids(),
                right: ids(),
            },
            true,
            false,
        ),
        (
            D::LeftOnly {
                id: id(),
                kind: ElementKind::Claim,
            },
            true,
            false,
        ),
        (
            D::RightOnly {
                id: id(),
                kind: ElementKind::Claim,
            },
            true,
            false,
        ),
        (
            D::Kind {
                id: id(),
                left: ElementKind::Claim,
                right: ElementKind::ArgumentReasoning,
            },
            true,
            false,
        ),
        (
            D::Parent {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Gid {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::IsCitation {
                id: id(),
                left: true,
                right: false,
            },
            true,
            false,
        ),
        (
            D::IsAbstract {
                id: id(),
                left: true,
                right: false,
            },
            true,
            false,
        ),
        (
            D::IsCounter {
                id: id(),
                left: true,
                right: false,
            },
            true,
            false,
        ),
        (
            D::CitedElement {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::AbstractForm {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::MetaClaims {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Reasoning {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Sources {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Target {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Structure {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ReferencedArtifactElements {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::GroupMembers {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::ArtifactGroupMembers {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::ArtifactSources {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::ArtifactTargets {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Categories {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::ExpressionElements {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Origin {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::TerminologyGroupMembers {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Interfaces {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Implements {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ParticipantPackages {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Hrefs {
                id: id(),
                end: ReferenceEnd::MetaClaim,
                left: vec![href.clone()],
                right: Vec::new(),
            },
            true,
            true,
        ),
        (
            D::Proxies {
                id: id(),
                left: proxies,
                right: Vec::new(),
            },
            true,
            true,
        ),
        (
            D::Name {
                id: id(),
                left: Some(LangString::new(BAD).with_lang(BAD).with_expression(BAD)),
                right: Some(LangString::new(BAD).with_expression_href(href)),
            },
            true,
            true,
        ),
        (
            D::NameId {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Content {
                id: id(),
                left: text(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ContentId {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ContentValueIds {
                id: id(),
                left: value_ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Key {
                id: id(),
                left: text(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::KeyId {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::KeyValueIds {
                id: id(),
                left: value_ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::Version {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Date {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Location {
                id: id(),
                left: text(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::LocationId {
                id: id(),
                left: some(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::LocationValueIds {
                id: id(),
                left: value_ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (
            D::StartTime {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::EndTime {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::Value {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ExternalReference {
                id: id(),
                left: string(),
                right: None,
            },
            true,
            false,
        ),
        (
            D::AssertionDeclaration {
                id: id(),
                left: Some(AssertionDeclaration::Assumed),
                right: None,
            },
            true,
            false,
        ),
        (
            D::ChildOrder {
                id: id(),
                left: ids(),
                right: Vec::new(),
            },
            true,
            false,
        ),
        (D::Metadata { id: id() }, true, false),
        (D::PreservedContent { id: id() }, true, false),
        (D::DocumentMetadata, false, false),
        (D::DocumentPreservedContent, false, false),
    ]
}

#[test]
fn lib_sec_026_every_difference_displays_its_values_escaped() {
    let declared = declared_difference_variants();
    assert_eq!(
        declared, DIFFERENCE_VARIANTS,
        "{ROW_026}: `pub enum Difference` declares other variants than the 53 this test \
         builds: add the new one to the list and to every_difference"
    );
    let differences = every_difference();
    let built: Vec<String> = differences
        .iter()
        .map(|(difference, _, _)| variant_name(difference))
        .collect();
    assert_eq!(
        built, DIFFERENCE_VARIANTS,
        "{ROW_026}: setup: the differences built are not one per variant, in order"
    );

    for (difference, carries_bad, carries_href) in &differences {
        let what = format!("Difference::{}", variant_name(difference));
        let shown = difference.to_string();
        assert_safe_line_of(ROW_026, &what, &shown);
        let mut written: Vec<(&str, String)> = Vec::new();
        if *carries_bad {
            written.push(("the hostile value", escaped(BAD)));
        }
        if *carries_href {
            written.push(("the hostile href", escaped(BAD_HREF)));
        }
        for (value, form) in &written {
            assert!(
                shown.contains(form.as_str()),
                "{ROW_026}: {what}: Display does not write {value} as {form}: {shown:?}"
            );
        }
        if *carries_bad || *carries_href {
            for escape in [r"\u{202e}", r"\u{9b}"] {
                assert!(
                    shown.contains(escape),
                    "{ROW_026}: {what}: Display does not write {escape}: {shown:?}"
                );
            }
        }
        if *carries_bad {
            assert!(
                shown.contains(r"\u{7}"),
                "{ROW_026}: {what}: Display does not write \\u{{7}}: {shown:?}"
            );
        }
    }
}

/// The `///` doc of the `fmt` of `impl fmt::Display for <type_name> {` in
/// `file`, relative to the crate: its lines joined by spaces, white space
/// collapsed.
fn display_doc(file: &str, type_name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("{ROW_026}: setup: cannot read {}: {error}", path.display())
    });
    let header = format!("impl fmt::Display for {type_name} {{");
    let mut lines = source.lines();
    assert!(
        lines.any(|line| line == header),
        "{ROW_026}: setup: {file} has no line {header:?}"
    );
    let doc: Vec<&str> = lines
        .map(str::trim_start)
        .take_while(|line| line.starts_with("///"))
        .map(|line| line.trim_start_matches('/').trim())
        .collect();
    doc.join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn lib_sec_026_the_raw_displays_say_the_caller_escapes() {
    let cases = [
        (
            "src/model/id.rs",
            "ElementId",
            "Writes the id's value, unquoted and unchanged.",
            "Control and format characters are written as they are, so escape the id before \
             showing one from an untrusted file.",
        ),
        (
            "src/model/href.rs",
            "Href",
            "The whole value, as [`as_str`](Self::as_str); width and alignment apply as to a \
             [`str`].",
            "Control and format characters are written as they are, so escape the href before \
             showing one from an untrusted file.",
        ),
        (
            "src/diagnostic.rs",
            "ArgumentValue",
            "Writes Text and Prose unchanged and a Count in decimal.",
            "Control and format characters are written as they are, so escape a value before \
             showing it, or show the `Diagnostic`, whose `Display` escapes.",
        ),
    ];
    for (file, type_name, first, sentence) in cases {
        let doc = display_doc(file, type_name);
        assert!(
            doc.starts_with(first),
            "{ROW_026}: the Display of {type_name} in {file} no longer starts with its first \
             line {first:?}: {doc:?}"
        );
        assert!(
            doc.contains(&format!("{first} {sentence}")),
            "{ROW_026}: the Display of {type_name} in {file} does not say, after its first \
             line, {sentence:?}: {doc:?}"
        );
    }
}
