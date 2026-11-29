//! A read accepts only what its write reads back under the same element limits
//! (LIB-COMPAT-024; D-RT; LIB-SEC-003; LIB-SEC-007; ADR 0041 D3 and amendment 3;
//! XMI 2.5.1 §7.10.1, p. 23: "When following the link from a proxy, the definition
//! of the proxy is replaced by the referenced element." and "Proxies may be
//! chained.").
//!
//! A write may give an element more than its read did: a root a same-file proxy
//! moves is nested in its holder, under the holder's bindings; a moved root gains
//! its `xmi:type`; an element without an `xmi:id` gains a generated one; an
//! element-form reference is written as an attribute; a C++ name shape is written
//! as a child, one level deeper. So a read checks its tolerant written form as the
//! pre-parse scan checks the input, at each written start tag: the depth, then the
//! bindings in scope, then the attributes. The first breach refuses the read, in
//! both modes, at the input start tag of the element it is written for.
//!
//! The size and node limits, namespace copies included, stay each file's own: a
//! written file may need higher ones to read back (ADR 0041 D3).
//!
//! Every input here is one line with no trailing newline, so a location is line 1
//! and the column of the `<` of the named start tag, 1-based.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use sacm::compare::semantic_compare;
use sacm::diagnostic::SourceLocation;
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-COMPAT-024";

const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";
const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";

/// The sacm crate's test data.
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

/// The sacm-cli crate's test data.
const CLI_DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../sacm-cli/tests/data");

/// Both read modes, strict first.
const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

/// The bindings of `xmi` and `sacm` that open every input, `H` in the design.
const H: &str = "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                 xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"";

// --- Inputs ------------------------------------------------------------------------------

/// Input A (318 bytes): a root `r0`, binding `v0` and keeping `v0:a`, holding a
/// same-file proxy of the root `r1`, which binds `v1` and keeps `v1:a`. Each start tag
/// has 3 bindings in scope; written, `r1` is nested in `r0` and has 4. The `<` of `r1`
/// is column 242.
fn input_a() -> String {
    format!(
        "<xmi:XMI {H}><sacm:AssuranceCasePackage xmi:id=\"r0\" xmlns:v0=\"urn:v0\" v0:a=\"1\">\
         <assuranceCasePackage xmi:idref=\"r1\"/></sacm:AssuranceCasePackage>\
         <sacm:AssuranceCasePackage xmi:id=\"r1\" xmlns:v1=\"urn:v1\" v1:a=\"1\"/></xmi:XMI>"
    )
}

/// Input B: A with `r1` holding a preserved `<foo>` that binds `w`. Written, `foo`
/// has `xmi`, `sacm`, `v0` and `w` in scope. The `<` of `r1` is column 242.
fn input_b() -> String {
    format!(
        "<xmi:XMI {H}><sacm:AssuranceCasePackage xmi:id=\"r0\" xmlns:v0=\"urn:v0\" v0:a=\"1\">\
         <assuranceCasePackage xmi:idref=\"r1\"/></sacm:AssuranceCasePackage>\
         <sacm:AssuranceCasePackage xmi:id=\"r1\"><foo xmlns:w=\"urn:w\"/>\
         </sacm:AssuranceCasePackage></xmi:XMI>"
    )
}

/// Input C: a root `ArgumentPackageInterface` `i` with two attributes, which a
/// same-file proxy moves into the AssuranceCasePackage `r0`; written there, it gains
/// its `xmi:type`. The `<` of `i` is column 209.
fn input_c() -> String {
    format!(
        "<xmi:XMI {H}><sacm:AssuranceCasePackage xmi:id=\"r0\">\
         <argumentPackage xmi:idref=\"i\"/></sacm:AssuranceCasePackage>\
         <sacm:ArgumentPackageInterface xmi:id=\"i\" isAbstract=\"true\"/></xmi:XMI>"
    )
}

/// Input D: a Claim with two attributes and no `xmi:id`; written, it gains the
/// generated one. The `<` of the Claim is column 134.
fn input_d() -> String {
    format!(
        "<sacm:ArgumentPackage {H} xmi:id=\"p\">\
         <argumentElement xmi:type=\"sacm:Claim\" isAbstract=\"true\"/></sacm:ArgumentPackage>"
    )
}

