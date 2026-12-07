//! The schema check of XMI metadata a strict save runs (SACM23-XMI-019;
//! XMI.xsd; ADR 0042): the `xmi:id`s it holds must be `NCName`s, and its
//! `IDREF` and `IDREFS` attributes must name ids the output writes.

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use crate::diagnostic::template::{ID_002_METADATA_ID_NOT_AN_NCNAME, REF_001_METADATA_DANGLING};
use crate::diagnostic::{Argument, Diagnostic, Severity, Specification};
use crate::model::{
    Attr, Document, ElementId, Event, Item, MetadataType, Preserved, QName, Region, SacmElement,
    Scope, XMI_NS, is_ncname,
};

/// The row the findings enforce.
const ROW: &str = "SACM23-XMI-019";

/// The element of XMI metadata that carries an `xmi:id` or a reference: the
/// document's `xmi:XMI`, or an element of a fragment.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Carrier<'a> {
    /// `xmi:XMI`, whose attributes the document keeps as its metadata.
    Xmi,
    /// An element of a fragment of metadata, by its name.
    Element(&'a QName),
}

impl Carrier<'_> {
    /// The carrier's name as written, such as `xmi:Extension`.
    pub(crate) fn written(self) -> String {
        match self {
            Self::Xmi => "xmi:XMI".to_owned(),
            Self::Element(name) => name.written(),
        }
    }
}

/// What the walk of XMI metadata finds, as a strict write checks it
/// (SACM23-XMI-019).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Found<'a> {
    /// An `xmi:id`, with its value as held.
    Id {
        /// The element that carries it.
        carrier: Carrier<'a>,
        /// Its value as held.
        value: &'a str,
    },
    /// An attribute that XMI.xsd types `IDREF` or `IDREFS` on its carrier.
    Reference {
        /// The element that carries it.
        carrier: Carrier<'a>,
        /// The attribute; [`tokens`] splits its value.
        attribute: &'a Attr,
    },
}

/// Walks the document's own XMI metadata (`document`): the `xmi:id` and
/// `xmi:idref` of `xmi:XMI`, in input order, then its fragments as
/// [`walk_fragments`] does. Stops at the first `Break`.
pub(crate) fn walk_document<'a, B>(
    document: &'a Preserved,
    visit: &mut impl FnMut(Found<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    for attr in &document.attributes {
        let name = &attr.name;
        if name.namespace.as_deref() != Some(XMI_NS) {
            continue;
        }
        match name.local.as_str() {
            "id" => visit(Found::Id {
                carrier: Carrier::Xmi,
                value: &attr.value,
            })?,
            "idref" => visit(Found::Reference {
                carrier: Carrier::Xmi,
                attribute: attr,
            })?,
            _ => {}
        }
    }
    walk_fragments(document, visit)
}

/// Walks the fragments of `metadata`, each from its top by XMI.xsd type: each
/// `xmi:id`, and each `IDREF` or `IDREFS` attribute of an element XMI.xsd
/// types, in event order, then attribute order. Nothing in a Difference's
/// `target` is visited (SACM23-XMI-031). Stops at the first `Break`.
pub(crate) fn walk_fragments<'a, B>(
    metadata: &'a Preserved,
    visit: &mut impl FnMut(Found<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    for placed in &metadata.children {
        let Item::Element(fragment) = &placed.item else {
            continue;
        };
        // For each open element, innermost last: its type, `None` for one
        // that is not walked, whose children are not either; and the scope
        // of its children.
        let mut open: Vec<(Option<MetadataType>, Scope)> = Vec::new();
        for event in &fragment.events {
            match event {
                Event::Start {
                    name, attributes, ..
                } => {
                    let (kind, scope) = match open.last() {
                        None => (MetadataType::of_xmi(name), Scope::default()),
                        Some(&(parent, scope)) => {
                            (parent.and_then(|parent| parent.child(name)), scope)
                        }
                    };
                    let namespace = name.namespace.as_deref();
                    let (region, below) =
                        scope.enter(namespace, &name.local, namespace == Some(XMI_NS));
                    open.push((kind, below));
                    if region == Region::Skip {
                        continue;
                    }
                    let carrier = Carrier::Element(name);
                    for attr in attributes {
                        let attribute = &attr.name;
                        if attribute.namespace.as_deref() == Some(XMI_NS) && attribute.local == "id"
                        {
                            visit(Found::Id {
                                carrier,
                                value: &attr.value,
                            })?;
                        } else if kind.is_some_and(|kind| kind.is_reference(attr)) {
                            visit(Found::Reference {
                                carrier,
                                attribute: attr,
                            })?;
                        }
                    }
                }
                Event::End => {
                    open.pop();
                }
                Event::Text(_) => {}
            }
        }
    }
    ControlFlow::Continue(())
}

