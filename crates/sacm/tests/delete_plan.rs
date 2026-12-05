//! LIB-PERF-005: a delete is planned from the deleted element's subtree and
//! the document's index of referrers, and plans exactly what the walks of
//! 0.5.2 planned.
//!
//! The reference is the `test-support` seam `edit::preview_delete_by_walk`:
//! the 0.5.2 delete planner and the LIB-EDIT-026 delete checks, kept
//! verbatim.

use std::path::{Path, PathBuf};

use sacm::edit::{
    self, CrossPackageReferencePolicy, DeleteElement, EditError, Operation, PackageDeletePolicy,
    Preview, ReferenceDeletePolicy,
};
use sacm::model::{Document, ElementId, ReferenceEnd};
use sacm::xmi::{self, Mode, ReadOptions, WriteOptions};

const ROW: &str = "LIB-PERF-005";

/// Reads `input` tolerantly, under the default limits.
fn tolerant(input: &[u8]) -> Result<Document, xmi::ReadError> {
    let options = ReadOptions::default().with_mode(Mode::Tolerant);
    xmi::read(input, &options).map(xmi::ReadOutput::into_document)
}

/// Every `.xmi` file under `directory` and its subdirectories.
fn xmi_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{ROW}: {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("{ROW}: {}: {error}", directory.display()))
            .path();
        if path.is_dir() {
            xmi_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "xmi") {
            files.push(path);
        }
    }
}

/// The 12 combinations of the three delete policies.
fn policies() -> Vec<(
    ReferenceDeletePolicy,
    PackageDeletePolicy,
    CrossPackageReferencePolicy,
)> {
    let mut combinations = Vec::with_capacity(12);
    for reference in [
        ReferenceDeletePolicy::RejectIfReferenced,
        ReferenceDeletePolicy::DeleteReferencingRelationships,
        ReferenceDeletePolicy::ScrubReferences,
    ] {
        for package in [
            PackageDeletePolicy::RejectIfNonEmpty,
            PackageDeletePolicy::DeleteRecursively,
        ] {
            for cross in [
                CrossPackageReferencePolicy::RejectIfExternalReferencesExist,
                CrossPackageReferencePolicy::ApplyReferencePolicy,
            ] {
                combinations.push((reference, package, cross));
            }
        }
    }
    combinations
}

/// A tolerant write of `doc`, with the default options otherwise.
fn tolerant_write(doc: &Document) -> Result<String, xmi::WriteError> {
    xmi::write(doc, &WriteOptions::default().with_mode(Mode::Tolerant))
}

/// Checks every delete of every element of `doc`, under every policy
/// combination, against the walk; returns how many deletes it compared.
fn compare_deletes(file: &Path, doc: &Document) -> usize {
    let ids: Vec<ElementId> = doc.elements().map(|element| element.id().clone()).collect();
    let mut compared = 0;
    for id in &ids {
        for (reference, package, cross) in policies() {
            let delete = DeleteElement::new(id.clone())
                .with_reference_policy(reference)
                .with_package_policy(package)
                .with_cross_package_policy(cross);
            let operation = Operation::from(delete.clone());
            let what = format!(
                "{}: the delete of {:?} under {reference:?}, {package:?}, {cross:?}",
                file.display(),
                id.as_str()
            );

            let preview = edit::preview(doc, &operation);
            let by_walk = edit::preview_delete_by_walk(doc, &delete);
            assert_eq!(
                preview, by_walk,
                "{ROW}: {what}: edit::preview (left) differs from the walk (right) \
                 (after {compared} deletes compared)"
            );

            let mut applied = doc.clone();
            let outcome = edit::apply(&mut applied, operation.clone());
            match &preview {
                Ok(preview) => {
                    assert_eq!(
                        outcome.as_ref(),
                        Ok(preview.mutation()),
                        "{ROW}: {what}: edit::apply on a clone does not return the preview's \
                         mutation"
                    );
                    let mut previewed = doc.clone();
                    let from_preview = edit::apply_preview(&mut previewed, preview);
                    assert_eq!(
                        from_preview.as_ref(),
                        Ok(preview.mutation()),
                        "{ROW}: {what}: edit::apply_preview on a clone does not return the \
                         preview's mutation"
                    );
                    assert_eq!(
                        tolerant_write(&applied),
                        tolerant_write(&previewed),
                        "{ROW}: {what}: the tolerant write after edit::apply (left) differs \
                         from the one after edit::apply_preview (right)"
                    );
                }
                Err(error) => {
                    assert_eq!(
                        outcome.as_ref(),
                        Err(error),
                        "{ROW}: {what}: edit::apply on a clone refuses otherwise than the \
                         preview"
                    );
                }
            }
            compared += 1;
        }
    }
    compared
}