/// Input E: a Claim `b` with two attributes and its `abstractForm` in element form;
/// written, the reference is an attribute. The `<` of `b` is column 185.
fn input_e() -> String {
    format!(
        "<sacm:ArgumentPackage {H} xmi:id=\"p\">\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"a\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"b\"><abstractForm xmi:idref=\"a\"/>\
         </argumentElement></sacm:ArgumentPackage>"
    )
}

/// Input F: a Claim at depth 2 with the C++ name shape `name="C"`; written, its name
/// is a child at depth 3. The `<` of the Claim is column 134.
fn input_f() -> String {
    format!(
        "<sacm:ArgumentPackage {H} xmi:id=\"p\">\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\" name=\"C\"/></sacm:ArgumentPackage>"
    )
}

/// An `xmi:XMI` holding `roots` assurance case packages `r0…`, each declaring and using
/// `bindings` kept bindings `p{k}_{i}` and holding a same-file proxy of the next, the
/// last of `last`, an ArgumentPackage binding `q` that holds `claims` Claims, each
/// keeping `q:a` (slice 0093's `chain_of_roots`, with the bindings a parameter).
fn chain(roots: usize, bindings: usize, claims: usize) -> String {
    let mut text = format!("<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">");
    for k in 0..roots {
        let _ = write!(text, "<sacm:AssuranceCasePackage xmi:id=\"r{k}\"");
        for i in 0..bindings {
            let _ = write!(text, " xmlns:p{k}_{i}=\"urn:p{k}_{i}\" p{k}_{i}:a=\"1\"");
        }
        text.push('>');
        if k + 1 < roots {
            let _ = write!(text, "<assuranceCasePackage xmi:idref=\"r{}\"/>", k + 1);
        } else {
            text.push_str("<argumentPackage xmi:idref=\"last\"/>");
        }
        text.push_str("</sacm:AssuranceCasePackage>");
    }
    text.push_str("<sacm:ArgumentPackage xmi:id=\"last\" xmlns:q=\"urn:q\">");
    for k in 0..claims {
        let _ = write!(
            text,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{k}\" q:a=\"1\"/>"
        );
    }
    text.push_str("</sacm:ArgumentPackage></xmi:XMI>");
    text
}

/// Input G (1,127 bytes): `chain(4, 3, 2)`. Written, `r0` binds 5 prefixes, each
/// nested root 3 more, so `r3` has 14 in scope. `last` declares no binding when written
/// (it keeps no `q` attribute), so it has 14 too; each Claim declares `q` and has 15. The
/// `<` of `r3` is column 722, of the first Claim `c0` 975.
fn input_g() -> String {
    chain(4, 3, 2)
}

/// Inputs A to G, named.
fn inputs() -> Vec<(&'static str, String)> {
    vec![
        ("input A", input_a()),
        ("input B", input_b()),
        ("input C", input_c()),
        ("input D", input_d()),
        ("input E", input_e()),
        ("input F", input_f()),
        ("input G", input_g()),
    ]
}

// --- Helpers -----------------------------------------------------------------------------

/// Read options for `mode` under `limits`.
fn options(mode: Mode, limits: Limits) -> ReadOptions {
    ReadOptions::default().with_mode(mode).with_limits(limits)
}

fn tolerant_write() -> WriteOptions {
    WriteOptions::default().with_mode(Mode::Tolerant)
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
            "{ROW}: {what}: the read returns a document, with {} diagnostic(s)",
            output.diagnostics().len()
        ),
        Err(error) => error,
    }
}

/// The tolerant write of `output`'s document, which must succeed.
fn write_tolerantly(what: &str, output: &ReadOutput) -> String {
    match xmi::write(output.document(), &tolerant_write()) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: the tolerant write refuses it: {error}"),
    }
}

