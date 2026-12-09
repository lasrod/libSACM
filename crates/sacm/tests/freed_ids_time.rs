//! Tests that freeing many ids one holder names is linear (LIB-SEC-029), in
//! the style of LIB-SEC-013's tests (`edit_time.rs`).
//!
//! A `DeleteElement` removes elements, and a `DiscardPreservedContent` frees
//! the ids of the content it removes. For each id, the cascade, the
//! dangling-reference check and LIB-EDIT-026's check of names look at the
//! holders that name it. One holder whose `metaClaim` names 50,000 of those
//! ids was read once per id, all its references each time: the square of the
//! ids. Each test times one shape under each reference policy:
//!
//! - **A delete.** `q` holds the Claim `h`, whose `metaClaim` names `n0` to
//!   `n49999`, and the package `d` holding those Claims; `d` is deleted with
//!   its contents, crossing references going to the reference policy.
//! - **A discard.** The Claim `o` keeps `<v:x xmi:id="nK"/>` children `n0` to
//!   `n49999` as preserved content, which `h`'s `metaClaim` names; `o`'s
//!   content is discarded.
//! - **A delete of names.** As the delete, but `h` names the `xmi:id`s `m0` to
//!   `m49999` of the Claims' names, which LIB-EDIT-026 refuses to remove under
//!   every policy.
//!
//! Each policy is previewed, and the delete or discard is then applied once
//! under `ScrubReferences`. Fuzzing's small inputs cannot show the
//! difference.

// The time tests report how long they took, so a passing run shows it too.
#![allow(clippy::print_stdout)]

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::edit::{
    self, CrossPackageReferencePolicy, DeleteElement, DiscardPreservedContent, EditError,
    Operation, PackageDeletePolicy, ReferenceDeletePolicy,
};
use sacm::model::{Document, ElementId, ReferenceEnd};
use sacm::xmi::{self, Limits, Mode, ReadOptions};

const ROW: &str = "LIB-SEC-029";

const MIB: usize = 1024 * 1024;

/// The ids one holder names.
const N: usize = 50_000;

/// How long the edits of one test may take: a guard against quadratic work,
/// not a measure of speed. Measured before the fix (2026-12-10, test
/// profile): with 10,000 ids the previews and the apply took 28.6 s for the
/// delete, 17.3 s for the discard and 11.6 s for the delete of names, so
/// about 25 times that, 290 s to 720 s, for these 50,000. Below the 120 s at
/// which the mutants nextest profile terminates a test.
const DEADLINE: Duration = Duration::from_secs(60);

const NS: &str = " xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
                  xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"";

/// The three reference policies, in declaration order.
const POLICIES: [ReferenceDeletePolicy; 3] = [
    ReferenceDeletePolicy::RejectIfReferenced,
    ReferenceDeletePolicy::DeleteReferencingRelationships,
    ReferenceDeletePolicy::ScrubReferences,
];

/// Runs `job` on a worker thread of a 2 MiB stack, which must return within
/// [`DEADLINE`]. Gives what it returned and how long it took.
fn within_deadline<T: Send + 'static>(
    what: &str,
    job: impl FnOnce() -> T + Send + 'static,
) -> (T, Duration) {
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("lib_sec_029_worker".to_owned())
        .stack_size(2 * MIB)
        .spawn(move || {
            let result = job();
            // The receiver is gone only after the deadline has already failed the test.
            let _ = sender.send((result, started.elapsed()));
        })
        .unwrap_or_else(|error| panic!("{ROW}: {what}: setup: cannot spawn the worker: {error}"));
    match receiver.recv_timeout(DEADLINE) {
        Ok(timed) => timed,
        Err(RecvTimeoutError::Timeout) => {
            panic!("{ROW}: {what}: the edits did not return within {DEADLINE:?}")
        }
        Err(RecvTimeoutError::Disconnected) => panic!("{ROW}: {what}: the worker panicked"),
    }
}

/// `input` read in `mode` under the default limits, which must succeed.
fn read(what: &str, input: &str, mode: Mode) -> Document {
    let length = u64::try_from(input.len()).unwrap_or(u64::MAX);
    let max = Limits::default().max_input_bytes();
    assert!(
        length < max,
        "{ROW}: {what}: setup: the input of {length} bytes is not below the default size limit \
         of {max}"
    );
    match xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode)) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: {what}: setup: the {mode:?} read refuses it: {error}"),
    }
}

/// `count` ids `<prefix>0`, `<prefix>1`, …, separated by spaces.
fn tokens(prefix: &str, count: usize) -> String {
    let mut list = String::new();
    for n in 0..count {
        if n > 0 {
            list.push(' ');
        }
        list.push_str(prefix);
        list.push_str(&n.to_string());
    }
    list
}

