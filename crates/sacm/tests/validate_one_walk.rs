//! LIB-PERF-003: `validate` and the schema check a strict `xmi::write` runs
//! each walk the document's elements once, and find exactly what their rules
//! find run one after another.
//!
//! The walk count and the rule-by-rule references are `test-support` seams:
//! `Document::take_walks_started`, `validation::schema_check`,
//! `validation::validate_rule_by_rule` and
//! `validation::schema_check_rule_by_rule`.

use std::path::{Path, PathBuf};

use sacm::diagnostic::{Code, Diagnostic};
use sacm::model::Document;
use sacm::validation::{schema_check, schema_check_rule_by_rule, validate, validate_rule_by_rule};
use sacm::xmi::{self, Mode, ReadOptions};

/// Reads `input` tolerantly, under the default limits.
fn tolerant(input: &[u8]) -> Result<Document, xmi::ReadError> {
    let options = ReadOptions::default().with_mode(Mode::Tolerant);
    xmi::read(input, &options).map(xmi::ReadOutput::into_document)
}

/// Every `.xmi` file under `directory` and its subdirectories.
fn xmi_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("LIB-PERF-003: {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("LIB-PERF-003: {}: {error}", directory.display()))
            .path();
        if path.is_dir() {
            xmi_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "xmi") {
            files.push(path);
        }
    }
}

/// The ids a diagnostic affects, as text.
fn affected(found: &Diagnostic) -> Vec<&str> {
    found
        .affected()
        .iter()
        .map(sacm::model::ElementId::as_str)
        .collect()
}

/// A document of packages, Claims and an `AssertedInference`, with a `gid`
/// on two elements, XMI metadata on the document and on an element (each
/// with an `xmi:idref` that names nothing), and findings for both
/// `validate` and the schema check.
const WALKED: &str = r#"<xmi:XMI xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:sacm="http://www.omg.org/spec/SACM/20220301">
  <xmi:documentation xmi:id="d1" xmi:idref="elsewhere"><exporter>Tool</exporter></xmi:documentation>
  <sacm:ArgumentPackage xmi:id="p" gid="g">
    <name content="Arguments"/>
    <xmi:Extension extender="Tool" xmi:idref="nowhere"/>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c1" gid="g"><name content="C1"/></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c2"/>
    <argumentElement xmi:type="sacm:AssertedInference" xmi:id="i1" source="c2" target="c1"><name content="I1"/></argumentElement>
  </sacm:ArgumentPackage>
  <sacm:ArgumentPackage xmi:id="q"><name content="More"/></sacm:ArgumentPackage>
</xmi:XMI>"#;

/// `validate` and the schema check each start one walk of the document's
/// elements, however many rules they run. A control first shows that the walk
/// counter counts every walk started and that taking the count resets it.
#[test]
fn lib_perf_003_validate_and_the_schema_check_walk_the_document_once() {
    let document = tolerant(WALKED.as_bytes())
        .unwrap_or_else(|error| panic!("LIB-PERF-003: the document reads: {error:?}"));

    // Control: the counter counts every walk started, and taking it resets it.
    let _ = Document::take_walks_started();
    let consumed = document.elements().count();
    let _unconsumed = document.elements();
    let _ = document.elements().next();
    let started = Document::take_walks_started();
    assert_eq!(
        started, 3,
        "LIB-PERF-003: three calls of elements ({consumed} elements walked once, one walk \
         left unconsumed, one stopped after the first element) start 3 walks, not {started}"
    );
    let after_take = Document::take_walks_started();
    assert_eq!(
        after_take, 0,
        "LIB-PERF-003: taking the walk count resets it to 0, not {after_take}"
    );

    let _ = Document::take_walks_started();
    let validated = validate(&document);
    let validate_walks = Document::take_walks_started();
    let schema = schema_check(&document);
    let schema_walks = Document::take_walks_started();
    assert!(
        !validated.is_empty(),
        "LIB-PERF-003: validate finds something in the walked document"
    );
    // The metadata of the document and of the element are both held and
    // checked: each dangling `xmi:idref` is one SACM-REF-001. The document's
    // is reported exactly once, so its check runs once, not once per walk.
    let of_document = schema
        .iter()
        .filter(|found| found.code() == Code::REF_DANGLING && affected(found) == ["elsewhere"])
        .count();
    assert_eq!(
        of_document, 1,
        "LIB-PERF-003: the schema check finds the document metadata's dangling xmi:idref \
         exactly once, not {of_document} times: {schema:?}"
    );
    assert!(
        schema.iter().any(|found| {
            found.code() == Code::REF_DANGLING && affected(found) == ["p", "nowhere"]
        }),
        "LIB-PERF-003: the schema check finds the element metadata's dangling xmi:idref: {schema:?}"
    );
    assert_eq!(
        (validate_walks, schema_walks),
        (1, 1),
        "LIB-PERF-003: validate started {validate_walks} walks of the elements and \
         the schema check {schema_walks}, not 1 each"
    );
}

/// For every `.xmi` file under `tests/` a tolerant read accepts, the one
/// walk finds exactly what the rules find one by one: the same diagnostics,
/// every field, in the same order.
#[test]
fn lib_perf_003_one_walk_finds_exactly_what_the_rules_find_one_by_one() {
    let mut files = Vec::new();
    xmi_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        &mut files,
    );
    files.sort();
    let mut compared = 0_usize;
    for file in &files {
        let input = std::fs::read(file)
            .unwrap_or_else(|error| panic!("LIB-PERF-003: {}: {error}", file.display()));
        let Ok(document) = tolerant(&input) else {
            continue;
        };
        assert_eq!(
            validate(&document),
            validate_rule_by_rule(&document),
            "LIB-PERF-003: validate differs from the rules one by one on {} \
             (after {compared} documents compared)",
            file.display()
        );
        assert_eq!(
            schema_check(&document),
            schema_check_rule_by_rule(&document),
            "LIB-PERF-003: the schema check differs from the rules one by one on {} \
             (after {compared} documents compared)",
            file.display()
        );
        compared += 1;
    }
    #[expect(
        clippy::print_stdout,
        reason = "LIB-PERF-003 reports how many documents it compared"
    )]
    {
        println!(
            "LIB-PERF-003: {compared} of {} documents compared",
            files.len()
        );
    }
    assert!(
        compared >= 50,
        "LIB-PERF-003: only {compared} of {} .xmi files under tests/ were compared, not at least 50",
        files.len()
    );
}