/// Line 1, `column`.
fn at_column(column: u32) -> Option<SourceLocation> {
    let location = SourceLocation::new(1, column);
    assert!(
        location.is_some(),
        "{ROW}: setup: (1, {column}) is no location"
    );
    location
}

/// Asserts that `input`'s `<` of `open` is at `column`, so that the expected
/// location is the start tag the design names.
fn assert_column(what: &str, input: &str, open: &str, column: u32) {
    let found = input.find(open).map(|offset| offset + 1);
    assert_eq!(
        found,
        usize::try_from(column).ok(),
        "{ROW}: setup: {what}: the start tag {open:?} is not at column {column}"
    );
}

/// Asserts that `error` is `LimitExceeded` for `limit` with `max`, SACM-SEC-003 with
/// `template`, at `location`.
fn assert_limit_refusal(
    what: &str,
    error: &ReadError,
    (limit, max): (Limit, u64),
    template: &str,
    location: Option<SourceLocation>,
) {
    let found = match error {
        ReadError::LimitExceeded {
            limit: found_limit,
            max: found_max,
            ..
        } => Some((*found_limit, *found_max)),
        _ => None,
    };
    assert_eq!(
        (
            found,
            error.code().as_str(),
            error.template(),
            error.location()
        ),
        (Some((limit, max)), "SACM-SEC-003", template, location),
        "{ROW}: {what}: the refusal: {error:?} ({error})"
    );
}

/// Asserts that `text`, the tolerant write of `output`, read again with `options`
/// gives `output`'s document and writes `text` again.
fn assert_reads_back_equal(what: &str, output: &ReadOutput, text: &str, options: &ReadOptions) {
    let again = read_ok(&format!("{what}, written"), text.as_bytes(), options);
    if again.document() != output.document() {
        let differences = semantic_compare(output.document(), again.document());
        panic!(
            "{ROW}: {what}: the tolerant write reads back as another document: {} \
             difference(s), first: {:?}\n{text}",
            differences.len(),
            differences.iter().take(3).collect::<Vec<_>>()
        );
    }
    let rewritten = write_tolerantly(&format!("{what}, read back"), &again);
    assert!(
        rewritten == text,
        "{ROW}: {what}: the tolerant write, read back, writes other bytes:\n{text}\n---\n{rewritten}"
    );
}

/// The files under `dir`, recursively, with the extension `.xmi`, sorted by path.
fn xmi_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let entries = std::fs::read_dir(&next).unwrap_or_else(|error| {
            panic!("{ROW}: setup: cannot list {}: {error}", next.display())
        });
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| {
                    panic!("{ROW}: setup: cannot list {}: {error}", next.display())
                })
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "xmi") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// One of the element limits the written form keeps.
#[derive(Clone, Copy, Debug)]
enum ElementLimit {
    Depth,
    Bindings,
    Attributes,
}

impl ElementLimit {
    const ALL: [Self; 3] = [Self::Depth, Self::Bindings, Self::Attributes];

    /// The default limits with this one set to `value`.
    fn limits(self, value: u64) -> Limits {
        let limits = Limits::default();
        match self {
            Self::Depth => limits.with_max_depth(value),
            Self::Bindings => limits.with_max_namespace_bindings(value),
            Self::Attributes => limits.with_max_attributes(value),
        }
    }
}

/// The most test 5 tries for each element limit.
const MOST: u64 = 600;

