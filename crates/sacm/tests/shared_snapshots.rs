//! Tests that clones of a document stay independent while they share what no
//! edit changed (LIB-EDIT-027; ADR 0037 amendment 1; ADR 0036 amendment 2).
//!
//! A `Document::clone` shares its storage with the original until one of them
//! writes. These tests pin what that sharing must never show:
//! - an edit of a clone changes neither the original nor another clone, and an
//!   edit of the original changes no clone taken before it, for every kind of
//!   edit: names, contents, creates, recursive deletes, references, moves, an
//!   accepted draft, flags over preserved attributes and reorders;
//! - a long history kept by the LIB-EDIT-011 recipe undoes and redoes exactly,
//!   to the recorded XMI bytes, revision and next generated id;
//! - a batch that fails, by an error, a panic or a refusal, and a batch
//!   preview, leave the document and its clones as they were.
//!
//! Each unedited document is compared with a fresh tolerant read of
//! [`FIXTURE`] and with its tolerant write as read, so a write through shared
//! storage cannot hide by changing the expected value too.
//!
//! Not checked here: memory. `tests/snapshot_memory.rs` measures it, alone in
//! its binary, as its allocator counts every thread.

use std::collections::VecDeque;
use std::fmt::Display;
use std::panic::{AssertUnwindSafe, catch_unwind};

use sacm::diagnostic::Code;
use sacm::edit::CrossPackageReferencePolicy::ApplyReferencePolicy;
use sacm::edit::PackageDeletePolicy::DeleteRecursively;
use sacm::edit::ReferenceDeletePolicy::ScrubReferences;
use sacm::edit::{
    self, Batch, BatchError, CopyElements, CreateClaim, DeleteElement, MoveElement, Operation,
    ReorderElements, SetContent, SetFlag, SetName, SetReferences,
};
use sacm::model::{Document, ElementId, Flag, LangString, ReferenceEnd, Revision};
use sacm::xmi::{self, Mode, ReadOptions, WriteOptions};

const ROW: &str = "LIB-EDIT-027";

/// Hand-written for this slice. Preserved content at three levels: on the
/// document (the attribute `v:w` and the element `<xmi:foo>` between the two
/// packages), on the ArgumentPackage `p` (the attribute `v:owner` and the
/// vendor child `<v:review xmi:id="r1">` with mixed content) and on the
/// Claims `c1` (`v:weight`) and `c3` (`isAbstract="yes"`, not an
/// `xs:boolean`). Part ids: `p_name`, `c1_name`, `c2_name` and the
/// Description `c1_d` with `c1_d_content` and `c1_d_v`. A reference: the
/// `AssertedInference` `i1` from `c2` to `c1`. A second root, the
/// ArgumentPackage `q` with the Claim `d1`. No id was generated, so the next
/// generated Claim id is `claim_1`.
const FIXTURE: &str = r#"<xmi:XMI xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:v="urn:v" v:w="1">
  <sacm:ArgumentPackage xmi:id="p" v:owner="team-a">
    <name xmi:id="p_name" lang="en" content="P"/>
    <v:review xmi:id="r1" v:by="ann">Checked <v:em>twice</v:em></v:review>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c1" v:weight="3">
      <name xmi:id="c1_name" lang="en" content="C1"/>
      <description xmi:id="c1_d"><content xmi:id="c1_d_content"><value xmi:id="c1_d_v" lang="en" content="Why"/></content></description>
    </argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c2"><name xmi:id="c2_name" content="C2"/></argumentElement>
    <argumentElement xmi:type="sacm:Claim" xmi:id="c3" isAbstract="yes"><name content="C3"/></argumentElement>
    <argumentElement xmi:type="sacm:AssertedInference" xmi:id="i1" source="c2" target="c1"><name content="I1"/></argumentElement>
  </sacm:ArgumentPackage>
  <xmi:foo exporter="tool"/>
  <sacm:ArgumentPackage xmi:id="q"><name content="Q"/>
    <argumentElement xmi:type="sacm:Claim" xmi:id="d1"><name content="D1"/></argumentElement>
  </sacm:ArgumentPackage>
