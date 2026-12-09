//! Preserved content as the reader takes it from the parsed tree (LIB-COMPAT-003,
//! ADR 0033).
//!
//! - **Shapes.** An element with its subtree becomes a [`Fragment`] of flat pre-order
//!   events, and an attribute an [`Attr`], with namespace URIs, prefixes, local names
//!   and values exactly as written.
//! - **No SACM here.** The caller decides what is preserved and checks the `xmi:id`s
//!   inside it.
//! - **No recursion.** The walk uses a stack, so a deep subtree cannot exhaust the call
//!   stack.
//!
//! What each keeps counts against a read's size limit (LIB-SEC-003, LIB-SEC-023;
//! ADR 0041 D2, amendments 1 and 5):
//!
//! - **A kept element.** 240 bytes, and 96 for each of its attributes, with its
//!   namespace text, as one sum at its start tag.
//! - **A kept name.** The bytes of each namespace URI it holds.
//! - **A kept start tag.** `prefix + URI + 10` for each binding it declares, about what
//!   a written declaration ` xmlns:p="u"` takes.
//! - **Who counts.** A fragment counts it into the read's budget element by element, as
//!   it is built; an attribute gives it to the caller.

use std::collections::HashMap;

use roxmltree::{Attribute, Children, Node};

use super::ReadError;
use super::limits::Budget;
use super::namespaces::{SACM_NS, SACM_PREFIX, XMI_NS, XMI_PREFIX};
use crate::model::{Attr, Event, Fragment, QName};

/// `node`, an element, with its subtree, as a fragment written where the
/// holder is: its start tag declares every binding in scope where it is
/// read except those the written document has there anyway (`xml`, and
/// `sacm` and `xmi` bound to SACM 2.3 and XMI 2.5.1), and each element
/// inside declares the bindings it declares itself. Once the holder's
/// place in the written document is known, the reader completes that start
/// tag with the bindings the start tags written around it declare for kept
/// content, for each prefix it does not bind
/// ([`Fragment::complete_scope`], LIB-COMPAT-022), counts them against the
/// size limit there, and drops each declaration inside that the scope
/// written around it then repeats. Character data is kept exactly, adjacent
/// pieces joined, CDATA sections and references giving their characters;
/// comments and processing instructions are dropped. Each element, with its
/// attributes and their namespace text, is counted into `budget` at its start
/// tag as it is kept.
///
/// # Errors
///
/// `LimitExceeded` at the start tag of the first element whose count, the
/// element, its attributes and their namespace text, passes the size limit.
pub(super) fn fragment(
    text: &str,
    node: Node<'_, '_>,
    budget: &Budget<'_>,
) -> Result<Fragment, ReadError> {
    let mut events = Vec::new();
    events.push(start(text, node, in_scope(node), budget)?);
    // The children still to visit of each open element, innermost last.
    let mut open = vec![Frame::of(node)];
    while let Some(frame) = open.last_mut() {
        let Some(child) = frame.children.next() else {
            open.pop();
            events.push(Event::End);
            continue;
        };
        if child.is_element() {
            let declares = declared(child, frame.scope());
            events.push(start(text, child, declares, budget)?);
            open.push(Frame::of(child));
        } else if child.is_text() {
            let piece = child.text().unwrap_or_default();
            match events.last_mut() {
                Some(Event::Text(joined)) => joined.push_str(piece),
                _ => events.push(Event::Text(piece.to_owned())),
            }
        }
    }
    Ok(Fragment { events })
}

/// An open element of [`fragment`]'s walk: its children still to visit, and the
/// bindings in scope at it, mapped once, when its first child element is met
/// (LIB-SEC-027).
struct Frame<'a, 'input> {
    /// The open element.
    parent: Node<'a, 'input>,
    /// Its children still to visit.
    children: Children<'a, 'input>,
    /// The URI of each prefix in scope at `parent`, the default as `None`; built on first
    /// use. Only looked up.
    scope: Option<HashMap<Option<&'a str>, &'a str>>,
}

