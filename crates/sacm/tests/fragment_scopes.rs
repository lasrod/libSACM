//! A preserved fragment reads back with the bindings its written place
//! declares (LIB-COMPAT-022; D-RT; ADR 0033 amendment 3; ADR 0035;
//! SACM23-XMI-030; XMI 2.5.1 §7.3.3, p. 7: "Tools that rely on XMI are
//! expected to store the extension information and export it again to enable
//! round trip engineering").
//!
//! A preserved fragment (a preserved or kept child element, a kept same-file
//! proxy, an XMI metadata child) records the namespace bindings in scope where
//! it was read. The writer may declare more around it: a prefix `nsN` for a
//! renamed attribute, type value or subclass on its holder, an enclosing
//! element or the document, or the bindings of a holder a same-file proxy
//! moves its root into. The read records each such binding on the fragment's
//! outermost element, as a read of the written document would, counted
//! against the size limit; a binding the fragment has of its own for that
//! prefix is kept. So a tolerant write of a tolerant read reads back `==` and
//! writes the same bytes again.
//!
//! An edit that puts a fragment under other start tags does the same
//! (LIB-COMPAT-023; D-RT; ADR 0033 amendment 4; ADR 0036 D1; ADR 0042 D6): a
//! `MoveElement` or `CopyElements` completes the fragments it moves or copies with
//! the bindings declared around their new place, drops each declaration inside
//! them that the new place repeats, and removes none. So a read document, after
//! accepted edits, writes in the read's mode and reads back `==`, and a move
//! reports each element whose fragments change, as `compare::changes` does.

#[path = "common/oracle_xmi.rs"]
mod oracle_xmi;

use std::fmt::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::compare::{Difference, changes, semantic_compare};
use sacm::diagnostic::SourceLocation;
use sacm::edit::{self, CopyElements, MoveElement};
use sacm::model::{Document, ElementId, ElementKind};
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-COMPAT-022";

const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";
const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";
const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The sacm crate's test data.
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

/// The sacm-cli crate's test data.
const CLI_DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../sacm-cli/tests/data");

/// The regression inputs of the `xmi_read` fuzz target.
const REGRESSIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/fuzz/xmi");

/// The row's minimal input: `xmi` bound to another namespace, so the root's
/// `xmi:id` is written with a renamed prefix `ns1`, and a kept Claim beside
/// it. The regression input `renamed-xmi-prefix-minimal` holds these bytes.
const MINIMAL: &str = "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                       xmlns:xmi=\"urn:x\" xmi:id=\"p\"><argumentElement \
                       xmi:type=\"sacm:Claim\"/></sacm:ArgumentPackage>";

/// The designed tolerant write of [`MINIMAL`].
const MINIMAL_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"argument_package_1\" ",
    "xmlns:ns1=\"urn:x\" ns1:id=\"p\">\n",
    "  <argumentElement xmlns:ns1=\"urn:x\" xmlns:xmi=\"urn:x\" xmi:type=\"sacm:Claim\" />\n",
    "</sacm:ArgumentPackage>\n",
);

/// The designed tolerant write of the regression input
/// `renamed-xmi-prefix-crash-1aa1ae6a`.
const CRASH_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"argument_package_1\" ",
    "xmlns:ns1=\"http://www.omg.org/spec/XMI/20131000\" ns1:id=\"arguments\">\n",
    "  <name lang=\"en\" content=\"Arguments\" />\n",
    "  <argumentElement xmlns:ns1=\"http://www.omg.org/spec/XMI/20131000\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131000\" xmi:type=\"sacm:Claim\" xmi:id=\"a\" ",
    "isAbstract=\"true\">\n",
    "    <name lang=\"en\" content=\"{System} is safe\" />\n",
    "  </argumentElement>\n",
    "  <argumentElement xmlns:ns1=\"http://www.omg.org/spec/XMI/20131000\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131000\" xmi:type=\"sacm:Claim\" xmi:id=\"c1\" ",
    "isAbstract=\"true\" abstractForm=\"a\">\n",
    "    <name lang=\"en\" content=\"{Subsystem} is safe\" />\n",
    "  </argumentElement>\n",
    "</sacm:ArgumentPackage>\n",
);

/// A root AssuranceCasePackage `case` with a kept binding of `v`, whose
/// same-file proxy moves the root ArgumentPackage `args`, holding a preserved
/// `<foo/>`, into it (SACM23-XMI-030). The regression input
/// `proxy-moved-root-binding` holds these bytes.
const PROXY: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                     xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
                     <sacm:AssuranceCasePackage xmi:id=\"case\" xmlns:v=\"urn:v\" v:a=\"1\">\
                     <argumentPackage xmi:idref=\"args\"/></sacm:AssuranceCasePackage>\
                     <sacm:ArgumentPackage xmi:id=\"args\"><foo/></sacm:ArgumentPackage></xmi:XMI>";

/// The designed tolerant write of [`PROXY`].
const PROXY_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<sacm:AssuranceCasePackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"case\" xmlns:v=\"urn:v\" ",
    "v:a=\"1\">\n",
    "  <argumentPackage xmi:id=\"args\">\n",
    "    <foo xmlns:v=\"urn:v\" />\n",
    "  </argumentPackage>\n",
    "</sacm:AssuranceCasePackage>\n",
);

/// What test 5 adds right after the name of each fixture's document element.
const DEFAULT_NAMESPACE_AND_TYPE: &str = concat!(
    " xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
    " xmlns=\"urn:lib-compat-022\" xsi:type=\"T\"",
);

// --- Helpers ---------------------------------------------------------------------------

fn tolerant() -> ReadOptions {
    ReadOptions::default().with_mode(Mode::Tolerant)
}

fn tolerant_write() -> WriteOptions {
    WriteOptions::default().with_mode(Mode::Tolerant)
}

/// The bytes of the regression input `name`.
fn regression(name: &str) -> Vec<u8> {
    let path = Path::new(REGRESSIONS).join(name);
    std::fs::read(&path)
        .unwrap_or_else(|error| panic!("{ROW}: setup: cannot read {}: {error}", path.display()))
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

/// The tolerant read of `input` with `options` and its tolerant write.
fn read_and_write(what: &str, input: &[u8], options: &ReadOptions) -> (ReadOutput, String) {
    let output = read_ok(what, input, options);
    let text = write_tolerantly(what, &output);
    (output, text)
}

/// Asserts that `text`, the tolerant write of `output`, read again with
/// `options` is `==` to `output`'s document and writes `text` again.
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

/// [`read_and_write`], then [`assert_reads_back_equal`]; returns the text.
fn assert_round_trip(what: &str, input: &[u8], options: &ReadOptions) -> String {
    let (output, text) = read_and_write(what, input, options);
    assert_reads_back_equal(what, &output, &text, options);
    text
}

/// The first start tag of `text` that begins with `open` (such as `"<foo "`),
/// up to and including its `>`.
fn start_tag<'t>(what: &str, text: &'t str, open: &str) -> &'t str {
    let Some(from) = text.find(open) else {
        panic!("{ROW}: {what}: the written text has no start tag {open:?}:\n{text}");
    };
    let Some(length) = text[from..].find('>') else {
        panic!("{ROW}: {what}: the start tag {open:?} has no end:\n{text}");
    };
    &text[from..=from + length]
}

/// Asserts that the start tag `open` of `text` declares `binding` (such as
/// `xmlns:ns1="urn:x"`).
fn assert_declares(what: &str, text: &str, open: &str, binding: &str) {
    let tag = start_tag(what, text, open);
    assert!(
        tag.contains(&format!(" {binding}")),
        "{ROW}: {what}: the start tag {open:?} does not declare {binding}: {tag}\n{text}"
    );
}

/// Asserts that the start tag `open` of `text` declares `prefix` once, as
/// `binding` (the fragment's own binding of it).
fn assert_declares_only(what: &str, text: &str, open: &str, prefix: &str, binding: &str) {
    let tag = start_tag(what, text, open);
    let declarations = tag.matches(&format!(" xmlns:{prefix}=")).count();
    assert!(
        declarations == 1 && tag.contains(&format!(" {binding}")),
        "{ROW}: {what}: the start tag {open:?} does not declare {prefix} only as {binding}: \
         {tag}\n{text}"
    );
}