/// The least value of `limit` in `0..=MOST` at which `input` reads in `mode`, found by
/// bisection, or `None` if it does not read at `MOST`.
fn least(input: &[u8], mode: Mode, limit: ElementLimit) -> Option<u64> {
    let reads = |value: u64| xmi::read(input, &options(mode, limit.limits(value))).is_ok();
    if !reads(MOST) {
        return None;
    }
    let (mut low, mut high) = (0, MOST);
    while low < high {
        let middle = low + (high - low) / 2;
        if reads(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Some(low)
}

// --- 1. Roots joined by proxies, bindings ------------------------------------------------

#[test]
fn lib_compat_024_roots_joined_by_proxies_are_refused_where_their_written_bindings_pass_the_limit()
{
    for (name, input) in [("input A", input_a()), ("input B", input_b())] {
        assert_column(
            name,
            &input,
            "<sacm:AssuranceCasePackage xmi:id=\"r1\"",
            242,
        );
        for mode in MODES {
            let what = format!("{name}, {mode:?}");
            let three = options(mode, Limits::default().with_max_namespace_bindings(3));
            let error = refusal(&format!("{what}, 3 bindings"), input.as_bytes(), &three);
            assert_limit_refusal(
                &format!("{what}, 3 bindings"),
                &error,
                (Limit::NamespaceBindings, 3),
                "SACM-SEC-003/namespace-bindings",
                at_column(242),
            );
            let four = options(mode, Limits::default().with_max_namespace_bindings(4));
            let what = format!("{what}, 4 bindings");
            let output = read_ok(&what, input.as_bytes(), &four);
            let text = write_tolerantly(&what, &output);
            if mode == Mode::Tolerant {
                assert_reads_back_equal(&what, &output, &text, &four);
            } else {
                read_ok(&format!("{what}, written"), text.as_bytes(), &four);
            }
        }
    }
}

// --- 2. A chain of roots, bindings -------------------------------------------------------

#[test]
fn lib_compat_024_a_chain_reads_under_the_bindings_its_write_needs_and_round_trips() {
    let input = input_g();
    assert_eq!(
        input.len(),
        1127,
        "{ROW}: setup: input G is not 1,127 bytes"
    );
    assert_column(
        "input G",
        &input,
        "<sacm:AssuranceCasePackage xmi:id=\"r3\"",
        722,
    );
    assert_column(
        "input G",
        &input,
        "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c0\"",
        975,
    );
    for mode in MODES {
        for (bindings, column) in [(13, 722), (14, 975)] {
            let what = format!("input G, {mode:?}, {bindings} bindings");
            let limited = options(
                mode,
                Limits::default().with_max_namespace_bindings(bindings),
            );
            let error = refusal(&what, input.as_bytes(), &limited);
            assert_limit_refusal(
                &what,
                &error,
                (Limit::NamespaceBindings, bindings),
                "SACM-SEC-003/namespace-bindings",
                at_column(column),
            );
        }
        let what = format!("input G, {mode:?}, 15 bindings");
        let fifteen = options(mode, Limits::default().with_max_namespace_bindings(15));
        let output = read_ok(&what, input.as_bytes(), &fifteen);
        let text = write_tolerantly(&what, &output);
        assert_reads_back_equal(&what, &output, &text, &fifteen);
    }
}

// --- 3. More attributes written ----------------------------------------------------------

#[test]
fn lib_compat_024_an_element_written_with_more_attributes_is_refused_at_its_start_tag() {
    let cases = [
        (
            "input C, a moved root's xmi:type",
            input_c(),
            "<sacm:ArgumentPackageInterface",
            209,
        ),
        (
            "input D, a generated xmi:id",
            input_d(),
            "<argumentElement",
            134,
        ),
        (
            "input E, an element-form reference",
            input_e(),
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"b\"",
            185,
        ),
    ];
    for (name, input, open, column) in &cases {
        assert_column(name, input, open, *column);
        for mode in MODES {
            let what = format!("{name}, {mode:?}, 2 attributes");
            let two = options(mode, Limits::default().with_max_attributes(2));
            let error = refusal(&what, input.as_bytes(), &two);
            assert_limit_refusal(
                &what,
                &error,
                (Limit::Attributes, 2),
                "SACM-SEC-003/attributes",
                at_column(*column),
            );
            let what = format!("{name}, {mode:?}, 3 attributes");
            let three = options(mode, Limits::default().with_max_attributes(3));
            let output = read_ok(&what, input.as_bytes(), &three);
            let text = write_tolerantly(&what, &output);
            if mode == Mode::Tolerant {
                assert_reads_back_equal(&what, &output, &text, &three);
            } else {
                read_ok(&format!("{what}, written"), text.as_bytes(), &three);
            }
        }
    }
}

// --- 4. A name shape written deeper ------------------------------------------------------

#[test]
fn lib_compat_024_a_name_shape_written_deeper_is_refused_at_its_element() {
    let input = input_f();
    assert_column("input F", &input, "<argumentElement", 134);

    let what = "input F, tolerant, depth 2";
    let error = refusal(
        what,
        input.as_bytes(),
        &options(Mode::Tolerant, Limits::default().with_max_depth(2)),
    );
    assert_limit_refusal(
        what,
        &error,
        (Limit::Depth, 2),
        "SACM-SEC-003/depth",
        at_column(134),
    );

    // Strict never applies the tolerance: the shape is refused as itself.
    let what = "input F, strict, depth 2";
    let error = refusal(
        what,
        input.as_bytes(),
        &options(Mode::Strict, Limits::default().with_max_depth(2)),
    );
    assert!(
        matches!(error, ReadError::LegacyShape { .. }),
        "{ROW}: {what}: the refusal is not LegacyShape: {error:?} ({error})"
    );
    assert_eq!(
        (error.code().as_str(), error.template()),
        ("SACM-XMI-012", "SACM-XMI-012/name-attribute"),
        "{ROW}: {what}: the refusal: {error}"
    );

    let what = "input F, tolerant, depth 3";
    let three = options(Mode::Tolerant, Limits::default().with_max_depth(3));
    let output = read_ok(what, input.as_bytes(), &three);
    let text = write_tolerantly(what, &output);
    assert_reads_back_equal(what, &output, &text, &three);
}

// --- 5. Every fixture under the least limits it reads under -----------------------------

#[test]
fn lib_compat_024_every_fixture_reads_back_under_the_least_limits_it_reads_under() {
    let started = Instant::now();
    let mut paths = xmi_files_under(Path::new(DATA));
    paths.extend(xmi_files_under(Path::new(CLI_DATA)));
    paths.sort();
    let mut cases: Vec<(String, Vec<u8>)> = paths
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).unwrap_or_else(|error| {
                panic!("{ROW}: setup: cannot read {}: {error}", path.display())
            });
            (path.display().to_string(), bytes)
        })
        .collect();
    let files = cases.len();
    cases.extend(
        inputs()
            .into_iter()
            .map(|(name, input)| (name.to_owned(), input.into_bytes())),
    );

    let mut reads = 0_usize;
    let mut checked = 0_usize;
    let mut unwritten = Vec::new();
    let mut failures = Vec::new();
    for (name, input) in &cases {
        for mode in MODES {
            if xmi::read(input, &options(mode, Limits::default())).is_err() {
                continue;
            }
            reads += 1;
            for limit in ElementLimit::ALL {
                let what = format!("{name}, {mode:?}, {limit:?}");
                let Some(value) = least(input, mode, limit) else {
                    failures.push(format!(
                        "{what}: reads at the defaults but not under {MOST}"
                    ));
                    continue;
                };
                let limited = options(mode, limit.limits(value));
                let output = read_ok(&format!("{what} {value}"), input, &limited);
                let text = match xmi::write(output.document(), &tolerant_write()) {
                    Ok(text) => text,
                    Err(error) => {
                        unwritten.push(format!("{what}: {error}"));
                        continue;
                    }
                };
                checked += 1;
                match xmi::read(text.as_bytes(), &limited) {
                    Err(error) => {
                        let needs = least(text.as_bytes(), mode, limit)
                            .map_or_else(|| format!("more than {MOST}"), |v| v.to_string());
                        failures.push(format!(
                            "{what}: reads under {value}, its write needs {needs}: {error}"
                        ));
                    }
                    Ok(again) => {
                        if mode == Mode::Tolerant && again.document() != output.document() {
                            failures.push(format!(
                                "{what} {value}: the write reads back as another document"
                            ));
                        }
                    }
                }
            }
        }
    }
    let elapsed = started.elapsed();
    // 95 fixture files and 188 reads when written; a fall means the walk lost files.
    assert!(
        files >= 90 && reads >= files,
        "{ROW}: setup: only {files} fixture file(s) and {reads} read(s) at the defaults"
    );
    assert!(
        failures.is_empty(),
        "{ROW}: {} of {checked} written form(s) of {reads} read(s) ({files} fixture files \
         and inputs A to G, {elapsed:?}) do not read back under the least limit their read \
         passes; {} write(s) refused:\n{}",
        failures.len(),
        unwritten.len(),
        failures.join("\n")
    );
}

