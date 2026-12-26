//! Read limits (LIB-SEC-003; the robustness policy of `docs/architecture.md`;
//! M6 decision Q9; ADR 0041 D1, D2, D3).
//!
//! `ReadOptions::with_limits(Limits)` bounds what `xmi::read` accepts, in
//! both modes: the input's size (32 MiB), the nesting depth of elements
//! (256), the XML nodes the parser builds (1,000,000) and the namespace
//! bindings in scope at any element (256). A breach is
//! `ReadError::LimitExceeded` (SACM-SEC-003), which names the limit, its value
//! and, where known, its location. Two counts need no setter (D2): the
//! bindings in scope at every element that declares one count against the
//! node limit, because roxmltree 0.21 copies them, and everything else a read
//! keeps besides the parsed tree counts against the size limit, in one budget
//! (ADR 0041 amendment 1, the maintainer, 2026-11-20): the namespace text
//! that preserved content keeps, for each preserved name the bytes of its
//! namespace URI and for each binding it keeps `prefix + URI + 10`, counted
//! as each element or attribute is kept, with 240 bytes for each element and
//! 96 for each attribute (LIB-SEC-023, ADR 0041 amendment 5), as one sum
//! (`SACM-SEC-003/kept-content`; `SACM-SEC-003/kept-namespaces` for the
//! namespace text kept apart from them);
//! and each diagnostic, 160 bytes (LIB-SEC-022) and the bytes of its text
//! arguments and of its affected ids, counted where it is emitted
//! (`SACM-SEC-003/kept-text`).
//! The parser's capacities that no limit covers stay `Unsupported` with
//! SACM-SEC-002 and no location.
//!
//! The default edges and 65,536 prefixes compare codes and templates by
//! their text. The peak memory of a read at the defaults was measured once,
//! outside the tests, and is recorded in the `xmi::read` docs ("# Limits").

use std::fmt::Write as _;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use sacm::diagnostic::{Severity, SourceLocation};
use sacm::xmi::{self, Mode, ReadError, ReadOptions, ReadOutput};
use sacm::xmi::{Limit, Limits, WriteOptions};

const ROW: &str = "LIB-SEC-003";

const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

/// The namespace declarations of a root: `sacm` and `xmi`.
const NS: &str = concat!(
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
);

/// The start tag of a root ArgumentPackage `p`.
const ROOT_START: &str = concat!(
    "<sacm:ArgumentPackage",
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmi:id=\"p\">",
);

const ROOT_END: &str = "</sacm:ArgumentPackage>";

/// The defaults: 32 MiB, depth 256, 1,000,000 nodes, 256 bindings.
const DEFAULT_INPUT_BYTES: usize = 33_554_432;
const DEFAULT_DEPTH: usize = 256;
const DEFAULT_BINDINGS: usize = 256;

// --- Helpers ---------------------------------------------------------------------------

fn options(mode: Mode) -> ReadOptions {
    ReadOptions::default().with_mode(mode)
}

fn loc(line: u32, column: u32) -> SourceLocation {
    SourceLocation::new(line, column)
        .unwrap_or_else(|| panic!("{ROW}: setup: ({line}, {column}) is no location"))
}

/// The location of the first `needle` in `text`, whose lines end with LF:
/// the line, and the column in characters.
fn position_of(text: &str, needle: &str) -> SourceLocation {
    nth_position_of(text, needle, 0)
}

