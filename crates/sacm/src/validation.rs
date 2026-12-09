//! Check a document against the SACM 2.3 rules.
//!
//! A document read from a file can break SACM's rules and still load, so that it can be
//! inspected and fixed. [`validate`] is the one entry point: it reports what is wrong
//! as [`Diagnostic`]s.
//!
//! # Rules
//!
//! - **Read-only.** `validate` never changes a document and never refuses one.
//! - **Sorted.** The result is sorted by [`Diagnostic`]'s order.
//! - **Bounded.** Findings stop at [`ValidateOptions::max_output_bytes`], 64 MiB by
//!   default; SACM-SEC-004 says so (LIB-SEC-012).
//! - **No locations.** Its diagnostics have no [`location`](Diagnostic::location),
//!   because a [`Document`] records no source positions.
//! - **Rules are added.** Later releases add rules, so a document with no findings today
//!   may have findings later. A code's meaning never changes.
//! - **With reading.** To report reading and validation together, copy
//!   [`ReadOutput::diagnostics`](crate::xmi::ReadOutput::diagnostics) into a `Vec`,
//!   extend it with the result and sort it again, as in the [example](#examples).
//! - **The reader reports its own findings,** which `validate` does not repeat, such as an
//!   element without an `xmi:id` (SACM-XMI-004), an `xmi:id` read trimmed (SACM-ID-004), an
//!   `xsi:type` (SACM-XMI-010) and an `xmi:version` (SACM-XMI-011); see
//!   [Diagnostics](crate::xmi::read#diagnostics). A strict read refuses what it cannot represent.
//!
//! # Checked in this release
//!
//! | Code | Row | Clause | Severity | Finding |
//! |---|---|---|---|---|
//! | SACM-MULT-001 | SACM23-VAL-018 | §8.6 | Error | a `ModelElement` has no name (`name:LangString[1]`) |
//! | SACM-MULT-001 | SACM23-VAL-010 | §8.5 | Error | a `content`, `key` or `location` (§12.10) has no value (`value:LangString[1..*]`), or two or more of its values share a language (each `lang` "must be unique") |
//! | SACM-MULT-001 | SACM23-VAL-010 | §8.12 | Error | a `TaggedValue` has no `key` (`key:MultiLangString[1]`) |
//! | SACM-MULT-001 | SACM23-TERM-003 | §10.9 | Error | a `Term` or an `Expression` has no `value` (`value:String[1]`) |
//! | SACM-MULT-001 | SACM23-BASE-009 | §8.4 | Error | an `ExpressionLangString`, a name or a value of a `content`, `key` or `location`, has no `expression` (`expression:ExpressionElement[1]`) |
//! | SACM-EXPR-001 | SACM23-VAL-009 | §8.4 | Warning | an `ExpressionLangString` has an `expression` and a content that is not empty ("If expression is not empty, then +content should be empty"); an absent content and `""` are empty |
//! | SACM-ID-002 | SACM23-VAL-020 | XMI 2.5.1 §7.6.1 | Error | an element's id, or the `xmi:id` of its name, `content`, `key`, `location` or a `value`, is not an XML `NCName` (an `xmi:id` is an `xsd:ID`) |
//! | SACM-MULT-001 | SACM23-VAL-011 | §8.6 | Warning | a `ModelElement` has two or more descriptions (`description:Description[0..1]`) |
//! | SACM-ID-003 | SACM23-VAL-002 | §8.2 | Error | two or more elements hold the same non-empty `gid` ("unique within the scope of the model instance") |
//! | SACM-PKG-001 | SACM23-VAL-012 | §11.4 | Error | an `ArgumentPackage` nests a plain `ArgumentPackage` and also holds another argumentation element ("only allowed to contain `ArgumentPackages`") |
//! | SACM-REF-001 | SACM23-VAL-003 | the end's: §8.2, §8.4 (an `ExpressionLangString`'s `expression`), §10.3, §10.8 (a Category's `category`), §10.9, §10.10, §10.11, §11.2, §11.9, §11.10, §11.12, §11.13, §12.3 or §12.14 | Error | an id a reference end holds (`citedElement`, `abstractForm`, `metaClaim`, `reasoning`, `source`, `target`, `structure`, `referencedArtifactElement`, a group's `argumentElement`, `artifactElement` or `terminologyElement`, an `ArtifactAssetRelationship`'s `source` or `target`, `category`, an Expression's `element`, a Term's `origin`, or the `expression` of a name or text) names no element of the document |
//! | SACM-REF-003 | LIB-COMPAT-003 | the end's | Warning | an id a reference end holds is the `xmi:id` of an element the document holds only as preserved content (ADR 0033), so its type cannot be checked |
//! | SACM-REF-002 | SACM23-VAL-004 | the end's | Error | an id a reference end holds names an element of a kind the end's declared type does not admit, such as a `metaClaim` naming an `ArgumentReasoning` |
//! | SACM-REF-002 | SACM23-VAL-016 | §11.15, §11.17 or §11.18 | Error | a source of an `AssertedEvidence`, or a source or target of an `AssertedArtifactSupport` or `AssertedArtifactContext`, is an `ArgumentAsset` but not an `ArtifactReference` |
//! | SACM-MULT-001 | SACM23-VAL-005 | §11.13 | Error | an asserted relationship has no `source` (`source:ArgumentAsset[1..*]`), or no `target` (`target:ArgumentAsset[1]`): one finding per missing end |
//! | SACM-MULT-001 | SACM23-ART-010 | §12.14 | Error | an `ArtifactAssetRelationship` has no `source` (`source:ArtifactAsset[1..*]`), or no `target` (`target:ArtifactAsset[1..*]`): one finding per missing end |
//! | SACM-MULT-001 | SACM23-VAL-022 | the end's: §10.3, §10.8, §10.9, §10.10, §11.2, §11.9, §11.10, §11.13, §12.3 or §12.14 | Warning | a multi-valued reference end of an element holds an id two or more times: one finding per repeated id |
//! | SACM-CITE-001 | SACM23-VAL-007 | §8.2 | Error | an element has a `citedElement` but its `isCitation` is not true (OCL `self.citedElement <> null implies self.isCitation = true`) |
//! | SACM-ABS-001 | SACM23-VAL-008 | §8.2 | Error | an element with an `abstractForm` is itself abstract ("+isAbstract of the `SACMElement` is false") |
//! | SACM-ABS-001 | SACM23-VAL-008 | §8.2 | Warning | the element the `abstractForm` references is not abstract, or is of another kind (both "should") |
//! | SACM-ABS-001 | SACM23-VAL-021 | §8.6 | Error | a `ModelElement` with one or more `implementationConstraint`s is not abstract (OCL `implementationConstraint->size() > 0 implies isAbstract = true`) |
//! | SACM-ABS-001 | SACM23-VAL-017 | §10.10 | Error | a concrete `Expression`'s `element` names an abstract `Term` or `Expression` (OCL `self.isAbstract = false implies self.element->forall(...)`): one finding per distinct id |
//! | SACM-CITE-002 | SACM23-VAL-019 | §11.8 | Warning | an Assertion declared `asCited` is not a citation (`isCitation` not true), has no `citedElement`, or cites an element that is no Assertion: one finding each |
//! | SACM-PKG-001 | SACM23-VAL-013 | §10.5, §10.6, §11.5, §11.6, §12.4 or §12.5 | Error | a child in the family role of a package interface or binding is no citation (`isCitation` true and a `citedElement`), an `AssertedRelationship` in an `ArgumentPackageBinding` and an `ArtifactAssetRelationship` in an `ArtifactPackageBinding` excepted |
//! | SACM-PKG-001 | SACM23-VAL-013 | §10.5, §11.6 or §12.5 | Warning | an interface's citation cites an element of the document that is not of the kind the clause names, or that is not inside the package the interface implements: one finding each |
//! | SACM-PKG-001 | SACM23-VAL-015 | §9.3 | Error | a child of an `AssuranceCasePackageInterface` is not exactly the interface class of its role (the §9.3 OCL) |
//! | SACM-MULT-001 | SACM23-VAL-014 | §9.3, §10.5, §11.6 or §12.5 | Error | a package interface has no `implements` (`implements:<Package>[1]`) |
//! | SACM-MULT-001 | SACM23-VAL-014 | §9.4, §10.6, §11.5 or §12.4 | Error | a package binding has fewer than two distinct participants, ids and `href`s counted (`participantPackage:<Package>[2..*]`) |
//! | SACM-PKG-001 | SACM23-VAL-014 | §9.4, §10.6, §11.5 or §12.4 | Warning | a binding names a binding of its own kind as a participant (D-BIND-PART) |
//! | SACM-PKG-002 | SACM23-VAL-023 | §10.5, §11.6 or §12.5 | Warning | an interface whose `isCitation` is not true does not reside inside the package its `implements` names |
//! | SACM-SEC-004 | LIB-SEC-012 | none | Error | validation reached its output limit, so the document has findings that are not listed |
//!
//! [`validate`]'s docs say what each rule counts. The [diagnostics catalog][catalog]
//! gives, for each code, the elements a finding affects and how to fix it.
//!
//! # Examples
//!
//! ```
//! use sacm::diagnostic::{self, Code};
//! use sacm::validation;
//! use sacm::xmi::{self, ReadOptions};
//!
//! let input = br#"<sacm:ArgumentPackage
//!     xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
//!     xmlns:xmi="http://www.omg.org/spec/XMI/20131001"
//!     xmi:id="arguments"/>"#;
//! let output = xmi::read(input, &ReadOptions::default())?;
//!
//! let found = validation::validate(output.document());
//! assert_eq!(found.len(), 1);
//! assert_eq!(found[0].code(), Code::MULTIPLICITY_VIOLATION);
//! assert_eq!(found[0].affected()[0].as_str(), "arguments");
//! assert!(diagnostic::has_errors(&found));
//!
//! // Reading and validation, together and in order.
//! let mut all = output.diagnostics().to_vec();
//! all.extend(found);
//! all.sort();
//! assert_eq!(all.len(), 1);
//! assert!(diagnostic::has_errors(&all));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [catalog]: https://github.com/lasrod/libSACM/blob/main/docs/sacm/diagnostics.md