// --- 6. The size and node limits stay each file's own ----------------------------------

#[test]
fn lib_compat_024_the_size_and_node_limits_are_each_files_own() {
    // The written form adds an XML declaration, indentation and the generated ids'
    // length: a file within its own size may need more to read back (ADR 0041 D3).
    let small = format!(
        "<sacm:ArgumentPackage {H} xmi:id=\"p\">\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"/></sacm:ArgumentPackage>"
    );
    assert_eq!(
        small.len(),
        207,
        "{ROW}: setup: the package is not 207 bytes"
    );
    for mode in MODES {
        let what = format!("207 bytes, {mode:?}");
        let own = options(mode, Limits::default().with_max_input_bytes(207));
        let output = read_ok(&what, small.as_bytes(), &own);
        let text = write_tolerantly(&what, &output);
        assert_eq!(
            text.len(),
            252,
            "{ROW}: {what}: the write is not 252 bytes:\n{text}"
        );
        read_ok(
            &format!("{what}, written, 252 bytes"),
            text.as_bytes(),
            &options(mode, Limits::default().with_max_input_bytes(252)),
        );
        let error = refusal(&format!("{what}, written"), text.as_bytes(), &own);
        assert_limit_refusal(
            &format!("{what}, written"),
            &error,
            (Limit::InputBytes, 207),
            "SACM-SEC-003/input-bytes",
            None,
        );
    }

    // The document node, the package and 10 Claims are 12 nodes; the written form
    // adds the white space between them.
    let mut claims = format!("<sacm:ArgumentPackage {H} xmi:id=\"p\">");
    for c in 0..10 {
        let _ = write!(
            claims,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{c}\"/>"
        );
    }
    claims.push_str("</sacm:ArgumentPackage>");
    for mode in MODES {
        let what = format!("10 Claims, {mode:?}");
        let own = options(mode, Limits::default().with_max_nodes(12));
        let output = read_ok(&what, claims.as_bytes(), &own);
        let text = write_tolerantly(&what, &output);
        read_ok(
            &format!("{what}, written, default limits"),
            text.as_bytes(),
            &options(mode, Limits::default()),
        );
        let error = refusal(&format!("{what}, written"), text.as_bytes(), &own);
        assert_limit_refusal(
            &format!("{what}, written"),
            &error,
            (Limit::Nodes, 12),
            "SACM-SEC-003/nodes",
            None,
        );
    }

    // Each preserved `foo` is written with the package's kept bindings `a` and `b`, so
    // the bindings copied at the elements that declare one grow from 4 to 16.
    let copies = format!(
        "<sacm:ArgumentPackage {H} xmi:id=\"p\" xmlns:a=\"urn:a\" xmlns:b=\"urn:b\" \
         a:x=\"1\" b:x=\"1\"><foo/><foo/><foo/></sacm:ArgumentPackage>"
    );
    let what = "three foo under two kept bindings, tolerant";
    let own = options(Mode::Tolerant, Limits::default().with_max_nodes(8));
    let output = read_ok(what, copies.as_bytes(), &own);
    let text = write_tolerantly(what, &output);
    read_ok(
        &format!("{what}, written, default limits"),
        text.as_bytes(),
        &options(Mode::Tolerant, Limits::default()),
    );
    let error = refusal(&format!("{what}, written"), text.as_bytes(), &own);
    let found = match &error {
        ReadError::LimitExceeded { limit, max, .. } => Some((*limit, *max)),
        _ => None,
    };
    assert_eq!(
        (found, error.code().as_str(), error.template()),
        (
            Some((Limit::Nodes, 8)),
            "SACM-SEC-003",
            "SACM-SEC-003/namespace-copies"
        ),
        "{ROW}: {what}, written: the refusal: {error:?} ({error})"
    );
}