/// For every `.xmi` file under `tests/` a tolerant read accepts, every
/// delete of every element under each of the 12 policy combinations plans as
/// the walk does: the same `Preview` or the same `EditError`. An accepted
/// delete applies as previewed, by `edit::apply` and by `edit::apply_preview`
/// alike.
#[test]
fn lib_perf_005_every_repository_file_plans_each_delete_as_the_walk_does() {
    let mut files = Vec::new();
    xmi_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        &mut files,
    );
    files.sort();
    let mut documents = 0_usize;
    let mut deletes = 0_usize;
    for file in &files {
        let input = std::fs::read(file)
            .unwrap_or_else(|error| panic!("{ROW}: {}: {error}", file.display()));
        let Ok(document) = tolerant(&input) else {
            continue;
        };
        deletes += compare_deletes(file, &document);
        documents += 1;
    }
    #[expect(
        clippy::print_stdout,
        reason = "LIB-PERF-005 reports how many files and deletes it compared"
    )]
    {
        println!(
            "{ROW}: {deletes} deletes compared in {documents} of {} documents",
            files.len()
        );
    }
    assert!(
        documents >= 50,
        "{ROW}: only {documents} of {} .xmi files under tests/ were compared, not at least 50",
        files.len()
    );
}

/// The namespace declarations of a document element: `sacm` and `xmi`.
const NS: &str = concat!(
    " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\"",
    " xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
);

/// The ArgumentPackage `p` holding the Claims `c1`, `c2` and `c3`, and the
/// `AssertedInference` `i1` whose `source` holds `c1` twice: `c1 c1 c2`.
fn held_twice_in_a_source() -> String {
    let claim = |id: &str| {
        format!(
            "<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"{id}\">\
             <name content=\"{id}\"/></argumentElement>"
        )
    };
    format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"p\"><name content=\"p\"/>{}{}{}\
         <argumentElement xmi:type=\"sacm:AssertedInference\" xmi:id=\"i1\" \
         source=\"c1 c1 c2\" target=\"c3\"><name content=\"i1\"/></argumentElement>\
         </sacm:ArgumentPackage>",
        claim("c1"),
        claim("c2"),
        claim("c3"),
    )
}

/// The `ArgumentPackage`s `a`, `b` and `c`, and the `ArgumentPackageBinding`
/// `ab` whose `participantPackage` holds `a` twice: `a a b c`.
fn held_twice_in_a_binding() -> String {
    let package = |id: &str| {
        format!(
            "<sacm:ArgumentPackage xmi:id=\"{id}\"><name content=\"{id}\"/></sacm:ArgumentPackage>"
        )
    };
    format!(
        "<xmi:XMI{NS}>{}{}{}\
         <sacm:ArgumentPackageBinding xmi:id=\"ab\" participantPackage=\"a a b c\">\
         <name content=\"ab\"/></sacm:ArgumentPackageBinding></xmi:XMI>",
        package("a"),
        package("b"),
        package("c"),
    )
}

/// The ids, as strings.
fn strs(ids: &[ElementId]) -> Vec<&str> {
    ids.iter().map(ElementId::as_str).collect()
}

/// The dangling references of `preview`: holder, end, id and whether it
/// crosses a package boundary.
fn dangling(preview: &Preview) -> Vec<(&str, &'static str, &str, bool)> {
    preview
        .dangling_references()
        .iter()
        .map(|reference| {
            (
                reference.holder().as_str(),
                reference.end().name(),
                reference.id().as_str(),
                reference.crosses_package(),
            )
        })
        .collect()
}

/// `edit::preview` of `delete` on `doc`, which the test expects to be
/// accepted.
fn accepted(doc: &Document, delete: &DeleteElement, what: &str) -> Preview {
    edit::preview(doc, &Operation::from(delete.clone()))
        .unwrap_or_else(|error| panic!("{ROW}: {what}: refused: {error:?}"))
}

/// An id held twice in one end of one holder is one reference and one
/// trigger: it leaves the end one distinct id fewer, not two. Deleting `c1`,
/// which `i1`'s `source` holds as `c1 c1 c2`, scrubs `c1` and keeps `i1`
/// with the source `c2`; deleting the ArgumentPackage `a`, which the binding
/// `ab`'s `participantPackage` holds as `a a b c`, keeps `ab` with two
/// distinct participants under both cascading policies. Counting `c1` or `a`
/// twice would delete `i1` or `ab`: data the delete was not asked to remove.
#[test]
fn lib_perf_005_an_id_held_twice_in_one_end_counts_once() {
    // (a) An AssertedInference whose source holds the deleted Claim twice.
    let source_doc = tolerant(held_twice_in_a_source().as_bytes())
        .unwrap_or_else(|error| panic!("{ROW}: setup: the source document does not read: {error}"));
    deletes_of_c1_held_twice(&source_doc);

    // (b) A binding whose participantPackage holds the deleted package twice.
    let binding_doc = tolerant(held_twice_in_a_binding().as_bytes()).unwrap_or_else(|error| {
        panic!("{ROW}: setup: the binding document does not read: {error}")
    });
    deletes_of_a_held_twice(&binding_doc);

    // (c) Every delete of either document, under every policy, plans as the
    // walk does.
    let compared = compare_deletes(Path::new("<i1 source=\"c1 c1 c2\">"), &source_doc)
        + compare_deletes(
            Path::new("<ab participantPackage=\"a a b c\">"),
            &binding_doc,
        );
    assert_eq!(
        compared,
        (5 + 4) * 12,
        "{ROW}: the deletes compared with the walk"
    );
}