</xmi:XMI>
"#;

/// A draft to accept: the ArgumentPackage `draft` with the Claims `top2` and
/// `sub2` and the `AssertedInference` `di` from `sub2` to `top2`.
const DRAFT: &str = r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="draft">
  <name content="Draft"/>
  <argumentElement xmi:type="sacm:Claim" xmi:id="top2"><name content="The brake is safe"/></argumentElement>
  <argumentElement xmi:type="sacm:Claim" xmi:id="sub2"><name content="Hazard H1 is mitigated"/></argumentElement>
  <argumentElement xmi:type="sacm:AssertedInference" xmi:id="di" source="sub2" target="top2"><name content="Inference"/></argumentElement>
</sacm:ArgumentPackage>
"#;

/// Undo and redo as an application keeps them: whole documents.
struct History {
    undo: VecDeque<Document>,
    redo: Vec<Document>,
    limit: usize,
}

impl History {
    /// Records `before`, the document as it was before a change that
    /// succeeded. A limit of 0 records nothing.
    fn push(&mut self, before: Document) {
        if self.limit == 0 {
            return;
        }
        if self.undo.len() == self.limit {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
    }
    fn undo(&mut self, doc: &mut Document) -> bool {
        let Some(before) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(doc, before));
        true
    }
    fn redo(&mut self, doc: &mut Document) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push_back(std::mem::replace(doc, after));
        true
    }
}

/// The part ids whose use an edit of another document must not change, and
/// `claim_1`, the id the next create generates.
const PART_IDS: [&str; 7] = [
    "p_name",
    "r1",
    "c1_name",
    "c1_d_content",
    "c1_d_v",
    "c2_name",
    "claim_1",
];

/// The elements of [`FIXTURE`].
const ELEMENTS: [&str; 7] = ["p", "c1", "c2", "c3", "i1", "q", "d1"];

fn en(content: impl Into<String>) -> LangString {
    LangString::new(content).with_lang("en")
}

fn id(value: &str) -> ElementId {
    ElementId::from(value)
}

/// Reads `input` in tolerant mode.
fn read(what: &str, input: &str) -> Document {
    match xmi::read(
        input.as_bytes(),
        &ReadOptions::default().with_mode(Mode::Tolerant),
    ) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: setup: {what} does not read: {error}"),
    }
}

/// Writes `doc` in tolerant mode, which must succeed.
fn write_tolerant(what: &str, doc: &Document) -> String {
    match xmi::write(doc, &WriteOptions::default().with_mode(Mode::Tolerant)) {
        Ok(text) => text,
        Err(error) => panic!("{ROW}: {what}: the tolerant write failed: {error}"),
    }
}

/// The id a Claim created under `q` would get in `doc` now, by a preview,
/// which changes nothing.
fn next_claim(what: &str, doc: &Document) -> ElementId {
    let operation = Operation::from(CreateClaim::new("q", en("Next")));
    match edit::preview(doc, &operation) {
        Ok(preview) => match preview.mutation().created_ids() {
            [only] => only.clone(),
            other => panic!("{ROW}: {what}: the preview of a create made {other:?}"),
        },
        Err(error) => panic!("{ROW}: {what}: the preview of a create was refused: {error}"),
    }
}

/// Each reference to `id` in `doc`: its holder, end and position.
fn referrers(doc: &Document, id: &str) -> Vec<(String, ReferenceEnd, usize)> {
    doc.referrers(id)
        .into_iter()
        .map(|referrer| {
            (
                referrer.holder().id().as_str().to_owned(),
                referrer.end(),
                referrer.position(),
            )
        })
        .collect()
}