/// Walks all the XMI metadata that can name an id: the document's own, as
/// [`walk_document`] does, then that of each element of `holders`, in their
/// order, as `metadata_of` gives it (`None` skips the element) and
/// [`walk_fragments`] walks it. `visit` gets the element that holds the
/// metadata, or `None` for the document. Stops at the first `Break`.
///
/// The one walk behind the edit checks (LIB-EDIT-026) and
/// [`Document::metadata_named_elements`] (LIB-API-030), so the two read the
/// same tokens.
pub(crate) fn walk_held<'d, B, I>(
    document: &'d Document,
    holders: impl IntoIterator<Item = SacmElement<'d>>,
    metadata_of: impl Fn(SacmElement<'d>) -> Option<I>,
    visit: &mut impl FnMut(Option<&'d ElementId>, Found<'d>) -> ControlFlow<B>,
) -> ControlFlow<B>
where
    I: IntoIterator<Item = &'d Preserved>,
{
    if let Some(metadata) = document.document_metadata() {
        walk_document(metadata, &mut |item| visit(None, item))?;
    }
    for element in holders {
        let Some(parts) = metadata_of(element) else {
            continue;
        };
        for metadata in parts {
            walk_fragments(metadata, &mut |item| visit(Some(element.id()), item))?;
        }
    }
    ControlFlow::Continue(())
}

/// The tokens of the value of an `IDREF` or `IDREFS` attribute, split on XML
/// white space, in order.
pub(crate) fn tokens(value: &str) -> impl Iterator<Item = &str> {
    value.split(is_xml_space).filter(|token| !token.is_empty())
}

/// SACM23-XMI-019: the XMI metadata of `document` as XMI.xsd types it, for a
/// strict save (ADR 0042). Each `xmi:id` in metadata that is not an `NCName`
/// is one SACM-ID-002 Error, with clause 7.6.1; each distinct token of an
/// `IDREF` or `IDREFS` attribute of an element of metadata that names no
/// `xmi:id` of the document is one SACM-REF-001 Error, per attribute: the
/// `xmi:idref` of `xmi:XMI`, and those of the elements XMI.xsd defines, by
/// their type. Both affect the element that holds the metadata, if one does;
/// a dangling one affects the token too. What an extension holds is not
/// checked otherwise, which is a documented limit.
///
/// This is the rule's part for the metadata of `element`; the document's own
/// is [`unwritten_of_document`], checked before the walk.
pub(super) fn unwritten(
    document: &Document,
    element: SacmElement<'_>,
    found: &mut Vec<Diagnostic>,
) {
    for metadata in element.metadata_parts() {
        let _ = walk_fragments(metadata, &mut |item| {
            record(document, item, Some(element.id()), found);
            ControlFlow::<()>::Continue(())
        });
    }
}

/// SACM23-XMI-019, as [`unwritten`], for the XMI metadata the document holds
/// itself (on `xmi:XMI`), which no element holds.
pub(super) fn unwritten_of_document(document: &Document, found: &mut Vec<Diagnostic>) {
    if let Some(metadata) = document.document_metadata() {
        let _ = walk_document(metadata, &mut |item| {
            record(document, item, None, found);
            ControlFlow::<()>::Continue(())
        });
    }
}

/// The finding of `item`, metadata that `holder` holds, or the document for
/// `None`, if it is one.
fn record(
    document: &Document,
    item: Found<'_>,
    holder: Option<&ElementId>,
    found: &mut Vec<Diagnostic>,
) {
    match item {
        Found::Id { carrier, value } => check_id(&carrier.written(), value, holder, found),
        Found::Reference { carrier, attribute } => {
            check_references(document, attribute, &carrier.written(), holder, found);
        }
    }
}

