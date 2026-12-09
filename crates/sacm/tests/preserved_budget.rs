//! What preserved content keeps counts against the size limit (LIB-SEC-023;
//! ADR 0041 amendment 5).
//!
//! Each element that preserved content keeps counts 240 bytes against the
//! size limit, and each attribute it keeps 96, besides their namespace text,
//! in both modes. An element is counted at its `<`, with its attributes and
//! its namespace text, as one sum; an attribute kept on a SACM element or on
//! `xmi:XMI` at its name, with its namespace text. The first count that
//! passes the limit refuses the read there: `ReadError::LimitExceeded {
//! InputBytes, max }`, template `SACM-SEC-003/kept-content`, argument `max`.
//! Text and namespace declarations have no fixed cost. Diagnostics still
//! count 160 bytes and their text where they are emitted (LIB-SEC-022,
//! `SACM-SEC-003/kept-text`): a top-level preserved element's after its
//! subtree, a preserved attribute's after its 96.
//!
//! Every input is built from the pinned root start of an ArgumentPackage
//! (133 bytes with the id `p`, as in `diagnostic_budget.rs`) and its end tag,
//! and its length is asserted, so a change of the input fails here rather
//! than shifting the arithmetic. Each table is checked against the rule
//! before it is checked against a read. What a read takes in memory for the
//! largest inputs that the budget admits is measured in
//! `preserved_budget_memory.rs`.

use std::fmt::Write as _;

use sacm::diagnostic::{Diagnostic, Severity, SourceLocation};
use sacm::model::ElementId;
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput};

const ROW: &str = "LIB-SEC-023";

const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

/// The start tag of a root ArgumentPackage `p`: 133 bytes.
const ROOT_START: &str = concat!(
    "<sacm:ArgumentPackage",
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmi:id=\"p\">",
);

const ROOT_END: &str = "</sacm:ArgumentPackage>";

/// What each element that preserved content keeps counts besides its
/// namespace text.
const ELEMENT_BYTES: u64 = 240;

/// What each attribute that preserved content keeps counts besides its
/// namespace text.
const ATTRIBUTE_BYTES: u64 = 96;

/// What each kept diagnostic counts besides its text (LIB-SEC-022).
const DIAGNOSTIC_BYTES: u64 = 160;

/// The default size limit, 32 MiB.
const DEFAULT_INPUT_BYTES: u64 = 33_554_432;

/// The template of a refusal at a kept element or attribute.
const KEPT_CONTENT: &str = "SACM-SEC-003/kept-content";

/// The template of a refusal at a kept diagnostic (LIB-SEC-022).
const KEPT_TEXT: &str = "SACM-SEC-003/kept-text";

/// The template of a refusal at namespace text kept apart from a kept
/// element or attribute (LIB-SEC-003, LIB-COMPAT-022).
const KEPT_NAMESPACES: &str = "SACM-SEC-003/kept-namespaces";

/// The template of a preserved element's diagnostic.
const ELEMENT_KEPT: &str = "SACM-XMI-003/element-kept";

/// The template of a preserved attribute's diagnostic.
const ATTRIBUTE_KEPT: &str = "SACM-XMI-003/attribute-kept";

/// The text of the SACM-XMI-003 diagnostic of a preserved `x` directly in
/// the root `p`: `x` (1), `ArgumentPackage` (15), `p` (1) and the affected
/// `p` (1).
const ELEMENT_DIAGNOSTIC_TEXT: u64 = 1 + 15 + 1 + 1;

// --- Helpers ---------------------------------------------------------------------------

fn under(max: u64, mode: Mode) -> ReadOptions {
    ReadOptions::default()
        .with_mode(mode)
        .with_limits(Limits::default().with_max_input_bytes(max))
}

/// The severity of a SACM-XMI-003 diagnostic in `mode`.
fn severity_in(mode: Mode) -> Severity {
    if mode == Mode::Strict {
        Severity::Error
    } else {
        Severity::Warning
    }
}

/// The column of byte `offset` of a one-line ASCII input.
fn column_of(offset: usize) -> u32 {
    u32::try_from(offset + 1)
        .unwrap_or_else(|_| panic!("{ROW}: setup: the offset {offset} is no column"))
}

/// The location of `column` on line 1.
fn at_column(column: u32) -> SourceLocation {
    SourceLocation::new(1, column)
        .unwrap_or_else(|| panic!("{ROW}: setup: (1, {column}) is no location"))
}

