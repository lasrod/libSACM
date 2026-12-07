//! The id lookups Assurance Forge asked for (LIB-API-029, LIB-API-030;
//! `lasrod/libSACM#150`, `#151`; slice 0109).
//!
//! - LIB-API-029: `Document::is_id_referenced` is true for an id that a
//!   reference end, preserved content or XMI metadata names, in use or not;
//!   `Document::is_id_free` is `!is_id_in_use && !is_id_referenced`, the ids
//!   a generated id may take. A create's `with_id` still accepts an id that
//!   is only referenced.
//! - LIB-API-030: `Document::metadata_named_elements` is the set of elements
//!   that hold an id XMI metadata names, as LIB-EDIT-026's delete check reads
//!   the metadata: the elements a delete can be refused for as
//!   `EditError::MetadataReference`. It walks none of the document's elements.
//!
//! Four samples:
//! - **M** (metadata): `xmi:XMI` holding an `xmi:Difference`, an `xmi:Add`, an
//!   `xmi:Replace` and an `xmi:Extension` that name ids, and a Claim whose own
//!   `xmi:Extension` names it.
//! - **D** (dangling reference): a `citedElement` that names no element, and
//!   an `AssertedInference`; no metadata.
//! - **P** (preserved content): a Claim holding two foreign elements with an
//!   `href`; read tolerantly.
//! - **N** (none): built by edits, never read.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sacm::edit::{
    self, CreateArgumentPackage, CreateClaim, DeleteElement, EditError, Operation,
    PackageDeletePolicy, ReferenceDeletePolicy,
};
use sacm::model::{Document, ElementId, LangString, SacmElement};
use sacm::xmi::{self, Mode, ReadOptions};

const ROW_029: &str = "LIB-API-029";
const ROW_030: &str = "LIB-API-030";

/// M: XMI metadata that names ids.
///
/// - `c1`: by the Difference's `container`, and through `c1_name`, the
///   `xmi:id` of its name, by the Replace's `replacement`.
/// - `c2`: by the Add's `addition`, with `claim_1`, which no element has.
/// - `c3`: by the Add in its own Extension.
/// - `c4`: only by `<v target>`, which XMI.xsd does not type.
/// - `c5`: only through `c5_name`, the `xmi:id` of its name, by the Replace's
///   `replacement`.
const M: &str = r#"<xmi:XMI xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:sacm="http://www.omg.org/spec/SACM/20220301">
  <xmi:Difference container="c1"/>
  <xmi:Add addition="c2 claim_1"/>
  <xmi:Replace replacement="c1_name c5_name"/>
  <xmi:Extension><v target="c4"/></xmi:Extension>
  <sacm:ArgumentPackage xmi:id="p">
    <name content="P"/>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c1"><name xmi:id="c1_name" content="C1"/></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c2"><name content="C2"/></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c3"><name content="C3"/><xmi:Extension><xmi:Add addition="c3"/></xmi:Extension></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c4"><name content="C4"/></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c5"><name xmi:id="c5_name" content="C5"/></argumentElement>
  </sacm:ArgumentPackage>
</xmi:XMI>
"#;

/// D: a reference that names no element (`ghost`), and no metadata.
const D: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">
  <name xmi:id="p_name" content="P"/>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c1" isCitation="true" citedElement="ghost"><name content="C1"/></argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c2"><name content="C2"/></argumentElement>
  <argumentElement xmi:type="sacm:AssertedInference" xmi:id="i1" source="c2" target="c1"><name content="I1"/></argumentElement>
</sacm:ArgumentPackage>
"#;

/// P: preserved content of `c2` that names `c1` and `kept_1`.
const P: &str = r##"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">
  <name content="P"/>
  <argumentElement xmi:type="sacm:Claim" xmi:id="c1"><name content="C1"/></argumentElement>
  <argumentElement xmlns:v="urn:v" xmi:type="sacm:Claim" xmi:id="c2"><name content="C2"/><v:x href="#c1"/><v:y href="#kept_1"/></argumentElement>