/// The message of a panic's `payload`.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else {
        "a panic without a message".to_owned()
    }
}

/// The shared XMI oracle on `data`: `Err` with its first line where it fails.
fn oracle(data: &[u8]) -> Result<(), String> {
    panic::catch_unwind(AssertUnwindSafe(|| oracle_xmi::check_xmi(data))).map_err(|payload| {
        panic_message(payload.as_ref())
            .lines()
            .next()
            .unwrap_or("")
            .to_owned()
    })
}

/// Asserts that `data` passes the shared XMI oracle.
fn assert_oracle(what: &str, data: &[u8]) {
    if let Err(failure) = oracle(data) {
        panic!("{ROW}: {what}: the XMI oracle fails: {failure}");
    }
}

/// The location of the first `needle` in `text`, which is on one line and
/// ASCII: line 1, the column of its first character.
fn column_location(text: &str, needle: &str) -> SourceLocation {
    let Some(offset) = text.find(needle) else {
        panic!("{ROW}: setup: {needle:?} is not in the input");
    };
    assert!(
        !text[..offset].contains('\n'),
        "{ROW}: setup: {needle:?} is not on the first line"
    );
    let column = u32::try_from(offset + 1).unwrap_or(u32::MAX);
    SourceLocation::new(1, column)
        .unwrap_or_else(|| panic!("{ROW}: setup: (1, {column}) is no location"))
}

/// A root ArgumentPackage `p` that binds `x2` to XMI 2.5.1 and `xmi` to
/// `urn:x`, with the kept attribute `xmi:a`, which the writer writes with the
/// renamed prefix `ns1`, holding `body`.
fn renaming_root(body: &str) -> String {
    format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:x2=\"{XMI_NS}\" xmlns:xmi=\"urn:x\" \
         x2:id=\"p\" xmi:a=\"1\">{body}</sacm:ArgumentPackage>"
    )
}

/// The files under `dir`, recursively, with the extension `.xmi`, sorted by
/// path.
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

/// The offsets of the `<` of the document element of `text` and of the end
/// of its name: the first `<` outside the XML declaration, comments,
/// processing instructions and the DOCTYPE; the name ends at white space,
/// `/` or `>`.
fn document_element(text: &str) -> Option<(usize, usize)> {
    let mut at = 0;
    loop {
        let open = at + text[at..].find('<')?;
        let rest = &text[open..];
        if rest.starts_with("<?") {
            at = open + rest.find("?>")? + 2;
        } else if rest.starts_with("<!--") {
            at = open + rest.find("-->")? + 3;
        } else if rest.starts_with("<!") {
            let mut depth = 0_usize;
            let mut end = None;
            for (index, character) in rest.char_indices() {
                match character {
                    '[' => depth += 1,
                    ']' => depth = depth.saturating_sub(1),
                    '>' if depth == 0 => {
                        end = Some(index);
                        break;
                    }
                    _ => {}
                }
            }
            at = open + end? + 1;
        } else {
            let name = rest[1..].find(|c: char| c.is_whitespace() || c == '/' || c == '>')?;
            return Some((open, open + 1 + name));
        }
    }
}

/// `text` with [`DEFAULT_NAMESPACE_AND_TYPE`] added to its document element,
/// unless that start tag already has a default namespace, binds `xsi` or has
/// an `xsi:type`.
fn with_default_namespace_and_type(text: &str) -> Option<String> {
    let (open, name_end) = document_element(text)?;
    let tag_end = name_end + text[name_end..].find('>')?;
    let tag = &text[open..tag_end];
    if ["xmlns=", "xmlns:xsi=", "xsi:type="]
        .iter()
        .any(|attribute| tag.contains(attribute))
    {
        return None;
    }
    let mut variant = String::with_capacity(text.len() + DEFAULT_NAMESPACE_AND_TYPE.len());
    variant.push_str(&text[..name_end]);
    variant.push_str(DEFAULT_NAMESPACE_AND_TYPE);
    variant.push_str(&text[name_end..]);
    Some(variant)
}

/// The `count` bindings `xmlns:vI="urn:vI"`, each with a kept attribute
/// `vI:a="1"`, of test 6's `case`.
fn many_kept_bindings(count: usize) -> String {
    let mut text = String::new();
    for i in 0..count {
        let _ = write!(text, " xmlns:v{i}=\"urn:v{i}\" v{i}:a=\"1\"");
    }
    text
}

/// The `count` preserved elements `<fI/>` of test 6's `args`.
fn many_preserved(count: usize) -> String {
    let mut text = String::new();
    for i in 0..count {
        let _ = write!(text, "<f{i}/>");
    }
    text
}

// --- 1. The fuzz crashes and the minimal input -------------------------------------------

#[test]
fn lib_compat_022_the_fuzz_crash_and_minimal_inputs_read_back_equal() {
    assert!(
        regression("renamed-xmi-prefix-minimal") == MINIMAL.as_bytes(),
        "{ROW}: setup: the regression input renamed-xmi-prefix-minimal is not the row's \
         minimal input"
    );
    for (name, designed) in [
        ("renamed-xmi-prefix-minimal", MINIMAL_WRITTEN),
        ("renamed-xmi-prefix-crash-1aa1ae6a", CRASH_WRITTEN),
    ] {
        let input = regression(name);
        let (_, text) = read_and_write(name, &input, &tolerant());
        assert!(
            text == designed,
            "{ROW}: {name}: the tolerant write is not the designed text:\n{text}\n--- designed\n\
             {designed}"
        );
        assert_oracle(name, &input);
    }
    // A second crash of the same class (CI run 46139496422); no designed text.
    let name = "renamed-xmi-prefix-crash-cc2fde73";
    assert_oracle(name, &regression(name));
}

// --- 2. A renamed prefix reaches every fragment below its holder ------------------------

/// A case of test 2: what it is, its input, the read options, and for each
/// fragment its start tag's beginning and the binding it must declare.
type Case = (
    &'static str,
    String,
    ReadOptions,
    Vec<(&'static str, &'static str)>,
);

#[test]
fn lib_compat_022_a_renamed_prefix_reaches_every_fragment_below_its_holder() {
    let subclass =
        tolerant().with_subclass("urn:example:profile", "Proposition", ElementKind::Claim);
    let cases: Vec<Case> = vec![
        (
            "(a) the minimal input: a kept Claim below a root whose xmi:id is renamed",
            MINIMAL.to_owned(),
            tolerant(),
            vec![("<argumentElement ", "xmlns:ns1=\"urn:x\"")],
        ),
        (
            "(b) a kept child of a typed Claim below a root whose xmi:a is renamed",
            renaming_root(
                "<argumentElement x2:type=\"sacm:Claim\" x2:id=\"c\"><foo/></argumentElement>",
            ),
            tolerant(),
            vec![("<foo ", "xmlns:ns1=\"urn:x\"")],
        ),
        (
            "(c) a renamed sacm prefix on xmi:XMI, a kept child of a root and an unknown \
             element beside the roots",
            format!(
                "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:s=\"{SACM_NS}\" xmlns:sacm=\"urn:other\" \
                 sacm:a=\"1\"><s:ArgumentPackage xmi:id=\"p\"><foo/></s:ArgumentPackage>\
                 <xmi:Thing/></xmi:XMI>"
            ),
            tolerant(),
            vec![
                ("<foo ", "xmlns:ns1=\"urn:other\""),
                ("<xmi:Thing ", "xmlns:ns1=\"urn:other\""),
            ],
        ),
        (
            "(d) a default namespace and an xsi:type on the root",
            format!(
                "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" \
                 xmlns:xsi=\"{XSI_NS}\" xmlns=\"urn:d\" xsi:type=\"Foo\" xmi:id=\"p\"><foo/>\
                 </sacm:ArgumentPackage>"
            ),
            tolerant(),
            vec![("<foo ", "xmlns:ns1=\"urn:d\"")],
        ),
        (
            "(e) an xmi:Extension metadata child of the renaming root",
            renaming_root("<x2:Extension extender=\"t\"><e/></x2:Extension>"),
            tolerant(),
            vec![("<x2:Extension ", "xmlns:ns1=\"urn:x\"")],
        ),
        (
            "(f) an xmi:Extension metadata child of the renaming root's name",
            renaming_root("<name lang=\"en\" content=\"p\"><x2:Extension extender=\"t\"/></name>"),
            tolerant(),
            vec![("<x2:Extension ", "xmlns:ns1=\"urn:x\"")],
        ),
        (
            "(h) a kept child of a Claim whose subclass prefix sacm is renamed (LIB-COMPAT-017)",
            format!(
                "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" \
                 xmlns:xsi=\"{XSI_NS}\" xmlns:p=\"urn:example:profile\" \
                 xmlns:q=\"urn:example:profile\" xmi:id=\"a\">\n  <name lang=\"en\" \
                 content=\"a\"/>\n  <argumentElement xmlns:sacm=\"urn:example:profile\" \
                 xmi:type=\"sacm:Proposition\" sacm:weight=\"high\" xmi:id=\"c9\"><name \
                 lang=\"en\" content=\"c\"/><foo/></argumentElement>\n</sacm:ArgumentPackage>"
            ),
            subclass,
            vec![("<foo ", "xmlns:ns1=\"urn:example:profile\"")],
        ),
    ];
    for (what, input, options, fragments) in &cases {
        let text = assert_round_trip(what, input.as_bytes(), options);
        for (open, binding) in fragments {
            assert_declares(what, &text, open, binding);
        }
        if what.starts_with("(b)") {
            let tag = start_tag(what, &text, "<foo ");
            assert!(
                tag == "<foo xmlns:ns1=\"urn:x\" xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" \
                        xmlns:xmi=\"urn:x\" />",
                "{ROW}: {what}: the start tag of foo: {tag}\n{text}"
            );
        }
    }
}