/// What an unedited document must keep, beyond `==`.
#[derive(Debug, PartialEq)]
struct Observed {
    xmi: String,
    next_claim: ElementId,
    referrers_c1: Vec<(String, ReferenceEnd, usize)>,
    referrers_c2: Vec<(String, ReferenceEnd, usize)>,
    in_use: Vec<(&'static str, bool)>,
    contains: Vec<(&'static str, bool)>,
}

fn observe(what: &str, doc: &Document) -> Observed {
    Observed {
        xmi: write_tolerant(what, doc),
        next_claim: next_claim(what, doc),
        referrers_c1: referrers(doc, "c1"),
        referrers_c2: referrers(doc, "c2"),
        in_use: PART_IDS
            .iter()
            .map(|part| (*part, doc.is_id_in_use(part)))
            .collect(),
        contains: ELEMENTS
            .iter()
            .map(|element| (*element, doc.contains(element)))
            .collect(),
    }
}

/// Asserts that `doc`, which no edit touched, is `expected` as read, with the
/// revision `revision` it had before the edit of another document.
fn assert_unchanged(
    what: &str,
    doc: &Document,
    expected: &Document,
    observed: &Observed,
    revision: Revision,
) {
    assert!(
        doc == expected,
        "{ROW}: {what}: the unedited document is == to the fixture as read"
    );
    assert_eq!(
        doc.revision(),
        revision,
        "{ROW}: {what}: the unedited document keeps its revision"
    );
    let now = observe(what, doc);
    assert_eq!(
        now.xmi, observed.xmi,
        "{ROW}: {what}: the unedited document writes the tolerant XMI bytes it wrote as read"
    );
    assert_eq!(
        now.next_claim, observed.next_claim,
        "{ROW}: {what}: the unedited document generates the same next Claim id"
    );
    assert_eq!(
        now.referrers_c1, observed.referrers_c1,
        "{ROW}: {what}: the unedited document has the same referrers of c1"
    );
    assert_eq!(
        now.referrers_c2, observed.referrers_c2,
        "{ROW}: {what}: the unedited document has the same referrers of c2"
    );
    assert_eq!(
        now.in_use, observed.in_use,
        "{ROW}: {what}: the unedited document has the same ids in use"
    );
    assert_eq!(
        now.contains, observed.contains,
        "{ROW}: {what}: the unedited document contains the same elements"
    );
}

/// The ten edits of the first test, by number, for messages.
const CASES: [&str; 10] = [
    "SetName of c1",
    "SetContent of c1_d",
    "CreateClaim under q",
    "recursive DeleteElement of p",
    "SetReferences of the source of i1",
    "MoveElement of c2 to q",
    "an accepted draft: CopyElements and SetName in one batch",
    "SetFlag isAbstract of c3 over a preserved attribute",
    "ReorderElements of the roots",
    "ReorderElements of the children of p",
];

/// Applies edit `case` (1 to 10) of [`CASES`] to `doc`, which must accept it.
fn change(case: usize, doc: &mut Document, draft: &Document) {
    let what = CASES[case - 1];
    let outcome = match case {
        1 => edit::apply(doc, SetName::new("c1", en("C1, renamed"))).map(drop),
        2 => edit::apply(doc, SetContent::new("c1_d", en("Because"))).map(drop),
        3 => edit::apply(doc, CreateClaim::new("q", en("New"))).map(drop),
        4 => edit::apply(
            doc,
            DeleteElement::new("p").with_package_policy(DeleteRecursively),
        )
        .map(drop),
        5 => edit::apply(
            doc,
            SetReferences::new("i1", ReferenceEnd::Source, ["c2", "c3"]),
        )
        .map(drop),
        6 => edit::apply(doc, MoveElement::new("c2", "q").with_position(0)).map(drop),
        7 => {
            let copy = match CopyElements::new(draft, ["top2", "sub2", "di"], "q") {
                Ok(copy) => copy,
                Err(error) => panic!("{ROW}: {what}: CopyElements::new refused the draft: {error}"),
            };
            let batch = edit::batch(doc, |tx| -> Result<(), BatchError> {
                tx.apply(copy)?;
                tx.apply(SetName::new("top2", en("Accepted")))?;
                Ok(())
            });
            match batch {
                Ok(_) => Ok(()),
                Err(error) => panic!("{ROW}: {what}: the batch was refused: {error}"),
            }
        }
        8 => edit::apply(doc, SetFlag::new("c3", Flag::IsAbstract, true)).map(drop),
        9 => edit::apply(doc, ReorderElements::roots(["q", "p"])).map(drop),
        10 => edit::apply(doc, ReorderElements::new("p", ["i1", "c3", "c2", "c1"])).map(drop),
        _ => panic!("{ROW}: setup: there is no case {case}"),
    };
    if let Err(error) = outcome {
        panic!("{ROW}: {what}: the edit was refused: {error}");
    }
}

#[test]
fn lib_edit_027_an_edit_of_a_clone_changes_neither_the_original_nor_another_clone() {
    let draft = read("DRAFT", DRAFT);
    let expected = read("FIXTURE", FIXTURE);
    assert!(
        expected.has_preserved_content(),
        "{ROW}: setup: the fixture holds preserved content on the document"
    );
    assert!(
        expected
            .get("c3")
            .is_some_and(sacm::model::SacmElement::has_preserved_content),
        "{ROW}: setup: the fixture holds preserved content on c3"
    );
    let observed = observe("the fixture as read", &expected);
    assert_eq!(
        observed.next_claim,
        id("claim_1"),
        "{ROW}: setup: the next generated Claim id of the fixture is claim_1"
    );

    for case in 1..=CASES.len() {
        let what = CASES[case - 1];

        // (a) Edit a clone while the original and another clone are kept.
        let original = read("FIXTURE", FIXTURE);
        let revision = original.revision();
        let mut edited = original.clone();
        let sibling = original.clone();
        change(case, &mut edited, &draft);
        assert!(
            edited != expected,
            "{ROW}: {what}, on a clone: the edited clone differs from before"
        );
        assert_unchanged(
            &format!("{what}, on a clone: the original"),
            &original,
            &expected,
            &observed,
            revision,
        );
        assert_unchanged(
            &format!("{what}, on a clone: the sibling clone"),
            &sibling,
            &expected,
            &observed,
            revision,
        );

        // (b) Edit the original after a clone is kept.
        let mut original = read("FIXTURE", FIXTURE);
        let revision = original.revision();
        let kept = original.clone();
        change(case, &mut original, &draft);
        assert!(
            original != expected,
            "{ROW}: {what}, on the original: the edited original differs from before"
        );
        assert_unchanged(
            &format!("{what}, on the original: the kept clone"),
            &kept,
            &expected,
            &observed,
            revision,
        );
    }
}

/// One state of the history: what its document writes, its revision and the
/// next generated Claim id.
#[derive(Debug)]
struct Record {
    xmi: String,
    revision: Revision,
    next_claim: ElementId,
}

fn record(what: &str, doc: &Document) -> Record {
    Record {
        xmi: write_tolerant(what, doc),
        revision: doc.revision(),
        next_claim: next_claim(what, doc),
    }
}

/// A document edited by the LIB-EDIT-011 recipe, with its history and a
/// record of the state before each step.
struct Session {
    doc: Document,
    history: History,
    records: Vec<Record>,
}

impl Session {
    /// One step of the recipe: records the state before it, clones, makes
    /// the one atomic call `call`, which must succeed, and pushes the clone.
    fn step<T, E: Display>(
        &mut self,
        what: &str,
        call: impl FnOnce(&mut Document) -> Result<T, E>,
    ) -> T {
        self.records.push(record(what, &self.doc));
        let before = self.doc.clone();
        match call(&mut self.doc) {
            Ok(value) => {
                self.history.push(before);
                value
            }
            Err(error) => panic!("{ROW}: {what}: the step was refused: {error}"),
        }
    }
}

/// Round `r` of the long history: ten steps, one of each kind of edit.
fn round(session: &mut Session, draft: &Document, r: usize) {
    session.step(&format!("round {r}, SetName"), |d| {
        edit::apply(d, SetName::new("c1", en(format!("C1, round {r}"))))
    });
    session.step(&format!("round {r}, SetContent"), |d| {
        edit::apply(
            d,
            SetContent::new("c1_d", en(format!("Because, round {r}"))),
        )
    });
    let what = format!("round {r}, CreateClaim");
    let created = session.step(&what, |d| {
        edit::apply(d, CreateClaim::new("p", en(format!("Generated {r}"))))
    });
    let g = match created.created_ids() {
        [only] => only.clone(),
        other => panic!("{ROW}: {what}: the create made {other:?}"),
    };
    session.step(&format!("round {r}, SetReferences"), |d| {
        edit::apply(
            d,
            SetReferences::new("i1", ReferenceEnd::Source, [id("c2"), g.clone()]),
        )
    });
    session.step(&format!("round {r}, MoveElement"), |d| {
        edit::apply(d, MoveElement::new(g.clone(), "q").with_position(0))
    });
    let what = format!("round {r}, an accepted draft");
    let copy = match CopyElements::new(draft, ["top2", "sub2", "di"], "q") {
        Ok(copy) => copy,
        Err(error) => panic!("{ROW}: {what}: CopyElements::new refused the draft: {error}"),
    };
    session.step(&what, |d| {
        edit::batch(d, |tx| -> Result<(), BatchError> {
            let copied = tx.apply(copy)?;
            let Some(top) = copied.created_ids().first().cloned() else {
                panic!("{ROW}: round {r}, an accepted draft: the copy created nothing");
            };
            tx.apply(SetName::new(top, en(format!("Accepted {r}"))))?;
            Ok(())
        })
    });
    session.step(&format!("round {r}, SetFlag"), |d| {
        edit::apply(d, SetFlag::new("c3", Flag::IsAbstract, r % 2 == 0))
    });
    let what = format!("round {r}, ReorderElements");
    let Some(p) = session.doc.get("p") else {
        panic!("{ROW}: {what}: the document has no p");
    };
    let mut reversed: Vec<ElementId> = p.children().map(|child| child.id().clone()).collect();
    reversed.reverse();
    session.step(&what, |d| {
        edit::apply(d, ReorderElements::new("p", reversed))
    });
    // `g` is in `q` now and the source of `i1` in `p` names it: a reference
    // that crosses a package boundary, which the default cross-package
    // policy refuses (SACM-CMD-007).
    session.step(&format!("round {r}, DeleteElement"), |d| {
        edit::apply(
            d,
            DeleteElement::new(g.clone())
                .with_reference_policy(ScrubReferences)
                .with_cross_package_policy(ApplyReferencePolicy),
        )
    });
    session.step(&format!("round {r}, apply_all"), |d| {
        edit::apply_all(
            d,
            [
                CreateClaim::new("q", en(format!("Pair {r}, first"))),
                CreateClaim::new("q", en(format!("Pair {r}, second"))),
            ],
        )
    });
}

/// Asserts that `doc` is the recorded state `record`.
fn assert_recorded(what: &str, doc: &Document, record: &Record) {
    let reread = read(what, &record.xmi);
    assert!(
        doc == &reread,
        "{ROW}: {what}: the document is == to a tolerant re-read of the XMI recorded"
    );
    assert_eq!(
        write_tolerant(what, doc),
        record.xmi,
        "{ROW}: {what}: the document writes the tolerant XMI bytes recorded"
    );
    assert_eq!(
        doc.revision(),
        record.revision,
        "{ROW}: {what}: the document has the revision recorded"
    );
    assert_eq!(
        next_claim(what, doc),
        record.next_claim,
        "{ROW}: {what}: the document generates the next Claim id recorded"
    );
}

#[test]
fn lib_edit_027_a_long_history_of_shared_clones_undoes_and_redoes_exactly() {
    let draft = read("DRAFT", DRAFT);
    let mut session = Session {
        doc: read("FIXTURE", FIXTURE),
        history: History {
            undo: VecDeque::new(),
            redo: Vec::new(),
            limit: 100,
        },
        records: Vec::new(),
    };
    for r in 0..4 {
        round(&mut session, &draft, r);
    }
    session.step("step 41, recursive DeleteElement of p", |d| {
        edit::apply(
            d,
            DeleteElement::new("p").with_package_policy(DeleteRecursively),
        )
    });
    let Session {
        mut doc,
        mut history,
        mut records,
    } = session;
    records.push(record("after step 41", &doc));
    assert_eq!(
        records.len(),
        42,
        "{ROW}: setup: one record before each of the 41 steps and one after the last"
    );

    // Undo k restores the state before step 42 - k.
    for (undone, expected) in records.iter().rev().skip(1).enumerate() {
        let undone = undone + 1;
        assert!(
            history.undo(&mut doc),
            "{ROW}: undo {undone}: there is a step to undo"
        );
        assert_recorded(&format!("after undo {undone}"), &doc, expected);
    }
    // Redo k restores the state after step k.
    for (redone, expected) in records.iter().enumerate().skip(1) {
        assert!(
            history.redo(&mut doc),
            "{ROW}: redo {redone}: there is a step to redo"
        );
        assert_recorded(&format!("after redo {redone}"), &doc, expected);
    }
    assert!(
        !history.redo(&mut doc),
        "{ROW}: after 41 redos there is no step to redo"
    );
}

/// The operations of the failing batches: a write, a recursive delete and a
/// create.
fn three_edits(tx: &mut Batch<'_>) -> Result<(), BatchError> {
    tx.apply(SetName::new("c1", en("C1, in a failing batch")))?;
    tx.apply(DeleteElement::new("q").with_package_policy(DeleteRecursively))?;
    tx.apply(CreateClaim::new("p", en("Created in a failing batch")))?;
    Ok(())
}

#[test]
fn lib_edit_027_a_batch_that_fails_changes_neither_the_document_nor_its_clones() {
    let mut doc = read("FIXTURE", FIXTURE);
    let kept = doc.clone();
    let revision = doc.revision();
    let original_xmi = write_tolerant("the fixture as read", &doc);
    let original_next = next_claim("the fixture as read", &doc);

    let assert_as_before = |what: &str, doc: &Document, kept: &Document| {
        assert!(
            doc == kept,
            "{ROW}: {what}: the document is == to the clone kept before"
        );
        for (which, document) in [("the document", doc), ("the kept clone", kept)] {
            assert_eq!(
                write_tolerant(what, document),
                original_xmi,
                "{ROW}: {what}: {which} writes the original bytes"
            );
            assert_eq!(
                document.revision(),
                revision,
                "{ROW}: {what}: {which} keeps its revision"
            );
            assert_eq!(
                next_claim(what, document),
                original_next,
                "{ROW}: {what}: {which} generates the same next Claim id"
            );
        }
    };

    // (a) A batch that writes, then returns an error.
    let outcome = edit::batch(&mut doc, |tx| -> Result<(), String> {
        three_edits(tx).map_err(|error| format!("setup: refused: {error}"))?;
        Err("stop".to_owned())
    });
    assert_eq!(
        outcome.map(drop),
        Err("stop".to_owned()),
        "{ROW}: the batch returns the closure's error"
    );
    assert_as_before("a batch that returns an error", &doc, &kept);

    // (b) A batch that writes, then panics.
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        edit::batch(&mut doc, |tx| -> Result<(), BatchError> {
            three_edits(tx)?;
            panic!("{ROW}: the closure panics after its edits, as the test intends");
        })
    }));
    assert!(
        outcome.is_err(),
        "{ROW}: setup: the panic in the closure did not reach catch_unwind"
    );
    assert_as_before("a batch that panics", &doc, &kept);

    // (c) A preview of the same batch.
    let preview = edit::preview_batch(&doc, three_edits);
    assert!(
        preview.is_ok(),
        "{ROW}: the preview of the three edits is accepted: {preview:?}"
    );
    assert_as_before("a batch preview", &doc, &kept);

    // (d) A list whose second operation is refused.
    let refused = edit::apply_all(
        &mut doc,
        [
            Operation::from(SetName::new("c1", en("C1, in a refused list"))),
            Operation::from(CreateClaim::new("p", en("X")).with_id("c1")),
        ],
    );
    match &refused {
        Err(error) => {
            assert_eq!(
                error.index(),
                1,
                "{ROW}: the second operation is the one refused"
            );
            assert_eq!(
                error.code(),
                Code::CMD_DUPLICATE_ID,
                "{ROW}: the refusal is a duplicate id"
            );
        }
        Ok(batch) => panic!("{ROW}: the list with a duplicate id was accepted: {batch:?}"),
    }
    assert_as_before("a refused apply_all", &doc, &kept);
}