/// The location of the `n`th (0-based) `needle` in `text`, as
/// [`position_of`].
fn nth_position_of(text: &str, needle: &str, n: usize) -> SourceLocation {
    let Some((offset, _)) = text.match_indices(needle).nth(n) else {
        panic!("{ROW}: setup: {needle:?} is not in the input {n} times and more");
    };
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    loc(
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

/// The read of `input` with `options`, which must succeed.
fn read_ok(what: &str, input: &[u8], options: &ReadOptions) -> ReadOutput {
    match xmi::read(input, options) {
        Ok(output) => output,
        Err(error) => panic!("{ROW}: {what}: the read refuses it: {error:?} ({error})"),
    }
}

/// The refusal of `input` with `options`.
fn refusal(what: &str, input: &[u8], options: &ReadOptions) -> ReadError {
    match xmi::read(input, options) {
        Ok(output) => panic!(
            "{ROW}: {what}: the read returns a document, with {:?}",
            output.diagnostics()
        ),
        Err(error) => error,
    }
}

/// Asserts, with today's API only, that `input` read at the defaults in both
/// modes alike is refused with SACM-SEC-003, `template` and `location`.
fn assert_sec_003_at_the_defaults(
    what: &str,
    input: &[u8],
    template: &str,
    location: Option<SourceLocation>,
) {
    let strict = refusal(what, input, &options(Mode::Strict));
    let tolerant = refusal(what, input, &options(Mode::Tolerant));
    assert_eq!(
        (strict.code().as_str(), strict.template(), strict.location()),
        ("SACM-SEC-003", template, location),
        "{ROW}: {what}: the code, template and location of {strict}"
    );
    assert!(
        tolerant == strict,
        "{ROW}: {what}: the modes refuse differently: {tolerant:?} and {strict:?}"
    );
}

/// `options(mode)` under `limits`.
fn under(limits: Limits, mode: Mode) -> ReadOptions {
    options(mode).with_limits(limits)
}

/// Asserts that `input`, read under `limits`, reads in both modes.
fn assert_reads_under(what: &str, input: &[u8], limits: Limits) {
    for mode in MODES {
        read_ok(what, input, &under(limits, mode));
    }
}

/// Asserts that `input`, read under `limits` in both modes alike, is
/// `LimitExceeded` for `limit` with `max` at `location`, with the code
/// SACM-SEC-003 and `template`, and returns the refusal.
fn assert_exceeded(
    what: &str,
    input: &[u8],
    limits: Limits,
    expected: (Limit, u64, Option<SourceLocation>),
    template: &str,
) -> ReadError {
    let strict = refusal(what, input, &under(limits, Mode::Strict));
    let tolerant = refusal(what, input, &under(limits, Mode::Tolerant));
    assert_eq!(
        tolerant, strict,
        "{ROW}: {what}: the modes refuse differently"
    );
    let ReadError::LimitExceeded {
        limit,
        max,
        location,
        ..
    } = &strict
    else {
        panic!("{ROW}: {what}: not LimitExceeded: {strict:?}");
    };
    assert_eq!(
        (*limit, *max, *location),
        expected,
        "{ROW}: {what}: the limit, its value and the location"
    );
    assert_eq!(
        (strict.code().as_str(), strict.template(), strict.location()),
        ("SACM-SEC-003", template, expected.2),
        "{ROW}: {what}: code(), template() and location()"
    );
    strict
}

/// The arguments of `error` as `(name, count)`; a Text shows as `None`.
fn counts_of(error: &ReadError) -> Vec<(&'static str, Option<u64>)> {
    error
        .arguments()
        .iter()
        .map(|argument| (argument.name(), argument.value().as_count()))
        .collect()
}

/// A root ArgumentPackage `p` holding `body`.
fn package(body: &str) -> String {
    format!("{ROOT_START}{body}{ROOT_END}")
}

/// A root ArgumentPackage that binds `v` and nests `levels` preserved `v:x`
/// elements inside it: `levels + 1` deep.
fn chain(levels: usize) -> String {
    format!(
        "<sacm:ArgumentPackage{NS} xmlns:v=\"urn:v\" xmi:id=\"p\">{}{}{ROOT_END}",
        "<v:x>".repeat(levels),
        "</v:x>".repeat(levels)
    )
}

/// A root ArgumentPackage that declares `extra` bindings `nN` beside `sacm`
/// and `xmi`: `extra + 2` in scope.
fn root_with_bindings(extra: usize) -> String {
    let mut input = format!("<sacm:ArgumentPackage{NS}");
    for n in 0..extra {
        let _ = write!(input, " xmlns:n{n}=\"urn:n\"");
    }
    input.push_str(" xmi:id=\"p\"/>");
    input
}

/// The 42-character URI the kept-namespaces inputs bind `v` to.
const V_URI: &str = "urn:a-namespace-of-forty-characters-long-x";

/// The start tag of a root ArgumentPackage `p` that binds `v` to [`V_URI`].
fn v_root_start() -> String {
    format!("<sacm:ArgumentPackage{NS} xmlns:v=\"{V_URI}\" xmi:id=\"p\">")
}

/// The design brief's kept-namespaces input: a pinned ArgumentPackage that
/// binds `v` to a 42-character URI and holds ten preserved `<v:x/>`. Each
/// keeps the binding (1 + 42 + 10) and the name's URI (42): 95 bytes.
fn ten_preserved() -> String {
    format!("{}{}{ROOT_END}", v_root_start(), "<v:x/>".repeat(10))
}

/// The namespace text each `<v:x/>` of [`ten_preserved`] keeps.
const KEPT_PER_CHILD: usize = 1 + 42 + 10 + 42;

/// The text of the SACM-XMI-003 diagnostic each `<v:x/>` of
/// [`ten_preserved`] gets, at its `<` after its namespace text: its text
/// arguments `element` (`v:x`), `holder_class` (`ArgumentPackage`) and
/// `holder_id` (`p`), and its affected id `p`.
const TEXT_PER_CHILD: usize = 3 + 15 + 1 + 1;

/// What each kept diagnostic counts besides its text (LIB-SEC-022, ADR 0041
/// amendment 4).
const DIAGNOSTIC_BYTES: usize = 160;

/// What each element preserved content keeps counts besides its namespace
/// text (LIB-SEC-023, ADR 0041 amendment 5).
const KEPT_ELEMENT_BYTES: usize = 240;

/// What each attribute preserved content keeps counts besides its namespace
/// text (LIB-SEC-023, ADR 0041 amendment 5).
const KEPT_ATTRIBUTE_BYTES: usize = 96;

// --- 1. The type and its defaults ------------------------------------------------------

fn assert_traits<T: Copy + Send + Sync + Eq + std::hash::Hash + std::fmt::Debug>() {}

#[test]
fn lib_sec_003_limits_have_the_stated_defaults_and_setters() {
    let defaults = Limits::default();
    let values = |limits: Limits| {
        (
            limits.max_input_bytes(),
            limits.max_depth(),
            limits.max_nodes(),
            limits.max_namespace_bindings(),
        )
    };
    assert_eq!(
        values(defaults),
        (33_554_432, 256, 1_000_000, 256),
        "{ROW}: the defaults"
    );
    assert_eq!(
        [
            values(defaults.with_max_input_bytes(7)),
            values(defaults.with_max_depth(7)),
            values(defaults.with_max_nodes(7)),
            values(defaults.with_max_namespace_bindings(7)),
        ],
        [
            (7, 256, 1_000_000, 256),
            (33_554_432, 7, 1_000_000, 256),
            (33_554_432, 256, 7, 256),
            (33_554_432, 256, 1_000_000, 7),
        ],
        "{ROW}: each with_max_* sets only its own value"
    );
    assert_eq!(
        ReadOptions::default().limits(),
        Limits::default(),
        "{ROW}: ReadOptions::default() reads under the default limits"
    );
    let set = defaults
        .with_max_input_bytes(1)
        .with_max_depth(2)
        .with_max_nodes(3)
        .with_max_namespace_bindings(4);
    assert_eq!(values(set), (1, 2, 3, 4), "{ROW}: the setters chain");
    assert_eq!(
        ReadOptions::default().with_limits(set).limits(),
        set,
        "{ROW}: with_limits round-trips"
    );
    assert_eq!(
        ReadOptions::default()
            .with_limits(set)
            .with_mode(Mode::Strict)
            .limits(),
        set,
        "{ROW}: with_mode keeps the limits"
    );
    assert_eq!(
        ReadOptions::default()
            .with_mode(Mode::Strict)
            .with_limits(set)
            .mode(),
        Mode::Strict,
        "{ROW}: with_limits keeps the mode"
    );
    assert_traits::<Limits>();
    assert_traits::<Limit>();
    assert_eq!(
        [
            Limit::InputBytes.to_string(),
            Limit::Depth.to_string(),
            Limit::Nodes.to_string(),
            Limit::NamespaceBindings.to_string(),
        ],
        ["input bytes", "depth", "nodes", "namespace bindings"],
        "{ROW}: the Display of Limit"
    );
}

// --- 2. The input's size ---------------------------------------------------------------

#[test]
fn lib_sec_003_the_input_size_is_checked_first_on_the_bytes() {
    let input = package("");
    let n = input.len();
    let max = u64::try_from(n).unwrap_or(u64::MAX);
    let limits = Limits::default().with_max_input_bytes(max);
    // An input of n bytes reads under a limit of n.
    assert_reads_under("an input of n bytes", input.as_bytes(), limits);
    // One more byte, white space after the root, passes it.
    let longer = format!("{input} ");
    let error = assert_exceeded(
        "an input of n + 1 bytes",
        longer.as_bytes(),
        limits,
        (Limit::InputBytes, max, None),
        "SACM-SEC-003/input-bytes",
    );
    assert_eq!(
        counts_of(&error),
        [("size", Some(max + 1)), ("max", Some(max))],
        "{ROW}: the arguments size and max"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "the input is {} bytes long, over the size limit of {max} bytes",
            max + 1
        ),
        "{ROW}: the Display of the size refusal"
    );
    // It is checked on the bytes, before decoding: input that would be
    // refused for its encoding, as a DOCTYPE or as malformed is refused for
    // its size.
    let mut utf32 = vec![0x00, 0x00, 0xFE, 0xFF];
    utf32.extend("<r/>".chars().flat_map(|c| u32::from(c).to_be_bytes()));
    let doctype = b"<!DOCTYPE r><r/>".to_vec();
    let not_utf8 = b"<r>\xFF</r>".to_vec();
    for (what, bytes) in [
        ("a UTF-32 byte order mark", utf32),
        ("a DOCTYPE", doctype),
        ("invalid UTF-8", not_utf8),
    ] {
        let max = u64::try_from(bytes.len() - 1).unwrap_or(u64::MAX);
        assert_exceeded(
            what,
            &bytes,
            Limits::default().with_max_input_bytes(max),
            (Limit::InputBytes, max, None),
            "SACM-SEC-003/input-bytes",
        );
    }
}

// --- 3. The depth ----------------------------------------------------------------------

#[test]
fn lib_sec_003_the_depth_is_checked_before_parsing_at_the_first_element_too_deep() {
    let limits = Limits::default().with_max_depth(3);
    // The root is depth 1, the Claim 2 and its name 3.
    let claim = "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name content=\"c\"/>\
                 </argumentElement>";
    let three = package(claim);
    assert_reads_under("a depth-3 document", three.as_bytes(), limits);
    // In a wrapper, `xmi:XMI` is a level, so the name is depth 4.
    let four = format!(
        "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
         xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\n\
         <sacm:ArgumentPackage xmi:id=\"p\">{claim}</sacm:ArgumentPackage>\n</xmi:XMI>"
    );
    assert_exceeded(
        "a depth-4 document",
        four.as_bytes(),
        limits,
        (Limit::Depth, 3, Some(position_of(&four, "<name"))),
        "SACM-SEC-003/depth",
    );
    // Comments, CDATA sections, processing instructions and `>` in a value
    // add no depth: the scan lets it through to the root check.
    let hidden = b"<a b=\">\"><!-- <x><x> --><![CDATA[<y>]]><?p <z>?></a>";
    for mode in MODES {
        let error = refusal(
            "markup that adds no depth",
            hidden,
            &under(Limits::default().with_max_depth(1), mode),
        );
        assert!(
            matches!(error, ReadError::InvalidRoot { .. }),
            "{ROW}: markup that adds no depth: a {mode:?} read is not InvalidRoot: {error:?}"
        );
    }
    // Unclosed input too deep is refused for its depth before it is parsed.
    assert_exceeded(
        "<a><b><c></a>",
        b"<a><b><c></a>",
        Limits::default().with_max_depth(2),
        (Limit::Depth, 2, Some(loc(1, 7))),
        "SACM-SEC-003/depth",
    );
    // The scan stops at a DOCTYPE, which is refused as before.
    for mode in MODES {
        let error = refusal(
            "a DOCTYPE document over the depth",
            b"<!DOCTYPE r><r><s><t/></s></r>",
            &under(Limits::default().with_max_depth(1), mode),
        );
        assert!(
            matches!(error, ReadError::Doctype { .. }),
            "{ROW}: a DOCTYPE over the depth: a {mode:?} read is not Doctype: {error:?}"
        );
    }
}

/// The scan follows comments, CDATA sections, processing instructions, white
/// space around an attribute's `=` and every closed end tag, so an element
/// after them that is too deep is still refused for its depth, at its `<`,
/// before the parse (the order of `xmi::read`: the scan, then the parse).
#[test]
fn lib_sec_003_the_depth_is_checked_past_markup_spacing_and_end_tags() {
    let limits = Limits::default().with_max_depth(2);
    // Each input is well-formed, so only the scan can refuse it.
    for (what, input) in [
        (
            "an XML declaration first",
            "<?xml version=\"1.0\"?><a><b><c/></b></a>",
        ),
        ("a comment first", "<!-- x --><a><b><c/></b></a>"),
        (
            "a processing instruction first",
            "<?p x?><a><b><c/></b></a>",
        ),
        ("a CDATA section first", "<a><![CDATA[x]]><b><c/></b></a>"),
        ("white space before =", "<a d =\"1\"><b><c/></b></a>"),
        ("white space after =", "<a d= \"1\"><b><c/></b></a>"),
    ] {
        assert_exceeded(
            what,
            input.as_bytes(),
            limits,
            (Limit::Depth, 2, Some(position_of(input, "<c"))),
            "SACM-SEC-003/depth",
        );
    }
    // An end tag the parser refuses is still passed whole, `<` and all, so
    // the scan refuses the element too deep after it first.
    let what = "an element too deep after the end tag </b<>";
    let input = "<a><b></b<><b><c/></b></a>";
    assert_exceeded(
        what,
        input.as_bytes(),
        limits,
        (Limit::Depth, 2, Some(position_of(input, "<c"))),
        "SACM-SEC-003/depth",
    );
}

// --- 4. The node limit -----------------------------------------------------------------

#[test]
fn lib_sec_003_the_node_limit_is_the_parsers_and_has_no_location() {
    // The document node, the root and three comments: 5 nodes.
    let five = package("<!--1--><!--2--><!--3-->");
    let limits = Limits::default().with_max_nodes(5);
    assert_reads_under("a document of 5 nodes", five.as_bytes(), limits);
    // A processing instruction is one more.
    let six = package("<!--1--><!--2--><!--3--><?p?>");
    assert_exceeded(
        "a document of 6 nodes",
        six.as_bytes(),
        limits,
        (Limit::Nodes, 5, None),
        "SACM-SEC-003/nodes",
    );
    // `<r/>` is 2 nodes, and a text node is one more.
    for (input, nodes) in [(&b"<r/>"[..], 2), (b"<r>x</r>", 3)] {
        for mode in MODES {
            let error = refusal(
                "a document of its node limit",
                input,
                &under(Limits::default().with_max_nodes(nodes), mode),
            );
            assert!(
                matches!(error, ReadError::InvalidRoot { .. }),
                "{ROW}: {nodes} nodes under a limit of {nodes}: a {mode:?} read is not \
                 InvalidRoot: {error:?}"
            );
        }
        assert_exceeded(
            "a document of one node more than its limit",
            input,
            Limits::default().with_max_nodes(nodes - 1),
            (Limit::Nodes, nodes - 1, None),
            "SACM-SEC-003/nodes",
        );
    }
}

// --- 5. The bindings in scope ----------------------------------------------------------

#[test]
fn lib_sec_003_bindings_in_scope_count_one_per_prefix() {
    let two = Limits::default().with_max_namespace_bindings(2);
    // A root declaring `sacm` and `xmi`: 2, `xml` not counted.
    assert_reads_under("a root with sacm and xmi", package("").as_bytes(), two);
    // A child declaring `v` has 3 in scope.
    let child = package("<v:x xmlns:v=\"urn:v\"/>");
    assert_exceeded(
        "a child declaring v",
        child.as_bytes(),
        two,
        (
            Limit::NamespaceBindings,
            2,
            Some(position_of(&child, "<v:x")),
        ),
        "SACM-SEC-003/namespace-bindings",
    );
    // Redeclaring an in-scope prefix adds nothing.
    let redeclared = package(
        "<argumentElement xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmi:type=\"sacm:Claim\" xmi:id=\"c\"/>",
    );
    assert_reads_under("a redeclared prefix", redeclared.as_bytes(), two);
    let rebound = package("<x xmlns:sacm=\"urn:other\"/>");
    assert_reads_under("a prefix bound to another URI", rebound.as_bytes(), two);
    // A sibling's bindings do not count: each child has 3 in scope.
    let siblings = package("<v:x xmlns:v=\"urn:v\"/><w:x xmlns:w=\"urn:w\"/>");
    assert_reads_under(
        "two siblings declaring one each",
        siblings.as_bytes(),
        Limits::default().with_max_namespace_bindings(3),
    );
    // `xmlns=""` counts.
    let undeclared = package("<x xmlns=\"\"/>");
    assert_exceeded(
        "xmlns=\"\" on a child",
        undeclared.as_bytes(),
        two,
        (
            Limit::NamespaceBindings,
            2,
            Some(position_of(&undeclared, "<x")),
        ),
        "SACM-SEC-003/namespace-bindings",
    );
    // `xml` does not, declared or not.
    let xml = package("<x xmlns:xml=\"http://www.w3.org/XML/1998/namespace\"/>");
    assert_reads_under("xmlns:xml on a child", xml.as_bytes(), two);
}

// --- 6. Namespace copies ---------------------------------------------------------------

#[test]
fn lib_sec_003_namespace_copies_count_against_the_node_limit() {
    // `r` declares one and has 1 in scope; `x` declares one and has 2: 3
    // copies in all.
    let input = "<r xmlns:a=\"u\"><x xmlns:b=\"v\"/></r>";
    assert_exceeded(
        "3 copies under a node limit of 2",
        input.as_bytes(),
        Limits::default().with_max_nodes(2),
        (Limit::Nodes, 2, Some(position_of(input, "<x"))),
        "SACM-SEC-003/namespace-copies",
    );
    // Under a limit of 3 the copies and the 3 nodes fit: the root check
    // refuses `r`.
    for mode in MODES {
        let error = refusal(
            "3 copies under a node limit of 3",
            input.as_bytes(),
            &under(Limits::default().with_max_nodes(3), mode),
        );
        assert!(
            matches!(error, ReadError::InvalidRoot { .. }),
            "{ROW}: 3 copies under a node limit of 3: a {mode:?} read is not InvalidRoot: \
             {error:?}"
        );
    }
}

// --- 7. Kept namespace text ------------------------------------------------------------

#[test]
fn lib_sec_003_kept_namespace_text_counts_against_the_size_limit() {
    let input = ten_preserved();
    let len = input.len();
    assert_eq!(len, 269, "{ROW}: setup: the input's size");
    // Each child keeps 95 bytes of namespace text and 240 for the element,
    // as one sum at its `<` (LIB-SEC-023, `kept-content`), and then its
    // diagnostic, 20 bytes of text and 160 besides, in the one budget (ADR
    // 0041 amendments 1, 4 and 5). Under a limit of the input's size the
    // first child passes it as kept content: 95 + 240 = 335 > 269.
    let max = u64::try_from(len).unwrap_or(u64::MAX);
    let kept_per_child = KEPT_PER_CHILD + KEPT_ELEMENT_BYTES;
    let per_child = kept_per_child + TEXT_PER_CHILD + DIAGNOSTIC_BYTES;
    assert!(
        kept_per_child == 335 && kept_per_child > len && per_child == 515,
        "{ROW}: setup: the first child's kept content is where the count passes"
    );
    assert_exceeded(
        "ten preserved children under a limit of the input's size",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(max),
        (
            Limit::InputBytes,
            max,
            Some(nth_position_of(&input, "<v:x", 0)),
        ),
        "SACM-SEC-003/kept-content",
    );
    // The count is 5,150 in all: a limit of 5,150 reads it, and 5,149 passes
    // it at the tenth child's diagnostic, which is located at its `<`.
    let total = 10 * per_child;
    assert_eq!(total, 5150, "{ROW}: setup: what the ten children keep");
    let total_max = u64::try_from(total).unwrap_or(u64::MAX);
    assert_reads_under(
        "ten preserved children under a limit of what they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total_max),
    );
    assert_exceeded(
        "ten preserved children under one byte less than they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total_max - 1),
        (
            Limit::InputBytes,
            total_max - 1,
            Some(nth_position_of(&input, "<v:x", 9)),
        ),
        "SACM-SEC-003/kept-text",
    );
    // One byte less than the count up to the tenth child's kept content: it
    // passes there, as kept content.
    let namespaces_max = u64::try_from(9 * per_child + kept_per_child - 1).unwrap_or(u64::MAX);
    assert_eq!(
        namespaces_max, 4969,
        "{ROW}: setup: one byte less than the count up to the tenth child's kept content"
    );
    assert_exceeded(
        "ten preserved children under one byte less than the tenth child's kept content",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(namespaces_max),
        (
            Limit::InputBytes,
            namespaces_max,
            Some(nth_position_of(&input, "<v:x", 9)),
        ),
        "SACM-SEC-003/kept-content",
    );
    // XMI metadata counts the same (SACM23-XMI-019, slice 0073a): the same
    // ten `<v:x/>`, each held in an `<xmi:Extension>`, keep at least the
    // same namespace text and element count, and give no diagnostic. Under a
    // limit of the input's size the count passes it at a kept element's `<`;
    // under a large limit the input reads with no diagnostic.
    let holders = format!(
        "{}{}{ROOT_END}",
        v_root_start(),
        "<xmi:Extension><v:x/></xmi:Extension>".repeat(10)
    );
    let len = u64::try_from(holders.len()).unwrap_or(u64::MAX);
    assert!(
        10 * kept_per_child > holders.len(),
        "{ROW}: setup: the ten extensions keep more than the input's size"
    );
    let error = assert_exceeded_somewhere(
        "ten xmi:Extension holders under a limit of the input's size",
        holders.as_bytes(),
        Limits::default().with_max_input_bytes(len),
        "SACM-SEC-003/kept-content",
    );
    let sites: Vec<SourceLocation> = (0..10)
        .flat_map(|n| {
            [
                nth_position_of(&holders, "<xmi:Extension", n),
                nth_position_of(&holders, "<v:x", n),
            ]
        })
        .collect();
    assert!(
        error.location().is_some_and(|at| sites.contains(&at)),
        "{ROW}: ten xmi:Extension holders: the refusal is not at a kept element's `<`: {error:?}"
    );
    for mode in MODES {
        let options = under(Limits::default().with_max_input_bytes(1 << 20), mode);
        let output = read_ok(
            "ten xmi:Extension holders under 1 MiB",
            holders.as_bytes(),
            &options,
        );
        assert_eq!(
            output.diagnostics(),
            [],
            "{ROW}: ten xmi:Extension holders: a {mode:?} read gives diagnostics"
        );
    }
}

/// Asserts that `input`, read under `limits` in both modes alike, is
/// `LimitExceeded` for the input's size, with `template`, at a location the
/// caller checks, and returns the refusal.
fn assert_exceeded_somewhere(
    what: &str,
    input: &[u8],
    limits: Limits,
    template: &str,
) -> ReadError {
    let strict = refusal(what, input, &under(limits, Mode::Strict));
    let tolerant = refusal(what, input, &under(limits, Mode::Tolerant));
    assert_eq!(
        tolerant, strict,
        "{ROW}: {what}: the modes refuse differently"
    );
    assert!(
        matches!(
            strict,
            ReadError::LimitExceeded {
                limit: Limit::InputBytes,
                ..
            }
        ),
        "{ROW}: {what}: not LimitExceeded for the input's size: {strict:?}"
    );
    assert_eq!(
        (strict.code().as_str(), strict.template()),
        ("SACM-SEC-003", template),
        "{ROW}: {what}: code and template"
    );
    strict
}

#[test]
fn lib_sec_003_a_preserved_subtree_is_counted_as_it_is_kept() {
    // One preserved `<v:x>` holding ten `<v:y/>`. The `v:x` keeps the
    // binding of `v` (1 + 42 + 10) and its name's URI (42), 95 bytes, and
    // 240 for the element (LIB-SEC-023): 335; each `v:y` declares nothing
    // and keeps its name's URI, 42 bytes, and 240: 282. Each is counted at
    // its `<` as the subtree is built.
    let input = format!(
        "{}<v:x>{}</v:x>{ROOT_END}",
        v_root_start(),
        "<v:y/>".repeat(10)
    );
    let len = input.len();
    assert_eq!(len, 280, "{ROW}: setup: the input's size");
    // Under a limit of 1,463: 335 + 4 x 282 = 1,463, and 1,463 + 282 >
    // 1,463, so the count passes at the fifth `v:y`, not at `v:x`.
    let max =
        u64::try_from(95 + KEPT_ELEMENT_BYTES + 4 * (42 + KEPT_ELEMENT_BYTES)).unwrap_or(u64::MAX);
    assert_eq!(max, 1463, "{ROW}: setup: what v:x and four v:y keep");
    assert_exceeded(
        "a preserved subtree under a limit of what v:x and four v:y keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(max),
        (
            Limit::InputBytes,
            max,
            Some(nth_position_of(&input, "<v:y", 4)),
        ),
        "SACM-SEC-003/kept-content",
    );
    // The subtree keeps 95 + 10 x 42 = 515 bytes of namespace text and 11 x
    // 240 for its elements, 3,155, and its SACM-XMI-003 diagnostic at `<v:x`
    // 20 bytes of text, `v:x` (3), `ArgumentPackage` (15), `p` (1) and the
    // affected `p` (1), and 160 besides. 3,335 reads; 3,334 passes at the
    // diagnostic; 3,154 passes at the tenth `v:y`.
    let kept_content = 95 + 10 * 42 + 11 * KEPT_ELEMENT_BYTES;
    let total = u64::try_from(kept_content + 20 + DIAGNOSTIC_BYTES).unwrap_or(u64::MAX);
    assert_eq!(total, 3335, "{ROW}: setup: what the subtree keeps");
    assert_reads_under(
        "a preserved subtree under a limit of what it keeps",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total),
    );
    assert_exceeded(
        "a preserved subtree under one byte less than what it keeps",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total - 1),
        (
            Limit::InputBytes,
            total - 1,
            Some(position_of(&input, "<v:x")),
        ),
        "SACM-SEC-003/kept-text",
    );
    let content_max = u64::try_from(kept_content - 1).unwrap_or(u64::MAX);
    assert_eq!(
        content_max, 3154,
        "{ROW}: setup: one byte less than the subtree's kept content"
    );
    assert_exceeded(
        "a preserved subtree under one byte less than its kept content",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(content_max),
        (
            Limit::InputBytes,
            content_max,
            Some(nth_position_of(&input, "<v:y", 9)),
        ),
        "SACM-SEC-003/kept-content",
    );
}

