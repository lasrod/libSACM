//! The XMI oracle of LIB-SEC-004: what must hold for any input to
//! `xmi::read`.
//!
//! Shared by the `xmi_read` fuzz target (`fuzz/fuzz_targets/xmi_read.rs`,
//! included with `#[path]`) and the stable replay in `fuzz_regressions.rs`, so
//! every input the fuzzer finds is replayed in the normal test run. It
//! depends on `std` and `sacm` only.
//!
//! The walk of the preserved views and the edit after a reservation are
//! LIB-SEC-039's.

use sacm::compare::semantic_compare;
use sacm::edit::{self, CreateArgumentPackage};
use sacm::model::{Document, ElementId, PreservedAttribute, PreservedChild, PreservedElement};
use sacm::validation;
use sacm::xmi::{self, Mode, ReadOptions, WriteOptions};

/// Checks `data` as an XMI document, in [`Mode::Strict`] then
/// [`Mode::Tolerant`]. In each mode:
///
/// 1. **Read.** A refusal is formatted (`Display` and `code()`), and the
///    mode ends there.
/// 2. **Format** every diagnostic of the read, then `validate` the document
///    and format each finding.
/// 3. **Walk** every preserved view of the document ([`check_views`]), and
///    create an element after reserving ids ([`check_reserved_ids`]).
/// 4. **Write** in the same mode. Only a strict write may refuse (its
///    refusal is formatted): a tolerant read's document always writes
///    tolerantly. The text written reads back in that mode, `==` to the
///    document, and writes again to the same text.
///
/// # Panics
///
/// When one of these does not hold, with a message starting `LIB-SEC-004` or
/// `LIB-SEC-039`;
/// and wherever the library itself panics, which is the finding.
pub(crate) fn check_xmi(data: &[u8]) {
    for mode in [Mode::Strict, Mode::Tolerant] {
        check_in(data, mode);
    }
}

/// [`check_xmi`] in one mode.
fn check_in(data: &[u8], mode: Mode) {
    let read_options = ReadOptions::default().with_mode(mode);
    let output = match xmi::read(data, &read_options) {
        Ok(output) => output,
        Err(error) => {
            let _formatted = format!("{error} {}", error.code());
            return;
        }
    };
    for diagnostic in output.diagnostics() {
        let _formatted = diagnostic.to_string();
    }
    for finding in validation::validate(output.document()) {
        let _formatted = finding.to_string();
    }
    check_views(output.document());
    check_reserved_ids(output.document());
    let write_options = WriteOptions::default().with_mode(mode);
    let text = match xmi::write(output.document(), &write_options) {
        Ok(text) => text,
        Err(error) => {
            assert!(
                mode == Mode::Strict,
                "LIB-SEC-004: a tolerant read's document does not write tolerantly: {error} ({})",
                error.code()
            );
            let _formatted = format!("{error} {}", error.code());
            return;
        }
    };
    let again = match xmi::read(text.as_bytes(), &read_options) {
        Ok(again) => again,
        Err(error) => panic!(
            "LIB-SEC-004: the {mode} output does not read back in {mode} mode: {error} ({})\n{text}",
            error.code()
        ),
    };
    if again.document() != output.document() {
        let differences = semantic_compare(output.document(), again.document());
        panic!(
            "LIB-SEC-004: the {mode} output reads back as another document: {} difference(s), \
             first: {:?}\n{text}",
            differences.len(),
            differences.iter().take(3).collect::<Vec<_>>()
        );
    }
    match xmi::write(again.document(), &write_options) {
        Ok(rewritten) => assert!(
            rewritten == text,
            "LIB-SEC-004: the {mode} output, read back, writes other bytes:\n{text}\n---\n{rewritten}"
        ),
        Err(error) => panic!("LIB-SEC-004: the {mode} output, read back, does not write: {error}"),
    }
}

/// Reads the parts of a preserved attribute.
fn check_attribute(attribute: PreservedAttribute<'_>) {
    let _length = attribute.namespace().map_or(0, str::len)
        + attribute.name().len()
        + attribute.value().len();
}

/// Walks every preserved view of `doc`: each element's subclass, attributes
/// and children, and every element kept whole, at any depth, with its names,
/// class, id, holder, attributes and children. The first few kept ids are
/// looked up too, because each lookup is a pass over the kept content.
fn check_views(doc: &Document) {
    const LOOKUPS: usize = 8;
    let mut pending: Vec<PreservedElement<'_>> = doc.preserved_elements().collect();
    let listed = pending.len();
    let mut held = 0_usize;
    for element in doc.elements() {
        let _length = element
            .subclass()
            .map(|class| class.namespace().len() + class.name().len());
        element.preserved_attributes().for_each(check_attribute);
        held += element
            .preserved_children()
            .filter(|child| matches!(child, PreservedChild::Element(_)))
            .count();
    }
    assert!(
        held <= listed,
        "LIB-SEC-039: the elements hold {held} kept elements, but the document lists {listed}"
    );
    let mut looked_up = 0_usize;
    while let Some(element) = pending.pop() {
        let _length = element.namespace().map_or(0, str::len) + element.local_name().len();
        let class = element.class();
        let _length = class.map(|class| class.namespace().len() + class.name().len());
        let _holder = element.holder().map(|holder| holder.id().clone());
        element.attributes().for_each(check_attribute);
        if let Some(id) = element.id().filter(|_| looked_up < LOOKUPS) {
            looked_up += 1;
            let found = doc.preserved_element(id);
            assert!(
                found.is_some_and(|found| found.local_name() == element.local_name()),
                "LIB-SEC-039: preserved_element({id:?}) does not give the element kept with it"
            );
        }
        for child in element.children() {
            if let PreservedChild::Element(inner) = child {
                pending.push(inner);
            }
        }
    }
}

/// Reserves an id of `doc`, and the id its next root ArgumentPackage would
/// get, on a copy: a create then gives neither, nor any id in use.
fn check_reserved_ids(doc: &Document) {
    let create = || CreateArgumentPackage::root("Reserved");
    let next = match edit::apply(&mut doc.clone(), create()) {
        Ok(mutation) => mutation.created_ids().to_vec(),
        Err(error) => {
            let _formatted = format!("{error} {}", error.code());
            return;
        }
    };
    let own = doc.elements().next().map(|element| element.id().clone());
    let kept = doc
        .preserved_elements()
        .find_map(|element| element.id().map(ElementId::from));
    let mut edited = doc.clone();
    edited.reserve_ids(own.into_iter().chain(kept).chain(next));
    match edit::apply(&mut edited, create()) {
        Ok(mutation) => {
            for id in mutation.created_ids() {
                assert!(
                    !edited.is_id_reserved(id.as_str()) && !doc.is_id_in_use(id.as_str()),
                    "LIB-SEC-039: a create gave the id {id}, which is reserved or in use"
                );
            }
        }
        Err(error) => panic!("LIB-SEC-039: a create is refused after a reservation: {error}"),
    }
}