/// The byte offset of the `n`th (0-based) `needle` in `text`.
fn nth_offset(text: &str, needle: &str, n: usize) -> usize {
    match text.match_indices(needle).nth(n) {
        Some((offset, _)) => offset,
        None => panic!("{ROW}: setup: {needle:?} is not in the input {n} times and more"),
    }
}

/// The read of `input` with `options`, which must succeed.
fn read_ok(what: &str, input: &str, options: &ReadOptions) -> ReadOutput {
    match xmi::read(input.as_bytes(), options) {
        Ok(output) => output,
        Err(error) => panic!("{ROW}: {what}: the read refuses it: {error:?} ({error})"),
    }
}

/// The refusal of `input` with `options`.
fn refusal(what: &str, input: &str, options: &ReadOptions) -> ReadError {
    match xmi::read(input.as_bytes(), options) {
        Ok(output) => panic!(
            "{ROW}: {what}: the read returns a document, with {} diagnostics",
            output.diagnostics().len()
        ),
        Err(error) => error,
    }
}

/// The arguments of `error` as `(name, count)`; a Text shows as `None`.
fn counts_of(error: &ReadError) -> Vec<(&'static str, Option<u64>)> {
    error
        .arguments()
        .iter()
        .map(|argument| (argument.name(), argument.value().as_count()))
        .collect()
}

/// The English of a refusal of `template` under `max` at `column`.
fn display(template: &str, max: u64, column: u32) -> String {
    let what = match template {
        KEPT_CONTENT => "the elements, attributes and namespace text that preserved content keeps",
        KEPT_NAMESPACES => "the namespace names and bindings that preserved content keeps",
        _ => "the namespace text and diagnostics that the read keeps",
    };
    format!("{what} come to more than the size limit of {max} bytes at line 1, column {column}")
}

/// Asserts that `input`, read with `options(mode)` in both modes alike, is
/// `LimitExceeded` for the input's size with `max` at line 1, `column`, with
/// the code SACM-SEC-003, `template`, the one argument `max` and its Display.
fn assert_refused_with(
    what: &str,
    input: &str,
    options: impl Fn(Mode) -> ReadOptions,
    max: u64,
    template: &str,
    column: u32,
) {
    assert_refused_in(&MODES, what, input, options, max, template, column);
}

/// [`assert_refused_with`] in `modes` only, which refuse alike.
fn assert_refused_in(
    modes: &[Mode],
    what: &str,
    input: &str,
    options: impl Fn(Mode) -> ReadOptions,
    max: u64,
    template: &str,
    column: u32,
) {
    let location = at_column(column);
    let Some((&first, rest)) = modes.split_first() else {
        panic!("{ROW}: {what}: setup: no mode to read in");
    };
    let refused = refusal(what, input, &options(first));
    for &mode in rest {
        let other = refusal(what, input, &options(mode));
        assert_eq!(
            other, refused,
            "{ROW}: {what}: the modes refuse differently"
        );
    }
    let ReadError::LimitExceeded {
        limit,
        max: limit_max,
        location: limit_location,
        ..
    } = &refused
    else {
        panic!("{ROW}: {what}: not LimitExceeded: {refused:?}");
    };
    assert_eq!(
        (*limit, *limit_max, *limit_location),
        (Limit::InputBytes, max, Some(location)),
        "{ROW}: {what}: the limit, its value and the location of {refused}"
    );
    assert_eq!(
        (
            refused.code().as_str(),
            refused.template(),
            refused.location()
        ),
        ("SACM-SEC-003", template, Some(location)),
        "{ROW}: {what}: code(), template() and location()"
    );
    assert_eq!(
        counts_of(&refused),
        [("max", Some(max))],
        "{ROW}: {what}: the arguments"
    );
    assert_eq!(
        refused.to_string(),
        display(template, max, column),
        "{ROW}: {what}: the Display of the refusal"
    );
}

/// Asserts that every one of `diagnostics` has `template` and the severity
/// of SACM-XMI-003 in `mode`.
fn assert_all(what: &str, diagnostics: &[Diagnostic], template: &str, mode: Mode) {
    let severity = severity_in(mode);
    if let Some(other) = diagnostics
        .iter()
        .position(|found| found.template() != template || found.severity() != severity)
    {
        panic!(
            "{ROW}: {what}: a {mode:?} read's diagnostic {other} is not a {severity:?} {template}: \
             {:?}",
            diagnostics[other]
        );
    }
}