#[test]
fn lib_sec_003_kept_namespace_text_counts_preserved_attributes() {
    // Ten Claims, each with the attribute `v:a="1"`, which is preserved. Each
    // attribute keeps its name's URI (42) and the binding of `v` on its
    // holder, the Claim (1 + 42 + 10): 95 bytes of namespace text, and 96
    // for the attribute (LIB-SEC-023), as one sum at its name: 191. Then its
    // SACM-XMI-003 diagnostic, at the attribute's name, keeps its text
    // arguments `attribute` (`v:a`, 3), `holder_class` (`Claim`, 5) and
    // `holder_id` (`cN`, 2) and its affected id (`cN`, 2): 12 bytes, and 160
    // besides (LIB-SEC-022). The design brief's 950 is the namespace text
    // alone; the rule as implemented adds the diagnostics' 1,720 and the
    // attributes' 960 (ADR 0041 amendments 1, 4 and 5).
    let mut body = String::new();
    for n in 0..10 {
        let _ = write!(
            body,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n}\" v:a=\"1\"/>"
        );
    }
    let input = format!("{}{body}{ROOT_END}", v_root_start());
    let kept_content = 42 + (1 + 42 + 10) + KEPT_ATTRIBUTE_BYTES;
    let diagnostic_text = 3 + 5 + 2 + 2;
    let per_claim = kept_content + diagnostic_text + DIAGNOSTIC_BYTES;
    assert_eq!(
        (kept_content, per_claim),
        (191, 363),
        "{ROW}: setup: what each attribute keeps"
    );
    let total = 10 * per_claim;
    assert_eq!(total, 3630, "{ROW}: setup: what the ten attributes keep");
    assert!(
        input.len() < 9 * per_claim,
        "{ROW}: setup: the input is smaller than the limits below"
    );
    let tenth = nth_position_of(&input, "v:a=", 9);
    assert_eq!(
        tenth,
        loc(1, 778),
        "{ROW}: setup: the tenth v:a is at line 1, column 778"
    );
    // The exact total reads, in both modes.
    let total_max = u64::try_from(total).unwrap_or(u64::MAX);
    assert_reads_under(
        "ten preserved attributes under a limit of what they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total_max),
    );
    // One byte less passes at the tenth attribute's diagnostic, at its name.
    assert_exceeded(
        "ten preserved attributes under one byte less than they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total_max - 1),
        (Limit::InputBytes, total_max - 1, Some(tenth)),
        "SACM-SEC-003/kept-text",
    );
    // One byte less than the count up to the tenth attribute's kept content
    // passes at its name, as kept content.
    let content_max = u64::try_from(9 * per_claim + kept_content - 1).unwrap_or(u64::MAX);
    assert_eq!(
        content_max, 3457,
        "{ROW}: setup: one byte less than the count up to the tenth attribute's kept content"
    );
    assert_exceeded(
        "ten preserved attributes under one byte less than the tenth one's kept content",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(content_max),
        (Limit::InputBytes, content_max, Some(tenth)),
        "SACM-SEC-003/kept-content",
    );
}

