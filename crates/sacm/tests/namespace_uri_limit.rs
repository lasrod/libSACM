//! The limit on the length of a namespace URI (LIB-SEC-033; ADR 0041 amendment 7).
//!
//! roxmltree compares the whole namespace URIs of two attributes of one element
//! that have the same local name, so the time per attribute grows with the length
//! of the URIs. `Limits::with_max_namespace_uri_bytes` bounds the bytes of each
//! `xmlns` and `xmlns:p` value, as written between its quotes, by default 512, in
//! both modes.
//!
//! - **The scan before parsing** checks it last at each start tag, after the
//!   depth, the bindings, the copies and the attributes, and refuses with
//!   `ReadError::LimitExceeded` (SACM-SEC-003, `Limit::NamespaceUriBytes`,
//!   template `SACM-SEC-003/namespace-uri-bytes`) at the `<` of the tag.
//! - **The written form** is checked alike (LIB-COMPAT-024): a write escapes a
//!   URI, and declares SACM 2.3's, which can be longer than the one read.

use std::fmt::Write as _;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::compare::semantic_compare;
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-SEC-033";

const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

/// The default limit.
const DEFAULT: u64 = 512;

/// The template of the refusal.
const TEMPLATE: &str = "SACM-SEC-003/namespace-uri-bytes";

const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";
const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";

/// How long the reads of near-equal URIs, both modes at once, may take: a guard
/// against a comparison that is not bounded, not a measure of speed.
const DEADLINE: Duration = Duration::from_secs(60);

// --- Helpers ---------------------------------------------------------------------------

/// The default limits but the URI length, which is `max`.
fn uri_bytes(max: u64) -> Limits {
    Limits::default().with_max_namespace_uri_bytes(max)
}

fn under(limits: Limits, mode: Mode) -> ReadOptions {
    ReadOptions::default().with_mode(mode).with_limits(limits)
}

fn read_ok(what: &str, input: &[u8], options: &ReadOptions) -> ReadOutput {
    match xmi::read(input, options) {
        Ok(output) => output,
        Err(error) => panic!("{ROW}: {what}: the read refuses it: {error:?} ({error})"),
    }
}

fn refusal(what: &str, input: &[u8], options: &ReadOptions) -> ReadError {
    match xmi::read(input, options) {
        Ok(output) => panic!(
            "{ROW}: {what}: the read returns a document, with {} diagnostics",
            output.diagnostics().len()
        ),
        Err(error) => error,
    }
}

/// The refusal of `input` under `limits`, which must be the same in both modes.
fn refused_alike(what: &str, input: &[u8], limits: Limits) -> ReadError {
    let [strict, tolerant] = MODES.map(|mode| refusal(what, input, &under(limits, mode)));
    assert_eq!(
        tolerant, strict,
        "{ROW}: {what}: the modes refuse differently"
    );
    strict
}

/// The line and column of a refusal.
fn place(error: &ReadError) -> Option<(u32, u32)> {
    error.location().map(|at| (at.line(), at.column()))
}

/// Asserts that `error` is this limit's refusal at `max`, located at `at`.
fn assert_uri_refusal(what: &str, error: &ReadError, max: u64, at: (u32, u32)) {
    let limit = match error {
        ReadError::LimitExceeded { limit, max, .. } => Some((*limit, *max)),
        _ => None,
    };
    assert_eq!(
        (limit, error.code().as_str(), error.template(), place(error)),
        (
            Some((Limit::NamespaceUriBytes, max)),
            "SACM-SEC-003",
            TEMPLATE,
            Some(at)
        ),
        "{ROW}: {what}: the limit, code, template and location: {error:?} ({error})"
    );
    let arguments: Vec<_> = error
        .arguments()
        .iter()
        .map(|argument| (argument.name(), argument.value().as_count()))
        .collect();
    assert_eq!(
        arguments,
        [("max", Some(max))],
        "{ROW}: {what}: the arguments"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "an element declares a namespace URI longer than the limit of {max} bytes at line {}, \
             column {}",
            at.0, at.1
        ),
        "{ROW}: {what}: the Display"
    );
}