// --- 3. A root moved by a same-file proxy ----------------------------------------------

#[test]
fn lib_compat_022_a_root_moved_by_a_same_file_proxy_reads_back_equal() {
    let what = "proxy-moved-root-binding: args, holding foo, moved into case, which binds v";
    let input = regression("proxy-moved-root-binding");
    assert!(
        input == PROXY.as_bytes(),
        "{ROW}: setup: the regression input proxy-moved-root-binding is not the designed input"
    );
    let (output, text) = read_and_write(what, &input, &tolerant());
    assert!(
        text == PROXY_WRITTEN,
        "{ROW}: {what}: the tolerant write is not the designed text:\n{text}\n--- designed\n\
         {PROXY_WRITTEN}"
    );
    assert_reads_back_equal(what, &output, &text, &tolerant());
}

// --- 4. A fragment's own binding of a prefix is kept -------------------------------------

#[test]
fn lib_compat_022_a_fragment_keeps_its_own_binding_of_a_prefix() {
    let what = "(g) foo binding ns1 to urn:own below a root that renames xmi:a to ns1 (urn:x)";
    let text = assert_round_trip(
        what,
        renaming_root("<foo xmlns:ns1=\"urn:own\"/>").as_bytes(),
        &tolerant(),
    );
    assert_declares_only(what, &text, "<foo ", "ns1", "xmlns:ns1=\"urn:own\"");

    let what = "a proxy-moved args binding v to urn:w, holding foo, inside case binding v to urn:v";
    let input = PROXY.replace(
        "<sacm:ArgumentPackage xmi:id=\"args\">",
        "<sacm:ArgumentPackage xmi:id=\"args\" xmlns:v=\"urn:w\">",
    );
    assert!(
        input != PROXY,
        "{ROW}: setup: the binding of v on args is not added"
    );
    let text = assert_round_trip(what, input.as_bytes(), &tolerant());
    assert_declares_only(what, &text, "<foo ", "v", "xmlns:v=\"urn:w\"");
}

// --- 4b. A declaration inside a fragment that its written place repeats --------------------

#[test]
fn lib_compat_022_a_declaration_inside_a_fragment_that_its_written_place_repeats_is_dropped() {
    // A read of the written document drops a declaration inside a fragment
    // that repeats the binding in scope at its parent: `sacm` and `xmi`, which
    // the document element binds, and a binding the fragment's outermost
    // element gains.
    let cases = [
        (
            "(a) bar binds sacm to SACM 2.3, which the document element binds where foo is \
             written",
            format!(
                "<s:ArgumentPackage xmlns:s=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\">\
                 <foo><bar xmlns:sacm=\"{SACM_NS}\"/></foo></s:ArgumentPackage>"
            ),
            "<foo xmlns:s=\"http://www.omg.org/spec/SACM/20220301\"><bar /></foo>",
        ),
        (
            "(b) bar binds xmi to XMI 2.5.1, which the document element binds where foo is \
             written",
            format!(
                "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:x=\"{XMI_NS}\" x:id=\"p\">\
                 <foo><bar xmlns:xmi=\"{XMI_NS}\"/></foo></sacm:ArgumentPackage>"
            ),
            "<foo xmlns:x=\"http://www.omg.org/spec/XMI/20131001\"><bar /></foo>",
        ),
        (
            "(c) bar binds ns1 to urn:x, which foo gains from the root that renames xmi:a",
            renaming_root("<foo><bar xmlns:ns1=\"urn:x\"/></foo>"),
            "<foo xmlns:ns1=\"urn:x\" xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" \
             xmlns:xmi=\"urn:x\"><bar /></foo>",
        ),
    ];
    for (what, input, designed) in &cases {
        let text = assert_round_trip(what, input.as_bytes(), &tolerant());
        let written = text
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("<foo"))
            .unwrap_or_else(|| panic!("{ROW}: {what}: no line holds foo:\n{text}"));
        assert!(
            written == *designed,
            "{ROW}: {what}: foo is written as {written}, not {designed}\n{text}"
        );
    }
}

// --- 4c. The innermost binding written around a fragment --------------------------------

#[test]
fn lib_compat_022_a_fragment_takes_the_innermost_renamed_binding() {
    // The root renames `xmi` (urn:x) to `ns1`; the Claim, read where `ns1` is
    // not bound, renames its own `xmi` (urn:y) to `ns1` too. `foo` is written
    // inside the Claim, where `ns1` is urn:y.
    let what = "foo below a Claim that renames xmi (urn:y) to ns1, below a root that renames \
                xmi (urn:x) to ns1";
    let input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:x2=\"{XMI_NS}\" xmlns:xmi=\"urn:x\" \
         x2:id=\"p\" xmi:a=\"1\"><argumentElement x2:type=\"sacm:Claim\" x2:id=\"c\" \
         xmlns:xmi=\"urn:y\" xmi:b=\"1\"><foo/></argumentElement></sacm:ArgumentPackage>"
    );
    let text = assert_round_trip(what, input.as_bytes(), &tolerant());
    let tag = start_tag(what, &text, "<foo ");
    assert!(
        tag == "<foo xmlns:ns1=\"urn:y\" xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" \
                xmlns:xmi=\"urn:y\" />",
        "{ROW}: {what}: foo declares the Claim's ns1, not the root's: {tag}\n{text}"
    );
}

// --- 4d. The metadata children of a text and its values ----------------------------------