// --- 7b. Diagnostic text ---------------------------------------------------------------

/// The URI of [`sacm_like_roots`]: `urn:example:sacm:` and 1,000 `a`, 1,017
/// bytes, a SACM-like namespace.
fn long_sacm_like_uri() -> String {
    format!("urn:example:sacm:{}", "a".repeat(1000))
}

/// An `xmi:XMI` that binds `p` to [`long_sacm_like_uri`] and holds the 100
/// roots `<p:ArgumentPackage xmi:id="aN"/>`, N from 1 to 100.
fn sacm_like_roots() -> String {
    let mut input = format!(
        "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:p=\"{}\">",
        long_sacm_like_uri()
    );
    for n in 1..=100 {
        let _ = write!(input, "<p:ArgumentPackage xmi:id=\"a{n}\"/>");
    }
    input.push_str("</xmi:XMI>");
    input
}

/// The text the SACM-XMI-002 Warning of the root `aN` keeps: its text
/// arguments `class` (`ArgumentPackage`, 15), `id` (`aN`) and `namespace`
/// (1,017), and its affected id `aN`, and the 160 bytes of the Warning
/// itself.
fn root_warning_text(n: usize) -> usize {
    let id = format!("a{n}").len();
    15 + id + 1017 + id + DIAGNOSTIC_BYTES
}