/// Asserts that `input` reads with `options(mode)` in both modes with
/// exactly `count` diagnostics, each of `template`.
fn assert_reads_with(
    what: &str,
    input: &str,
    options: impl Fn(Mode) -> ReadOptions,
    count: usize,
    template: &str,
) {
    for mode in MODES {
        let output = read_ok(what, input, &options(mode));
        let diagnostics = output.diagnostics();
        assert_eq!(
            diagnostics.len(),
            count,
            "{ROW}: {what}: a {mode:?} read keeps another number of diagnostics"
        );
        assert_all(what, diagnostics, template, mode);
    }
}

/// One count the read adds, in the order it adds them: `bytes` at byte
/// `offset`, refused there with `template` once the sum passes the limit.
#[derive(Clone, Copy, Debug)]
struct Charge {
    bytes: u64,
    offset: usize,
    template: &'static str,
}

/// The template and offset of the first of `charges` whose running sum
/// passes `max`, or `None` if none does.
fn first_passing(charges: &[Charge], max: u64) -> Option<(&'static str, usize)> {
    let mut kept: u64 = 0;
    for charge in charges {
        kept = kept.saturating_add(charge.bytes);
        if kept > max {
            return Some((charge.template, charge.offset));
        }
    }
    None
}

/// What a size limit does to an input: refuses it with a template at a
/// column, or reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Refused(&'static str, u32),
    Reads,
}

/// Checks each `(max, outcome)` of `table` first against `charges` (the
/// rule), then against a read of `input` in both modes. A read keeps
/// `count` diagnostics of `template`.
fn assert_table(
    what: &str,
    input: &str,
    charges: &[Charge],
    table: &[(u64, Outcome)],
    count: usize,
    template: &str,
) {
    for &(max, outcome) in table {
        let what = format!("{what} under a size limit of {max}");
        let predicted = match first_passing(charges, max) {
            Some((template, offset)) => Outcome::Refused(template, column_of(offset)),
            None => Outcome::Reads,
        };
        assert_eq!(
            predicted, outcome,
            "{ROW}: setup: {what}: the table is not what the rule gives"
        );
        match outcome {
            Outcome::Refused(template, column) => {
                assert_refused_with(&what, input, |mode| under(max, mode), max, template, column);
            }
            Outcome::Reads => {
                assert_reads_with(&what, input, |mode| under(max, mode), count, template);
            }
        }
    }
}

/// `R<x>` + `count` × `child` + `</x>E`: one preserved `x` in the root `p`.
fn one_x_holding(child: &str, count: usize) -> String {
    format!("{ROOT_START}<x>{}</x>{ROOT_END}", child.repeat(count))
}

/// The charges of [`one_x_holding`] whose children each keep `attributes`
/// attributes, at their `<`, found by `needle`: `x` with no attribute, each
/// child, then `x`'s diagnostic at its `<`.
fn charges_of_one_x(input: &str, needle: &str, count: usize, attributes: u64) -> Vec<Charge> {
    let x = nth_offset(input, "<x>", 0);
    let mut charges = vec![Charge {
        bytes: ELEMENT_BYTES,
        offset: x,
        template: KEPT_CONTENT,
    }];
    for n in 0..count {
        charges.push(Charge {
            bytes: ELEMENT_BYTES + attributes * ATTRIBUTE_BYTES,
            offset: nth_offset(input, needle, n),
            template: KEPT_CONTENT,
        });
    }
    charges.push(Charge {
        bytes: DIAGNOSTIC_BYTES + ELEMENT_DIAGNOSTIC_TEXT,
        offset: x,
        template: KEPT_TEXT,
    });
    charges
}

// --- 1. The rule -----------------------------------------------------------------------

/// Size limits and what each does to an input.
type Table = [(u64, Outcome); 8];