#[test]
fn lib_compat_022_the_metadata_children_of_a_text_and_its_values_read_back_equal() {
    // The root renames `xmi` (urn:x) to `ns1`. Its Description binds `xmi` to
    // XMI 2.5.1 again; its `content` holds an `xmi:Extension` before its
    // value, and its value holds one: both are written inside the root, where
    // `ns1` is bound.
    let what = "an xmi:Extension of a content and of its value, below a root that renames xmi:a";
    let input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:x2=\"{XMI_NS}\" xmlns:xmi=\"urn:x\" \
         x2:id=\"p\" xmi:a=\"1\"><description xmlns:xmi=\"{XMI_NS}\" xmi:id=\"d\"><content>\
         <xmi:Extension extender=\"role\"/><value lang=\"en\" content=\"v\">\
         <xmi:Extension extender=\"value\"/></value></content></description>\
         </sacm:ArgumentPackage>"
    );
    let text = assert_round_trip(what, input.as_bytes(), &tolerant());
    for extender in ["role", "value"] {
        let open = format!(
            "<xmi:Extension xmlns:ns1=\"urn:x\" xmlns:x2=\"{XMI_NS}\" extender=\"{extender}\""
        );
        let tag = start_tag(what, &text, &open);
        assert!(
            tag == format!("{open} />"),
            "{ROW}: {what}: the {extender} Extension: {tag}\n{text}"
        );
    }

    // The Description renames its own `xmi` (urn:y) to `ns1`: its texts are
    // written inside it, where `ns1` is bound, not only where its parent's
    // content is.
    let what = "an x2:Extension of a content and of its value, in a Description that renames xmi:b";
    let input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\">\
         <description xmlns:x2=\"{XMI_NS}\" xmlns:xmi=\"urn:y\" x2:id=\"d\" xmi:b=\"1\"><content>\
         <x2:Extension extender=\"role\"/><value lang=\"en\" content=\"v\">\
         <x2:Extension extender=\"value\"/></value></content></description>\
         </sacm:ArgumentPackage>"
    );
    let text = assert_round_trip(what, input.as_bytes(), &tolerant());
    let tag = start_tag(what, &text, "<description ");
    assert!(
        tag == "<description xmi:id=\"d\" xmlns:ns1=\"urn:y\" ns1:b=\"1\">",
        "{ROW}: {what}: the Description's start tag: {tag}\n{text}"
    );
    for extender in ["role", "value"] {
        let open = format!(
            "<x2:Extension xmlns:ns1=\"urn:y\" xmlns:x2=\"{XMI_NS}\" xmlns:xmi=\"urn:y\" \
             extender=\"{extender}\""
        );
        let tag = start_tag(what, &text, &open);
        assert!(
            tag == format!("{open} />"),
            "{ROW}: {what}: the {extender} Extension: {tag}\n{text}"
        );
    }
}

// --- 4e. A chain of roots with many bindings --------------------------------------------

/// How long test 4e's read may take: more than ten times the 1.0 to 1.7 s it takes in
/// the debug test build, idle, and well under the 54 s the read took that copied the
/// scope for every element whose start tag changed it.
const CHAIN_DEADLINE: Duration = Duration::from_secs(20);