#[test]
fn lib_sec_003_root_namespace_warnings_count_against_the_size_limit() {
    let input = sacm_like_roots();
    let len = input.len();
    assert_eq!(
        (long_sacm_like_uri().len(), len),
        (1017, 4388),
        "{ROW}: setup: the URI's and the input's size"
    );
    let tolerant = |max: usize| {
        under(
            Limits::default()
                .with_max_input_bytes(u64::try_from(max).unwrap_or(u64::MAX))
                .with_max_namespace_uri_bytes(u64::MAX),
            Mode::Tolerant,
        )
    };
    // Each of a1 to a9 keeps 15 + 2 + 1017 + 2 + 160 = 1,196 bytes. Under a
    // limit of the input's size, 3 x 1,196 = 3,588 <= 4,388 and 4 x 1,196 =
    // 4,784 > 4,388: the count passes at the fourth root, a4.
    let mut kept = 0;
    let passing = (1..=100)
        .position(|n| {
            kept += root_warning_text(n);
            kept > len
        })
        .unwrap_or_else(|| panic!("{ROW}: setup: the count never passes the input's size"));
    assert_eq!(passing, 3, "{ROW}: setup: the root where the count passes");
    let max = u64::try_from(len).unwrap_or(u64::MAX);
    let error = refusal(
        "100 SACM-like roots under the input's size",
        input.as_bytes(),
        &tolerant(len),
    );
    assert!(
        matches!(
            error,
            ReadError::LimitExceeded { limit: Limit::InputBytes, max: m, .. } if m == max
        ),
        "{ROW}: 100 SACM-like roots: not LimitExceeded {{ InputBytes, {max} }}: {error:?}"
    );
    assert_eq!(
        (error.code().as_str(), error.template(), error.location()),
        (
            "SACM-SEC-003",
            "SACM-SEC-003/kept-text",
            Some(nth_position_of(&input, "<p:ArgumentPackage", passing))
        ),
        "{ROW}: 100 SACM-like roots: the code, template and location"
    );
    assert_eq!(
        counts_of(&error),
        [("max", Some(max))],
        "{ROW}: 100 SACM-like roots: the argument max"
    );
    // In all they keep 100 x 1,032 + 2 x (9 x 2 + 90 x 3 + 4) + 100 x 160 =
    // 119,784 bytes: that limit reads, with 100 Warnings, and one byte less
    // passes at the hundredth root.
    let total: usize = (1..=100).map(root_warning_text).sum();
    assert_eq!(total, 119_784, "{ROW}: setup: what the 100 Warnings keep");
    let output = read_ok(
        "100 SACM-like roots under what they keep",
        input.as_bytes(),
        &tolerant(total),
    );
    let warnings: Vec<(&str, Severity)> = output
        .diagnostics()
        .iter()
        .map(|found| (found.template(), found.severity()))
        .collect();
    assert_eq!(
        warnings,
        vec![("SACM-XMI-002/sacm-like", Severity::Warning); 100],
        "{ROW}: 100 SACM-like roots do not read with 100 SACM-XMI-002 Warnings"
    );
    let error = refusal(
        "100 SACM-like roots under one byte less than what they keep",
        input.as_bytes(),
        &tolerant(total - 1),
    );
    assert_eq!(
        (error.template(), error.location()),
        (
            "SACM-SEC-003/kept-text",
            Some(nth_position_of(&input, "<p:ArgumentPackage", 99))
        ),
        "{ROW}: 100 SACM-like roots under one byte less: the template and location"
    );
}