#[test]
fn lib_sec_023_each_kept_element_counts_240_bytes_and_each_kept_attribute_96() {
    use Outcome::{Reads, Refused};
    assert_eq!(
        (ROOT_START.len(), ROOT_END.len()),
        (133, 23),
        "{ROW}: setup: the pinned root"
    );
    // Each input is one preserved `x` holding ten `y`. `x` is counted at its
    // `<` (column 134), 240, then each `y` at its `<`, 240 and 96 for each
    // attribute; none is in a namespace. `x`'s diagnostic, 160 and 18 of
    // text, is counted at its `<` after its subtree.
    let inputs: [(&str, &str, u64, usize, Table); 3] = [
        (
            "E: ten <y/>",
            "<y/>",
            0,
            203,
            [
                (239, Refused(KEPT_CONTENT, 134)),
                (240, Refused(KEPT_CONTENT, 137)),
                (479, Refused(KEPT_CONTENT, 137)),
                (480, Refused(KEPT_CONTENT, 141)),
                (2_639, Refused(KEPT_CONTENT, 173)),
                (2_640, Refused(KEPT_TEXT, 134)),
                (2_817, Refused(KEPT_TEXT, 134)),
                (2_818, Reads),
            ],
        ),
        (
            "A: ten <y a=\"\"/>",
            "<y a=\"\"/>",
            1,
            253,
            [
                (575, Refused(KEPT_CONTENT, 137)),
                (576, Refused(KEPT_CONTENT, 146)),
                (911, Refused(KEPT_CONTENT, 146)),
                (912, Refused(KEPT_CONTENT, 155)),
                (3_599, Refused(KEPT_CONTENT, 218)),
                (3_600, Refused(KEPT_TEXT, 134)),
                (3_777, Refused(KEPT_TEXT, 134)),
                (3_778, Reads),
            ],
        ),
        (
            "A2: ten <y a=\"\" b=\"\"/>",
            "<y a=\"\" b=\"\"/>",
            2,
            303,
            [
                (671, Refused(KEPT_CONTENT, 137)),
                (672, Refused(KEPT_CONTENT, 151)),
                (1_103, Refused(KEPT_CONTENT, 151)),
                (1_104, Refused(KEPT_CONTENT, 165)),
                (4_559, Refused(KEPT_CONTENT, 263)),
                (4_560, Refused(KEPT_TEXT, 134)),
                (4_737, Refused(KEPT_TEXT, 134)),
                (4_738, Reads),
            ],
        ),
    ];
    for (what, child, attributes, len, table) in inputs {
        let input = one_x_holding(child, 10);
        assert_eq!(input.len(), len, "{ROW}: setup: the size of input {what}");
        let charges = charges_of_one_x(&input, "<y", 10, attributes);
        let total: u64 = charges.iter().map(|charge| charge.bytes).sum();
        assert_eq!(
            total,
            11 * ELEMENT_BYTES + 10 * attributes * ATTRIBUTE_BYTES + 178,
            "{ROW}: setup: what input {what} keeps"
        );
        assert_table(what, &input, &charges, &table, 1, ELEMENT_KEPT);
    }
    // The refusal at the first count, in words.
    let input = one_x_holding("<y/>", 10);
    let error = refusal(
        "E under a size limit of 239",
        &input,
        &under(239, Mode::Strict),
    );
    assert_eq!(
        (
            error.code().as_str(),
            error.template(),
            counts_of(&error),
            error.to_string()
        ),
        (
            "SACM-SEC-003",
            KEPT_CONTENT,
            vec![("max", Some(239))],
            "the elements, attributes and namespace text that preserved content keeps come to \
             more than the size limit of 239 bytes at line 1, column 134"
                .to_owned()
        ),
        "{ROW}: E under a size limit of 239: the code, template, arguments and Display"
    );
}

#[test]
fn lib_sec_023_each_attribute_kept_on_a_sacm_element_counts_96_bytes() {
    use Outcome::{Reads, Refused};
    // A Claim `c` with ten attributes `a` to `j`, none of them SACM 2.3.
    // Each is counted at its name: 96 (no namespace text), then its
    // SACM-XMI-003 diagnostic, 160 and 8 of text: `a` (1), `Claim` (5), `c`
    // (1) and the affected `c` (1).
    let mut attributes = String::new();
    for name in 'a'..='j' {
        let _ = write!(attributes, " {name}=\"\"");
    }
    let input = format!(
        "{ROOT_START}<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\"{attributes}/>\
         {ROOT_END}"
    );
    assert_eq!(input.len(), 257, "{ROW}: setup: the size of input H");
    let mut charges = Vec::new();
    for (k, name) in ('a'..='j').enumerate() {
        let offset = nth_offset(&input, &format!(" {name}=\"\""), 0) + 1;
        assert_eq!(
            column_of(offset),
            184 + 5 * u32::try_from(k).unwrap_or(u32::MAX),
            "{ROW}: setup: the column of the attribute {name}"
        );
        charges.push(Charge {
            bytes: ATTRIBUTE_BYTES,
            offset,
            template: KEPT_CONTENT,
        });
        charges.push(Charge {
            bytes: DIAGNOSTIC_BYTES + 1 + 5 + 1 + 1,
            offset,
            template: KEPT_TEXT,
        });
    }
    let table = [
        (263, Refused(KEPT_TEXT, 184)),
        (264, Refused(KEPT_CONTENT, 189)),
        (359, Refused(KEPT_CONTENT, 189)),
        (360, Refused(KEPT_TEXT, 189)),
        (2_471, Refused(KEPT_CONTENT, 229)),
        (2_472, Refused(KEPT_TEXT, 229)),
        (2_639, Refused(KEPT_TEXT, 229)),
        (2_640, Reads),
    ];
    assert_table(
        "H: a Claim with ten unknown attributes",
        &input,
        &charges,
        &table,
        10,
        ATTRIBUTE_KEPT,
    );
    // Each diagnostic is at its attribute's name and affects the Claim.
    let output = read_ok(
        "H under a size limit of 2,640",
        &input,
        &under(2_640, Mode::Tolerant),
    );
    let places: Vec<(Option<SourceLocation>, &[ElementId])> = output
        .diagnostics()
        .iter()
        .map(|found| (found.location(), found.affected()))
        .collect();
    let claim = [ElementId::new("c")];
    let expected: Vec<(Option<SourceLocation>, &[ElementId])> = (0..10)
        .map(|k| (Some(at_column(184 + 5 * k)), &claim[..]))
        .collect();
    assert_eq!(
        places, expected,
        "{ROW}: H: the location and the affected ids of each diagnostic"
    );
}