</sacm:ArgumentPackage>
"##;

/// The ids `is_id_referenced` is asked about, per sample: those it is true
/// for, then those it is false for.
const D_REFERENCED: [&str; 3] = ["ghost", "c1", "c2"];
const D_NOT_REFERENCED: [&str; 5] = ["p", "p_name", "i1", "unused", ""];
const M_REFERENCED: [&str; 7] = ["c1", "c2", "claim_1", "c1_name", "c3", "c4", "c5_name"];
const M_NOT_REFERENCED: [&str; 3] = ["p", "unused", "c5"];
const P_REFERENCED: [&str; 2] = ["c1", "kept_1"];
const P_NOT_REFERENCED: [&str; 1] = ["c2"];

// --- Helpers -----------------------------------------------------------------------------

/// The document of `input`, read in `mode`, which must not refuse it.
fn read(row: &str, what: &str, mode: Mode, input: &str) -> Document {
    xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode))
        .unwrap_or_else(|error| panic!("{row}: setup: {what}: a {mode:?} read refuses: {error}"))
        .into_document()
}

/// M, read with the default options.
fn metadata_document(row: &str) -> Document {
    xmi::read(M.as_bytes(), &ReadOptions::default())
        .unwrap_or_else(|error| panic!("{row}: setup: M: a default read refuses: {error}"))
        .into_document()
}

/// D, read with the default options.
fn dangling_document(row: &str) -> Document {
    xmi::read(D.as_bytes(), &ReadOptions::default())
        .unwrap_or_else(|error| panic!("{row}: setup: D: a default read refuses: {error}"))
        .into_document()
}

/// P, read tolerantly.
fn preserved_document(row: &str) -> Document {
    read(row, "P", Mode::Tolerant, P)
}

/// N: `packages` root `ArgumentPackage`s `p{j}`, each built by one
/// `edit::apply_all` with 100 Claims `p{j}_c{i}`, as `tests/delete_cost.rs`
/// builds them, without its relationships and additions. Never read, so it
/// holds no XMI metadata.
fn built_document(row: &str, packages: usize) -> Document {
    let mut doc = Document::new();
    for j in 0..packages {
        let package = format!("p{j}");
        let mut operations: Vec<Operation> = Vec::with_capacity(101);
        operations.push(
            CreateArgumentPackage::root(format!("Package {j}"))
                .with_id(package.as_str())
                .into(),
        );
        for i in 0..100 {
            operations.push(
                CreateClaim::new(
                    package.as_str(),
                    format!("Claim {j}.{i}: the braking function is acceptably safe"),
                )
                .with_id(format!("p{j}_c{i}"))
                .into(),
            );
        }
        if let Err(error) = edit::apply_all(&mut doc, operations) {
            panic!("{row}: setup: building package p{j} was refused: {error}");
        }
    }
    assert_eq!(
        doc.element_count(),
        packages * 101,
        "{row}: setup: the document of {packages} packages has {} elements",
        packages * 101
    );
    doc
}

/// The set of the ids `ids`.
fn set<const N: usize>(ids: [&str; N]) -> BTreeSet<ElementId> {
    ids.into_iter().map(ElementId::from).collect()
}

/// The fields of `outcome`, which must be a refusal as
/// `EditError::MetadataReference`: its holder, element, attribute and id.
fn metadata_refusal<T: std::fmt::Debug>(
    what: &str,
    outcome: &Result<T, EditError>,
) -> (Option<String>, String, String, String) {
    match outcome {
        Err(EditError::MetadataReference {
            holder,
            element,
            attribute,
            id,
            ..
        }) => (
            holder.as_ref().map(|holder| holder.as_str().to_owned()),
            element.clone(),
            attribute.clone(),
            id.as_str().to_owned(),
        ),
        other => panic!("{ROW_030}: {what} is not refused as MetadataReference: {other:?}"),
    }
}

