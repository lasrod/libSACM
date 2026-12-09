//! What the diagnostics a read keeps count against the size limit
//! (LIB-SEC-022; ADR 0041 amendment 4).
//!
//! Each diagnostic a read keeps counts 160 bytes against the size limit,
//! about the size of a `Diagnostic` on a 64-bit target, besides the bytes of
//! its text arguments and of its affected ids, as one sum where it is
//! emitted, in both modes. The first diagnostic whose count passes the limit
//! refuses the read there: `ReadError::LimitExceeded { InputBytes, max }`,
//! template `SACM-SEC-003/kept-text`, argument `max`. So a read keeps at most
//! `max_input_bytes / 160` diagnostics, 209,715 at the defaults.
//!
//! Since slice 0121 each element that preserved content keeps counts 240
//! bytes too, at its `<`, and each attribute 96, at its name, besides their
//! namespace text (LIB-SEC-023, ADR 0041 amendment 5, template
//! `SACM-SEC-003/kept-content`): a preserved `<x/>` counts 240 and then its
//! diagnostic, and a preserved attribute 96 and then its diagnostic.
//!
//! Every input is built from the pinned root start of an ArgumentPackage
//! (133 bytes with the id `p`) and its end tag, and its length is asserted,
//! so a change of the input fails here rather than shifting the arithmetic.
//! What a read takes in memory for the largest inputs that the budget admits
//! is measured in `diagnostic_budget_memory.rs`.

use std::fmt::Write as _;

use sacm::diagnostic::{Diagnostic, Severity, SourceLocation};
use sacm::model::ElementId;
use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput};

const ROW: &str = "LIB-SEC-022";

const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

/// The namespace declarations of a root: `sacm` and `xmi`.
const NS: &str = concat!(
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
);

/// The start tag of a root ArgumentPackage `p`: 133 bytes.
const ROOT_START: &str = concat!(
    "<sacm:ArgumentPackage",
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    " xmi:id=\"p\">",
);

const ROOT_END: &str = "</sacm:ArgumentPackage>";

/// What each kept diagnostic counts besides its text.
const DIAGNOSTIC_BYTES: u64 = 160;

/// What each element preserved content keeps counts besides its namespace
/// text (LIB-SEC-023).
const ELEMENT_BYTES: u64 = 240;

/// What each attribute preserved content keeps counts besides its namespace
/// text (LIB-SEC-023).
const ATTRIBUTE_BYTES: u64 = 96;

/// The default size limit, 32 MiB.
const DEFAULT_INPUT_BYTES: u64 = 33_554_432;

/// The template of the refusal at a diagnostic.
const KEPT_TEXT: &str = "SACM-SEC-003/kept-text";

/// The template of the refusal at a kept element or attribute (LIB-SEC-023).
const KEPT_CONTENT: &str = "SACM-SEC-003/kept-content";

/// The template of each preserved `<x/>`'s diagnostic.
const ELEMENT_KEPT: &str = "SACM-XMI-003/element-kept";

/// The template of each preserved attribute's diagnostic.
const ATTRIBUTE_KEPT: &str = "SACM-XMI-003/attribute-kept";

// --- Helpers ---------------------------------------------------------------------------

fn options(mode: Mode) -> ReadOptions {
    ReadOptions::default().with_mode(mode)
}

/// `options(mode)` under `limits`.
fn under(limits: Limits, mode: Mode) -> ReadOptions {
    options(mode).with_limits(limits)
}

/// The default limits but the size limit, which is `max`.
fn size(max: u64) -> Limits {
    Limits::default().with_max_input_bytes(max)
}

/// The severity of a SACM-XMI-003 diagnostic in `mode`: an Error in strict
/// mode, a Warning in tolerant mode.
fn severity_in(mode: Mode) -> Severity {
    if mode == Mode::Strict {
        Severity::Error
    } else {
        Severity::Warning
    }
}