mod constraints;
mod descriptions;
mod expressions;
mod gid;
mod homogeneity;
mod ids;
mod metadata;
#[cfg(feature = "test-support")]
pub(crate) use metadata::walk_document;
pub(crate) use metadata::{Found, tokens, walk_fragments, walk_held};
mod modularity;
mod multi_lang;
mod names;
mod references;
mod relationships;
mod repeats;
mod terminology;

use crate::diagnostic::template::SEC_004_FINDINGS_LEFT_OUT;
use crate::diagnostic::{Argument, ArgumentValue, Diagnostic, Severity};
use crate::model::{Document, SacmElement};

/// The default of [`ValidateOptions::max_output_bytes`]: 64 MiB.
const DEFAULT_MAX_OUTPUT_BYTES: u64 = 67_108_864;

/// What every finding counts against the limit besides its text: about what
/// a [`Diagnostic`] and its argument slots hold.
const FINDING_BYTES: u64 = 512;

/// How [`validate_with`] runs: the limit on its output.
///
/// - **For.** Validating a document that is not trusted: a small file can
///   name one long id in many findings (LIB-SEC-012).
/// - **Default.** 67,108,864 bytes (64 MiB), which [`validate`] uses.
///
/// # Examples
///
/// ```
/// use sacm::validation::ValidateOptions;
///
/// let options = ValidateOptions::default();
/// assert_eq!(options.max_output_bytes(), 64 * 1024 * 1024);
/// assert_eq!(options.with_max_output_bytes(4096).max_output_bytes(), 4096);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ValidateOptions {
    max_output_bytes: u64,
}