#[test]
fn lib_sec_023_text_and_bindings_have_no_fixed_cost() {
    use Outcome::{Reads, Refused};
    // T: input E with a piece of text after each `y`. The text adds nothing:
    // T keeps what E keeps, 2,818 bytes.
    let input = one_x_holding("<y/>t", 10);
    assert_eq!(input.len(), 213, "{ROW}: setup: the size of input T");
    let charges = charges_of_one_x(&input, "<y", 10, 0);
    assert_table(
        "T: ten <y/>t",
        &input,
        &charges,
        &[(2_817, Refused(KEPT_TEXT, 134)), (2_818, Reads)],
        1,
        ELEMENT_KEPT,
    );
    // N: one preserved `x` that declares `q`. The binding counts its
    // namespace text only, `q` (1), `urn:q` (5) and 10, with the element's
    // 240 as one sum at its `<`: 256. Its diagnostic then counts 178.
    let input = format!("{ROOT_START}<x xmlns:q=\"urn:q\"/>{ROOT_END}");
    assert_eq!(input.len(), 176, "{ROW}: setup: the size of input N");
    let x = nth_offset(&input, "<x", 0);
    let charges = [
        Charge {
            bytes: ELEMENT_BYTES + 1 + 5 + 10,
            offset: x,
            template: KEPT_CONTENT,
        },
        Charge {
            bytes: DIAGNOSTIC_BYTES + ELEMENT_DIAGNOSTIC_TEXT,
            offset: x,
            template: KEPT_TEXT,
        },
    ];
    assert_table(
        "N: one <x xmlns:q=\"urn:q\"/>",
        &input,
        &charges,
        &[
            (255, Refused(KEPT_CONTENT, 134)),
            (256, Refused(KEPT_TEXT, 134)),
            (433, Refused(KEPT_TEXT, 134)),
            (434, Reads),
        ],
        1,
        ELEMENT_KEPT,
    );
    assert_a_gained_binding_has_no_fixed_cost();
}