/// Asserts that `input` passes the limit `max`, in both modes, and is refused
/// afterwards with `template` at `at`, when given.
fn assert_passes_to(what: &str, input: &[u8], max: u64, template: &str, at: Option<(u32, u32)>) {
    let what = format!("{what}, limit {max}");
    let error = refused_alike(&what, input, uri_bytes(max));
    assert_eq!(
        error.template(),
        template,
        "{ROW}: {what}: another refusal: {error:?} ({error})"
    );
    if at.is_some() {
        assert_eq!(place(&error), at, "{ROW}: {what}: the location ({error})");
    }
}

/// `text` as UTF-16 with a byte order mark, little-endian.
fn utf16(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

// --- 1. The limit, its default, its setter and its names -------------------------------

#[test]
fn lib_sec_033_the_limit_has_its_default_setter_and_names() {
    let defaults = Limits::default();
    assert_eq!(
        defaults.max_namespace_uri_bytes(),
        DEFAULT,
        "{ROW}: the default"
    );
    let others = |limits: Limits| {
        (
            limits.max_input_bytes(),
            limits.max_depth(),
            limits.max_nodes(),
            limits.max_namespace_bindings(),
            limits.max_attributes(),
        )
    };
    let seven = defaults.with_max_namespace_uri_bytes(7);
    assert_eq!(
        (seven.max_namespace_uri_bytes(), others(seven)),
        (7, (33_554_432, 256, 1_000_000, 256, 256)),
        "{ROW}: with_max_namespace_uri_bytes sets only its own value"
    );
    assert_eq!(
        [
            defaults.with_max_input_bytes(7),
            defaults.with_max_depth(7),
            defaults.with_max_nodes(7),
            defaults.with_max_namespace_bindings(7),
            defaults.with_max_attributes(7),
        ]
        .map(|limits| limits.max_namespace_uri_bytes()),
        [DEFAULT; 5],
        "{ROW}: each other with_max_* leaves the URI limit"
    );
    assert_eq!(
        ReadOptions::default()
            .with_limits(seven)
            .limits()
            .max_namespace_uri_bytes(),
        7,
        "{ROW}: with_limits round-trips the URI limit"
    );
    assert_eq!(
        Limit::NamespaceUriBytes.to_string(),
        "namespace URI bytes",
        "{ROW}: the Display of the limit"
    );
    #[cfg(feature = "serde")]
    assert_json_shape();
}

/// The JSON of the limit, and of G1's refusal, both ways.
#[cfg(feature = "serde")]
fn assert_json_shape() {
    let json = serde_json::to_string(&Limit::NamespaceUriBytes).ok();
    assert_eq!(
        json.as_deref(),
        Some("\"namespaceUriBytes\""),
        "{ROW}: the limit as JSON"
    );
    assert_eq!(
        serde_json::from_str::<Limit>("\"namespaceUriBytes\"").ok(),
        Some(Limit::NamespaceUriBytes),
        "{ROW}: the limit from JSON"
    );
    let error = refused_alike("G1 as JSON", b"<r xmlns:a=\"urn:1234\"/>", uri_bytes(7));
    let value = serde_json::to_value(&error)
        .unwrap_or_else(|failure| panic!("{ROW}: the refusal does not serialize: {failure}"));
    for (key, expected) in [
        ("code", serde_json::json!("SACM-SEC-003")),
        ("template", serde_json::json!(TEMPLATE)),
        ("arguments", serde_json::json!({ "max": 7 })),
        ("limit", serde_json::json!("namespaceUriBytes")),
        ("max", serde_json::json!(7)),
        ("location", serde_json::json!({ "line": 1, "column": 1 })),
    ] {
        assert_eq!(
            value.get(key),
            Some(&expected),
            "{ROW}: the key {key:?} of the refusal as JSON: {value}"
        );
    }
    assert_eq!(
        serde_json::from_value::<ReadError>(value).ok(),
        Some(error),
        "{ROW}: the refusal read back from JSON"
    );
}

// --- 2. What is measured ---------------------------------------------------------------

/// G1 to G6 of the design: each passes at its raw length, where another refusal
/// follows, and is refused at its start tag one byte under.
#[test]
fn lib_sec_033_a_uri_over_the_limit_is_refused_at_its_start_tag() {
    const NO_PACKAGE: &str = "SACM-XMI-001/not-a-package";
    let xml = "<r xmlns:xml=\"http://www.w3.org/XML/1998/namespace\"/>";
    let two_bytes = "<r xmlns:a=\"urn:\u{e9}\"/>";
    for (what, input, length, at) in [
        ("G1, a prefix", "<r xmlns:a=\"urn:1234\"/>", 8, (1, 1)),
        (
            "G2, the default namespace",
            "<r xmlns='urn:1234'/>",
            8,
            (1, 1),
        ),
        (
            // The value has 7 bytes: `urn:&A<`.
            "G3, references inside a child",
            "<r>\n  <x xmlns:a=\"urn:&amp;&#x41;&lt;\"/></r>",
            19,
            (2, 3),
        ),
        ("G4, a two-byte character", two_bytes, 6, (1, 1)),
        ("G5, xmlns:xml", xml, 36, (1, 1)),
        (
            "white space around the =",
            "<r xmlns:a \n = \n 'urn:1234'/>",
            8,
            (1, 1),
        ),
        (
            "the longest of three, in the middle",
            "<r xmlns:a=\"u\" xmlns:b=\"urn:1234\" xmlns:c=\"v\"/>",
            8,
            (1, 1),
        ),
    ] {
        assert_passes_to(what, input.as_bytes(), length, NO_PACKAGE, None);
        let error = refused_alike(what, input.as_bytes(), uri_bytes(length - 1));
        assert_uri_refusal(what, &error, length - 1, at);
    }
    // UTF-16 input is measured in the UTF-8 bytes it is decoded to.
    let what = "G4 as UTF-16";
    let encoded = utf16(two_bytes);
    assert_passes_to(what, &encoded, 6, NO_PACKAGE, None);
    let error = refused_alike(what, &encoded, uri_bytes(5));
    assert_uri_refusal(what, &error, 5, (1, 1));
    // A repeated declaration is measured too, though the parser refuses it.
    let what = "G6, a repeated declaration";
    let repeated = b"<r xmlns:a=\"u\" xmlns:a=\"uv\"/>";
    assert_passes_to(
        what,
        repeated,
        2,
        "SACM-XML-001/duplicate-prefix",
        Some((1, 16)),
    );
    let error = refused_alike(what, repeated, uri_bytes(1));
    assert_uri_refusal(what, &error, 1, (1, 1));
}

// --- 3. When it is checked -------------------------------------------------------------

#[test]
fn lib_sec_033_the_limit_is_checked_last_at_a_start_tag_and_before_the_parse() {
    // `c`, at column 16, passes every limit at once: depth 2, 2 bindings in
    // scope, 3 copies, 2 attributes and a URI of 2 bytes.
    let what = "a start tag over every limit";
    let input = b"<a xmlns:b=\"u\"><c xmlns:d=\"vw\" e=\"1\" f=\"2\"/></a>";
    let limits = uri_bytes(1)
        .with_max_depth(1)
        .with_max_namespace_bindings(1)
        .with_max_nodes(2)
        .with_max_attributes(1);
    let template = |limits: Limits| refused_alike(what, input, limits).template();
    assert_eq!(
        refused_alike(what, input, limits.with_max_input_bytes(10)).template(),
        "SACM-SEC-003/input-bytes",
        "{ROW}: the size wins"
    );
    assert_eq!(
        template(limits),
        "SACM-SEC-003/depth",
        "{ROW}: the depth wins"
    );
    let limits = limits.with_max_depth(2);
    assert_eq!(
        template(limits),
        "SACM-SEC-003/namespace-bindings",
        "{ROW}: the bindings win"
    );
    let limits = limits.with_max_namespace_bindings(2);
    assert_eq!(
        template(limits),
        "SACM-SEC-003/namespace-copies",
        "{ROW}: the copies win"
    );
    let limits = limits.with_max_nodes(3);
    assert_eq!(
        template(limits),
        "SACM-SEC-003/attributes",
        "{ROW}: the attributes win"
    );
    let limits = limits.with_max_attributes(2);
    assert_uri_refusal(what, &refused_alike(what, input, limits), 1, (1, 16));

    // G7: an attribute's value is not measured, nor is that of `p:xmlns`.
    assert_passes_to(
        "G7, a long attribute value",
        b"<r a=\"0123456789\"/>",
        1,
        "SACM-XMI-001/not-a-package",
        None,
    );
    assert_passes_to(
        "an attribute named p:xmlns",
        b"<r xmlns:p=\"u\" p:xmlns=\"vwx\"/>",
        1,
        "SACM-SEC-002/xmlns-attribute",
        None,
    );
    // G8: the scan stops at a DOCTYPE, so its refusal wins.
    assert_passes_to(
        "G8, a DOCTYPE before it",
        b"<!DOCTYPE r><r xmlns:a=\"uv\"/>",
        1,
        "SACM-SEC-001/doctype",
        Some((1, 1)),
    );
    // G9: it wins over the malformed part after it.
    let what = "G9, malformed after it";
    let error = refused_alike(what, b"<r xmlns:a=\"uv\"><x></r>", uri_bytes(1));
    assert_uri_refusal(what, &error, 1, (1, 1));
    // It is checked before the parse, which finds more nodes than the limit.
    let what = "more nodes than the limit after it";
    let error = refused_alike(
        what,
        b"<r xmlns:a=\"uv\"><x/><x/></r>",
        uri_bytes(1).with_max_nodes(2),
    );
    assert_uri_refusal(what, &error, 1, (1, 1));
}

// --- 4. The written form ---------------------------------------------------------------

/// Asserts that the tolerant write of `output` reads back `==` with `options`,
/// and returns it.
fn assert_reads_back(what: &str, output: &ReadOutput, options: &ReadOptions) -> String {
    let tolerant = WriteOptions::default().with_mode(Mode::Tolerant);
    let text = xmi::write(output.document(), &tolerant)
        .unwrap_or_else(|error| panic!("{ROW}: {what}: the write refuses: {error}"));
    let again = read_ok(&format!("{what}, written"), text.as_bytes(), options);
    assert!(
        again.document() == output.document(),
        "{ROW}: {what}: the write reads back as another document: {:?}\n{text}",
        semantic_compare(output.document(), again.document())
    );
    text
}

#[test]
fn lib_sec_033_a_uri_written_longer_than_it_was_read_is_refused_at_its_element() {
    // G10: 10 raw bytes in single quotes, written as 40 with `&quot;`.
    let what = "G10, a URI of quotes";
    let input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\">\n  \
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\" xmlns:v='urn:\"\"\"\"\"\"' \
         v:a=\"1\"/></sacm:ArgumentPackage>"
    );
    for mode in MODES {
        let options = under(uri_bytes(40), mode);
        let output = read_ok(what, input.as_bytes(), &options);
        let text = assert_reads_back(what, &output, &options);
        let written = format!("xmlns:v=\"urn:{}\"", "&quot;".repeat(6));
        assert!(
            text.contains(&written),
            "{ROW}: {what}: setup: the write does not hold {written}:\n{text}"
        );
    }
    for max in [39, 37] {
        let error = refused_alike(what, input.as_bytes(), uri_bytes(max));
        assert_uri_refusal(what, &error, max, (2, 3));
    }
    // The root's own SACM namespace has 37 bytes.
    let error = refused_alike(what, input.as_bytes(), uri_bytes(36));
    assert_uri_refusal(what, &error, 36, (1, 1));

    // G11: a root of SACM 2.2, 19 bytes, is written in SACM 2.3's 37.
    let what = "G11, a SACM 2.2 root";
    let input = format!(
        "<s:ArgumentPackage xmlns:s=\"http://omg.sacm/2.2\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\"/>"
    );
    let options = under(uri_bytes(37), Mode::Tolerant);
    let output = read_ok(what, input.as_bytes(), &options);
    assert_reads_back(what, &output, &options);
    let error = refusal(
        what,
        input.as_bytes(),
        &under(uri_bytes(36), Mode::Tolerant),
    );
    assert_uri_refusal(what, &error, 36, (1, 1));
}