impl Default for ValidateOptions {
    /// The options [`validate`] uses: a limit of 67,108,864 bytes (64 MiB).
    fn default() -> Self {
        Self {
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        }
    }
}

impl ValidateOptions {
    /// These options, keeping findings only while they count at most `bytes` bytes.
    ///
    /// [`validate_with`] says what a finding counts. With 0, or a limit below what
    /// the first finding counts, a document with findings gives SACM-SEC-004 alone.
    #[must_use]
    pub fn with_max_output_bytes(mut self, bytes: u64) -> Self {
        self.max_output_bytes = bytes;
        self
    }

    /// The bytes of findings after which validation stops.
    #[must_use]
    pub fn max_output_bytes(&self) -> u64 {
        self.max_output_bytes
    }
}

/// The findings of one run, made while the bytes they count are below the
/// limit (LIB-SEC-012).
pub(crate) struct Findings {
    /// The findings made, in the order of the walk.
    found: Vec<Diagnostic>,
    /// What `found` counts, never more than `max`.
    ///
    /// Per finding, [`FINDING_BYTES`] and the bytes of its message, of its
    /// Text and Prose arguments and of its affected ids.
    counted: u64,
    /// The limit: a finding is kept only while `counted` stays within it.
    max: u64,
    /// Whether a finding was left out; no finding is kept after one is
    /// (LIB-SEC-028).
    cut: bool,
}