/// C: a binding a preserved element gains where it is written counts its
/// namespace text only, and stays `kept-namespaces` (LIB-COMPAT-022).
fn assert_a_gained_binding_has_no_fixed_cost() {
    use Outcome::Refused;
    // The root `case` binds `v` to a 200-character URI and keeps `v:a`: 96
    // and 411 of namespace text, the URI (200) and the binding (1 + 200 +
    // 10), at its name, then its diagnostic, 160 and 31 of text (`v:a`,
    // `AssuranceCasePackage`, `case`, the affected `case`). The root `args`
    // holds `<f/>`: 240, then its diagnostic, 160 and 24 (`f`,
    // `ArgumentPackage`, `args`, the affected `args`). Moved into `case` by
    // its proxy, `f` gains the binding of `v`, 211, at `args`'s `<`.
    let uri = format!("urn:{}", "v".repeat(196));
    let input = format!(
        "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
         xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">\
         <sacm:AssuranceCasePackage xmi:id=\"case\" xmlns:v=\"{uri}\" v:a=\"1\">\
         <argumentPackage xmi:idref=\"args\"/></sacm:AssuranceCasePackage>\
         <sacm:ArgumentPackage xmi:id=\"args\"><f/></sacm:ArgumentPackage></xmi:XMI>"
    );
    assert_eq!(input.len(), 505, "{ROW}: setup: the size of input C");
    let attribute = nth_offset(&input, "v:a=", 0);
    let f = nth_offset(&input, "<f/>", 0);
    let args = nth_offset(&input, "<sacm:ArgumentPackage", 0);
    assert_eq!(
        (column_of(args), column_of(f)),
        (433, 469),
        "{ROW}: setup: the columns of args and f"
    );
    let charges = [
        Charge {
            bytes: ATTRIBUTE_BYTES + 200 + (1 + 200 + 10),
            offset: attribute,
            template: KEPT_CONTENT,
        },
        Charge {
            bytes: DIAGNOSTIC_BYTES + 3 + 20 + 4 + 4,
            offset: attribute,
            template: KEPT_TEXT,
        },
        Charge {
            bytes: ELEMENT_BYTES,
            offset: f,
            template: KEPT_CONTENT,
        },
        Charge {
            bytes: DIAGNOSTIC_BYTES + 1 + 15 + 4 + 4,
            offset: f,
            template: KEPT_TEXT,
        },
        Charge {
            bytes: 1 + 200 + 10,
            offset: args,
            template: KEPT_NAMESPACES,
        },
    ];
    assert_table(
        "C: a binding gained where it is written",
        &input,
        &charges,
        &[
            (1_121, Refused(KEPT_TEXT, 469)),
            (1_122, Refused(KEPT_NAMESPACES, 433)),
            (1_332, Refused(KEPT_NAMESPACES, 433)),
        ],
        0,
        ELEMENT_KEPT,
    );
    assert_eq!(
        first_passing(&charges, 1_333),
        None,
        "{ROW}: setup: C under a size limit of 1,333"
    );
    for mode in MODES {
        let output = read_ok("C under a size limit of 1,333", &input, &under(1_333, mode));
        let found: Vec<(&str, Severity)> = output
            .diagnostics()
            .iter()
            .map(|found| (found.template(), found.severity()))
            .collect();
        assert_eq!(
            found,
            [
                (ATTRIBUTE_KEPT, severity_in(mode)),
                (ELEMENT_KEPT, severity_in(mode))
            ],
            "{ROW}: C under a size limit of 1,333: a {mode:?} read's diagnostics"
        );
    }
}

/// An attribute in EMF's XMI namespace, kept as XMI metadata, counts 96 bytes
/// and its namespace text as kept content, as any kept attribute does
/// (LIB-SEC-023; step 2, a surviving hand mutation of the EMF branch). A
/// tolerant read only: a strict read refuses EMF's namespace (SACM-XMI-015).
#[test]
fn lib_sec_023_an_xmi_attribute_in_emf_s_namespace_counts_96_bytes() {
    use Outcome::{Reads, Refused};
    let input = "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                 xmlns:xmi=\"http://www.omg.org/XMI\" xmi:id=\"p\" xmi:uuid=\"u\"/>";
    assert_eq!(input.len(), 133, "{ROW}: setup: the size of the input");
    let id = nth_offset(input, "xmi:id=", 0);
    let uuid = nth_offset(input, "xmi:uuid=", 0);
    assert_eq!(
        (column_of(id), column_of(uuid)),
        (109, 120),
        "{ROW}: setup: the columns of xmi:id and xmi:uuid"
    );
    // The SACM-XMI-015 Warning at `xmi:id`, 160 and 6 of text (`xmi:id`),
    // then `xmi:uuid`, 96 and the 22 bytes of EMF's XMI namespace.
    let charges = [
        Charge {
            bytes: DIAGNOSTIC_BYTES + 6,
            offset: id,
            template: KEPT_TEXT,
        },
        Charge {
            bytes: ATTRIBUTE_BYTES + 22,
            offset: uuid,
            template: KEPT_CONTENT,
        },
    ];
    let tolerant = |max: u64| move |mode: Mode| under(max, mode);
    for (max, outcome) in [
        (165, Refused(KEPT_TEXT, 109)),
        (166, Refused(KEPT_CONTENT, 120)),
        (283, Refused(KEPT_CONTENT, 120)),
        (284, Reads),
    ] {
        let what = format!("xmi:uuid in EMF's namespace under a size limit of {max}");
        let predicted = match first_passing(&charges, max) {
            Some((template, offset)) => Refused(template, column_of(offset)),
            None => Reads,
        };
        assert_eq!(
            predicted, outcome,
            "{ROW}: setup: {what}: the table is not what the rule gives"
        );
        match outcome {
            Refused(template, column) => assert_refused_in(
                &[Mode::Tolerant],
                &what,
                input,
                tolerant(max),
                max,
                template,
                column,
            ),
            Reads => {
                let output = read_ok(&what, input, &under(max, Mode::Tolerant));
                let found: Vec<&str> = output
                    .diagnostics()
                    .iter()
                    .map(Diagnostic::template)
                    .collect();
                assert_eq!(
                    found,
                    ["SACM-XMI-015/emf-xmi-namespace-read"],
                    "{ROW}: {what}: the diagnostics"
                );
            }
        }
    }
}