/// The location of byte `offset` of a one-line input: line 1, the column
/// one more than the offset (each input is ASCII).
fn at_offset(offset: usize) -> SourceLocation {
    let column = u32::try_from(offset + 1)
        .unwrap_or_else(|_| panic!("{ROW}: setup: the offset {offset} is no column"));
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

/// Asserts that `input`, read under `limits` in both modes alike, is
/// `LimitExceeded` for the input's size with the limit's value at
/// `location`, with the code SACM-SEC-003, the template
/// `SACM-SEC-003/kept-text`, the one argument `max` and its Display.
fn assert_kept_text_refusal(what: &str, input: &str, limits: Limits, location: SourceLocation) {
    assert_budget_refusal(what, input, limits, KEPT_TEXT, location);
}

/// Asserts that `input`, read under `limits` in both modes alike, is
/// `LimitExceeded` for the input's size with the limit's value at
/// `location`, with the code SACM-SEC-003, `template` (`kept-text` or
/// `kept-content`), the one argument `max` and its Display.
fn assert_budget_refusal(
    what: &str,
    input: &str,
    limits: Limits,
    template: &str,
    location: SourceLocation,
) {
    let max = limits.max_input_bytes();
    let strict = refusal(what, input, &under(limits, Mode::Strict));
    let tolerant = refusal(what, input, &under(limits, Mode::Tolerant));
    assert_eq!(
        tolerant, strict,
        "{ROW}: {what}: the modes refuse differently"
    );
    let ReadError::LimitExceeded {
        limit,
        max: limit_max,
        location: limit_location,
        ..
    } = &strict
    else {
        panic!("{ROW}: {what}: not LimitExceeded: {strict:?}");
    };
    assert_eq!(
        (*limit, *limit_max, *limit_location),
        (Limit::InputBytes, max, Some(location)),
        "{ROW}: {what}: the limit, its value and the location of {strict}"
    );
    assert_eq!(
        (strict.code().as_str(), strict.template(), strict.location()),
        ("SACM-SEC-003", template, Some(location)),
        "{ROW}: {what}: code(), template() and location()"
    );
    assert_eq!(
        counts_of(&strict),
        [("max", Some(max))],
        "{ROW}: {what}: the arguments"
    );
    let kept = if template == KEPT_CONTENT {
        "the elements, attributes and namespace text that preserved content keeps"
    } else {
        "the namespace text and diagnostics that the read keeps"
    };
    assert_eq!(
        strict.to_string(),
        format!(
            "{kept} come to more than the size limit of {max} bytes at line {}, column {}",
            location.line(),
            location.column()
        ),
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

/// Asserts that `input` reads under `limits` in both modes with exactly
/// `count` diagnostics, each of `template`, an Error in strict mode and a
/// Warning in tolerant mode.
fn assert_reads_with(what: &str, input: &str, limits: Limits, count: usize, template: &str) {
    for mode in MODES {
        let output = read_ok(what, input, &under(limits, mode));
        let diagnostics = output.diagnostics();
        assert_eq!(
            diagnostics.len(),
            count,
            "{ROW}: {what}: a {mode:?} read keeps another number of diagnostics"
        );
        assert_all(what, diagnostics, template, mode);
    }
}

/// A root ArgumentPackage with the id `id` holding `count` preserved `<x/>`.
fn empty_elements(id: &str, count: usize) -> String {
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"{id}\">{}{ROOT_END}",
        "<x/>".repeat(count)
    )
}

/// The 254 attribute names `aa` to `eT`: the first 254 of `xy`, `x` and `y`
/// over `a` to `z` then `A` to `Z`.
fn attribute_names() -> Vec<String> {
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').collect();
    letters
        .iter()
        .flat_map(|x| letters.iter().map(move |y| format!("{x}{y}")))
        .take(254)
        .collect()
}

/// A root ArgumentPackage `p` holding `count` Claims `c000`, `c001`, ...,
/// each with the 254 attributes of [`attribute_names`], none of them SACM
/// 2.3, each with an empty value: 1,578 bytes a Claim.
fn claims_of_unknown_attributes(count: usize) -> String {
    let mut attributes = String::new();
    for name in attribute_names() {
        let _ = write!(attributes, " {name}=\"\"");
    }
    let mut input = String::from(ROOT_START);
    for n in 0..count {
        let _ = write!(
            input,
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c{n:03}\"{attributes}/>"
        );
    }
    input.push_str(ROOT_END);
    input
}

// --- 1. The rule -----------------------------------------------------------------------

/// Size limits and what each does to ten `<x/>`: refuses the read at the
/// `<` of the nth (0-based) `<x` with a template, or `None`, reads it.
type Table = [(u64, Option<(usize, &'static str)>); 6];

#[test]
fn lib_sec_022_each_kept_diagnostic_counts_160_bytes_besides_its_text() {
    assert!(
        ROOT_START.len() == 133 && empty_elements("p", 0) == format!("{ROOT_START}{ROOT_END}"),
        "{ROW}: setup: the pinned root start"
    );
    // Each `<x/>` counts 240 bytes at its `<` as a kept element (LIB-SEC-023,
    // `kept-content`), then keeps one SACM-XMI-003 diagnostic at its `<`:
    // its text arguments `element` (`x`), `holder_class` (`ArgumentPackage`)
    // and `holder_id` (the root's id) and its affected id (the root's id),
    // and 160 bytes besides (`kept-text`). No namespace text: `x` is in no
    // namespace.
    let inputs: [(&str, usize, u64, Table); 2] = [
        (
            "p",
            196,
            18,
            [
                (417, Some((0, KEPT_TEXT))),
                (418, Some((1, KEPT_CONTENT))),
                (657, Some((1, KEPT_CONTENT))),
                (658, Some((1, KEPT_TEXT))),
                (4_179, Some((9, KEPT_TEXT))),
                (4_180, None),
            ],
        ),
        (
            "ppppppppppp",
            206,
            38,
            [
                (437, Some((0, KEPT_TEXT))),
                (438, Some((1, KEPT_CONTENT))),
                (677, Some((1, KEPT_CONTENT))),
                (678, Some((1, KEPT_TEXT))),
                (4_379, Some((9, KEPT_TEXT))),
                (4_380, None),
            ],
        ),
    ];
    for (id, len, text, table) in inputs {
        let input = empty_elements(id, 10);
        assert_eq!(
            input.len(),
            len,
            "{ROW}: setup: the size of the input with the root {id:?}"
        );
        let id_bytes = u64::try_from(id.len()).unwrap_or(u64::MAX);
        assert_eq!(
            1 + 15 + 2 * id_bytes,
            text,
            "{ROW}: setup: the text of each diagnostic under the root {id:?}"
        );
        let counted = ELEMENT_BYTES + DIAGNOSTIC_BYTES + text;
        for (max, refused_at) in table {
            let what = format!("ten <x/> in the root {id:?} under a size limit of {max}");
            if let Some((n, template)) = refused_at {
                // The nth (0-based) `<x/>` is the first to pass it: at its
                // 240 (kept-content) or at its diagnostic (kept-text).
                let kept = u64::try_from(n).unwrap_or(u64::MAX) * counted;
                let passes_here = if template == KEPT_CONTENT {
                    kept <= max && kept + ELEMENT_BYTES > max
                } else {
                    kept + ELEMENT_BYTES <= max && kept + counted > max
                };
                assert!(
                    passes_here,
                    "{ROW}: setup: {what}: the {n}th <x> is not where the count passes as {template}"
                );
                let location = at_offset(nth_offset(&input, "<x", n));
                assert_budget_refusal(&what, &input, size(max), template, location);
            } else {
                assert!(
                    10 * counted <= max,
                    "{ROW}: setup: {what}: the ten elements and diagnostics pass the limit"
                );
                assert_reads_with(&what, &input, size(max), 10, ELEMENT_KEPT);
                // Each is located at its `<x` and affects the root.
                let output = read_ok(&what, &input, &under(size(max), Mode::Tolerant));
                let places: Vec<(Option<SourceLocation>, &[ElementId])> = output
                    .diagnostics()
                    .iter()
                    .map(|found| (found.location(), found.affected()))
                    .collect();
                let root = [ElementId::new(id)];
                let expected: Vec<(Option<SourceLocation>, &[ElementId])> = (0..10)
                    .map(|n| (Some(at_offset(nth_offset(&input, "<x", n))), &root[..]))
                    .collect();
                assert_eq!(
                    places, expected,
                    "{ROW}: {what}: the location and the affected ids of each diagnostic"
                );
            }
        }
    }
}

#[test]
fn lib_sec_022_the_fixed_cost_is_the_size_of_a_diagnostic_on_64_bit_targets() {
    if cfg!(target_pointer_width = "64") {
        assert_eq!(
            std::mem::size_of::<Diagnostic>(),
            160,
            "{ROW}: a Diagnostic is no longer 160 bytes on a 64-bit target: a change is a \
             decision on the charge (ADR 0041 amendment 4)"
        );
    }
}

// --- 2. At the defaults ----------------------------------------------------------------

#[test]
fn lib_sec_022_claims_of_254_unknown_attributes_are_refused_at_the_predicted_attribute() {
    let names = attribute_names();
    assert_eq!(
        (
            names.len(),
            names[0].as_str(),
            names[51].as_str(),
            names[119].as_str(),
            names[253].as_str()
        ),
        (254, "aa", "aZ", "cp", "eT"),
        "{ROW}: setup: the attribute names"
    );
    // A Claim has `xmi:type`, `xmi:id` and the 254: 256 attributes, the
    // default attribute limit. Each attribute counts 96 bytes at its name as
    // a kept attribute (LIB-SEC-023, `kept-content`), then keeps one
    // SACM-XMI-003 diagnostic at its name: `attribute` (2), `holder_class`
    // (`Claim`, 5), `holder_id` (`cNNN`, 4) and the affected id (4), and 160
    // besides (`kept-text`).
    let diagnostic = DIAGNOSTIC_BYTES + 2 + 5 + 4 + 4;
    let counted = ATTRIBUTE_BYTES + diagnostic;
    assert_eq!(
        (diagnostic, counted),
        (175, 271),
        "{ROW}: setup: what each diagnostic and each attribute count"
    );
    // 123,817 x 271 = 33,554,407 <= 33,554,432 < 33,554,503 = 33,554,407 +
    // 96: the 123,818th attribute, index 123,817 = 487 x 254 + 119, the name
    // `cp` of `c487`, passes the default limit as kept content.
    let kept: u64 = 123_817;
    assert!(
        kept * counted == 33_554_407
            && kept * counted <= DEFAULT_INPUT_BYTES
            && kept * counted + ATTRIBUTE_BYTES == 33_554_503
            && kept * counted + ATTRIBUTE_BYTES > DEFAULT_INPUT_BYTES
            && kept == 487 * 254 + 119,
        "{ROW}: setup: the attribute where the count passes the default limit"
    );
    let input = claims_of_unknown_attributes(1_000);
    assert_eq!(
        input.len(),
        1_578_156,
        "{ROW}: setup: the size of 1,000 Claims"
    );
    let claim = nth_offset(&input, "xmi:id=\"c487\"", 0);
    let name = claim
        + input[claim..]
            .find(" cp=\"\"")
            .unwrap_or_else(|| panic!("{ROW}: setup: c487 has no attribute cp"))
        + 1;
    let location = at_offset(name);
    assert_eq!(
        location,
        at_offset(769_386),
        "{ROW}: setup: the name cp of c487 is at line 1, column 769,387"
    );
    assert_budget_refusal(
        "1,000 Claims of 254 unknown attributes at the defaults",
        &input,
        Limits::default(),
        KEPT_CONTENT,
        location,
    );
    drop(input);
    // The first 487 Claims keep 123,698 attributes and diagnostics,
    // 33,522,158 bytes.
    assert_eq!(
        487 * 254 * counted,
        33_522_158,
        "{ROW}: setup: what 487 Claims keep"
    );
    let input = claims_of_unknown_attributes(487);
    assert_eq!(input.len(), 768_642, "{ROW}: setup: the size of 487 Claims");
    assert_reads_with(
        "487 Claims of 254 unknown attributes at the defaults",
        &input,
        Limits::default(),
        123_698,
        ATTRIBUTE_KEPT,
    );
}

#[test]
fn lib_sec_022_preserved_empty_elements_are_refused_at_the_predicted_diagnostic() {
    // Each `<x/>` counts 240 as a kept element (LIB-SEC-023), then 178 for
    // its diagnostic: 418. 80,273 x 418 = 33,554,114, and 33,554,114 + 240 =
    // 33,554,354 <= 33,554,432 < 33,554,532 = 33,554,354 + 178: the 80,274th
    // `<x`'s diagnostic, index 80,273, passes the default limit. 999,998
    // `<x/>`, the root and the document are the default node limit,
    // 1,000,000.
    let diagnostic = DIAGNOSTIC_BYTES + 18;
    let counted = ELEMENT_BYTES + diagnostic;
    let kept: u64 = 80_273;
    assert!(
        kept * counted == 33_554_114
            && kept * counted + ELEMENT_BYTES == 33_554_354
            && kept * counted + ELEMENT_BYTES <= DEFAULT_INPUT_BYTES
            && (kept + 1) * counted == 33_554_532
            && (kept + 1) * counted > DEFAULT_INPUT_BYTES,
        "{ROW}: setup: the diagnostic where the count passes the default limit"
    );
    let input = empty_elements("p", 999_998);
    assert_eq!(
        input.len(),
        4_000_148,
        "{ROW}: setup: the size of 999,998 <x/>"
    );
    let location = at_offset(nth_offset(&input, "<x", 80_273));
    assert_eq!(
        location,
        at_offset(321_225),
        "{ROW}: setup: the 80,274th <x is at line 1, column 321,226"
    );
    assert_kept_text_refusal(
        "999,998 preserved <x/> at the defaults",
        &input,
        Limits::default(),
        location,
    );
    drop(input);
    let input = empty_elements("p", 80_273);
    assert_eq!(
        input.len(),
        321_248,
        "{ROW}: setup: the size of 80,273 <x/>"
    );
    assert_reads_with(
        "80,273 preserved <x/> at the defaults",
        &input,
        Limits::default(),
        80_273,
        ELEMENT_KEPT,
    );
}

// --- 3. A diagnostic with no text --------------------------------------------------------

#[test]
fn lib_sec_022_an_info_diagnostic_with_no_text_or_affected_id_counts_160() {
    let input = concat!(
        "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
        " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" xmi:version=\"\">",
        "<sacm:ArgumentPackage xmi:id=\"p\"><x/><x/></sacm:ArgumentPackage></xmi:XMI>",
    );
    assert_eq!(input.len(), 198, "{ROW}: setup: the size of the input");
    // The empty `xmi:version` keeps one SACM-XMI-011 Info: its text argument
    // `value` is empty and it affects no id, so it counts 160 and no text.
    // Each `<x/>` then counts 240 as a kept element (LIB-SEC-023) and keeps
    // one SACM-XMI-003 diagnostic: 160 and 18 of text (`x`,
    // `ArgumentPackage`, `p` and the affected `p`).
    let info = DIAGNOSTIC_BYTES;
    let element = DIAGNOSTIC_BYTES + 1 + 15 + 1 + 1;
    assert!(
        info == 160 && element == 178,
        "{ROW}: setup: what each diagnostic counts"
    );
    // 160 + 240 + 178 = 578 passes 577 at the first `<x`'s diagnostic;
    // 160 + 2 x (240 + 178) = 996 passes 995 at the second's and reads
    // under 996.
    assert!(
        info + ELEMENT_BYTES + element == 578 && info + 2 * (ELEMENT_BYTES + element) == 996,
        "{ROW}: setup: where the count passes"
    );
    let first = nth_offset(input, "<x/>", 0);
    let second = nth_offset(input, "<x/>", 1);
    assert_eq!(
        (at_offset(first), at_offset(second)),
        (at_offset(157), at_offset(161)),
        "{ROW}: setup: the <x/> are at line 1, columns 158 and 162"
    );
    assert_kept_text_refusal(
        "an empty xmi:version and two <x/> under a size limit of 577",
        input,
        size(577),
        at_offset(first),
    );
    assert_kept_text_refusal(
        "an empty xmi:version and two <x/> under a size limit of 995",
        input,
        size(995),
        at_offset(second),
    );
    let what = "an empty xmi:version and two <x/> under a size limit of 996";
    for mode in MODES {
        let output = read_ok(what, input, &under(size(996), mode));
        let diagnostics = output.diagnostics();
        assert_eq!(
            diagnostics.len(),
            3,
            "{ROW}: {what}: a {mode:?} read keeps another number of diagnostics: {diagnostics:?}"
        );
        let version = &diagnostics[0];
        assert_eq!(
            (version.severity(), version.template(), version.affected()),
            (
                Severity::Info,
                "SACM-XMI-011/version-on-xmi-element",
                &[][..]
            ),
            "{ROW}: {what}: a {mode:?} read's first diagnostic: {version:?}"
        );
        assert_all(what, &diagnostics[1..], ELEMENT_KEPT, mode);
    }
}

// --- 4. The count never decreases -----------------------------------------------------

#[test]
fn lib_sec_022_a_diagnostic_dropped_when_its_part_is_preserved_stays_counted() {
    // A Claim whose name has an empty `xmi:id` and a child `<bad/>`. A
    // tolerant read reads the name, and its empty id gives a SACM-ID-002
    // Warning, `empty-id-of-name`, at the name's `<`: `class` (`Claim`, 5),
    // `id` (`c`, 1) and the affected `c` (1), and 160: 167. The child makes
    // the name not conform, so the name is preserved after all and that
    // Warning is dropped (ADR 0033); the count keeps it (ADR 0041 amendment
    // 4: the count never decreases). The preserved name then counts its two
    // elements (2 x 240), its attributes `xmi:id` and `content` (2 x 96) and
    // the URI of `xmi:id`'s namespace (36): 708; and two Warnings at its `<`,
    // `empty-id-of-kept-element` and `element-kept`, each `name` (4),
    // `Claim` (5), `c` (1) and the affected `c` (1), and 160: 171 each.
    let input = format!(
        "{ROOT_START}<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c\">\
         <name xmi:id=\"\" content=\"C\"><bad/></name></argumentElement>{ROOT_END}"
    );
    assert_eq!(input.len(), 265, "{ROW}: setup: the size of the input");
    let dropped = DIAGNOSTIC_BYTES + 5 + 1 + 1;
    let kept_content = 2 * ELEMENT_BYTES + 2 * ATTRIBUTE_BYTES + 36;
    let kept = 2 * (DIAGNOSTIC_BYTES + 4 + 5 + 1 + 1);
    let total = dropped + kept_content + kept;
    assert_eq!(
        (dropped, kept_content, kept, total),
        (167, 708, 342, 1217),
        "{ROW}: setup: what the dropped Warning, the preserved name and its Warnings count"
    );
    let at_name = at_offset(nth_offset(&input, "<name", 0));
    let tolerant = |max: u64| under(size(max), Mode::Tolerant);

    // The total reads: the dropped Warning is not reported.
    let what = "a name preserved after its Warning, under what the read counted";
    let output = read_ok(what, &input, &tolerant(total));
    let found: Vec<(&str, Severity, Option<SourceLocation>, &[ElementId])> = output
        .diagnostics()
        .iter()
        .map(|d| (d.template(), d.severity(), d.location(), d.affected()))
        .collect();
    let c = [ElementId::new("c")];
    assert_eq!(
        found,
        [
            (
                "SACM-ID-002/empty-id-of-kept-element",
                Severity::Warning,
                Some(at_name),
                &c[..]
            ),
            (ELEMENT_KEPT, Severity::Warning, Some(at_name), &c[..]),
        ],
        "{ROW}: {what}: the read reports the preserved name's two Warnings, not the dropped one"
    );

    // One byte less is refused at the last Warning: the dropped Warning's 167
    // bytes still count. A count that gave them back would read under the
    // total less 167.
    for max in [total - 1, total - dropped] {
        let what = format!("a name preserved after its Warning, under a size limit of {max}");
        let error = match xmi::read(input.as_bytes(), &tolerant(max)) {
            Ok(output) => panic!(
                "{ROW}: {what}: the read returns a document with {} diagnostics: the count gave \
                 back the dropped Warning's {dropped} bytes",
                output.diagnostics().len()
            ),
            Err(error) => error,
        };
        assert_eq!(
            (
                error.code().as_str(),
                error.template(),
                error.location(),
                counts_of(&error)
            ),
            (
                "SACM-SEC-003",
                KEPT_TEXT,
                Some(at_name),
                vec![("max", Some(max))]
            ),
            "{ROW}: {what}: the refusal at the name's last Warning: {error:?}"
        );
    }
}