/// The SACM-ID-002 Error of the `xmi:id` `value` of the element `element`, if
/// its value, without the XML white space around it, is no `NCName`.
fn check_id(element: &str, value: &str, holder: Option<&ElementId>, found: &mut Vec<Diagnostic>) {
    if is_ncname(value.trim_matches(is_xml_space)) {
        return;
    }
    let arguments = vec![
        Argument::text("element", element),
        Argument::text("xmi_id", value),
    ];
    found.push(
        Diagnostic::emit(
            &ID_002_METADATA_ID_NOT_AN_NCNAME,
            Severity::Error,
            ROW,
            arguments,
        )
        .set_clause(Specification::Xmi251, "7.6.1")
        .set_affected(holder.cloned()),
    );
}

/// The SACM-REF-001 Errors of the `IDREF` or `IDREFS` attribute `attr` of
/// the element `element`: one per distinct token, split on XML white space,
/// that is no `xmi:id` of `document`.
fn check_references(
    document: &Document,
    attr: &Attr,
    element: &str,
    holder: Option<&ElementId>,
    found: &mut Vec<Diagnostic>,
) {
    let attribute = attr.name.written();
    let mut reported = BTreeSet::new();
    for token in tokens(&attr.value) {
        if document.is_id_in_use(token) || !reported.insert(token) {
            continue;
        }
        let arguments = vec![
            Argument::text("attribute", attribute.as_str()),
            Argument::text("element", element),
            Argument::text("target", token),
        ];
        found.push(
            Diagnostic::emit(&REF_001_METADATA_DANGLING, Severity::Error, ROW, arguments)
                .set_affected(holder.cloned().into_iter().chain([ElementId::new(token)])),
        );
    }
}

/// Whether `c` is XML white space (XML 1.0 §2.3 `S`).
fn is_xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

#[cfg(test)]
mod tests {
    use crate::diagnostic::Diagnostic;
    use crate::xmi::{Mode, ReadOptions, read};

    /// The schema errors of `metadata` under `xmi:XMI`, beside the root
    /// package `p`, read strictly: each as its template and its arguments'
    /// texts.
    fn errors(metadata: &str) -> Vec<(&'static str, Vec<String>)> {
        let input = format!(
            "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
             xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">{metadata}\
             <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/></sacm:ArgumentPackage></xmi:XMI>"
        );
        let options = ReadOptions::default().with_mode(Mode::Strict);
        let output = read(input.as_bytes(), &options).unwrap_or_else(|error| panic!("{error:?}"));
        assert!(output.diagnostics().is_empty(), "{metadata}");
        crate::validation::schema_errors(output.document())
            .iter()
            .map(|found: &Diagnostic| {
                (
                    found.template(),
                    found
                        .arguments()
                        .iter()
                        .filter_map(|argument| argument.value().as_text().map(str::to_owned))
                        .collect(),
                )
            })
            .collect()
    }

    fn dangling(attribute: &str, element: &str, target: &str) -> (&'static str, Vec<String>) {
        (
            "SACM-REF-001/metadata-dangling",
            vec![attribute.to_owned(), element.to_owned(), target.to_owned()],
        )
    }

    /// Each IDREF and IDREFS attribute XMI.xsd gives an element, by its type,
    /// is checked once per distinct token; no other attribute is.
    #[test]
    fn the_idrefs_of_each_type_are_checked_and_nothing_else() {
        for (element, attribute) in [
            ("Difference", "target"),
            ("difference", "container"),
            ("Delete", "target"),
            ("Add", "addition"),
            ("Replace", "replacement"),
            ("Documentation", "xmi:idref"),
            ("extension", "xmi:idref"),
        ] {
            let found = errors(&format!("<xmi:{element} {attribute}=\"nope nope p\"/>"));
            assert_eq!(
                found,
                [dangling(attribute, &format!("xmi:{element}"), "nope")],
                "{element} {attribute}"
            );
        }
        // Not IDREFS on these types.
        for metadata in [
            "<xmi:Difference addition=\"nope\"/>",
            "<xmi:Add replacement=\"nope\"/>",
            "<xmi:Documentation target=\"nope\"/>",
            "<xmi:Extension target=\"nope\"/>",
            "<xmi:Add xmlns:v=\"urn:example:v\" v:addition=\"nope\" v:container=\"nope\"/>",
        ] {
            assert_eq!(errors(metadata), [], "{metadata}");
        }
    }