/// The expected fields of a refusal by the document's own metadata.
fn by_document(
    element: &str,
    attribute: &str,
    id: &str,
) -> (Option<String>, String, String, String) {
    (
        None,
        element.to_owned(),
        attribute.to_owned(),
        id.to_owned(),
    )
}

/// Asserts `is_id_referenced` on `doc` for each id of `referenced` (true)
/// and of `not_referenced` (false).
fn assert_referenced(doc: &Document, sample: &str, referenced: &[&str], not_referenced: &[&str]) {
    for id in referenced {
        assert!(
            doc.is_id_referenced(id),
            "{ROW_029}: {sample}: is_id_referenced({id:?}) is false for an id the document names"
        );
    }
    for id in not_referenced {
        assert!(
            !doc.is_id_referenced(id),
            "{ROW_029}: {sample}: is_id_referenced({id:?}) is true for an id nothing names"
        );
    }
}

// --- LIB-API-029 -------------------------------------------------------------------------

#[test]
fn lib_api_029_an_id_a_reference_end_names_is_referenced() {
    let doc = dangling_document(ROW_029);
    assert!(
        !doc.referrers("ghost").is_empty() && !doc.contains("ghost"),
        "{ROW_029}: setup: D: ghost is named by a reference end and is no element"
    );
    assert_referenced(&doc, "D", &D_REFERENCED, &D_NOT_REFERENCED);
}

#[test]
fn lib_api_029_an_id_xmi_metadata_names_is_referenced() {
    let doc = metadata_document(ROW_029);
    for id in M_REFERENCED {
        assert!(
            doc.referrers(id).is_empty(),
            "{ROW_029}: setup: M: a reference end names {id:?}, not only XMI metadata"
        );
    }
    assert_referenced(&doc, "M", &M_REFERENCED, &M_NOT_REFERENCED);
}

#[test]
fn lib_api_029_an_id_preserved_content_names_is_referenced() {
    let doc = preserved_document(ROW_029);
    assert!(
        doc.get("c2")
            .is_some_and(SacmElement::has_preserved_content),
        "{ROW_029}: setup: P: c2 holds no preserved content"
    );
    for id in P_REFERENCED {
        assert!(
            doc.referrers(id).is_empty(),
            "{ROW_029}: setup: P: a reference end names {id:?}, not only preserved content"
        );
    }
    assert_referenced(&doc, "P", &P_REFERENCED, &P_NOT_REFERENCED);
}

#[test]
fn lib_api_029_is_id_free_is_not_in_use_and_not_referenced() {
    let samples: [(&str, Document, Vec<&str>); 3] = [
        (
            "D",
            dangling_document(ROW_029),
            D_REFERENCED.into_iter().chain(D_NOT_REFERENCED).collect(),
        ),
        (
            "M",
            metadata_document(ROW_029),
            M_REFERENCED.into_iter().chain(M_NOT_REFERENCED).collect(),
        ),
        (
            "P",
            preserved_document(ROW_029),
            P_REFERENCED.into_iter().chain(P_NOT_REFERENCED).collect(),
        ),
    ];
    for (sample, doc, ids) in &samples {
        for id in ids {
            assert_eq!(
                doc.is_id_free(id),
                !doc.is_id_in_use(id) && !doc.is_id_referenced(id),
                "{ROW_029}: {sample}: is_id_free({id:?}) is not \
                 !is_id_in_use (in use: {}) && !is_id_referenced (referenced: {})",
                doc.is_id_in_use(id),
                doc.is_id_referenced(id)
            );
        }
    }

    let (_, dangling, _) = &samples[0];
    for (id, free, why) in [
        ("ghost", false, "only a reference end names it"),
        ("c1", false, "an element has it"),
        ("p_name", false, "it is the xmi:id of a name"),
        ("unused", true, "nothing holds or names it"),
    ] {
        assert_eq!(
            dangling.is_id_free(id),
            free,
            "{ROW_029}: D: is_id_free({id:?}): {why}"
        );
    }
    let (_, metadata, _) = &samples[1];
    for (id, free, why) in [
        ("claim_1", false, "only XMI metadata names it"),
        ("unused", true, "nothing holds or names it"),
    ] {
        assert_eq!(
            metadata.is_id_free(id),
            free,
            "{ROW_029}: M: is_id_free({id:?}): {why}"
        );
    }
}