impl Findings {
    /// No findings yet, under the limit `max`.
    fn new(max: u64) -> Self {
        Self {
            found: Vec::new(),
            counted: 0,
            max,
            cut: false,
        }
    }

    /// Makes and keeps a finding if the count stays within the limit with it;
    /// otherwise records that one was left out, and keeps none after it
    /// (LIB-SEC-028). Once one is left out, or the count is at the limit,
    /// `make` is not called, so neither the finding nor its arguments are
    /// built; a finding that passes the limit is built once and dropped.
    pub(crate) fn add(&mut self, make: impl FnOnce() -> Diagnostic) {
        if self.cut || self.counted >= self.max {
            self.cut = true;
            return;
        }
        let finding = make();
        let counted = self.counted.saturating_add(counted_bytes(&finding));
        if counted > self.max {
            self.cut = true;
            return;
        }
        self.counted = counted;
        self.found.push(finding);
    }

    /// The findings and, if one was left out, the SACM-SEC-004 Error, which
    /// is not counted, sorted together.
    fn finish(self) -> Vec<Diagnostic> {
        let mut found = self.found;
        if self.cut {
            found.push(Diagnostic::emit(
                &SEC_004_FINDINGS_LEFT_OUT,
                Severity::Error,
                "LIB-SEC-012",
                vec![Argument::count("max", self.max)],
            ));
        }
        found.sort();
        found
    }
}

/// What `finding` counts against the limit: [`FINDING_BYTES`] plus the bytes
/// of its message, of its Text and Prose arguments and of its affected ids,
/// saturating.
fn counted_bytes(finding: &Diagnostic) -> u64 {
    let arguments = finding
        .arguments()
        .iter()
        .map(|argument| match argument.value() {
            ArgumentValue::Text(text) | ArgumentValue::Prose(text) => text.len(),
            ArgumentValue::Count(_) => 0,
        })
        .fold(0_usize, usize::saturating_add);
    let affected = finding
        .affected()
        .iter()
        .map(|id| id.as_str().len())
        .fold(0_usize, usize::saturating_add);
    let text = finding
        .message()
        .len()
        .saturating_add(arguments)
        .saturating_add(affected);
    FINDING_BYTES.saturating_add(u64::try_from(text).unwrap_or(u64::MAX))
}