/// The package `q` holding the Claim `h`, whose `metaClaim` names the
/// [`N`] ids `<named>0…`, and the package `d` holding the [`N`] Claims `n0…`,
/// the name of each `nK` with the `xmi:id` `mK`.
fn named_by_one_holder(named: &str) -> String {
    let mut input = format!(
        "<sacm:ArgumentPackage{NS} xmi:id=\"q\"><name content=\"q\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"h\" metaClaim=\"{}\">\
         <name content=\"h\"/></argumentElement>\
         <argumentElement xmi:type=\"sacm:ArgumentPackage\" xmi:id=\"d\"><name content=\"d\"/>",
        tokens(named, N)
    );
    for n in 0..N {
        let n = n.to_string();
        input.push_str("<argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"n");
        input.push_str(&n);
        input.push_str("\"><name xmi:id=\"m");
        input.push_str(&n);
        input.push_str("\" content=\"n\"/></argumentElement>");
    }
    input.push_str("</argumentElement></sacm:ArgumentPackage>");
    input
}

/// The recursive delete of `d` under `policy`, crossing references going to
/// it.
fn delete_d(policy: ReferenceDeletePolicy) -> Operation {
    DeleteElement::new("d")
        .with_package_policy(PackageDeletePolicy::DeleteRecursively)
        .with_cross_package_policy(CrossPackageReferencePolicy::ApplyReferencePolicy)
        .with_reference_policy(policy)
        .into()
}

/// What a preview gave: the refusal as its variant, code, holder, end and
/// id; or the ids the mutation changed and deleted, and the dangling
/// references as holder, end and id.
#[derive(Debug, PartialEq, Eq)]
enum Previewed {
    Refused(&'static str, &'static str, String, &'static str, String),
    Accepted {
        changed: Vec<String>,
        deleted: usize,
        dangling: Vec<(String, ReferenceEnd, String)>,
    },
}

/// The ids of `ids`, as strings.
fn strings(ids: &[ElementId]) -> Vec<String> {
    ids.iter().map(|id| id.as_str().to_owned()).collect()
}

/// `error` as a refusal of [`Previewed`]: `Referenced` or `PartReference`.
fn refusal(error: &EditError) -> Previewed {
    let code = error.code().as_str();
    match error {
        EditError::Referenced {
            holder, end, id, ..
        } => Previewed::Refused(
            "Referenced",
            code,
            holder.as_str().to_owned(),
            end,
            id.as_str().to_owned(),
        ),
        EditError::PartReference {
            holder, end, id, ..
        } => Previewed::Refused(
            "PartReference",
            code,
            holder.as_str().to_owned(),
            end,
            id.as_str().to_owned(),
        ),
        other => Previewed::Refused(
            "another refusal",
            code,
            other.to_string(),
            "",
            String::new(),
        ),
    }
}

/// The preview of `operation` on `document`.
fn previewed(document: &Document, operation: &Operation) -> Previewed {
    match edit::preview(document, operation) {
        Ok(preview) => Previewed::Accepted {
            changed: strings(preview.mutation().changed_ids()),
            deleted: preview.mutation().deleted_ids().len(),
            dangling: preview
                .dangling_references()
                .iter()
                .map(|reference| {
                    (
                        reference.holder().as_str().to_owned(),
                        reference.end(),
                        reference.id().as_str().to_owned(),
                    )
                })
                .collect(),
        },
        Err(error) => refusal(&error),
    }
}

/// The [`N`] dangling references `h`'s `metaClaim` holds to `<prefix>0…`, in
/// order.
fn dangling_from_h(prefix: &str) -> Vec<(String, ReferenceEnd, String)> {
    (0..N)
        .map(|n| {
            (
                "h".to_owned(),
                ReferenceEnd::MetaClaim,
                format!("{prefix}{n}"),
            )
        })
        .collect()
}

/// The ids of `strings`, as strings.
fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// What the previews of `operation` under each of [`POLICIES`], then its
/// apply under `ScrubReferences`, give on `document`, within the deadline.
fn timed_edits(
    what: &str,
    document: Document,
    operation: impl Fn(ReferenceDeletePolicy) -> Operation + Send + 'static,
) -> (Vec<Previewed>, Document, Result<Vec<String>, Previewed>) {
    let ((previews, after, applied), elapsed) = within_deadline(what, move || {
        let previews: Vec<Previewed> = POLICIES
            .iter()
            .map(|policy| previewed(&document, &operation(*policy)))
            .collect();
        let mut after = document;
        let applied = edit::apply(
            &mut after,
            operation(ReferenceDeletePolicy::ScrubReferences),
        )
        .map(|mutation| strings(mutation.changed_ids()))
        .map_err(|error| refusal(&error));
        (previews, after, applied)
    });
    println!("{ROW}: {what}: three previews and an apply took {elapsed:?}");
    (previews, after, applied)
}

#[test]
fn lib_sec_029_deleting_50_000_claims_one_meta_claim_names_is_linear() {
    let what = "deleting d, whose 50,000 Claims h's metaClaim names";
    let document = read(what, &named_by_one_holder("n"), Mode::Strict);
    assert_eq!(
        (
            document.element_count(),
            document.get("h").map(|h| h.meta_claims().len())
        ),
        (N + 3, Some(N)),
        "{ROW}: {what}: setup: q, h, d and the Claims, and h's metaClaim"
    );

    let (previews, after, applied) = timed_edits(what, document, delete_d);
    let accepted = || Previewed::Accepted {
        changed: owned(&["h"]),
        deleted: N + 1,
        dangling: dangling_from_h("n"),
    };
    assert_eq!(
        previews,
        [
            Previewed::Refused(
                "Referenced",
                "SACM-CMD-002",
                "h".to_owned(),
                "metaClaim",
                "n0".to_owned()
            ),
            accepted(),
            accepted(),
        ],
        "{ROW}: {what}: RejectIfReferenced refuses the first reference, h's metaClaim to n0; \
         the other two policies delete d and its Claims, change h and list its 50,000 \
         references"
    );
    assert_eq!(
        applied,
        Ok(owned(&["h"])),
        "{ROW}: {what}: the apply under ScrubReferences changes h alone"
    );
    assert_eq!(
        (
            after.element_count(),
            after.get("h").map(|h| h.meta_claims().len()),
            after.is_id_referenced("n0")
        ),
        (2, Some(0), false),
        "{ROW}: {what}: after the apply, q and h are left, and h names nothing"
    );
}

#[test]
fn lib_sec_029_discarding_50_000_preserved_ids_one_meta_claim_names_is_linear() {
    let what = "discarding o's content, 50,000 ids h's metaClaim names";
    let mut input = format!(
        "<sacm:ArgumentPackage{NS} xmlns:v=\"urn:vendor\" xmi:id=\"q\"><name content=\"q\"/>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"o\"><name content=\"o\"/>"
    );
    for n in 0..N {
        input.push_str("<v:x xmi:id=\"n");
        input.push_str(&n.to_string());
        input.push_str("\"/>");
    }
    input.push_str(
        "</argumentElement>\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"h\" metaClaim=\"",
    );
    input.push_str(&tokens("n", N));
    input.push_str("\"><name content=\"h\"/></argumentElement></sacm:ArgumentPackage>");
    let document = read(what, &input, Mode::Tolerant);
    assert_eq!(
        (
            document.element_count(),
            document
                .get("o")
                .is_some_and(sacm::model::SacmElement::has_preserved_content),
            document.get("h").map(|h| h.meta_claims().len()),
            document.is_id_free("n0")
        ),
        (3, true, Some(N), false),
        "{ROW}: {what}: setup: q, o and h, o keeping the content, h naming its ids"
    );

    let discard =
        |policy| Operation::from(DiscardPreservedContent::new("o").with_reference_policy(policy));
    let (previews, after, applied) = timed_edits(what, document, discard);
    let accepted = || Previewed::Accepted {
        changed: owned(&["o", "h"]),
        deleted: 0,
        dangling: dangling_from_h("n"),
    };
    assert_eq!(
        previews,
        [
            Previewed::Refused(
                "Referenced",
                "SACM-CMD-002",
                "h".to_owned(),
                "metaClaim",
                "n0".to_owned()
            ),
            accepted(),
            accepted(),
        ],
        "{ROW}: {what}: RejectIfReferenced refuses the first reference, h's metaClaim to n0; \
         the other two policies change o and h and list h's 50,000 references"
    );
    assert_eq!(
        applied,
        Ok(owned(&["o", "h"])),
        "{ROW}: {what}: the apply under ScrubReferences changes o and h"
    );
    assert_eq!(
        (
            after.has_preserved_content(),
            after.get("h").map(|h| h.meta_claims().len()),
            after.is_id_free("n0"),
            after.is_id_free(&format!("n{}", N - 1))
        ),
        (false, Some(0), true, true),
        "{ROW}: {what}: after the apply, nothing is preserved, h names nothing, and the ids \
         are free"
    );
}

#[test]
fn lib_sec_029_deleting_50_000_names_one_meta_claim_names_is_linear() {
    let what = "deleting d, whose 50,000 Claims' names h's metaClaim names";
    let document = read(what, &named_by_one_holder("m"), Mode::Strict);
    assert_eq!(
        (
            document.element_count(),
            document.get("h").map(|h| h.meta_claims().len())
        ),
        (N + 3, Some(N)),
        "{ROW}: {what}: setup: q, h, d and the Claims, and h's metaClaim"
    );

    let (previews, after, applied) = timed_edits(what, document, delete_d);
    let refused = || {
        Previewed::Refused(
            "PartReference",
            "SACM-REF-001",
            "h".to_owned(),
            "metaClaim",
            "m0".to_owned(),
        )
    };
    assert_eq!(
        previews,
        [refused(), refused(), refused()],
        "{ROW}: {what}: every policy refuses the first name named, h's metaClaim to m0"
    );
    assert_eq!(
        applied,
        Err(refused()),
        "{ROW}: {what}: the apply under ScrubReferences refuses it too"
    );
    assert_eq!(
        (
            after.element_count(),
            after.get("h").map(|h| h.meta_claims().len())
        ),
        (N + 3, Some(N)),
        "{ROW}: {what}: the refused apply changes nothing"
    );
}