#[test]
fn lib_api_029_a_generated_id_takes_the_first_free_id() {
    let mut doc = metadata_document(ROW_029);
    assert!(
        !doc.is_id_free("claim_1"),
        "{ROW_029}: M: claim_1, which the Add's addition names, is free before the create"
    );
    assert!(
        doc.is_id_free("claim_2"),
        "{ROW_029}: M: claim_2 is not free before the create"
    );

    let mutation = edit::apply(&mut doc, CreateClaim::new("p", LangString::new("N")))
        .unwrap_or_else(|error| panic!("{ROW_029}: M: a create of a Claim is refused: {error}"));
    assert_eq!(
        mutation.created_id().map(ElementId::as_str),
        Some("claim_2"),
        "{ROW_029}: M: the generated id is not the first free one"
    );
    assert!(
        !doc.is_id_free("claim_2"),
        "{ROW_029}: M: claim_2 is still free after the create took it"
    );
    assert!(
        !doc.is_id_free("claim_1"),
        "{ROW_029}: M: claim_1 became free by a create that did not take it"
    );
}

#[test]
fn lib_api_029_a_create_still_accepts_a_callers_id_that_is_only_referenced() {
    // An id only a reference end names.
    let mut dangling = dangling_document(ROW_029);
    assert!(
        dangling.is_id_referenced("ghost") && !dangling.is_id_in_use("ghost"),
        "{ROW_029}: setup: D: ghost is referenced and not in use"
    );
    let created = edit::apply(
        &mut dangling,
        CreateClaim::new("p", LangString::new("N")).with_id("ghost"),
    )
    .unwrap_or_else(|error| {
        panic!("{ROW_029}: D: a create given the id ghost, only referenced, is refused: {error}")
    });
    assert_eq!(
        created.created_id().map(ElementId::as_str),
        Some("ghost"),
        "{ROW_029}: D: the create given the id ghost"
    );
    assert!(
        dangling.is_id_in_use("ghost"),
        "{ROW_029}: D: ghost is not in use after the create"
    );
    assert!(
        dangling.is_id_referenced("ghost"),
        "{ROW_029}: D: ghost, which c1's citedElement still names, is not referenced after the \
         create"
    );
    assert!(
        !dangling.is_id_free("ghost"),
        "{ROW_029}: D: ghost is free after the create"
    );

    // An id only XMI metadata names.
    let mut metadata = metadata_document(ROW_029);
    let created = edit::apply(
        &mut metadata,
        CreateClaim::new("p", LangString::new("N")).with_id("claim_1"),
    )
    .unwrap_or_else(|error| {
        panic!("{ROW_029}: M: a create given the id claim_1, only named by metadata, is refused: {error}")
    });
    assert_eq!(
        created.created_id().map(ElementId::as_str),
        Some("claim_1"),
        "{ROW_029}: M: the create given the id claim_1"
    );
    assert!(
        metadata.is_id_in_use("claim_1") && metadata.is_id_referenced("claim_1"),
        "{ROW_029}: M: claim_1 is in use and referenced after the create"
    );

    // An id in use.
    let mut unchanged = dangling_document(ROW_029);
    let refused = edit::apply(
        &mut unchanged,
        CreateClaim::new("p", LangString::new("N")).with_id("p_name"),
    );
    match &refused {
        Err(EditError::DuplicateId { id, .. }) => assert_eq!(
            id.as_str(),
            "p_name",
            "{ROW_029}: D: the id the DuplicateId names"
        ),
        other => panic!(
            "{ROW_029}: D: a create given p_name, the xmi:id of a name, is not refused as \
             DuplicateId: {other:?}"
        ),
    }
    assert_eq!(
        unchanged.element_count(),
        4,
        "{ROW_029}: D: the refused create changed the document"
    );
}