// --- 5. The default --------------------------------------------------------------------

#[test]
fn lib_sec_033_the_default_edge() {
    let root = |bytes: usize| {
        let uri = format!("urn:{}", "a".repeat(bytes - 4));
        assert_eq!(uri.len(), bytes, "{ROW}: setup: the URI's length");
        format!(
            "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" \
             xmlns:v=\"{uri}\" xmi:id=\"p\"/>"
        )
    };
    for mode in MODES {
        let options = ReadOptions::default().with_mode(mode);
        let output = read_ok("512 bytes", root(512).as_bytes(), &options);
        assert!(
            output.diagnostics().is_empty(),
            "{ROW}: 512 bytes, {mode:?}: diagnostics {:?}",
            output.diagnostics()
        );
    }
    let error = refused_alike("513 bytes", root(513).as_bytes(), Limits::default());
    assert_uri_refusal("513 bytes", &error, DEFAULT, (1, 1));
}

/// 250 prefixes bound to URIs of 512 bytes that differ in the last three, and 300
/// `<x>` of 250 attributes with one local name: the parser compares every pair of
/// an element's URIs almost to their ends. The kept content fills the budget.
#[test]
fn lib_sec_033_near_equal_uris_at_the_default_read_in_time() {
    let mut input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\""
    );
    let common = format!("urn:{}", "a".repeat(505));
    let mut element = String::from("<x");
    for n in 0..250 {
        let _ = write!(input, " xmlns:v{n}=\"{common}{n:03}\"");
        let _ = write!(element, " v{n}:a=\"\"");
    }
    element.push_str("/>");
    assert_eq!(common.len() + 3, 512, "{ROW}: setup: the URIs' length");
    input.push('>');
    input.push_str(&element.repeat(300));
    input.push_str("</sacm:ArgumentPackage>");

    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    for mode in MODES {
        let (sender, input) = (sender.clone(), input.clone());
        thread::spawn(move || {
            let result = xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode));
            // The receiver is gone only after the deadline has already failed the test.
            let _ = sender.send((mode, result));
        });
    }
    // Only the workers hold a sender now: a worker that panics disconnects.
    drop(sender);
    for _ in MODES {
        let (mode, result) = match receiver.recv_timeout(DEADLINE.saturating_sub(started.elapsed()))
        {
            Ok(done) => done,
            Err(RecvTimeoutError::Timeout) => {
                panic!("{ROW}: near-equal URIs: a read did not return within {DEADLINE:?}")
            }
            Err(RecvTimeoutError::Disconnected) => {
                panic!("{ROW}: near-equal URIs: a read panicked")
            }
        };
        let template = result.err().map(|error| error.template());
        assert_eq!(
            template,
            Some("SACM-SEC-003/kept-content"),
            "{ROW}: near-equal URIs, {mode:?}: the refusal"
        );
    }
}