/// The deletes of `c1` from [`held_twice_in_a_source`], under each reference
/// policy.
fn deletes_of_c1_held_twice(source_doc: &Document) {
    let what = "deleting c1 (i1 source=\"c1 c1 c2\") under ScrubReferences";
    let delete =
        DeleteElement::new("c1").with_reference_policy(ReferenceDeletePolicy::ScrubReferences);
    let preview = accepted(source_doc, &delete, what);
    assert_eq!(
        strs(preview.mutation().deleted_ids()),
        ["c1"],
        "{ROW}: {what}: the deleted ids"
    );
    assert_eq!(
        strs(preview.mutation().changed_ids()),
        ["i1"],
        "{ROW}: {what}: the changed ids"
    );
    assert_eq!(
        dangling(&preview),
        [("i1", "source", "c1", false)],
        "{ROW}: {what}: the dangling references: one per holder, end and distinct id"
    );
    let mut applied = source_doc.clone();
    let mutation = edit::apply(&mut applied, Operation::from(delete.clone()));
    assert_eq!(
        mutation.as_ref(),
        Ok(preview.mutation()),
        "{ROW}: {what}: edit::apply does not return the preview's mutation"
    );
    let i1 = applied
        .get("i1")
        .unwrap_or_else(|| panic!("{ROW}: {what}: i1 is gone after apply"));
    assert_eq!(
        strs(i1.references(ReferenceEnd::Source)),
        ["c2"],
        "{ROW}: {what}: i1's source after apply"
    );

    let what = "deleting c1 (i1 source=\"c1 c1 c2\") under DeleteReferencingRelationships";
    let delete = DeleteElement::new("c1")
        .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships);
    let preview = accepted(source_doc, &delete, what);
    assert_eq!(
        strs(preview.mutation().deleted_ids()),
        ["c1", "i1"],
        "{ROW}: {what}: the deleted ids"
    );

    let what = "deleting c1 (i1 source=\"c1 c1 c2\") under RejectIfReferenced";
    let delete =
        DeleteElement::new("c1").with_reference_policy(ReferenceDeletePolicy::RejectIfReferenced);
    let refusal = match edit::preview(source_doc, &Operation::from(delete)) {
        Err(EditError::Referenced {
            holder, end, id, ..
        }) => Some((holder.as_str().to_owned(), end, id.as_str().to_owned())),
        other => panic!("{ROW}: {what}: not refused as Referenced: {other:?}"),
    };
    assert_eq!(
        refusal,
        Some(("i1".to_owned(), "source", "c1".to_owned())),
        "{ROW}: {what}: the refusal names i1's source and c1"
    );
}

/// The deletes of `a` from [`held_twice_in_a_binding`], under each cascading
/// reference policy.
fn deletes_of_a_held_twice(binding_doc: &Document) {
    for policy in [
        ReferenceDeletePolicy::DeleteReferencingRelationships,
        ReferenceDeletePolicy::ScrubReferences,
    ] {
        let what = format!(
            "deleting a (ab participantPackage=\"a a b c\") under {policy:?}, ApplyReferencePolicy"
        );
        let delete = DeleteElement::new("a")
            .with_reference_policy(policy)
            .with_cross_package_policy(CrossPackageReferencePolicy::ApplyReferencePolicy);
        let preview = accepted(binding_doc, &delete, &what);
        assert_eq!(
            strs(preview.mutation().deleted_ids()),
            ["a"],
            "{ROW}: {what}: the deleted ids: ab keeps two distinct participants"
        );
        assert_eq!(
            strs(preview.mutation().changed_ids()),
            ["ab"],
            "{ROW}: {what}: the changed ids"
        );
        let mut applied = binding_doc.clone();
        let mutation = edit::apply(&mut applied, Operation::from(delete));
        assert_eq!(
            mutation.as_ref(),
            Ok(preview.mutation()),
            "{ROW}: {what}: edit::apply does not return the preview's mutation"
        );
        let ab = applied
            .get("ab")
            .unwrap_or_else(|| panic!("{ROW}: {what}: ab is gone after apply"));
        assert_eq!(
            strs(ab.references(ReferenceEnd::ParticipantPackage)),
            ["b", "c"],
            "{ROW}: {what}: ab's participantPackage after apply"
        );
    }
}