impl<'a, 'input> Frame<'a, 'input> {
    /// The frame of `parent`, its scope not built yet.
    fn of(parent: Node<'a, 'input>) -> Self {
        Self {
            parent,
            children: parent.children(),
            scope: None,
        }
    }

    /// The bindings in scope at the open element, built once: the first binding of
    /// each prefix wins, as `lookup_namespace_uri` takes it.
    fn scope(&mut self) -> &HashMap<Option<&'a str>, &'a str> {
        let parent = self.parent;
        self.scope.get_or_insert_with(|| {
            let mut scope = HashMap::new();
            for namespace in parent.namespaces() {
                scope.entry(namespace.name()).or_insert(namespace.uri());
            }
            scope
        })
    }
}

/// The bytes a binding of `prefix` to `uri` keeps: `prefix + URI + 10`.
pub(super) fn binding_bytes(prefix: Option<&str>, uri: &str) -> u64 {
    let length = prefix.map_or(0, str::len) + uri.len() + 10;
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// The bytes of the namespace URI `name` keeps.
fn name_bytes(name: &QName) -> u64 {
    name.namespace
        .as_deref()
        .map_or(0, |uri| u64::try_from(uri.len()).unwrap_or(u64::MAX))
}

/// The start event of the element `node`, declaring `namespaces`, after
/// counting the element, its attributes and the namespace text they keep into
/// `budget` at its start tag, as one sum (LIB-SEC-023).
fn start(
    text: &str,
    node: Node<'_, '_>,
    namespaces: Vec<(Option<String>, String)>,
    budget: &Budget<'_>,
) -> Result<Event, ReadError> {
    let name = element_name(text, node);
    let mut bytes = name_bytes(&name);
    for (prefix, uri) in &namespaces {
        bytes = bytes.saturating_add(binding_bytes(prefix.as_deref(), uri));
    }
    let attributes: Vec<_> = node
        .attributes()
        .map(|attribute| {
            let (attr, uri) = attr(text, &attribute);
            bytes = bytes.saturating_add(uri);
            attr
        })
        .collect();
    // The element, its attributes and their namespace text, as one sum
    // (LIB-SEC-023, ADR 0041 amendment 5).
    let count = u64::try_from(attributes.len()).unwrap_or(u64::MAX);
    budget.keep_content(1, count, bytes, node.range().start)?;
    Ok(Event::Start {
        name,
        namespaces,
        attributes,
    })
}

/// The bindings in scope at `node` that a written document may lack where
/// it is written: all but `xml`, `sacm` bound to SACM 2.3, `xmi` bound to
/// XMI 2.5.1, and a default namespace undeclared, which is how the writer
/// leaves it. The default first, then by prefix.
fn in_scope(node: Node<'_, '_>) -> Vec<(Option<String>, String)> {
    let mut bindings: Vec<(Option<String>, String)> = node
        .namespaces()
        .filter(|namespace| {
            !matches!(
                (namespace.name(), namespace.uri()),
                (None, "") | (Some(SACM_PREFIX), SACM_NS) | (Some(XMI_PREFIX), XMI_NS)
            )
        })
        .map(|namespace| {
            (
                namespace.name().map(str::to_owned),
                namespace.uri().to_owned(),
            )
        })
        .collect();
    bindings.sort();
    bindings
}

/// The bindings `node` declares itself: those in scope at it that are not
/// in `scope`, the bindings in scope at its parent, with the same URI. The
/// default first, then by prefix.
fn declared(
    node: Node<'_, '_>,
    scope: &HashMap<Option<&str>, &str>,
) -> Vec<(Option<String>, String)> {
    let mut bindings: Vec<(Option<String>, String)> = node
        .namespaces()
        .filter(|namespace| scope.get(&namespace.name()) != Some(&namespace.uri()))
        .map(|namespace| {
            (
                namespace.name().map(str::to_owned),
                namespace.uri().to_owned(),
            )
        })
        .collect();
    bindings.sort();
    bindings
}

/// The name of the element `node` as written.
fn element_name(text: &str, node: Node<'_, '_>) -> QName {
    let start = node.range().start.saturating_add(1);
    let written = text
        .get(start..)
        .and_then(|tag| {
            let end =
                tag.find(|c: char| super::input::is_xml_space(c) || matches!(c, '/' | '>'))?;
            tag.get(..end)
        })
        .unwrap_or(node.tag_name().name());
    qname(node.tag_name().namespace(), written, node.tag_name().name())
}

/// `attribute` as written, with its value after XML normalisation, and the
/// bytes of the namespace URI its name keeps.
pub(super) fn attr(text: &str, attribute: &Attribute<'_, '_>) -> (Attr, u64) {
    let written = text
        .get(attribute.range_qname())
        .unwrap_or(attribute.name());
    let name = qname(attribute.namespace(), written, attribute.name());
    let bytes = name_bytes(&name);
    (
        Attr {
            name,
            value: attribute.value().to_owned(),
        },
        bytes,
    )
}

/// The name written as `written` in the namespace `namespace`, whose local
/// part is `local`. Under `xmlns=""` the parser reports the empty string,
/// which is no namespace name (Namespaces 1.0 §2.2).
fn qname(namespace: Option<&str>, written: &str, local: &str) -> QName {
    let prefix = written.split_once(':').map(|(prefix, _)| prefix.to_owned());
    QName {
        namespace: namespace.filter(|uri| !uri.is_empty()).map(str::to_owned),
        prefix,
        local: local.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::fragment;
    use crate::model::{Event, QName};
    use crate::xmi::Limits;
    use crate::xmi::limits::Budget;

    #[test]
    fn a_fragment_is_its_events_in_document_order_with_text_joined() {
        let text = "<r xmlns:v=\"urn:v\"><v:a v:b=\"1\">x<!--c-->y<![CDATA[<z>]]><c xmlns=\"urn:d\"/></v:a></r>";
        let Ok(tree) = roxmltree::Document::parse(text) else {
            panic!("the test input is well-formed");
        };
        let Some(a) = tree.root_element().first_element_child() else {
            panic!("the test input has a child");
        };
        let budget = Budget::new(text, &Limits::default());
        let Ok(fragment) = fragment(text, a, &budget) else {
            panic!("the test input keeps less than the default size limit");
        };
        // `v` bound (1 + 5 + 10), the names `v:a` and `v:b` (5 + 5), and the
        // default binding of `c` (0 + 5 + 10) and its name (5): 46 of
        // namespace text; and the two elements `v:a` and `c`, 240 each, and
        // the attribute `v:b`, 96 (LIB-SEC-023, ADR 0041 amendment 5): 622.
        assert_eq!(budget.kept(), 16 + 10 + 15 + 5 + 2 * 240 + 96);
        let events = fragment.events;
        let name = |prefix: Option<&str>, namespace: &str, local: &str| QName {
            namespace: Some(namespace.to_owned()),
            prefix: prefix.map(str::to_owned),
            local: local.to_owned(),
        };
        assert_eq!(events.len(), 5);
        assert!(matches!(
            &events[0],
            Event::Start { name: n, namespaces, attributes }
                if *n == name(Some("v"), "urn:v", "a")
                    && namespaces == &[(Some("v".to_owned()), "urn:v".to_owned())]
                    && attributes.len() == 1
        ));
        assert_eq!(events[1], Event::Text("xy<z>".to_owned()));
        assert!(matches!(
            &events[2],
            Event::Start { name: n, namespaces, .. }
                if *n == name(None, "urn:d", "c")
                    && namespaces == &[(None, "urn:d".to_owned())]
        ));
        assert_eq!(events[3], Event::End);
        assert_eq!(events[4], Event::End);
    }
}