/// A `lang` that gives a `UtilityElement` no content is kept as an attribute
/// and counts 96 bytes as kept content, then its SACM-XMI-003 diagnostic at
/// the same place, as any kept attribute does (LIB-SEC-023; fix round 1).
#[test]
fn lib_sec_023_a_lang_attribute_kept_on_a_utility_element_counts_96_bytes() {
    use Outcome::{Reads, Refused};
    let notes = (0..10).fold(String::new(), |mut notes, k| {
        let _ = write!(notes, "<note xmi:id=\"n{k}\" lang=\"en\"/>");
        notes
    });
    let input = format!(
        "{ROOT_START}<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\
         <name content=\"C1\"/>{notes}</argumentElement>{ROOT_END}"
    );
    assert_eq!(input.len(), 534, "{ROW}: setup: the size of the input");
    // Each `lang`, unqualified: 96 at its name, then its diagnostic there,
    // 160 and 12 of text (`lang`, `Note`, the note's id and the affected id).
    let mut charges = Vec::new();
    for k in 0..10 {
        let lang = nth_offset(&input, "lang=", k);
        charges.push(Charge {
            bytes: ATTRIBUTE_BYTES,
            offset: lang,
            template: KEPT_CONTENT,
        });
        charges.push(Charge {
            bytes: DIAGNOSTIC_BYTES + 4 + 4 + 2 + 2,
            offset: lang,
            template: KEPT_TEXT,
        });
    }
    let columns: Vec<u32> = (0..10)
        .map(|k| column_of(nth_offset(&input, "lang=", k)))
        .collect();
    assert_eq!(
        (columns[0], columns[1], columns[2], columns[9]),
        (222, 251, 280, 483),
        "{ROW}: setup: the columns of the first three and the tenth lang"
    );
    // A size limit below the input's 534 bytes refuses the input itself, so
    // the table starts at the second note: each note is 268, 96 then 172.
    let table = [
        (534, Refused(KEPT_TEXT, 251)),
        (631, Refused(KEPT_CONTENT, 280)),
        (632, Refused(KEPT_TEXT, 280)),
        (803, Refused(KEPT_TEXT, 280)),
        (2_507, Refused(KEPT_CONTENT, 483)),
        (2_508, Refused(KEPT_TEXT, 483)),
        (2_679, Refused(KEPT_TEXT, 483)),
        (2_680, Reads),
    ];
    assert_table(
        "ten notes, each with a kept lang",
        &input,
        &charges,
        &table,
        10,
        ATTRIBUTE_KEPT,
    );
}

// --- 2. At the defaults ----------------------------------------------------------------

/// The 256 attribute names `aa` to `eV`: the first 256 of `xy`, `x` and `y`
/// over `a` to `z` then `A` to `Z` (the order of slice 0117's Claims).
fn attribute_names() -> Vec<String> {
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
    letters
        .iter()
        .flat_map(|x| letters.iter().map(move |y| format!("{x}{y}")))
        .take(256)
        .collect()
}

/// A root ArgumentPackage `p` holding `count` preserved `<x .../>`, each with
/// the 256 attributes of [`attribute_names`], each with an empty value:
/// 1,540 bytes an `x`.
fn elements_of_256_attributes(count: usize) -> String {
    let mut element = String::from("<x");
    for name in attribute_names() {
        let _ = write!(element, " {name}=\"\"");
    }
    element.push_str("/>");
    assert_eq!(element.len(), 1_540, "{ROW}: setup: the size of an <x>");
    let mut input = String::with_capacity(ROOT_START.len() + count * 1_540 + ROOT_END.len());
    input.push_str(ROOT_START);
    for _ in 0..count {
        input.push_str(&element);
    }
    input.push_str(ROOT_END);
    input
}

