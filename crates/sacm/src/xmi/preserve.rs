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
//! ADR 0041 D2, amendments 1, 5 and 7):
//!
//! - **A kept element.** 240 bytes, and 96 for each of its attributes, with its
//!   namespace text, as one sum at its start tag, before any of it is copied
//!   (LIB-SEC-034).
//! - **A kept name.** The bytes of each namespace URI it holds.
//! - **A kept start tag.** `prefix + URI + 10` for each binding it declares, about what
//!   a written declaration ` xmlns:p="u"` takes.
//! - **Who counts.** A fragment counts it into the read's budget element by element, as
//!   it is built; the caller counts an attribute it takes.

use std::collections::HashSet;
use std::ptr;

use roxmltree::{Attribute, Children, Namespace, Node};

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
    events.push(start(text, node, &in_scope(node), budget)?);
    // The children still to visit of each open element, innermost last.
    let mut open = vec![Frame::of(node)];
    while let Some(frame) = open.last_mut() {
        let Some(child) = frame.children.next() else {
            open.pop();
            events.push(Event::End);
            continue;
        };
        if child.is_element() {
            events.push(start(text, child, &frame.declared(child), budget)?);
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
/// bindings in scope at it, collected once, when its first child element is met
/// (LIB-SEC-027).
struct Frame<'a, 'input> {
    /// The open element.
    parent: Node<'a, 'input>,
    /// Its children still to visit.
    children: Children<'a, 'input>,
    /// The bindings in scope at `parent`, by address; built on first use. Only looked up.
    scope: Option<HashSet<*const Namespace<'input>>>,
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

    /// The bindings `child`, a child of the open element, declares itself: those in scope
    /// at it that are not in scope at the open element. The default first, then by prefix.
    ///
    /// Compared by address, never by text: the parser holds each distinct binding (prefix
    /// and URI) once in a document, and an element that inherits or repeats one refers to
    /// it. So the cost does not depend on how long the prefixes and URIs are (LIB-SEC-035).
    fn declared(&mut self, child: Node<'a, 'input>) -> Vec<&'a Namespace<'input>> {
        let parent = self.parent;
        let scope = self
            .scope
            .get_or_insert_with(|| parent.namespaces().map(ptr::from_ref).collect());
        let mut bindings: Vec<_> = child
            .namespaces()
            .filter(|namespace| !scope.contains(&ptr::from_ref(*namespace)))
            .collect();
        bindings.sort_by_key(|namespace| (namespace.name(), namespace.uri()));
        bindings
    }
}

/// The bytes a binding of `prefix` to `uri` keeps: `prefix + URI + 10`.
pub(super) fn binding_bytes(prefix: Option<&str>, uri: &str) -> u64 {
    let length = prefix.map_or(0, str::len) + uri.len() + 10;
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// The bytes of the namespace URI a kept name in the namespace `uri` holds.
pub(super) fn namespace_bytes(uri: Option<&str>) -> u64 {
    uri.map_or(0, |uri| u64::try_from(uri.len()).unwrap_or(u64::MAX))
}

/// The start event of the element `node`, declaring `namespaces`, after
/// counting the element, its attributes and the namespace text they keep into
/// `budget` at its start tag, as one sum (LIB-SEC-023). Nothing is copied
/// before the budget has taken it (LIB-SEC-034): each attribute holds its own
/// copy of its namespace URI, so the copies can take far more than the input.
fn start(
    text: &str,
    node: Node<'_, '_>,
    namespaces: &[&Namespace<'_>],
    budget: &Budget<'_>,
) -> Result<Event, ReadError> {
    let mut bytes = namespace_bytes(node.tag_name().namespace());
    for namespace in namespaces {
        bytes = bytes.saturating_add(binding_bytes(namespace.name(), namespace.uri()));
    }
    let mut count: u64 = 0;
    for attribute in node.attributes() {
        bytes = bytes.saturating_add(namespace_bytes(attribute.namespace()));
        count = count.saturating_add(1);
    }
    budget.keep_content(1, count, bytes, node.range().start)?;
    Ok(Event::Start {
        name: element_name(text, node),
        namespaces: namespaces
            .iter()
            .map(|namespace| {
                (
                    namespace.name().map(str::to_owned),
                    namespace.uri().to_owned(),
                )
            })
            .collect(),
        attributes: node
            .attributes()
            .map(|attribute| attr(text, &attribute))
            .collect(),
    })
}

/// The bindings in scope at `node` that a written document may lack where
/// it is written: all but `xml`, `sacm` bound to SACM 2.3, `xmi` bound to
/// XMI 2.5.1, and a default namespace undeclared, which is how the writer
/// leaves it. The default first, then by prefix.
fn in_scope<'a, 'input>(node: Node<'a, 'input>) -> Vec<&'a Namespace<'input>> {
    let mut bindings: Vec<_> = node
        .namespaces()
        .filter(|namespace| {
            !matches!(
                (namespace.name(), namespace.uri()),
                (None, "") | (Some(SACM_PREFIX), SACM_NS) | (Some(XMI_PREFIX), XMI_NS)
            )
        })
        .collect();
    bindings.sort_by_key(|namespace| (namespace.name(), namespace.uri()));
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

/// `attribute` as written, with its value after XML normalisation.
pub(super) fn attr(text: &str, attribute: &Attribute<'_, '_>) -> Attr {
    let written = super::input::attribute_written(text, attribute);
    Attr {
        name: qname(attribute.namespace(), written, attribute.name()),
        value: attribute.value().to_owned(),
    }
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

    /// A start tag's bindings are held in one order, the default first, then by
    /// prefix, whatever order the input declares them in.
    #[test]
    fn the_bindings_of_a_start_tag_are_ordered_by_prefix() {
        let text = "<r><a xmlns:c=\"1\" xmlns=\"2\" xmlns:b=\"3\">\
                    <a xmlns:e=\"4\" xmlns=\"5\" xmlns:d=\"6\"/></a></r>";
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
        let prefixes: Vec<Vec<Option<&str>>> = fragment
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Start { namespaces, .. } => Some(
                    namespaces
                        .iter()
                        .map(|(prefix, _)| prefix.as_deref())
                        .collect(),
                ),
                _ => None,
            })
            .collect();
        assert_eq!(
            prefixes,
            [[None, Some("b"), Some("c")], [None, Some("d"), Some("e")]]
        );
    }

    /// The bindings an element declares itself are those not in scope at its
    /// parent: a change and the change back are kept, a plain repeat is not
    /// (LIB-SEC-035).
    #[test]
    fn a_binding_repeated_inside_a_fragment_is_not_declared_again() {
        let text = "<r><p:a xmlns:p=\"u\"><p:b xmlns:p=\"u\"/><p:c xmlns:p=\"v\">\
                    <p:d xmlns:p=\"u\"/></p:c></p:a></r>";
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
        let declared: Vec<(&str, Vec<&str>)> = fragment
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Start {
                    name, namespaces, ..
                } => {
                    let uris = namespaces.iter().map(|(_, uri)| uri.as_str()).collect();
                    Some((name.local.as_str(), uris))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            declared,
            [
                ("a", vec!["u"]),
                ("b", vec![]),
                ("c", vec!["v"]),
                ("d", vec!["u"]),
            ],
            "LIB-SEC-035: the bindings each element declares"
        );
    }
}