#[test]
fn lib_api_029_edits_keep_the_lookups_current() {
    let mut doc = dangling_document(ROW_029);
    assert!(
        doc.is_id_referenced("c1") && doc.is_id_referenced("c2") && !doc.is_id_free("i1"),
        "{ROW_029}: setup: D: i1 names c1 and c2, and i1 is in use"
    );
    let mutation = edit::apply(&mut doc, DeleteElement::new("i1"))
        .unwrap_or_else(|error| panic!("{ROW_029}: D: the delete of i1 is refused: {error}"));
    assert_eq!(
        mutation
            .deleted_ids()
            .iter()
            .map(ElementId::as_str)
            .collect::<Vec<_>>(),
        ["i1"],
        "{ROW_029}: D: the delete of i1 deletes i1 only"
    );
    assert!(
        !doc.is_id_referenced("c2"),
        "{ROW_029}: D: c2 is still referenced after the delete of its only referrer"
    );
    assert!(
        !doc.is_id_referenced("c1"),
        "{ROW_029}: D: c1 is still referenced after the delete of its only referrer"
    );
    assert!(
        doc.is_id_free("i1"),
        "{ROW_029}: D: i1 is not free after its delete"
    );
    assert!(
        doc.is_id_referenced("ghost"),
        "{ROW_029}: D: ghost, which c1's citedElement still names, is no longer referenced"
    );
}

#[test]
fn lib_api_029_the_lookups_take_str_string_and_element_id() {
    let doc = dangling_document(ROW_029);
    for id in ["c1", "ghost", "unused"] {
        let referenced = doc.is_id_referenced(id);
        assert_eq!(
            (
                doc.is_id_referenced(&String::from(id)),
                doc.is_id_referenced(&ElementId::from(id))
            ),
            (referenced, referenced),
            "{ROW_029}: is_id_referenced({id:?}) answers differently for a str, a String and an \
             ElementId"
        );
        let free = doc.is_id_free(id);
        assert_eq!(
            (
                doc.is_id_free(&String::from(id)),
                doc.is_id_free(&ElementId::from(id))
            ),
            (free, free),
            "{ROW_029}: is_id_free({id:?}) answers differently for a str, a String and an \
             ElementId"
        );
    }
    // The answers are not all alike, so the comparison above means something.
    assert_eq!(
        ["c1", "ghost", "unused"].map(|id| (doc.is_id_referenced(id), doc.is_id_free(id))),
        [(true, false), (true, false), (false, true)],
        "{ROW_029}: D: (is_id_referenced, is_id_free) of c1, ghost and unused"
    );
}

// --- LIB-API-030 -------------------------------------------------------------------------

#[test]
fn lib_api_030_the_set_is_the_elements_holding_an_id_metadata_names() {
    let doc = metadata_document(ROW_030);
    assert!(
        doc.is_id_in_use("c1_name") && !doc.contains("c1_name") && !doc.is_id_in_use("claim_1"),
        "{ROW_030}: setup: M: c1_name is the xmi:id of a name, and claim_1 is no id of the \
         document"
    );
    assert_eq!(
        doc.metadata_named_elements(),
        set(["c1", "c2", "c3", "c5"]),
        "{ROW_030}: M: the elements holding an id XMI metadata names: c1 (container, and \
         c1_name by replacement), c2 (addition), c3 (its own Extension) and c5 (only c5_name \
         by replacement); not claim_1 (no element) nor c4 (an untyped target)"
    );
}