#[test]
fn lib_sec_003_diagnostic_text_counts_against_the_size_limit() {
    // A root whose `xmi:id` is 10,000 characters, holding 100 preserved
    // `<x/>`. Each `x` keeps no namespace text (it is in no namespace, and
    // the root binds only `sacm` and `xmi`, to SACM 2.3 and XMI 2.5.1) and
    // counts 240 for the element (LIB-SEC-023), and its SACM-XMI-003
    // diagnostic keeps its text arguments `element` (`x`, 1), `holder_class`
    // (`ArgumentPackage`, 15) and `holder_id` (10,000), and its affected id
    // (10,000): 20,016 bytes, and 160 besides.
    let id = "a".repeat(10_000);
    let input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"{id}\">{}{ROOT_END}",
        "<x/>".repeat(100)
    );
    let len = input.len();
    assert_eq!(len, 10_555, "{ROW}: setup: the input's size");
    let per_diagnostic = 1 + 15 + 10_000 + 10_000 + DIAGNOSTIC_BYTES;
    let per_child = KEPT_ELEMENT_BYTES + per_diagnostic;
    // Under a limit of the input's size, the first `x`'s diagnostic passes
    // it: 240 <= 10,555 < 20,416.
    assert!(
        KEPT_ELEMENT_BYTES <= len && per_child > len,
        "{ROW}: setup: the first child's diagnostic passes the limit"
    );
    let max = u64::try_from(len).unwrap_or(u64::MAX);
    let error = assert_exceeded(
        "100 preserved children of a long id under the input's size",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(max),
        (Limit::InputBytes, max, Some(position_of(&input, "<x"))),
        "SACM-SEC-003/kept-text",
    );
    assert_eq!(
        error.to_string(),
        format!(
            "the namespace text and diagnostics that the read keeps come to more than the size \
             limit of {max} bytes at line 1, column {}",
            input.find("<x").map_or(0, |at| at + 1)
        ),
        "{ROW}: the Display of the kept-text refusal"
    );
    // 100 x 20,416 = 2,041,600 reads; one byte less passes at the hundredth
    // `x`'s diagnostic.
    let total = u64::try_from(100 * per_child).unwrap_or(u64::MAX);
    assert_eq!(
        total, 2_041_600,
        "{ROW}: setup: what the 100 children and their diagnostics keep"
    );
    assert_reads_under(
        "100 preserved children of a long id under what they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total),
    );
    assert_exceeded(
        "100 preserved children of a long id under one byte less than they keep",
        input.as_bytes(),
        Limits::default().with_max_input_bytes(total - 1),
        (
            Limit::InputBytes,
            total - 1,
            Some(nth_position_of(&input, "<x", 99)),
        ),
        "SACM-SEC-003/kept-text",
    );
}