/// An `xmi:XMI` holding `roots` assurance case packages `r0…`, each declaring and using
/// 250 kept bindings and holding a same-file proxy of the next, the last of `last`,
/// an ArgumentPackage binding `q` that holds `claims` Claims, each keeping `q:a`.
fn chain_of_roots(roots: usize, claims: usize) -> String {
    let mut text = format!("<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">");
    for k in 0..roots {
        let _ = write!(text, "<sacm:AssuranceCasePackage xmi:id=\"r{k}\"");
        for i in 0..250 {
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

/// Read under the bindings its write needs, 30,003 in scope at `last` (120 roots of 250,
/// `xmi`, `sacm` and `q`): a read checks its written form's bindings (LIB-COMPAT-024).
#[test]
fn lib_compat_022_a_chain_of_roots_with_many_bindings_reads_in_linear_time() {
    let what = "120 roots, each binding 250 prefixes and moving the next, the last holding \
                10000 Claims that each keep a binding";
    let input = chain_of_roots(120, 10_000);
    let options = tolerant().with_limits(Limits::default().with_max_namespace_bindings(30_003));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let started = Instant::now();
        let read = xmi::read(input.as_bytes(), &options);
        // The receiver is gone only after the deadline has already failed the test.
        let _ = sender.send((read.map(|_| ()), started.elapsed()));
    });
    let (read, elapsed) = match receiver.recv_timeout(CHAIN_DEADLINE) {
        Ok(done) => done,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: {what}: the tolerant read did not return within {CHAIN_DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: {what}: the tolerant read panicked"),
    };
    if let Err(error) = read {
        panic!("{ROW}: {what}: the tolerant read refuses it after {elapsed:?}: {error}");
    }
}

// --- 4f. Nested packages below a chain of roots ----------------------------------------

/// How long test 4f's read may take: more than ten times the 1.5 s it takes in the
/// debug test build, idle, and well under the 31 s the read took that resolved every
/// frame on the way without counting it.
const NESTED_DEADLINE: Duration = Duration::from_secs(20);

/// The chain of `roots` assurance case packages of [`chain_of_roots`], the last moving
/// `last`, an ArgumentPackage holding `chains` chains of `depth` nested argument packages,
/// each binding its own prefix `zD`, with a preserved `<foo/>` in the innermost.
fn nested_packages_below_a_chain(roots: usize, chains: usize, depth: usize) -> String {
    let mut text = format!("<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">");
    for k in 0..roots {
        let _ = write!(text, "<sacm:AssuranceCasePackage xmi:id=\"r{k}\"");
        for i in 0..250 {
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
    text.push_str("<sacm:ArgumentPackage xmi:id=\"last\">");
    for l in 0..chains {
        for d in 0..depth {
            let _ = write!(
                text,
                "<argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"a{l}_{d}\" \
                 xmlns:z{d}=\"urn:z{d}\" z{d}:a=\"1\">"
            );
        }
        text.push_str("<foo/>");
        for _ in 0..depth {
            text.push_str("</argumentElement>");
        }
    }
    text.push_str("</sacm:ArgumentPackage></xmi:XMI>");
    text
}

#[test]
fn lib_compat_022_nested_packages_below_a_chain_of_roots_read_in_linear_time() {
    let what = "60 roots, each binding 250 prefixes and moving the next, the last holding 92 \
                chains of 140 nested packages, each binding a prefix, with foo innermost";
    let input = nested_packages_below_a_chain(60, 92, 140);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let started = Instant::now();
        let read = xmi::read(input.as_bytes(), &tolerant());
        // The receiver is gone only after the deadline has already failed the test.
        let _ = sender.send((read.map(|_| ()), started.elapsed()));
    });
    let (read, elapsed) = match receiver.recv_timeout(NESTED_DEADLINE) {
        Ok(done) => done,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: {what}: the tolerant read did not return within {NESTED_DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: {what}: the tolerant read panicked"),
    };
    // Each scope resolved counts against the size limit, which this input passes.
    match read {
        Ok(()) => panic!("{ROW}: {what}: the tolerant read accepts it after {elapsed:?}"),
        Err(error) => assert_eq!(
            (error.code().as_str(), error.template()),
            ("SACM-SEC-003", "SACM-SEC-003/kept-namespaces"),
            "{ROW}: {what}: the refusal after {elapsed:?}: {error}"
        ),
    }
}

// --- 4g. Text values below a chain of roots ---------------------------------------------

/// How long test 4g's read may take: more than ten times the 1.0 to 1.1 s it takes in
/// the debug test build, idle, and well under the 75 s the read took that built a
/// scope for every value whose metadata declares a binding.
const VALUES_DEADLINE: Duration = Duration::from_secs(20);

/// The chain of `roots` assurance case packages of [`chain_of_roots`], the last moving
/// `last`, which holds a Claim with a Description whose `content` holds an
/// `xmi:Extension` and `values` values, each with an `xmi:uuid` written with a prefix of
/// its own: XMI metadata that declares a binding and holds no fragment.
fn text_values_below_a_chain(roots: usize, values: usize) -> String {
    let mut text = format!("<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">");
    for k in 0..roots {
        let _ = write!(text, "<sacm:AssuranceCasePackage xmi:id=\"r{k}\"");
        for i in 0..250 {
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
    text.push_str(
        "<sacm:ArgumentPackage xmi:id=\"last\"><argumentElement xmi:type=\"sacm:Claim\" \
         xmi:id=\"c\"><description xmi:id=\"d\"><content><xmi:Extension extender=\"role\"/>",
    );
    for v in 0..values {
        let _ = write!(
            text,
            "<value lang=\"en\" content=\"v{v}\" xmlns:x{v}=\"{XMI_NS}\" x{v}:uuid=\"u{v}\"/>"
        );
    }
    text.push_str("</content></description></argumentElement></sacm:ArgumentPackage></xmi:XMI>");
    text
}

/// Read under the bindings its write needs, 15,003 in scope at each value (60 roots of
/// 250, `xmi`, `sacm` and the value's own): a read checks its written form's bindings
/// (LIB-COMPAT-024).
#[test]
fn lib_compat_022_text_values_below_a_chain_of_roots_read_in_linear_time() {
    let what = "60 roots, each binding 250 prefixes and moving the next, the last holding a \
                Description with an xmi:Extension and 20000 values, each binding a prefix";
    let input = text_values_below_a_chain(60, 20_000);
    let options = tolerant().with_limits(Limits::default().with_max_namespace_bindings(15_003));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let started = Instant::now();
        let read = xmi::read(input.as_bytes(), &options);
        // The receiver is gone only after the deadline has already failed the test.
        let _ = sender.send((read.map(|_| ()), started.elapsed()));
    });
    let (read, elapsed) = match receiver.recv_timeout(VALUES_DEADLINE) {
        Ok(done) => done,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: {what}: the tolerant read did not return within {VALUES_DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: {what}: the tolerant read panicked"),
    };
    if let Err(error) = read {
        panic!("{ROW}: {what}: the tolerant read refuses it after {elapsed:?}: {error}");
    }
}

// --- 4h. A resolved scope is not counted twice ------------------------------------------

#[test]
fn lib_compat_022_a_resolved_scope_is_not_counted_twice() {
    // The package binds 250 prefixes to long URIs; each of its 1200 Claims binds
    // a prefix of its own and holds foo, which records all 251 bindings where it
    // is read, and is counted for them. The Claim's scope, which foo's
    // completion uses, is not counted again.
    let what = "a package binding 250 long URIs, holding 1200 Claims, each binding q and \
                holding foo";
    let mut input = format!(
        "<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" xmi:id=\"p\""
    );
    for i in 0..250 {
        let _ = write!(
            input,
            " xmlns:p{i}=\"http://example.com/a-fairly-long-but-ordinary-extension-namespace/{i}\" \
             p{i}:a=\"1\""
        );
    }
    input.push('>');
    for n in 0..1200 {
        let _ = write!(
            input,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n}\" xmlns:q=\"urn:q{n}\" \
             q:a=\"1\"><foo/></argumentElement>"
        );
    }
    input.push_str("</sacm:ArgumentPackage>");
    read_ok(what, input.as_bytes(), &tolerant());
}

// --- 4i. A resolution refused at its element's start tag --------------------------------

/// The smallest size limit under which `input` reads tolerantly, found by bisection
/// from its own size up to the default limit, under which it must read.
fn smallest_limit(what: &str, input: &str) -> u64 {
    let reads = |max: u64| {
        xmi::read(
            input.as_bytes(),
            &tolerant().with_limits(Limits::default().with_max_input_bytes(max)),
        )
        .is_ok()
    };
    let mut low = u64::try_from(input.len()).unwrap_or(u64::MAX);
    let mut high = Limits::default().max_input_bytes();
    assert!(
        reads(high),
        "{ROW}: setup: {what}: no read at the default limits"
    );
    while low < high {
        let middle = low + (high - low) / 2;
        if reads(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

#[test]
fn lib_compat_022_a_resolution_charge_is_refused_at_the_start_tag_of_its_element() {
    // The scope a fragment's completion resolves on the way is the last thing a
    // read of each input counts: one byte below the smallest limit it reads under,
    // the read is refused there, at the start tag of the element whose scope it is.
    // An XML declaration on line 1 puts that start tag on line 2.
    let declaration = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
    let mut bindings = String::new();
    for i in 0..100 {
        let _ = write!(bindings, " xmlns:p{i}=\"urn:p{i}\" p{i}:a=\"1\"");
    }
    let claim = "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\" xmlns:q=\"urn:q\" \
                 q:a=\"1\"><foo/></argumentElement>";
    let cases = [
        (
            "the scope of a root binding 100 prefixes, on the way to a Claim holding foo",
            format!(
                "{declaration}<sacm:ArgumentPackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" \
                 xmi:id=\"p\"{bindings}>\n{claim}</sacm:ArgumentPackage>"
            ),
        ),
        (
            "the scope of xmi:XMI binding 100 prefixes, on the way to a root holding foo",
            format!(
                "{declaration}<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\"{bindings}>\n\
                 <sacm:ArgumentPackage xmi:id=\"p\" xmlns:q=\"urn:q\" q:a=\"1\"><foo/>\
                 </sacm:ArgumentPackage></xmi:XMI>"
            ),
        ),
    ];
    for (what, input) in &cases {
        let smallest = smallest_limit(what, input);
        let limited = tolerant().with_limits(Limits::default().with_max_input_bytes(smallest - 1));
        let error = refusal(what, input.as_bytes(), &limited);
        assert_eq!(
            (error.code().as_str(), error.template(), error.location()),
            (
                "SACM-SEC-003",
                "SACM-SEC-003/kept-namespaces",
                SourceLocation::new(2, 1)
            ),
            "{ROW}: {what}: the refusal one byte below the smallest limit {smallest}: {error}"
        );
    }
}

// --- 5. Every fixture with a default namespace and an xsi:type -------------------------

#[test]
fn lib_compat_022_every_fixture_with_a_renamed_default_namespace_passes_the_xmi_oracle() {
    let mut paths = xmi_files_under(Path::new(DATA));
    paths.extend(xmi_files_under(Path::new(CLI_DATA)));
    paths.sort();
    let mut variants = 0_usize;
    let mut read_tolerantly = 0_usize;
    let mut failures = Vec::new();
    for path in &paths {
        let bytes = std::fs::read(path).unwrap_or_else(|error| {
            panic!("{ROW}: setup: cannot read {}: {error}", path.display())
        });
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let Some(variant) = with_default_namespace_and_type(&text) else {
            continue;
        };
        variants += 1;
        if xmi::read(variant.as_bytes(), &tolerant()).is_ok() {
            read_tolerantly += 1;
        }
        if let Err(failure) = oracle(variant.as_bytes()) {
            failures.push(format!("{}: {failure}", path.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "{ROW}: {} of {variants} fixtures with a default namespace and an xsi:type fail the XMI \
         oracle:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(
        read_tolerantly >= 60,
        "{ROW}: only {read_tolerantly} of {variants} variants read tolerantly"
    );
}

// --- 6. The completed bindings count against the size limit -----------------------------

#[test]
fn lib_compat_022_completed_bindings_count_against_the_size_limit() {
    const BINDINGS: usize = 200;
    const PRESERVED: usize = 200;
    let bindings = many_kept_bindings(BINDINGS);
    let preserved = many_preserved(PRESERVED);
    let proxy = format!(
        "<xmi:XMI xmlns:xmi=\"{XMI_NS}\" xmlns:sacm=\"{SACM_NS}\">\
         <sacm:AssuranceCasePackage xmi:id=\"case\"{bindings}>\
         <argumentPackage xmi:idref=\"args\"/></sacm:AssuranceCasePackage>\
         <sacm:ArgumentPackage xmi:id=\"args\">{preserved}</sacm:ArgumentPackage></xmi:XMI>"
    );
    let nested = format!(
        "<sacm:AssuranceCasePackage xmlns:sacm=\"{SACM_NS}\" xmlns:xmi=\"{XMI_NS}\" \
         xmi:id=\"case\"{bindings}><argumentPackage xmi:id=\"args\">{preserved}\
         </argumentPackage></sacm:AssuranceCasePackage>"
    );
    // Since slice 0121 each preserved element counts 240 bytes besides its
    // namespace text (LIB-SEC-023, ADR 0041 amendment 5): 150,000 leaves the
    // proxy form room for its 200 elements, and refuses it where `args` gains
    // the bindings of `case`; the nested form counts them with each element,
    // as one sum (`kept-content`).
    let max = 150_000_u64;
    for input in [&proxy, &nested] {
        assert!(
            u64::try_from(input.len()).unwrap_or(u64::MAX) < max / 4,
            "{ROW}: setup: an input of {} bytes is not well within the limit",
            input.len()
        );
    }
    let limited = tolerant().with_limits(Limits::default().with_max_input_bytes(max));

    let what = "the proxy form: args, holding 200 preserved elements, moved into case, which \
                binds 200 prefixes";
    let error = refusal(what, proxy.as_bytes(), &limited);
    assert!(
        matches!(
            error,
            ReadError::LimitExceeded {
                limit: Limit::InputBytes,
                max: 150_000,
                ..
            }
        ),
        "{ROW}: {what}: not LimitExceeded for the input bytes at 150,000: {error:?}"
    );
    assert_eq!(
        (error.code().as_str(), error.template(), error.location()),
        (
            "SACM-SEC-003",
            "SACM-SEC-003/kept-namespaces",
            Some(column_location(
                &proxy,
                "<sacm:ArgumentPackage xmi:id=\"args\">"
            ))
        ),
        "{ROW}: {what}: the code, template and location of the refusal: {error}"
    );

    let what = "the nested form: args, holding 200 preserved elements, inside case, which binds \
                200 prefixes";
    let error = refusal(what, nested.as_bytes(), &limited);
    assert!(
        matches!(
            error,
            ReadError::LimitExceeded {
                limit: Limit::InputBytes,
                max: 150_000,
                ..
            }
        ),
        "{ROW}: {what}: not LimitExceeded for the input bytes at 150,000: {error:?}"
    );
    assert_eq!(
        (error.code().as_str(), error.template()),
        ("SACM-SEC-003", "SACM-SEC-003/kept-content"),
        "{ROW}: {what}: the code and template of the refusal: {error}"
    );

    for (what, input) in [("the proxy form", &proxy), ("the nested form", &nested)] {
        let what = format!("{what} at the default limits");
        read_ok(&what, input.as_bytes(), &tolerant());
        assert_oracle(&what, input.as_bytes());
    }
}

// =========================================================================================
// LIB-COMPAT-023: an edited document writes and reads back equal
// =========================================================================================

const EDIT_ROW: &str = "LIB-COMPAT-023";

/// A Claim `c`, with an `xmi:Extension` in its name, a Note `n` whose value
/// holds one and which keeps `<m/>`, and the kept `<foo/>` and `<bar>`, whose
/// `<baz>` binds `v`; its sibling `d`; and the root `q`, which keeps a binding
/// of `v`.
const MOVE: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                    xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
                    <sacm:ArgumentPackage xmi:id=\"p\"><argumentElement xmi:type=\"sacm:Claim\" \
                    xmi:id=\"c\"><name lang=\"en\" content=\"C\"><xmi:Extension extender=\"t\"/>\
                    </name><note xmi:id=\"n\"><content><value lang=\"en\" content=\"N\">\
                    <xmi:Extension extender=\"u\"/></value></content><m/></note><foo/><bar>\
                    <baz xmlns:v=\"urn:v\"/></bar></argumentElement><argumentElement \
                    xmi:type=\"sacm:Claim\" xmi:id=\"d\"/></sacm:ArgumentPackage>\
                    <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\"/></xmi:XMI>";

/// The designed tolerant write of [`MOVE`] after `MoveElement::new("c", "q")`.
const MOVED_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"d\" />\n",
    "  </sacm:ArgumentPackage>\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <name lang=\"en\" content=\"C\">\n",
    "        <xmi:Extension xmlns:v=\"urn:v\" extender=\"t\" />\n",
    "      </name>\n",
    "      <note xmi:id=\"n\">\n",
    "        <content>\n",
    "          <value lang=\"en\" content=\"N\">\n",
    "            <xmi:Extension xmlns:v=\"urn:v\" extender=\"u\" />\n",
    "          </value>\n",
    "        </content>\n",
    "        <m xmlns:v=\"urn:v\" />\n",
    "      </note>\n",
    "      <foo xmlns:v=\"urn:v\" />\n",
    "      <bar xmlns:v=\"urn:v\"><baz /></bar>\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "</xmi:XMI>\n",
);

/// The designed tolerant write of [`MOVE`] after the batch that moves `c`
/// into `q` and back to the front of `p`.
const MOVED_BACK_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <name lang=\"en\" content=\"C\">\n",
    "        <xmi:Extension xmlns:v=\"urn:v\" extender=\"t\" />\n",
    "      </name>\n",
    "      <note xmi:id=\"n\">\n",
    "        <content>\n",
    "          <value lang=\"en\" content=\"N\">\n",
    "            <xmi:Extension xmlns:v=\"urn:v\" extender=\"u\" />\n",
    "          </value>\n",
    "        </content>\n",
    "        <m xmlns:v=\"urn:v\" />\n",
    "      </note>\n",
    "      <foo xmlns:v=\"urn:v\" />\n",
    "      <bar xmlns:v=\"urn:v\"><baz /></bar>\n",
    "    </argumentElement>\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"d\" />\n",
    "  </sacm:ArgumentPackage>\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\" />\n",
    "</xmi:XMI>\n",
);

/// The document copies are made into: `xmi:XMI` keeps a binding of `w`, and
/// the root `q` one of `v`.
const COPY_TARGET: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                           xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                           xmlns:w=\"urn:w\" w:b=\"1\"><sacm:ArgumentPackage xmi:id=\"q\" \
                           xmlns:v=\"urn:v\" v:a=\"1\"/></xmi:XMI>";

/// The document copies are made from: a Claim `c` keeping `<foo/>` and
/// `<bar>`, whose `<baz>` binds `v`.
const COPY_SOURCE: &str = "<sacm:ArgumentPackage \
                           xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                           xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"p\">\
                           <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name lang=\"en\" \
                           content=\"C\"/><foo/><bar><baz xmlns:v=\"urn:v\"/></bar>\
                           </argumentElement></sacm:ArgumentPackage>";

/// The designed tolerant write of [`COPY_TARGET`] after a copy of `c` into `q`.
const COPIED_INTO_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:w=\"urn:w\" w:b=\"1\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <name lang=\"en\" content=\"C\" />\n",
    "      <foo xmlns:v=\"urn:v\" xmlns:w=\"urn:w\" />\n",
    "      <bar xmlns:v=\"urn:v\" xmlns:w=\"urn:w\"><baz /></bar>\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "</xmi:XMI>\n",
);

/// The designed tolerant write of [`COPY_TARGET`] after a copy of `p` as a
/// root.
const COPIED_ROOT_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:w=\"urn:w\" w:b=\"1\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\" />\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <name lang=\"en\" content=\"C\" />\n",
    "      <foo xmlns:w=\"urn:w\" />\n",
    "      <bar xmlns:w=\"urn:w\"><baz xmlns:v=\"urn:v\" /></bar>\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "</xmi:XMI>\n",
);

/// A Claim `c` keeping `<foo/>`, inside the root `q`, which keeps a binding
/// of `v`, and an empty root `p`.
const OUT: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                   xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
                   <sacm:ArgumentPackage xmi:id=\"p\"/><sacm:ArgumentPackage xmi:id=\"q\" \
                   xmlns:v=\"urn:v\" v:a=\"1\"><argumentElement xmi:type=\"sacm:Claim\" \
                   xmi:id=\"c\"><foo/></argumentElement></sacm:ArgumentPackage></xmi:XMI>";

/// The designed tolerant write of [`OUT`] after `MoveElement::new("c", "p")`.
const MOVED_OUT_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <foo xmlns:v=\"urn:v\" />\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\" />\n",
    "</xmi:XMI>\n",
);

/// A Claim `c` whose Note `n` keeps `<m/>` and which keeps `<foo/>`, each
/// binding `v` to `urn:own`, and the root `q`, which keeps a binding of `v`
/// to `urn:v`.
const OWN: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                   xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
                   <sacm:ArgumentPackage xmi:id=\"p\"><argumentElement xmi:type=\"sacm:Claim\" \
                   xmi:id=\"c\"><note xmi:id=\"n\"><content><value lang=\"en\" content=\"N\"/>\
                   </content><m xmlns:v=\"urn:own\"/></note><foo xmlns:v=\"urn:own\"/>\
                   </argumentElement></sacm:ArgumentPackage><sacm:ArgumentPackage xmi:id=\"q\" \
                   xmlns:v=\"urn:v\" v:a=\"1\"/></xmi:XMI>";

/// The designed tolerant write of [`OWN`] after `MoveElement::new("c", "q")`.
const OWN_MOVED_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\" />\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:v=\"urn:v\" v:a=\"1\">\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <note xmi:id=\"n\">\n",
    "        <content>\n",
    "          <value lang=\"en\" content=\"N\" />\n",
    "        </content>\n",
    "        <m xmlns:v=\"urn:own\" />\n",
    "      </note>\n",
    "      <foo xmlns:v=\"urn:own\" />\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "</xmi:XMI>\n",
);

/// A strict document: a Claim `c` with an `xmi:Extension`, in `p`, and the
/// root `q`, whose `x2:uuid` keeps a binding of `x2` to XMI 2.5.1.
const STRICT: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                      xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
                      <sacm:ArgumentPackage xmi:id=\"p\"><name lang=\"en\" content=\"P\"/>\
                      <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"><name lang=\"en\" \
                      content=\"C\"/><xmi:Extension extender=\"t\"/></argumentElement>\
                      </sacm:ArgumentPackage><sacm:ArgumentPackage xmi:id=\"q\" \
                      xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" x2:uuid=\"uq\">\
                      <name lang=\"en\" content=\"Q\"/></sacm:ArgumentPackage></xmi:XMI>";

/// The designed strict write of [`STRICT`] after `MoveElement::new("c", "q")`.
const STRICT_MOVED_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<xmi:XMI xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\">\n",
    "  <sacm:ArgumentPackage xmi:id=\"p\">\n",
    "    <name lang=\"en\" content=\"P\" />\n",
    "  </sacm:ArgumentPackage>\n",
    "  <sacm:ArgumentPackage xmi:id=\"q\" xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" ",
    "x2:uuid=\"uq\">\n",
    "    <name lang=\"en\" content=\"Q\" />\n",
    "    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\n",
    "      <name lang=\"en\" content=\"C\" />\n",
    "      <xmi:Extension xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" extender=\"t\" />\n",
    "    </argumentElement>\n",
    "  </sacm:ArgumentPackage>\n",
    "</xmi:XMI>\n",
);

/// Two Claims with an `xmi:uuid` and an `xmi:label`, one of each written with
/// the prefix `x2`, bound to XMI 2.5.1 on the root.
const UUID: &str = "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                    xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                    xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"p\">\
                    <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\" x2:uuid=\"u1\" \
                    xmi:label=\"l\"/><argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"e\" \
                    x2:uuid=\"u2\" x2:label=\"m\"/></sacm:ArgumentPackage>";

/// The designed write of [`UUID`], in either mode, after a copy of `c` and
/// `e` into `p`.
const UUID_COPIED_WRITTEN: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" ",
    "xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmi:id=\"p\">\n",
    "  <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\" ",
    "xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" x2:uuid=\"u1\" xmi:label=\"l\" />\n",
    "  <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"e\" ",
    "xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" x2:uuid=\"u2\" x2:label=\"m\" />\n",
    "  <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"claim_1\" xmi:label=\"l\" />\n",
    "  <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"claim_2\" ",
    "xmlns:x2=\"http://www.omg.org/spec/XMI/20131001\" x2:label=\"m\" />\n",
    "</sacm:ArgumentPackage>\n",
);

/// The document `input` reads as in `mode`, which must succeed; in strict mode
/// with no diagnostic.
fn read_document(what: &str, input: &str, mode: Mode) -> Document {
    let output = match xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode)) {
        Ok(output) => output,
        Err(error) => panic!("{EDIT_ROW}: {what}: the {mode} read refuses it: {error}"),
    };
    if mode == Mode::Strict {
        assert!(
            output.diagnostics().is_empty(),
            "{EDIT_ROW}: {what}: the strict read gives diagnostics: {:?}",
            output.diagnostics()
        );
    }
    output.into_document()
}

/// The ids as text.
fn ids(ids: &[ElementId]) -> Vec<&str> {
    ids.iter().map(ElementId::as_str).collect()
}

/// Asserts that `doc`, edited, writes in `mode` exactly `designed`, reads back
/// in `mode` (with no diagnostic in strict mode) `==` to `doc`, and writes the
/// same bytes again.
fn assert_edited_round_trip(what: &str, doc: &Document, mode: Mode, designed: &str) {
    let options = WriteOptions::default().with_mode(mode);
    let text = match xmi::write(doc, &options) {
        Ok(text) => text,
        Err(error) => panic!("{EDIT_ROW}: {what}: the {mode} write refuses it: {error}"),
    };
    assert!(
        text == designed,
        "{EDIT_ROW}: {what}: the {mode} write is not the designed text:\n{text}\n--- designed\n\
         {designed}"
    );
    let again = match xmi::read(text.as_bytes(), &ReadOptions::default().with_mode(mode)) {
        Ok(output) => output,
        Err(error) => panic!("{EDIT_ROW}: {what}: the {mode} write does not read back: {error}"),
    };
    if mode == Mode::Strict {
        assert!(
            again.diagnostics().is_empty(),
            "{EDIT_ROW}: {what}: the strict read back gives diagnostics: {:?}",
            again.diagnostics()
        );
    }
    if again.document() != doc {
        let differences = semantic_compare(doc, again.document());
        panic!(
            "{EDIT_ROW}: {what}: the {mode} write reads back as another document: {} \
             difference(s), first: {:?}\n{text}",
            differences.len(),
            differences.iter().take(3).collect::<Vec<_>>()
        );
    }
    let rewritten = match xmi::write(again.document(), &options) {
        Ok(rewritten) => rewritten,
        Err(error) => panic!("{EDIT_ROW}: {what}: the read back does not write: {error}"),
    };
    assert!(
        rewritten == text,
        "{EDIT_ROW}: {what}: the read back writes other bytes:\n{text}\n---\n{rewritten}"
    );
}

/// The mutation `edit::apply` gives for `operation` on `doc`, which must be
/// accepted.
fn applied(
    what: &str,
    doc: &mut Document,
    operation: impl Into<edit::Operation>,
) -> edit::Mutation {
    match edit::apply(doc, operation) {
        Ok(mutation) => mutation,
        Err(error) => panic!("{EDIT_ROW}: {what}: the edit is refused: {error}"),
    }
}

/// The copy of `elements` of `source` into `parent`, or as roots for `None`.
fn copy_of(what: &str, source: &Document, elements: &[&str], parent: Option<&str>) -> CopyElements {
    let copy = match parent {
        Some(parent) => CopyElements::new(source, elements.iter().copied(), parent),
        None => CopyElements::root(source, elements.iter().copied()),
    };
    copy.unwrap_or_else(|error| panic!("{EDIT_ROW}: {what}: the copy is refused: {error}"))
}

// --- 023.1 A moved element and what it contains --------------------------------------------

#[test]
fn lib_compat_023_a_moved_element_and_what_it_contains_read_back_equal() {
    let what = "c, with its name, a Note and kept content, moved into q, which binds v";
    let mut doc = read_document(what, MOVE, Mode::Tolerant);
    let mutation = applied(what, &mut doc, MoveElement::new("c", "q"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c", "n"],
        "{EDIT_ROW}: {what}: the changed ids"
    );
    assert_edited_round_trip(what, &doc, Mode::Tolerant, MOVED_WRITTEN);
}

// --- 023.2 A copy into a holder or as a root -------------------------------------------------

#[test]
fn lib_compat_023_a_copy_into_a_holder_or_as_a_root_reads_back_equal() {
    let source = read_document("the source", COPY_SOURCE, Mode::Tolerant);
    for (what, elements, parent, created, designed) in [
        (
            "(a) c copied into q, which binds v, in a document whose xmi:XMI binds w",
            &["c"][..],
            Some("q"),
            &["c"][..],
            COPIED_INTO_WRITTEN,
        ),
        (
            "(b) p copied as a root of a document whose xmi:XMI binds w",
            &["p"][..],
            None,
            &["p", "c"][..],
            COPIED_ROOT_WRITTEN,
        ),
    ] {
        let mut doc = read_document(what, COPY_TARGET, Mode::Tolerant);
        let copy = copy_of(what, &source, elements, parent);
        let mutation = applied(what, &mut doc, copy);
        assert_eq!(
            (
                ids(mutation.created_ids()),
                ids(mutation.changed_ids()),
                ids(mutation.deleted_ids())
            ),
            (created.to_vec(), Vec::<&str>::new(), Vec::<&str>::new()),
            "{EDIT_ROW}: {what}: the created, changed and deleted ids"
        );
        assert_edited_round_trip(what, &doc, Mode::Tolerant, designed);
    }
}

// --- 023.3 A fragment moved away keeps its bindings ------------------------------------------

#[test]
fn lib_compat_023_a_fragment_moved_away_keeps_its_bindings_and_reads_back_equal() {
    let what = "c, keeping foo, moved out of q, which binds v, into p";
    let read = read_document(what, OUT, Mode::Tolerant);
    let mut doc = read.clone();
    let mutation = applied(what, &mut doc, MoveElement::new("c", "p"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c"],
        "{EDIT_ROW}: {what}: the changed ids"
    );
    assert_edited_round_trip(what, &doc, Mode::Tolerant, MOVED_OUT_WRITTEN);

    let what = "c moved back into q";
    let mutation = applied(what, &mut doc, MoveElement::new("c", "q"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c"],
        "{EDIT_ROW}: {what}: the changed ids"
    );
    assert!(
        doc == read,
        "{EDIT_ROW}: {what}: the document is not == to the first read: {:?}",
        semantic_compare(&read, &doc)
    );
}

// --- 023.4 A fragment keeps its own binding when moved ----------------------------------------

#[test]
fn lib_compat_023_a_fragment_keeps_its_own_binding_when_moved() {
    let what = "c, whose Note keeps m and which keeps foo, each binding v to urn:own, moved into \
                q, which binds v to urn:v";
    let mut doc = read_document(what, OWN, Mode::Tolerant);
    let mutation = applied(what, &mut doc, MoveElement::new("c", "q"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c"],
        "{EDIT_ROW}: {what}: the changed ids (n is not listed)"
    );
    assert_edited_round_trip(what, &doc, Mode::Tolerant, OWN_MOVED_WRITTEN);
    let text = match xmi::write(&doc, &tolerant_write()) {
        Ok(text) => text,
        Err(error) => panic!("{EDIT_ROW}: {what}: the tolerant write refuses it: {error}"),
    };
    for open in ["<m ", "<foo "] {
        let tag = start_tag(what, &text, open);
        assert!(
            tag.matches(" xmlns:v=").count() == 1 && tag.contains(" xmlns:v=\"urn:own\""),
            "{EDIT_ROW}: {what}: the start tag {open:?} does not declare v once, as urn:own: \
             {tag}\n{text}"
        );
    }
}

// --- 023.5 The changed ids are those compare reports -----------------------------------------

#[test]
fn lib_compat_023_the_changed_ids_are_those_compare_reports() {
    let what = "c moved into q";
    let before = read_document(what, MOVE, Mode::Tolerant);
    let operation: edit::Operation = MoveElement::new("c", "q").into();
    let previewed: Vec<String> = match edit::preview(&before, &operation) {
        Ok(preview) => ids(preview.mutation().changed_ids())
            .into_iter()
            .map(str::to_owned)
            .collect(),
        Err(error) => panic!("{EDIT_ROW}: {what}: the preview is refused: {error}"),
    };
    let mut after = before.clone();
    let mutation = applied(what, &mut after, operation);
    let compared = changes(&before, &after);
    assert_eq!(
        previewed,
        ["c", "n"],
        "{EDIT_ROW}: {what}: the changed ids of the preview"
    );
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c", "n"],
        "{EDIT_ROW}: {what}: the changed ids of the edit"
    );
    assert_eq!(
        ids(compared.changed_ids()),
        ["c", "n"],
        "{EDIT_ROW}: {what}: the changed ids compare::changes reports"
    );
    assert!(
        mutation.created_ids().is_empty()
            && mutation.deleted_ids().is_empty()
            && compared.created_ids().is_empty()
            && compared.deleted_ids().is_empty(),
        "{EDIT_ROW}: {what}: a move creates and deletes nothing"
    );
    let differences = semantic_compare(&before, &after);
    let mut elements: Vec<&str> = Vec::new();
    for id in differences.iter().filter_map(Difference::element_id) {
        if !elements.contains(&id.as_str()) {
            elements.push(id.as_str());
        }
    }
    assert_eq!(
        elements,
        ["c", "n"],
        "{EDIT_ROW}: {what}: the elements semantic_compare names: {differences:?}"
    );
    for id in ["c", "n"] {
        let id = ElementId::from(id);
        assert!(
            differences.contains(&Difference::PreservedContent { id: id.clone() })
                && differences.contains(&Difference::Metadata { id: id.clone() }),
            "{EDIT_ROW}: {what}: {id} has no PreservedContent and Metadata difference: \
             {differences:?}"
        );
    }

    let what = "a batch that moves c into q and back to the front of p";
    let mut doc = before.clone();
    let batch = match edit::apply_all(
        &mut doc,
        [
            MoveElement::new("c", "q"),
            MoveElement::new("c", "p").with_position(0),
        ],
    ) {
        Ok(batch) => batch,
        Err(error) => panic!("{EDIT_ROW}: {what}: the batch is refused: {error}"),
    };
    let compared = changes(&before, &doc);
    assert_eq!(
        (ids(batch.changed_ids()), ids(compared.changed_ids())),
        (vec!["c", "n"], vec!["c", "n"]),
        "{EDIT_ROW}: {what}: the batch's changed ids and those compare::changes reports"
    );
    assert!(
        doc != before,
        "{EDIT_ROW}: {what}: the document is == to the read: its fragments gained no binding"
    );
    assert_edited_round_trip(what, &doc, Mode::Tolerant, MOVED_BACK_WRITTEN);
}

// --- 023.6 A strict document after a move or a copy -----------------------------------------

#[test]
fn lib_compat_023_a_strict_document_after_a_move_or_copy_reads_back_equal() {
    let what = "c, with an xmi:Extension, moved into q, whose x2:uuid binds x2";
    let mut doc = read_document(what, STRICT, Mode::Strict);
    let mutation = applied(what, &mut doc, MoveElement::new("c", "q"));
    assert_eq!(
        ids(mutation.changed_ids()),
        ["c"],
        "{EDIT_ROW}: {what}: the changed ids"
    );
    assert_edited_round_trip(what, &doc, Mode::Strict, STRICT_MOVED_WRITTEN);

    for mode in [Mode::Strict, Mode::Tolerant] {
        let what = format!("a {mode} read: c and e, with an x2:uuid each, copied into p");
        let mut doc = read_document(&what, UUID, mode);
        let copy = copy_of(&what, &doc.clone(), &["c", "e"], Some("p"));
        let mutation = applied(&what, &mut doc, copy);
        assert_eq!(
            ids(mutation.created_ids()),
            ["claim_1", "claim_2"],
            "{EDIT_ROW}: {what}: the created ids"
        );
        assert_edited_round_trip(&what, &doc, mode, UUID_COPIED_WRITTEN);
    }
}

// --- 023.7 A move lists only the elements whose fragments gain a binding ----------------

/// `p` holding the ArgumentPackage `c`, which holds the Claim `n` whose content is
/// `inner`, beside an empty root `q`. Neither root binds anything for kept content, so
/// moving `c` into `q` gives no fragment of `n` a binding it lacks.
fn unchanged_below_a_move(inner: &str) -> String {
    format!(
        r#"<xmi:XMI xmlns:xmi="{XMI_NS}" xmlns:sacm="{SACM_NS}"><sacm:ArgumentPackage xmi:id="p"><argumentElement xmi:type="sacm:ArgumentPackage" xmi:id="c"><argumentElement xmi:type="sacm:Claim" xmi:id="n">{inner}</argumentElement></argumentElement></sacm:ArgumentPackage><sacm:ArgumentPackage xmi:id="q"/></xmi:XMI>"#
    )
}

#[test]
fn lib_compat_023_a_move_lists_only_the_elements_whose_fragments_gain_a_binding() {
    for (what, inner) in [
        (
            "(a) n's description content holds an xmi:Extension",
            r#"<description xmi:id="d"><content><xmi:Extension extender="r"/><value lang="en" content="N"/></content></description>"#,
        ),
        (
            "(b) n's name holds an xmi:Extension",
            r#"<name lang="en" content="N"><xmi:Extension extender="r"/></name>"#,
        ),
    ] {
        let input = unchanged_below_a_move(inner);
        let mut doc = read_document(what, &input, Mode::Tolerant);
        let mutation = applied(what, &mut doc, MoveElement::new("c", "q"));
        assert_eq!(
            ids(mutation.changed_ids()),
            ["c"],
            "{EDIT_ROW}: {what}: the changed ids of moving c into q"
        );
    }
}