#[test]
fn lib_api_030_a_delete_is_refused_as_metadata_reference_only_for_an_element_in_the_set() {
    let doc = metadata_document(ROW_030);
    let named = doc.metadata_named_elements();

    // c1: in the set, refused.
    assert!(
        named.contains(&ElementId::from("c1")),
        "{ROW_030}: M: c1 is not in the set"
    );
    let refused = edit::check(&doc, &DeleteElement::new("c1").into());
    assert_eq!(
        metadata_refusal("M: the delete of c1", &refused),
        by_document("xmi:Difference", "container", "c1"),
        "{ROW_030}: M: the refusal of the delete of c1 (holder, element, attribute, id)"
    );
    assert_eq!(
        refused.as_ref().err().map(ToString::to_string).as_deref(),
        Some(
            "the attribute \"container\" of the element \"xmi:Difference\", kept as XMI \
             metadata, names \"c1\", and after the edit the document would have no such xmi:id"
        ),
        "{ROW_030}: M: the Display of the refusal of the delete of c1"
    );

    // c2: in the set, refused.
    assert!(
        named.contains(&ElementId::from("c2")),
        "{ROW_030}: M: c2 is not in the set"
    );
    let refused = edit::check(&doc, &DeleteElement::new("c2").into());
    assert_eq!(
        metadata_refusal("M: the delete of c2", &refused),
        by_document("xmi:Add", "addition", "c2"),
        "{ROW_030}: M: the refusal of the delete of c2 (holder, element, attribute, id)"
    );

    // c5: in the set only through the xmi:id of its name, refused for that id.
    assert!(
        named.contains(&ElementId::from("c5")),
        "{ROW_030}: M: c5, whose name's xmi:id the Replace names, is not in the set"
    );
    let refused = edit::check(&doc, &DeleteElement::new("c5").into());
    assert_eq!(
        metadata_refusal("M: the delete of c5", &refused),
        by_document("xmi:Replace", "replacement", "c5_name"),
        "{ROW_030}: M: the refusal of the delete of c5 (holder, element, attribute, id)"
    );

    // c4: not in the set, accepted.
    assert!(
        !named.contains(&ElementId::from("c4")),
        "{ROW_030}: M: c4, named only by an untyped target, is in the set"
    );
    let mut clone = doc.clone();
    let deleted = edit::apply(&mut clone, DeleteElement::new("c4")).unwrap_or_else(|error| {
        panic!("{ROW_030}: M: the delete of c4, not in the set, is refused: {error}")
    });
    assert_eq!(
        deleted
            .deleted_ids()
            .iter()
            .map(ElementId::as_str)
            .collect::<Vec<_>>(),
        ["c4"],
        "{ROW_030}: M: the delete of c4 deletes c4 only"
    );

    // p with its elements: refused for the first id of theirs metadata names.
    let recursive =
        DeleteElement::new("p").with_package_policy(PackageDeletePolicy::DeleteRecursively);
    let refused = edit::check(&doc, &recursive.into());
    assert_eq!(
        metadata_refusal("M: the recursive delete of p", &refused),
        by_document("xmi:Difference", "container", "c1"),
        "{ROW_030}: M: the refusal of the recursive delete of p (holder, element, attribute, id)"
    );

    // No refusal changed the document or the set.
    assert_eq!(
        doc.metadata_named_elements(),
        named,
        "{ROW_030}: M: the set changed without an edit"
    );
}

#[test]
fn lib_api_030_the_set_is_conservative_for_metadata_that_goes_with_the_edit() {
    let mut doc = metadata_document(ROW_030);
    assert!(
        doc.metadata_named_elements()
            .contains(&ElementId::from("c3")),
        "{ROW_030}: M: c3, which its own Extension names, is not in the set"
    );
    let deleted = edit::apply(&mut doc, DeleteElement::new("c3")).unwrap_or_else(|error| {
        panic!(
            "{ROW_030}: M: the delete of c3, named only by the metadata it holds, is refused: \
             {error}"
        )
    });
    assert_eq!(
        deleted
            .deleted_ids()
            .iter()
            .map(ElementId::as_str)
            .collect::<Vec<_>>(),
        ["c3"],
        "{ROW_030}: M: the delete of c3 deletes c3 only"
    );
    assert_eq!(
        doc.metadata_named_elements(),
        set(["c1", "c2", "c5"]),
        "{ROW_030}: M: the set after the delete of c3"
    );
}