    /// The children walked are those XMI.xsd types: an `xmi:Extension` in a
    /// Documentation or a Difference, an XMI element in an Extension, and a
    /// Difference's `difference` and `container`, never its `target`.
    #[test]
    fn only_the_children_xmi_xsd_types_are_walked() {
        for (metadata, found) in [
            (
                "<xmi:Documentation><xmi:Extension xmi:idref=\"nope\"/></xmi:Documentation>",
                vec![dangling("xmi:idref", "xmi:Extension", "nope")],
            ),
            (
                "<xmi:Documentation><v xmi:idref=\"nope\"/></xmi:Documentation>",
                vec![],
            ),
            (
                "<xmi:Extension><xmi:Difference target=\"nope\"/></xmi:Extension>",
                vec![dangling("target", "xmi:Difference", "nope")],
            ),
            (
                "<xmi:Extension><v target=\"nope\"/></xmi:Extension>",
                vec![],
            ),
            (
                "<xmi:Difference><difference target=\"nope\"/><container container=\"nope\"/>\
                 <target target=\"nope\"/></xmi:Difference>",
                vec![
                    dangling("container", "container", "nope"),
                    dangling("target", "difference", "nope"),
                ],
            ),
            (
                "<xmi:Difference><xmi:Extension xmi:idref=\"nope\"/></xmi:Difference>",
                vec![dangling("xmi:idref", "xmi:Extension", "nope")],
            ),
        ] {
            let mut found = found;
            found.sort();
            let mut got = errors(metadata);
            got.sort();
            assert_eq!(got, found, "{metadata}");
        }
    }

    /// Every `xmi:id` in metadata, at any depth, must be an `NCName`.
    #[test]
    fn every_metadata_id_must_be_an_ncname() {
        assert_eq!(
            errors("<xmi:Extension><v xmi:id=\"1y\"/></xmi:Extension>"),
            [(
                "SACM-ID-002/metadata-id-not-an-ncname",
                vec!["v".to_owned(), "1y".to_owned()]
            )]
        );
        assert_eq!(errors("<xmi:Extension xmi:id=\" ok \"/>"), []);
    }

    /// The metadata of the design cases T1-T14 of LIB-COMPAT-026, and where
    /// each stands: under `xmi:XMI`, in the body of the Claim `c1`, or in its
    /// name.
    const HELD_REFERENCE_CASES: [(&str, &str); 14] = [
        ("xmi", "<xmi:Difference container=\"claim_1\"/>"),
        ("xmi", "<xmi:difference container=\"claim_1\"/>"),
        ("xmi", "<xmi:Delete container=\"claim_1\"/>"),
        ("xmi", "<xmi:Add addition=\"claim_1\"/>"),
        ("xmi", "<xmi:Add container=\"claim_1\"/>"),
        ("xmi", "<xmi:Replace replacement=\"claim_1\"/>"),
        ("xmi", "<xmi:Replace container=\"claim_1\"/>"),
        (
            "xmi",
            "<xmi:Difference><difference container=\"claim_1\"/></xmi:Difference>",
        ),
        (
            "xmi",
            "<xmi:Difference><container container=\"claim_1\"/></xmi:Difference>",
        ),
        (
            "xmi",
            "<xmi:Extension><xmi:Add addition=\"claim_1\"/></xmi:Extension>",
        ),
        (
            "xmi",
            "<xmi:Documentation><xmi:Extension><xmi:Replace replacement=\"claim_1\"/>\
             </xmi:Extension></xmi:Documentation>",
        ),
        (
            "body",
            "<xmi:Extension><xmi:Add addition=\"claim_1\"/></xmi:Extension>",
        ),
        (
            "name",
            "<xmi:Extension><xmi:Difference container=\"claim_1\"/></xmi:Extension>",
        ),
        ("xmi", "<xmi:Add addition=\" p&#9;claim_1 \"/>"),
    ];

