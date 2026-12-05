//! LIB-PERF-005: a delete is planned from the deleted element's subtree and
//! the document's index of referrers, and plans exactly what the walks of
//! 0.5.2 planned.
//!
//! The reference is the `test-support` seam `edit::preview_delete_by_walk`:
//! the 0.5.2 delete planner and the LIB-EDIT-026 delete checks, kept
//! verbatim.

use std::path::{Path, PathBuf};

use sacm::edit::{
    self, CrossPackageReferencePolicy, DeleteElement, Operation, PackageDeletePolicy,
    ReferenceDeletePolicy,
};
use sacm::model::{Document, ElementId};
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