#[test]
fn lib_api_030_a_dangling_token_names_no_element_until_one_takes_its_id() {
    let mut doc = metadata_document(ROW_030);
    assert!(
        !doc.metadata_named_elements()
            .contains(&ElementId::from("claim_1")),
        "{ROW_030}: M: claim_1, which no element has, is in the set"
    );
    edit::apply(
        &mut doc,
        CreateClaim::new("p", LangString::new("N")).with_id("claim_1"),
    )
    .unwrap_or_else(|error| {
        panic!("{ROW_030}: M: a create given the id claim_1 is refused: {error}")
    });
    assert_eq!(
        doc.metadata_named_elements(),
        set(["c1", "c2", "c3", "c5", "claim_1"]),
        "{ROW_030}: M: the set after an element took the id claim_1"
    );
    let refused = edit::check(&doc, &DeleteElement::new("claim_1").into());
    assert_eq!(
        metadata_refusal("M: the delete of claim_1", &refused),
        by_document("xmi:Add", "addition", "claim_1"),
        "{ROW_030}: M: the refusal of the delete of claim_1 (holder, element, attribute, id)"
    );
}

#[test]
fn lib_api_030_a_document_without_metadata_names_no_element() {
    let dangling = dangling_document(ROW_030);
    assert_eq!(
        dangling.metadata_named_elements(),
        BTreeSet::new(),
        "{ROW_030}: D, which holds no XMI metadata: the set"
    );
    let built = built_document(ROW_030, 2);
    assert_eq!(
        built.metadata_named_elements(),
        BTreeSet::new(),
        "{ROW_030}: N, built by edits: the set"
    );
    assert_eq!(
        Document::new().metadata_named_elements(),
        BTreeSet::new(),
        "{ROW_030}: an empty document: the set"
    );
}

/// Every `.xmi` file under `directory` and its subdirectories.
fn xmi_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{ROW_030}: {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("{ROW_030}: {}: {error}", directory.display()))
            .path();
        if path.is_dir() {
            xmi_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "xmi") {
            files.push(path);
        }
    }
}

/// Adds `element` and every element under it to `ids`.
fn add_subtree(element: SacmElement<'_>, ids: &mut BTreeSet<ElementId>) {
    if ids.insert(element.id().clone()) {
        for child in element.children() {
            add_subtree(child, ids);
        }
    }
}

/// The elements a delete of `element` may take with it: itself and every
/// element under it; and, when `with_referrers`, every element that holds a
/// reference to one of them, with what is under it, and so on.
fn may_go(doc: &Document, element: SacmElement<'_>, with_referrers: bool) -> BTreeSet<ElementId> {
    let mut ids = BTreeSet::new();
    add_subtree(element, &mut ids);
    if !with_referrers {
        return ids;
    }
    loop {
        let mut more = ids.clone();
        for id in &ids {
            for referrer in doc.referrers(id) {
                add_subtree(referrer.holder(), &mut more);
            }
        }
        if more.len() == ids.len() {
            return ids;
        }
        ids = more;
    }
}