/// A check of one element of the document: adds its findings about it.
type Check = fn(&Document, SacmElement<'_>, &mut Findings);

/// A rule, as [`run`] runs it in its one walk of the elements.
#[derive(Clone, Copy)]
enum Rule {
    /// A check of each element on its own.
    Each(Check),
    /// A check of the document itself before the walk, then of each element.
    DocumentThenEach(fn(&Document, &mut Findings), Check),
    /// [`gid::DuplicateGid`]: collects each element's gid during the walk and
    /// reports after it.
    DuplicateGid,
}

/// Every rule [`validate`] runs, in the order they check each element.
const RULES: &[Rule] = &[
    Rule::Each(names::missing_name),
    Rule::Each(multi_lang::multi_lang_strings),
    Rule::Each(expressions::expression_lang_strings),
    Rule::Each(ids::invalid_id),
    Rule::DuplicateGid,
    Rule::Each(descriptions::repeated_description),
    Rule::Each(homogeneity::argument_package_homogeneity),
    Rule::Each(modularity::interface_and_binding_content),
    Rule::Each(modularity::assurance_case_interface_content),
    Rule::Each(modularity::implements_and_participants),
    Rule::Each(modularity::interface_placement),
    Rule::Each(references::dangling_references),
    Rule::Each(references::wrongly_typed_references),
    Rule::Each(references::citation),
    Rule::Each(references::as_cited),
    Rule::Each(references::abstract_form),
    Rule::Each(constraints::implementation_constraints),
    Rule::Each(relationships::relationship_ends),
    Rule::Each(relationships::artifact_reference_kinds),
    Rule::Each(repeats::repeated_references),
    Rule::Each(terminology::missing_values),
    Rule::Each(terminology::concrete_expressions),
];

/// Checks `document` against the SACM rules this release knows and returns
/// the findings, sorted by [`Diagnostic`]'s order.
///
/// - **Read-only.** The document is not changed. The [module docs](self)
///   list what is checked.
/// - **An empty result** means no rule found anything, not that the document
///   conforms in full.
/// - **Bounded.** It is [`validate_with`] under the default
///   [`ValidateOptions`]: the findings kept count at most 64 MiB, and a
///   result with findings left out holds one SACM-SEC-004 Error (LIB-SEC-012).
/// - **Rules are added.** A later minor release may add a rule. That is not a
///   breaking change, and it never changes what a strict
///   [`xmi::write`](crate::xmi::write) writes, which checks schema validity
///   only (ADR 0035 D4).
///
/// # What the rules count
///
/// The [diagnostics catalog][catalog] gives, for each code, the elements a
/// finding affects and how to fix it.
///
/// - **Names.** Every `ModelElement`
///   ([`AbstractClass::ModelElement`](crate::model::AbstractClass::ModelElement))
///   needs one; the four `UtilityElement` kinds have none. An empty name
///   (`<name/>`) is a name.
/// - **Languages.** The `lang`s of a `content`, `key` or `location` are
///   compared exactly: two absent ones are equal, an absent one and `""`
///   differ, and so do `en` and `EN`.
/// - **Absent texts.** An absent `content` or `location` gives no finding; a
///   `TaggedValue` must have a `key`.
/// - **Ids.** [`xmi::read`](crate::xmi::read) reads an id that is no `NCName`,
///   such as `1c`, `a:b` or `a b`, as written, so that nothing is lost.
///   [`edit::apply`](crate::edit::apply) never creates one.
/// - **Ids of names and texts.** The `xmi:id` of a name
///   ([`SacmElement::name_id`](crate::model::SacmElement::name_id)) or a text
///   ([`SacmElement::content_id`](crate::model::SacmElement::content_id) and
///   the like) is checked too; a finding affects the element that owns it.
/// - **Descriptions.** Two or more are SACM-MULT-001, a Warning, and every one
///   is kept. Notes, implementation constraints and tagged values are not
///   counted.
/// - **Why a Warning.** The text of §8.6 allows one description
///   (`description:Description[0..1]`), the model ptc/22-03-13 any number. The
///   crate holds them all, so such files round-trip, and reports the text's
///   bound (D-DESC-MULT).
/// - **`gid`.** Compared exactly across the whole document, on every kind. An
///   absent or empty (`""`) gid is not compared (D-GID-EMPTY). A gid is not
///   an `xmi:id`: a gid equal to an id is no finding.
/// - **Nested `ArgumentPackage`s.** Only a plain `ArgumentPackage` is checked
///   as an owner, for its own children. An interface or binding child neither
///   triggers the rule nor is reported, and `UtilityElement`s are not counted.
/// - **References.** A reference is held as the id it names (ADR 0026). A
///   reference to any element resolves, the element itself included. The
///   `xmi:id` of a `name`, `content`, `key`, `location` or `value` names none.
/// - **One finding per distinct id** of each end of each element. An id the
///   declared-type rule reports (SACM23-VAL-004) is not reported again by the
///   `ArtifactReference` rule (SACM23-VAL-016).
/// - **A reference that names no element** is only SACM-REF-001. The rules
///   about the element an `abstractForm`, or the `citedElement` of an
///   `asCited` Assertion, names do not report it.
/// - **Repeated ids.** A multi-valued end holds its ids as read, repeats
///   included (ADR 0027). A repeat is reported whatever else applies to the
///   id, and a strict save still writes it.
/// - **Preserved content.** An id of an element held as preserved content
///   (ADR 0033) is SACM-REF-003, never SACM-REF-001 or SACM-REF-002.
///   References inside preserved content are not checked.
/// - **Citations.** A citation has `isCitation` true and a `citedElement`, an
///   id or an `href`. `isCitation` true alone is no finding. A `citedElement`
///   without it is SACM-CITE-001, whether or not the cited id resolves.
/// - **Cross-document references.** An `href` (SACM23-XMI-027) counts as a
///   value of its end. Its target is never checked: an `href` is never
///   SACM-REF-001, SACM-REF-002 or SACM-REF-003 (ADR 0040 D6).
///
/// # Declared types
///
/// SACM-REF-002 reports an id that names an element its end's declared type
/// (ptc/22-03-13, on which the text agrees) does not admit. The catalog
/// gives the types of the ends not listed here.
///
/// | End | Declared type |
/// |---|---|
/// | `citedElement`, `abstractForm` | `SACMElement` |
/// | `metaClaim` | `Claim` |
/// | `reasoning` | `ArgumentReasoning` |
/// | `source`, `target` | `ArgumentAsset` |
/// | `structure` | `ArgumentPackage` |
/// | `referencedArtifactElement` | `ArtifactElement` (every kind but the `UtilityElement`s) |
/// | an `ArgumentGroup`'s `argumentElement` | `ArgumentationElement` |
/// | an `ArtifactGroup`'s `artifactElement` | `ArtifactElement` |
///
/// # Examples
///
/// An empty name is a name: `<name/>` gives no finding.
///
/// ```
/// use sacm::validation;
/// use sacm::xmi::{self, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage
///     xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001"
///     xmi:id="arguments"><name/></sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default())?.into_document();
/// assert!(validation::validate(&document).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Two values of one `content` in the same language are one finding:
///
/// ```
/// use sacm::diagnostic::Code;
/// use sacm::edit::{self, CreateArgumentPackage, CreateNote};
/// use sacm::model::{Document, LangString, MultiLangString};
/// use sacm::validation;
///
/// let mut doc = Document::new();
/// edit::apply(&mut doc, CreateArgumentPackage::root(LangString::new("Arguments")).with_id("p"))?;
/// // A Note whose content says two things in English.
/// let content: MultiLangString = [
///     LangString::new("Reviewed").with_lang("en"),
///     LangString::new("Checked").with_lang("en"),
/// ]
/// .into_iter()
/// .collect();
/// edit::apply(&mut doc, CreateNote::new("p", content).with_id("n1"))?;
///
/// let found = validation::validate(&doc);
/// assert_eq!(found.len(), 1);
/// assert_eq!(found[0].code(), Code::MULTIPLICITY_VIOLATION);
/// assert_eq!(found[0].affected()[0].as_str(), "n1");
/// # Ok::<(), sacm::edit::EditError>(())
/// ```
///
/// An `abstractForm` that names a concrete element is a Warning, affecting
/// the element, then the element it names:
///
/// ```
/// use sacm::diagnostic::{Code, Severity};
/// use sacm::validation;
/// use sacm::xmi::{self, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="arguments">
///   <name content="Arguments"/>
///   <argumentElement xmi:type="sacm:Claim" xmi:id="c1" abstractForm="c2">
///     <name content="The brakes are safe"/>
///   </argumentElement>
///   <argumentElement xmi:type="sacm:Claim" xmi:id="c2">
///     <name content="The pump is safe"/>
///   </argumentElement>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default())?.into_document();
/// // c2 is not abstract, so c1 should not conform to it.
/// let found = validation::validate(&document);
/// assert_eq!(found.len(), 1);
/// assert_eq!((found[0].code(), found[0].severity()), (Code::ABSTRACT_FORM_INVALID, Severity::Warning));
/// let affected: Vec<&str> = found[0].affected().iter().map(|id| id.as_str()).collect();
/// assert_eq!(affected, ["c1", "c2"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [catalog]: https://github.com/lasrod/libSACM/blob/main/docs/sacm/diagnostics.md
#[must_use]
pub fn validate(document: &Document) -> Vec<Diagnostic> {
    validate_with(document, &ValidateOptions::default())
}

/// As [`validate`], under `options`: the findings stop at a limit on the
/// bytes they count (LIB-SEC-012).
///
/// - **What a finding counts.** 512, plus the bytes of its message, of its
///   text and prose arguments and of its affected ids.
/// - **Walk order.** Findings are made element by element in
///   [`Document::elements`] order, duplicate `gid`s last, and kept while their
///   count stays within the limit. The first that would pass it is left out
///   with every one after it, and those are never built.
/// - **A cut result** holds the findings kept, sorted, which count at most the
///   limit, and one SACM-SEC-004 Error ([`Code::VALIDATION_OUTPUT_LIMIT`]),
///   which is not counted, so it never reads as "no errors".
/// - **Under the limit** the result is exactly [`validate`]'s.
///
/// # Examples
///
/// ```
/// use sacm::diagnostic::{self, Code};
/// use sacm::validation::{self, ValidateOptions};
/// use sacm::xmi::{self, ReadOptions};
///
/// // Two Claims with no name: two findings.
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="arguments">
///   <name content="Arguments"/>
///   <argumentElement xmi:type="sacm:Claim" xmi:id="c1"/>
///   <argumentElement xmi:type="sacm:Claim" xmi:id="c2"/>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default())?.into_document();
///
/// let options = ValidateOptions::default().with_max_output_bytes(8 * 1024 * 1024);
/// let found = validation::validate_with(&document, &options);
/// assert_eq!(found.len(), 2);
/// if found.iter().any(|d| d.code() == Code::VALIDATION_OUTPUT_LIMIT) {
///     eprintln!("more findings than listed; fix these and validate again");
/// }
/// for finding in &found {
///     println!("{finding}"); // one line, safe to print
/// }
///
/// // A limit the first finding fits in and the second does not.
/// let cut = validation::validate_with(&document, &options.with_max_output_bytes(600));
/// assert_eq!(cut.len(), 2);
/// assert_eq!(cut[0].affected()[0].as_str(), "c1");
/// assert_eq!(cut[1].code(), Code::VALIDATION_OUTPUT_LIMIT);
/// assert!(diagnostic::has_errors(&cut));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [`Code::VALIDATION_OUTPUT_LIMIT`]: crate::diagnostic::Code::VALIDATION_OUTPUT_LIMIT
#[must_use]
pub fn validate_with(document: &Document, options: &ValidateOptions) -> Vec<Diagnostic> {
    run(document, RULES, options.max_output_bytes)
}

/// The rules of the schema check a strict [`xmi::write`](crate::xmi::write)
/// runs (LIB-COMPAT-007, ADR 0035 D4): an `xmi:id` that is no `NCName`
/// (XML Schema 1.0 Part 2 §3.3.8), and a reference to no `xmi:id` the output
/// writes (Part 1 §3.3.4, XMI 2.5.1 rule 4i), of an element or in its XMI
/// metadata (SACM23-XMI-019, ADR 0042).
const SCHEMA_RULES: &[Rule] = &[
    Rule::Each(ids::invalid_id),
    Rule::Each(references::unwritten_references),
    Rule::DocumentThenEach(metadata::unwritten_of_document, metadata::unwritten),
];

/// The Errors that make the XMI output of `document` schema-invalid, sorted
/// by [`Diagnostic`]'s order: one SACM-ID-002 per `xmi:id` that is no
/// `NCName`, and one SACM-REF-001 per distinct reference id of an end that
/// names no `xmi:id` the output writes, of elements and of XMI metadata. It is no part of [`validate`], which
/// it never runs (ADR 0035 D4).
///
/// It runs under the default limit of [`ValidateOptions`], so the list can
/// end with the SACM-SEC-004 Error (LIB-SEC-012).
pub(crate) fn schema_errors(document: &Document) -> Vec<Diagnostic> {
    run(document, SCHEMA_RULES, DEFAULT_MAX_OUTPUT_BYTES)
}

/// The findings of `rules` about `document`, sorted, kept while the bytes
/// they count stay within `max` (LIB-SEC-028).
///
/// - **One walk.** All the rules run in one walk of the elements, so the
///   elements are walked once, not once per rule (LIB-PERF-003).
/// - **Walk order.** The checks of the document itself; then each element,
///   the rules in the order of `rules`; then the duplicate gids. That is the
///   order in which the limit leaves findings out (LIB-SEC-012).
/// - **Independent of the walk under the limit.** The sort is a total order
///   in which only equal diagnostics compare `Equal`, so the result is what
///   running the rules one after another gives.
fn run(document: &Document, rules: &[Rule], max: u64) -> Vec<Diagnostic> {
    let mut found = Findings::new(max);
    let mut gids = gid::DuplicateGid::default();
    for rule in rules {
        if let Rule::DocumentThenEach(before, _) = rule {
            before(document, &mut found);
        }
    }
    for element in document.elements() {
        for rule in rules {
            match rule {
                Rule::Each(check) | Rule::DocumentThenEach(_, check) => {
                    check(document, element, &mut found);
                }
                Rule::DuplicateGid => gids.collect(element),
            }
        }
    }
    // Empty unless `rules` holds the rule.
    gids.report(&mut found);
    found.finish()
}

/// The schema check a strict [`xmi::write`](crate::xmi::write) runs: the
/// Errors that make the XMI output of `document` schema-invalid, sorted.
///
/// - **For.** A test can check what a strict save would refuse, and how it
///   walks the document (LIB-PERF-003), without writing.
/// - **Not part of the stable API.** Public only under the `test-support`
///   feature; it may change or disappear in any release.
#[cfg(feature = "test-support")]
#[cfg_attr(docsrs, doc(cfg(feature = "test-support")))]
#[must_use]
pub fn schema_check(document: &Document) -> Vec<Diagnostic> {
    schema_errors(document)
}

/// What [`validate`] finds, found the reference way: each rule over every
/// element before the next, in the rules' order, then the stable sort.
///
/// - **For.** A test compares [`validate`]'s single walk with it
///   (LIB-PERF-003): both must give the same diagnostics in the same order.
/// - **Not part of the stable API.** Public only under the `test-support`
///   feature; it may change or disappear in any release.
#[cfg(feature = "test-support")]
#[cfg_attr(docsrs, doc(cfg(feature = "test-support")))]
#[must_use]
pub fn validate_rule_by_rule(document: &Document) -> Vec<Diagnostic> {
    rule_by_rule(document, RULES)
}

/// What [`schema_check`] finds, found the reference way: each rule over
/// every element before the next, in the rules' order, then the stable sort.
///
/// - **For.** A test compares the schema check's single walk with it
///   (LIB-PERF-003).
/// - **Not part of the stable API.** Public only under the `test-support`
///   feature; it may change or disappear in any release.
#[cfg(feature = "test-support")]
#[cfg_attr(docsrs, doc(cfg(feature = "test-support")))]
#[must_use]
pub fn schema_check_rule_by_rule(document: &Document) -> Vec<Diagnostic> {
    rule_by_rule(document, SCHEMA_RULES)
}

/// The findings of `rules` about `document`, each rule over every element
/// before the next, in the order of `rules`, then the stable sort. It runs
/// under no limit.
#[cfg(feature = "test-support")]
fn rule_by_rule(document: &Document, rules: &[Rule]) -> Vec<Diagnostic> {
    let mut found = Findings::new(u64::MAX);
    for rule in rules {
        match *rule {
            Rule::Each(check) => {
                for element in document.elements() {
                    check(document, element, &mut found);
                }
            }
            Rule::DocumentThenEach(before, check) => {
                before(document, &mut found);
                for element in document.elements() {
                    check(document, element, &mut found);
                }
            }
            Rule::DuplicateGid => {
                let mut gids = gid::DuplicateGid::default();
                for element in document.elements() {
                    gids.collect(element);
                }
                gids.report(&mut found);
            }
        }
    }
    found.finish()
}
