//! The preserved views of a document as plain values, and the invariants they
//! hold (LIB-API-031 to LIB-API-033, LIB-RT-007; ADR 0044 amendment 3).
//!
//! Shared by `preserved_reads.rs` and `properties.rs`, each of which includes
//! it with `#[path]`. A dump owns its text, so two documents' views compare
//! with `==`, and a dump taken before an edit compares with one taken after.

use sacm::model::{Document, PreservedAttribute, PreservedChild, PreservedElement, SacmElement};

/// One preserved attribute: namespace URI, local name and value.
pub(crate) type Attr = (Option<String>, String, String);

/// A class: namespace URI and name.
pub(crate) type Class = (String, String);

/// One element kept whole, with everything inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) namespace: Option<String>,
    pub(crate) local_name: String,
    pub(crate) id: Option<String>,
    pub(crate) class: Option<Class>,
    /// The holder's id; `None` for the document's own.
    pub(crate) holder: Option<String>,
    pub(crate) attributes: Vec<Attr>,
    pub(crate) children: Vec<Node>,
}

/// One kept child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Element(Kept),
    Text(String),
    /// A variant these tests do not know, by its `Debug`.
    Other(String),
}

/// What one SACM element holds as preserved content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) element: String,
    pub(crate) subclass: Option<Class>,
    pub(crate) attributes: Vec<Attr>,
    pub(crate) children: Vec<Node>,
}

/// Every view of a document: each element's, in `elements()` order, then
/// `preserved_elements()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dump {
    pub(crate) elements: Vec<Held>,
    pub(crate) kept: Vec<Kept>,
}

/// `attribute` as a value.
pub(crate) fn attr(attribute: PreservedAttribute<'_>) -> Attr {
    (
        attribute.namespace().map(str::to_owned),
        attribute.name().to_owned(),
        attribute.value().to_owned(),
    )
}

/// The class `element`'s type attribute names, as a value.
pub(crate) fn class(element: &PreservedElement<'_>) -> Option<Class> {
    element
        .class()
        .map(|class| (class.namespace().to_owned(), class.name().to_owned()))
}

/// `element`, with everything inside it, as a value.
pub(crate) fn kept(element: &PreservedElement<'_>) -> Kept {
    Kept {
        namespace: element.namespace().map(str::to_owned),
        local_name: element.local_name().to_owned(),
        id: element.id().map(str::to_owned),
        class: class(element),
        holder: element
            .holder()
            .map(|holder| holder.id().as_str().to_owned()),
        attributes: element.attributes().map(attr).collect(),
        children: element.children().map(|child| node(&child)).collect(),
    }
}

/// `child` as a value.
pub(crate) fn node(child: &PreservedChild<'_>) -> Node {
    match child {
        PreservedChild::Element(element) => Node::Element(kept(element)),
        PreservedChild::Text(text) => Node::Text((*text).to_owned()),
        other => Node::Other(format!("{other:?}")),
    }
}

/// The element `child` is, if it is one.
pub(crate) fn element_of(child: PreservedChild<'_>) -> Option<PreservedElement<'_>> {
    match child {
        PreservedChild::Element(element) => Some(element),
        _ => None,
    }
}

/// What `element` holds as preserved content, as a value.
pub(crate) fn held(element: SacmElement<'_>) -> Held {
    Held {
        element: element.id().as_str().to_owned(),
        subclass: element
            .subclass()
            .map(|class| (class.namespace().to_owned(), class.name().to_owned())),
        attributes: element.preserved_attributes().map(attr).collect(),
        children: element
            .preserved_children()
            .map(|child| node(&child))
            .collect(),
    }
}

/// Every view of `doc`, as a value.
pub(crate) fn dump(doc: &Document) -> Dump {
    Dump {
        elements: doc.elements().map(held).collect(),
        kept: doc
            .preserved_elements()
            .map(|element| kept(&element))
            .collect(),
    }
}

/// Every element kept whole in `doc`, at any depth, in pre-order: each of
/// `preserved_elements()`, followed by the elements inside it.
pub(crate) fn every_kept(doc: &Document) -> Vec<PreservedElement<'_>> {
    let mut found = Vec::new();
    let mut pending: Vec<PreservedElement<'_>> = doc.preserved_elements().collect();
    pending.reverse();
    while let Some(element) = pending.pop() {
        let mut inner: Vec<PreservedElement<'_>> =
            element.children().filter_map(element_of).collect();
        inner.reverse();
        pending.extend(inner);
        found.push(element);
    }
    found
}