/// How long the read of [`lib_sec_003_a_breach_stops_the_read`] may take:
/// one that stops at the breach takes well under a second, and one that goes
/// on building every later diagnostic takes minutes (the pattern of
/// `xmi_read.rs`).
const DEADLINE: Duration = Duration::from_secs(5);

#[test]
fn lib_sec_003_a_breach_stops_the_read() {
    // An `xmi:XMI` that binds `p` to `urn:example:sacm:` and 4,000,000 `a`,
    // 4,000,017 bytes, holding 20,000 SACM-like roots. Each root's
    // SACM-XMI-002 Warning keeps about 4,000,036 bytes of text and counts
    // 160 besides, about 4,000,196, so the budget passes the default size
    // limit at the ninth root: 8 x 4,000,196 = 32,001,568 <= 33,554,432 <
    // 36,001,764. The read stops there, and builds none of the 19,991
    // Warnings after it.
    let uri = format!("urn:example:sacm:{}", "a".repeat(4_000_000));
    let mut input =
        format!("<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:p=\"{uri}\">");
    for n in 1..=20_000 {
        let _ = write!(input, "<p:ArgumentPackage xmi:id=\"a{n}\"/>");
    }
    input.push_str("</xmi:XMI>");
    let ninth = nth_position_of(&input, "<p:ArgumentPackage", 8);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        // The receiver is gone only after the deadline has already failed the test.
        let options = under(
            Limits::default().with_max_namespace_uri_bytes(u64::MAX),
            Mode::Tolerant,
        );
        let _ = sender.send(xmi::read(input.as_bytes(), &options));
    });
    let result = match receiver.recv_timeout(DEADLINE) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: 20,000 SACM-like roots: the read did not stop within {DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => {
            panic!("{ROW}: 20,000 SACM-like roots: the read panicked")
        }
    };
    let error = match result {
        Ok(output) => panic!(
            "{ROW}: 20,000 SACM-like roots: the read returns a document, with {} diagnostics",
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
        "{ROW}: 20,000 SACM-like roots: not LimitExceeded {{ InputBytes, 33,554,432 }}: \
         {error:?}"
    );
    assert_eq!(
        (error.template(), error.location()),
        ("SACM-SEC-003/kept-text", Some(ninth)),
        "{ROW}: 20,000 SACM-like roots: the template and location"
    );
}

// --- 8. The parser's namespace capacity ------------------------------------------------

/// A root `r` with 65,536 children, each declaring a distinct `pN`.
fn many_prefixes() -> Vec<u8> {
    let mut input = String::from("<r>");
    for n in 0..65_536 {
        let _ = write!(input, "<x xmlns:p{n}=\"u\"/>");
    }
    input.push_str("</r>");
    input.into_bytes()
}

#[test]
fn lib_sec_003_65536_namespace_prefixes_are_sacm_sec_002_without_a_location() {
    let input = many_prefixes();
    let strict = refusal("65,536 prefixes", &input, &options(Mode::Strict));
    let tolerant = refusal("65,536 prefixes", &input, &options(Mode::Tolerant));
    assert!(
        tolerant == strict,
        "{ROW}: 65,536 prefixes: the modes refuse differently"
    );
    assert!(
        matches!(strict, ReadError::Unsupported { .. }),
        "{ROW}: 65,536 prefixes are not Unsupported: {strict:?}"
    );
    assert_eq!(
        (strict.code().as_str(), strict.template(), strict.location()),
        ("SACM-SEC-002", "SACM-SEC-002/namespaces", None),
        "{ROW}: 65,536 prefixes: the code, template and location"
    );
}

// --- 9. Both modes ---------------------------------------------------------------------

#[test]
fn lib_sec_003_a_breach_is_the_same_in_both_modes() {
    let preserved = ten_preserved();
    let ten_max = u64::try_from(preserved.len()).unwrap_or(u64::MAX);
    let cases: Vec<(&str, Vec<u8>, Limits)> = vec![
        (
            "the input's size",
            format!("{} ", package("")).into_bytes(),
            Limits::default().with_max_input_bytes(10),
        ),
        (
            "the depth",
            b"<a><b><c></a>".to_vec(),
            Limits::default().with_max_depth(2),
        ),
        (
            "the nodes",
            package("<!--1--><!--2-->").into_bytes(),
            Limits::default().with_max_nodes(3),
        ),
        (
            "the bindings in scope",
            package("<v:x xmlns:v=\"urn:v\"/>").into_bytes(),
            Limits::default().with_max_namespace_bindings(2),
        ),
        (
            "the namespace copies",
            b"<r xmlns:a=\"u\"><x xmlns:b=\"v\"/></r>".to_vec(),
            Limits::default().with_max_nodes(2),
        ),
        (
            "the read budget",
            preserved.into_bytes(),
            Limits::default().with_max_input_bytes(ten_max),
        ),
    ];
    for (what, input, limits) in cases {
        let strict = refusal(what, &input, &under(limits, Mode::Strict));
        let tolerant = refusal(what, &input, &under(limits, Mode::Tolerant));
        assert!(
            matches!(strict, ReadError::LimitExceeded { .. }),
            "{ROW}: {what}: not LimitExceeded: {strict:?}"
        );
        assert_eq!(
            tolerant, strict,
            "{ROW}: {what}: a tolerant read refuses it otherwise than a strict one"
        );
    }
}

// --- 10. The default edges -------------------------------------------------------------

#[test]
fn lib_sec_003_the_default_edges() {
    // 32 MiB + 1 bytes of white space.
    let spaces = vec![b' '; DEFAULT_INPUT_BYTES + 1];
    assert_sec_003_at_the_defaults(
        "32 MiB + 1 bytes",
        &spaces,
        "SACM-SEC-003/input-bytes",
        None,
    );
    drop(spaces);
    // Depth 256 reads; 257 does not, at the 257th element.
    let deep = chain(DEFAULT_DEPTH - 1);
    for mode in MODES {
        read_ok("a depth-256 chain", deep.as_bytes(), &options(mode));
    }
    let deeper = chain(DEFAULT_DEPTH);
    assert_sec_003_at_the_defaults(
        "a depth-257 chain",
        deeper.as_bytes(),
        "SACM-SEC-003/depth",
        Some(nth_position_of(&deeper, "<v:x", DEFAULT_DEPTH - 1)),
    );
    // 256 bindings in scope read; 257 do not, at the root.
    let bindings = root_with_bindings(DEFAULT_BINDINGS - 2);
    for mode in MODES {
        read_ok("256 bindings in scope", bindings.as_bytes(), &options(mode));
    }
    let more = root_with_bindings(DEFAULT_BINDINGS - 1);
    assert_sec_003_at_the_defaults(
        "257 bindings in scope",
        more.as_bytes(),
        "SACM-SEC-003/namespace-bindings",
        Some(loc(1, 1)),
    );
}