#[test]
fn lib_sec_023_preserved_content_is_refused_at_the_predicted_element_at_the_defaults() {
    let defaults = |mode: Mode| ReadOptions::default().with_mode(mode);
    // One `x` holding `<y a=""/>t`s: 240 for `x`, then 336 for each `y`, and
    // `x`'s diagnostic, 178. 240 + 99,863 x 336 + 178 = 33,554,386 <=
    // 33,554,432; 240 + 99,864 x 336 = 33,554,544 passes at the 99,864th `y`.
    let per_y = ELEMENT_BYTES + ATTRIBUTE_BYTES;
    assert!(
        ELEMENT_BYTES + 99_863 * per_y + 178 == 33_554_386
            && ELEMENT_BYTES + 99_864 * per_y == 33_554_544
            && 33_554_386 <= DEFAULT_INPUT_BYTES
            && 33_554_544 > DEFAULT_INPUT_BYTES,
        "{ROW}: setup: the y where the count passes the default limit"
    );
    let input = one_x_holding("<y a=\"\"/>t", 99_864);
    assert_eq!(
        input.len(),
        998_803,
        "{ROW}: setup: the size of 99,864 <y a=\"\"/>t"
    );
    let offset = nth_offset(&input, "<y", 99_863);
    assert_eq!(
        column_of(offset),
        998_767,
        "{ROW}: setup: the 99,864th <y is at line 1, column 998,767"
    );
    assert_refused_with(
        "99,864 preserved <y a=\"\"/>t at the defaults",
        &input,
        defaults,
        DEFAULT_INPUT_BYTES,
        KEPT_CONTENT,
        998_767,
    );
    drop(input);
    let input = one_x_holding("<y a=\"\"/>t", 99_863);
    assert_eq!(
        input.len(),
        998_793,
        "{ROW}: setup: the size of 99,863 <y a=\"\"/>t"
    );
    assert_reads_with(
        "99,863 preserved <y a=\"\"/>t at the defaults",
        &input,
        defaults,
        1,
        ELEMENT_KEPT,
    );
    drop(input);

    // `x`s of 256 attributes, each counted at its `<`: 240 + 256 x 96 =
    // 24,816, then its diagnostic, 178: 24,994 an `x`. 1,342 x 24,994 =
    // 33,541,948 <= 33,554,432; 33,541,948 + 24,816 = 33,566,764 passes at
    // the 1,343rd `x`. 256 attributes are the default attribute limit.
    let names = attribute_names();
    assert_eq!(
        (names.len(), names[0].as_str(), names[255].as_str()),
        (256, "aa", "eV"),
        "{ROW}: setup: the attribute names"
    );
    let per_x = ELEMENT_BYTES + 256 * ATTRIBUTE_BYTES;
    assert!(
        per_x == 24_816
            && 1_342 * (per_x + 178) == 33_541_948
            && 33_541_948 <= DEFAULT_INPUT_BYTES
            && 33_541_948 + per_x == 33_566_764
            && 33_566_764 > DEFAULT_INPUT_BYTES,
        "{ROW}: setup: the x where the count passes the default limit"
    );
    let input = elements_of_256_attributes(1_342);
    assert_eq!(
        input.len(),
        2_066_836,
        "{ROW}: setup: the size of 1,342 <x>"
    );
    assert_reads_with(
        "1,342 preserved <x> of 256 attributes at the defaults",
        &input,
        defaults,
        1_342,
        ELEMENT_KEPT,
    );
    drop(input);
    // The 33.5 MB input of 21,788 `x` is read in tolerant mode only: a debug
    // build takes about a minute to parse it in each mode, and the 1,343-`x`
    // input shows that both modes refuse at the same `x` (the lead, slice
    // 0121).
    for (count, len, modes) in [
        (1_343, 2_068_376, &MODES[..]),
        (21_788, 33_553_676, &[Mode::Tolerant][..]),
    ] {
        let input = elements_of_256_attributes(count);
        assert_eq!(input.len(), len, "{ROW}: setup: the size of {count} <x>");
        let offset = nth_offset(&input, "<x", 1_342);
        assert_eq!(
            (offset, column_of(offset)),
            (ROOT_START.len() + 1_342 * 1_540, 2_066_814),
            "{ROW}: setup: the 1,343rd <x is at line 1, column 2,066,814"
        );
        assert_refused_in(
            modes,
            &format!("{count} preserved <x> of 256 attributes at the defaults"),
            &input,
            defaults,
            DEFAULT_INPUT_BYTES,
            KEPT_CONTENT,
            2_066_814,
        );
    }
}