/// The identity of `element` as `preserved_element` must give it back: its
/// holder's id, namespace, local name and attributes.
fn identity(element: &PreservedElement<'_>) -> (Option<String>, Option<String>, String, Vec<Attr>) {
    (
        element
            .holder()
            .map(|holder| holder.id().as_str().to_owned()),
        element.namespace().map(str::to_owned),
        element.local_name().to_owned(),
        element.attributes().map(attr).collect(),
    )
}

/// Invariants 1 to 4 of LIB-RT-007 on `doc`, whose messages start with `row`
/// and name `what`:
///
/// 1. `has_preserved_content()` of every element holds exactly when its
///    `subclass()` is `Some` or one of its views yields something;
/// 2. every `id()` of a kept element resolves through `preserved_element` to
///    an element with the same holder, namespace, local name and attributes,
///    is in use and is not `get`-able;
/// 3. `preserved_elements()` is the document's own (holder `None`) followed by
///    each element's kept elements, in `elements()` order;
/// 4. dumping twice gives equal dumps, and leaves the document `==` and its
///    revision unchanged.
///
/// # Errors
///
/// The first invariant that does not hold, as a message.
pub(crate) fn invariants(row: &str, what: &str, doc: &Document) -> Result<(), String> {
    let before = doc.clone();
    let revision = doc.revision();
    // 1.
    for element in doc.elements() {
        let viewed = element.subclass().is_some()
            || element.preserved_attributes().next().is_some()
            || element.preserved_children().next().is_some();
        if element.has_preserved_content() != viewed {
            return Err(format!(
                "{row}: {what}: {}: has_preserved_content() is {}, but the views say {viewed}",
                element.id(),
                element.has_preserved_content()
            ));
        }
    }
    // 2.
    for element in every_kept(doc) {
        let Some(id) = element.id() else {
            continue;
        };
        let Some(found) = doc.preserved_element(id) else {
            return Err(format!(
                "{row}: {what}: the kept element with the id {id:?} is not found by preserved_element"
            ));
        };
        if identity(&found) != identity(&element) {
            return Err(format!(
                "{row}: {what}: preserved_element({id:?}) gives {:?}, not the element met in the walk, {:?}",
                identity(&found),
                identity(&element)
            ));
        }
        if !doc.is_id_in_use(id) {
            return Err(format!("{row}: {what}: the kept id {id:?} is not in use"));
        }
        if doc.get(id).is_some() {
            return Err(format!("{row}: {what}: the kept id {id:?} is get-able"));
        }
    }
    // 3.
    let listed: Vec<Kept> = doc
        .preserved_elements()
        .map(|element| kept(&element))
        .collect();
    let own = listed.iter().take_while(|element| element.holder.is_none());
    let expected: Vec<Kept> = own
        .cloned()
        .chain(doc.elements().flat_map(|element| {
            element
                .preserved_children()
                .filter_map(element_of)
                .map(|element| kept(&element))
                .collect::<Vec<_>>()
        }))
        .collect();
    if listed != expected {
        return Err(format!(
            "{row}: {what}: preserved_elements() is not the document's own followed by each \
             element's in elements() order: {listed:?} != {expected:?}"
        ));
    }
    // 4.
    let first = dump(doc);
    let second = dump(doc);
    if first != second {
        return Err(format!("{row}: {what}: two dumps differ"));
    }
    if *doc != before {
        return Err(format!(
            "{row}: {what}: reading the views changed the document"
        ));
    }
    if doc.revision() != revision {
        return Err(format!(
            "{row}: {what}: reading the views changed the revision"
        ));
    }
    Ok(())
}