// --- 12. The output bound of write -----------------------------------------------------

/// The bound of `write`'s docs, "# Output size": `(2·D + 48)·B + 6·M + 8192`.
fn bound(depth: usize, input: usize, kept: usize) -> usize {
    (2 * depth + 48) * input + 6 * kept + 8192
}

/// A chain of `AssuranceCasePackage`s `depth` deep in all: the root, nested
/// packages down to depth `depth - 3`, then an ArgumentPackage, Claims and
/// their names.
fn package_chain(depth: usize) -> String {
    let nested = depth - 4;
    let mut input = format!("<sacm:AssuranceCasePackage{NS} xmi:id=\"a0\">");
    for n in 1..=nested {
        let _ = write!(
            input,
            "<assuranceCasePackage xmi:type=\"sacm:AssuranceCasePackage\" xmi:id=\"a{n}\">"
        );
    }
    input.push_str("<argumentPackage xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"ap\">");
    for n in 0..10 {
        let _ = write!(
            input,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n}\"><name content=\"c{n}\"/>\
             </argumentElement>"
        );
    }
    input.push_str("</argumentPackage>");
    input.push_str(&"</assuranceCasePackage>".repeat(nested));
    input.push_str("</sacm:AssuranceCasePackage>");
    input
}

/// 200 `TaggedValue`s of an `ArgumentPackage` in the C++ shape `key=""`, which
/// a tolerant read reads as the standard form, and what they keep against the
/// size limit: each SACM-XMI-012 Warning's text, `TaggedValue`, its id and the
/// affected id, and the 160 bytes of the diagnostic.
fn tagged_values() -> (String, usize) {
    let mut body = String::from("<name content=\"P\"/>");
    let mut kept = 0;
    for n in 0..200 {
        let id = format!("t{n}");
        kept += "TaggedValue".len() + 2 * id.len() + DIAGNOSTIC_BYTES;
        let _ = write!(body, "<taggedValue xmi:id=\"{id}\" key=\"\"/>");
    }
    (package(&body), kept)
}

/// Claims whose names are full of `&` and `"`, in CDATA sections of the
/// element form and in single-quoted values.
fn escaped_names() -> String {
    let mut body = String::new();
    for n in 0..100 {
        let _ = write!(
            body,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n}\">\
             <name><content><![CDATA[&\"&\"&\"&\"&\"&\"]]></content></name></argumentElement>\
             <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"d{n}\">\
             <name content='\"\"\"\"&amp;&amp;'/></argumentElement>"
        );
    }
    package(&body)
}

/// 1,000 preserved `<v0:x/>` under 200 bindings in scope, and what they keep
/// against the size limit: each keeps the 198 bindings that are not `sacm`
/// and `xmi` (`prefix + URI + 10` each) and its name's URI, 240 for the
/// element (LIB-SEC-023), and the text of its SACM-XMI-003 diagnostic:
/// `v0:x`, `ArgumentPackage`, `p` and the affected `p`, and the 160 bytes of
/// the diagnostic.
fn preserved_under_bindings() -> (String, usize) {
    let mut start = format!("<sacm:ArgumentPackage{NS}");
    let mut per_child = 0;
    for n in 0..198 {
        let prefix = format!("v{n}");
        let uri = format!("urn:v{n}");
        per_child += prefix.len() + uri.len() + 10;
        let _ = write!(start, " xmlns:{prefix}=\"{uri}\"");
    }
    per_child += "urn:v0".len();
    per_child += "v0:x".len() + "ArgumentPackage".len() + 2 * "p".len();
    per_child += DIAGNOSTIC_BYTES;
    per_child += KEPT_ELEMENT_BYTES;
    assert_eq!(
        1000 * per_child,
        4_563_000,
        "{ROW}: setup: what 1,000 preserved elements under 200 bindings keep"
    );
    start.push_str(" xmi:id=\"p\">");
    let input = format!("{start}{}{ROOT_END}", "<v0:x/>".repeat(1000));
    (input, 1000 * per_child)
}

/// `count` flat root `AssuranceCasePackage`s under `xmi:XMI`, each but the
/// last holding a same-file proxy of the next (SACM23-XMI-030): as resolved,
/// root `n` (from 1) is at depth `n + 1` and its name at `n + 2`.
fn flat_proxy_chain(count: usize) -> String {
    let mut input = format!("<xmi:XMI{NS}>");
    for n in 1..=count {
        let _ = write!(
            input,
            "<sacm:AssuranceCasePackage xmi:id=\"a{n}\"><name content=\"a{n}\"/>"
        );
        if n < count {
            let _ = write!(input, "<assuranceCasePackage xmi:idref=\"a{}\"/>", n + 1);
        }
        input.push_str("</sacm:AssuranceCasePackage>");
    }
    input.push_str("</xmi:XMI>");
    input
}

#[test]
fn lib_sec_003_write_stays_within_the_documented_bound() {
    const D: usize = 64;
    let (preserved, kept) = preserved_under_bindings();
    let (tagged, tagged_kept) = tagged_values();
    // One root more than the depth admits is refused, so no flat chain is
    // written nested deeper than D: the depth is counted as resolved.
    let longer = flat_proxy_chain(D - 1);
    assert_exceeded(
        "a flat proxy chain of 63 roots under depth 64",
        longer.as_bytes(),
        Limits::default().with_max_depth(64),
        (
            Limit::Depth,
            64,
            Some(position_of(&longer, "<name content=\"a63\"/>")),
        ),
        "SACM-SEC-003/depth",
    );
    let inputs = [
        (
            "the longest flat proxy chain depth 64 admits",
            flat_proxy_chain(D - 2),
            0,
        ),
        (
            "a chain of AssuranceCasePackages 64 deep",
            package_chain(D),
            0,
        ),
        (
            "TaggedValues in the C++ key=\"\" shape",
            tagged,
            tagged_kept,
        ),
        ("names full of & and \"", escaped_names(), 0),
        (
            "1,000 preserved elements under 200 bindings",
            preserved,
            kept,
        ),
    ];
    for (what, input, kept) in inputs {
        let b = input.len();
        let m = b.max(kept);
        let limits = Limits::default()
            .with_max_depth(u64::try_from(D).unwrap_or(u64::MAX))
            .with_max_input_bytes(u64::try_from(m).unwrap_or(u64::MAX));
        let document =
            read_ok(what, input.as_bytes(), &under(limits, Mode::Tolerant)).into_document();
        let limit = bound(D, b, m);
        let mut wrote = 0;
        for mode in MODES {
            // A strict write may refuse (preserved content); the bound is for
            // what is written.
            if let Ok(written) = xmi::write(&document, &WriteOptions::default().with_mode(mode)) {
                wrote += 1;
                assert!(
                    written.len() <= limit,
                    "{ROW}: {what}: a {mode:?} write of {b} input bytes under depth {D} and \
                     size {m} writes {} bytes, more than the bound {limit}",
                    written.len()
                );
            }
        }
        assert!(wrote > 0, "{ROW}: {what}: no write mode writes it");
    }
}