    /// Every file under `dir` whose name ends in `.xmi`, sorted.
    fn idref_fixtures(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let entries = std::fs::read_dir(dir)
            .unwrap_or_else(|error| panic!("LIB-COMPAT-026: list {}: {error}", dir.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| panic!("LIB-COMPAT-026: list {}: {error}", dir.display()))
                .path();
            if path.is_dir() {
                idref_fixtures(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "xmi") {
                out.push(path);
            }
        }
    }

    /// Records each token of `found`, if it is a reference, that `part` does
    /// not hold as a reference or `document` does not count as referenced.
    fn check_held(
        what: &str,
        document: &crate::model::Document,
        part: &crate::model::Preserved,
        found: super::Found<'_>,
        walked: &mut usize,
        wrong: &mut Vec<String>,
    ) {
        let super::Found::Reference { carrier, attribute } = found else {
            return;
        };
        for token in super::tokens(&attribute.value) {
            *walked += 1;
            let held = part.references.iter().any(|id| id.as_str() == token);
            let referenced = document.is_id_referenced(token);
            if !held || !referenced {
                wrong.push(format!(
                    "{what}: {} {}=\"{}\": the token {token:?} is held by the part: {held}, \
                     referenced in the document: {referenced}",
                    carrier.written(),
                    attribute.name.written(),
                    attribute.value
                ));
            }
        }
    }

    /// Every token of an IDREF or IDREFS attribute the strict check walks
    /// (`walk_document`, `walk_fragments`), in the design cases and in the
    /// metadata of every fixture, is a reference its part holds and the
    /// document counts, so no id is generated that it would then resolve to.
    /// Backs LIB-COMPAT-026.
    #[test]
    fn every_metadata_idref_token_is_a_held_reference() {
        use std::ops::ControlFlow;

        let mut inputs: Vec<(String, Vec<u8>)> = Vec::new();
        for (index, (place, metadata)) in HELD_REFERENCE_CASES.iter().enumerate() {
            let (before, name, body) = match *place {
                "body" => ("", "", *metadata),
                "name" => ("", *metadata, ""),
                _ => (*metadata, "", ""),
            };
            let input = format!(
                "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                 xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">{before}\
                 <sacm:ArgumentPackage xmi:id=\"p\"><name content=\"p\"/>\
                 <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"c1\">\
                 <name content=\"c1\">{name}</name>{body}</argumentElement>\
                 </sacm:ArgumentPackage></xmi:XMI>"
            );
            inputs.push((format!("T{}", index + 1), input.into_bytes()));
        }
        let mut paths = Vec::new();
        idref_fixtures(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data"),
            &mut paths,
        );
        paths.sort();
        for path in paths {
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|error| panic!("LIB-COMPAT-026: read {}: {error}", path.display()));
            inputs.push((path.display().to_string(), bytes));
        }

        let options = ReadOptions::default().with_mode(Mode::Tolerant);
        let (mut walked, mut wrong) = (0, Vec::new());
        let mut cases_walked = 0;
        for (index, (what, input)) in inputs.iter().enumerate() {
            let Ok(output) = read(input.as_slice(), &options) else {
                continue;
            };
            let document = output.document();
            if let Some(metadata) = document.document_metadata() {
                let _ = super::walk_document(metadata, &mut |found| {
                    check_held(what, document, metadata, found, &mut walked, &mut wrong);
                    ControlFlow::<()>::Continue(())
                });
            }
            for element in document.elements() {
                for part in element.metadata_parts() {
                    let _ = super::walk_fragments(part, &mut |found| {
                        check_held(what, document, part, found, &mut walked, &mut wrong);
                        ControlFlow::<()>::Continue(())
                    });
                }
            }
            if index < HELD_REFERENCE_CASES.len() {
                cases_walked = walked;
            }
        }
        assert_eq!(
            cases_walked, 15,
            "LIB-COMPAT-026: the walk does not visit the 15 tokens of T1-T14"
        );
        assert!(
            wrong.is_empty(),
            "LIB-COMPAT-026: IDREF tokens of metadata the document does not hold as references:\n{}",
            wrong.join("\n")
        );
    }
}