/// Checks every delete of every element of `doc`, under each reference and
/// package policy, against the set; returns how many refusals as
/// `MetadataReference` it saw.
fn compare_refusals(file: &Path, doc: &Document) -> usize {
    let named = doc.metadata_named_elements();
    let ids: Vec<ElementId> = doc.elements().map(|element| element.id().clone()).collect();
    let mut refusals = 0;
    for id in &ids {
        for reference in [
            ReferenceDeletePolicy::RejectIfReferenced,
            ReferenceDeletePolicy::DeleteReferencingRelationships,
            ReferenceDeletePolicy::ScrubReferences,
        ] {
            for package in [
                PackageDeletePolicy::RejectIfNonEmpty,
                PackageDeletePolicy::DeleteRecursively,
            ] {
                let delete = DeleteElement::new(id.clone())
                    .with_reference_policy(reference)
                    .with_package_policy(package);
                let Err(EditError::MetadataReference { id: freed, .. }) =
                    edit::check(doc, &delete.into())
                else {
                    continue;
                };
                refusals += 1;
                let what = format!(
                    "{}: the delete of {:?} under {reference:?}, {package:?} is refused as \
                     MetadataReference naming {:?}",
                    file.display(),
                    id.as_str(),
                    freed.as_str()
                );
                if doc.contains(&freed) {
                    // The id is an element's: that element is the owner.
                    assert!(
                        named.contains(&freed),
                        "{ROW_030}: {what}, an element that is not in the set {named:?}"
                    );
                } else {
                    // The id is the xmi:id of a name, a text or kept content
                    // of an element the delete takes: one of those is the owner.
                    let element = doc.get(id).unwrap_or_else(|| {
                        panic!("{ROW_030}: {what}: the document has no such element")
                    });
                    let with_referrers =
                        reference == ReferenceDeletePolicy::DeleteReferencingRelationships;
                    let candidates = may_go(doc, element, with_referrers);
                    assert!(
                        candidates.iter().any(|candidate| named.contains(candidate)),
                        "{ROW_030}: {what}, which no element has, and none of the elements the \
                         delete may take ({candidates:?}) is in the set {named:?}"
                    );
                }
            }
        }
    }
    refusals
}

/// For every `.xmi` file under `tests/` a tolerant read accepts, every
/// delete of every element that `edit::check` refuses as `MetadataReference`
/// concerns an element of `metadata_named_elements()`.
#[test]
fn lib_api_030_every_repository_file_agrees_with_the_delete_check() {
    let mut files = Vec::new();
    xmi_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        &mut files,
    );
    files.sort();
    let options = ReadOptions::default().with_mode(Mode::Tolerant);
    let mut documents = 0_usize;
    let mut refusals = 0_usize;
    for file in &files {
        let input = std::fs::read(file)
            .unwrap_or_else(|error| panic!("{ROW_030}: {}: {error}", file.display()));
        let Ok(output) = xmi::read(input.as_slice(), &options) else {
            continue;
        };
        refusals += compare_refusals(file, &output.into_document());
        documents += 1;
    }
    #[expect(
        clippy::print_stdout,
        reason = "LIB-API-030 reports how many files and refusals it compared"
    )]
    {
        println!(
            "{ROW_030}: {refusals} refusals as MetadataReference compared in {documents} of {} \
             documents",
            files.len()
        );
    }
    assert!(
        documents >= 50,
        "{ROW_030}: only {documents} of {} .xmi files under tests/ were compared, not at least 50",
        files.len()
    );
    assert!(
        refusals >= 1,
        "{ROW_030}: no delete of any element of {documents} documents was refused as \
         MetadataReference, so nothing was compared"
    );
}

#[test]
fn lib_api_030_the_lookup_walks_no_elements() {
    for (packages, claims) in [(2_usize, 200_usize), (32, 3_200)] {
        let doc = built_document(ROW_030, packages);
        let _ = Document::take_walks_started();
        let named = doc.metadata_named_elements();
        let walks = Document::take_walks_started();
        assert_eq!(
            walks, 0,
            "{ROW_030}: N of {claims} Claims: metadata_named_elements started {walks} walks of \
             the document's elements, not 0"
        );
        assert_eq!(
            named,
            BTreeSet::new(),
            "{ROW_030}: N of {claims} Claims, built by edits: the set"
        );
    }

    let doc = metadata_document(ROW_030);
    let _ = Document::take_walks_started();
    let named = doc.metadata_named_elements();
    let walks = Document::take_walks_started();
    assert_eq!(
        walks, 0,
        "{ROW_030}: M: metadata_named_elements started {walks} walks of the document's elements, \
         not 0"
    );
    assert_eq!(
        named,
        set(["c1", "c2", "c3", "c5"]),
        "{ROW_030}: M: the set the lookup gave without a walk"
    );
}
