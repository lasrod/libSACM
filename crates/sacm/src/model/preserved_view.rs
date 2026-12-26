//! Read-only views of preserved content, by value (ADR 0044 amendment 3, D8 to D12).
//!
//! - **What they show.** What a read kept as written instead of read (ADR 0033): an
//!   element's attributes and children, and each element kept whole, with everything in it.
//! - **Borrowed.** Every view borrows the [`Document`](super::Document); none changes it.
//! - **No index.** A kept element is a slice of its fragment's events, so a view is found by
//!   walking the events, never by position, and never panics.

use std::fmt;
use std::sync::Arc;

use super::href::is_xml_space;
use super::id::is_ncname;
use super::{
    Attr, EMF_XMI_NS, Event, Fragment, Item, Preserved, QName, Region, SACM_NS, SacmElement, Scope,
    XMI_NS, XSI_NS,
};

/// An attribute a read kept as written instead of read (ADR 0033): its namespace, local
/// name and value.
///
/// - **From** [`SacmElement::preserved_attributes`] and [`PreservedElement::attributes`].
/// - **By namespace, not prefix.** Two attributes written with other prefixes bound to one
///   namespace are equal.
/// - **Value as read,** after XML attribute-value normalisation: a character reference is
///   replaced, a literal line feed is a space.
///
/// # Examples
///
/// ```
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor"
///     xmi:id="p" v:colour="red">
///   <name content="P"/>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let p = document.get("p").expect("p is read");
/// let colour = p.preserved_attributes().next().expect("p keeps v:colour");
/// assert_eq!((colour.namespace(), colour.name(), colour.value()), (Some("urn:vendor"), "colour", "red"));
/// # Ok::<(), xmi::ReadError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PreservedAttribute<'a> {
    namespace: Option<&'a str>,
    name: &'a str,
    value: &'a str,
}

impl<'a> PreservedAttribute<'a> {
    /// The view of `attr`.
    fn of(attr: &'a Attr) -> Self {
        Self {
            namespace: attr.name.namespace.as_deref(),
            name: &attr.name.local,
            value: &attr.value,
        }
    }

    /// The attribute's namespace URI, or `None` for an attribute in no namespace.
    #[must_use]
    pub fn namespace(self) -> Option<&'a str> {
        self.namespace
    }

    /// Its local name, without a prefix.
    #[must_use]
    pub fn name(self) -> &'a str {
        self.name
    }

    /// Its value as read, after XML attribute-value normalisation.
    #[must_use]
    pub fn value(self) -> &'a str {
        self.value
    }
}

/// The class a kept element's type attribute names (XMI 2.5.1 §9.5.2 rule 2g): a namespace
/// URI and a local name.
///
/// - **From** [`PreservedElement::class`].
/// - **Any class.** It may name a SACM 2.3 class that the element's role does not admit.
///
/// # Examples
///
/// ```
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmi:id="p">
///   <name content="P"/>
///   <argumentElement xmi:type="sacm:Artifact" xmi:id="a1"/>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// // An Artifact is no argument element, so the package keeps it whole.
/// let class = document.preserved_element("a1").and_then(|a1| a1.class()).expect("a1 has a type");
/// assert_eq!(class.namespace(), "http://www.omg.org/spec/SACM/20220301");
/// assert_eq!(class.name(), "Artifact");
/// # Ok::<(), xmi::ReadError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassName<'a> {
    namespace: &'a str,
    name: &'a str,
}

impl<'a> ClassName<'a> {
    /// The class's namespace URI.
    #[must_use]
    pub fn namespace(self) -> &'a str {
        self.namespace
    }

    /// The class's name: the local part of the type.
    #[must_use]
    pub fn name(self) -> &'a str {
        self.name
    }
}

/// The namespace bindings an enclosing kept element declares, and those around it: the
/// chain [`PreservedElement::class`] resolves a prefix in, innermost first.
struct Declared<'a> {
    namespaces: &'a [(Option<String>, String)],
    outer: Option<Arc<Declared<'a>>>,
}

impl Drop for Declared<'_> {
    /// Drops the bindings around it that nothing else holds without recursion, so a view
    /// of a deeply nested element cannot exhaust the call stack (LIB-SEC-036).
    fn drop(&mut self) {
        let mut outer = self.outer.take();
        // Stops at the first link another view still holds. Unlike `try_unwrap`, it frees
        // the link once when two threads drop at once.
        while let Some(mut declared) = outer.and_then(Arc::into_inner) {
            outer = declared.outer.take();
        }
    }
}

/// An element a read kept whole, as written, with everything inside it (ADR 0033).
///
/// - **From** [`SacmElement::preserved_children`], [`Document::preserved_elements`] and
///   [`Document::preserved_element`]; the elements inside it come from
///   [`children`](Self::children), and are `PreservedElement`s too.
/// - **Borrows the document.** Cloning one is cheap; it is not `Copy`, as it carries the
///   namespace bindings around it, which [`class`](Self::class) resolves in. Declare it
///   after the document: a variable declared before it is refused (`error[E0597]`).
/// - **`Debug`** shows its name, id and holder, not its content.
///
/// [`Document::preserved_elements`]: super::Document::preserved_elements
/// [`Document::preserved_element`]: super::Document::preserved_element
///
/// # Examples
///
/// ```
/// use sacm::model::PreservedChild;
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:p="urn:example:profile"
///     xmi:id="arguments">
///   <name content="Arguments"/>
///   <argumentElement xmi:type="p:Situation" xmi:id="x1"><p:text>The vehicle</p:text></argumentElement>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let x1 = document.preserved_element("x1").expect("x1 is kept");
/// assert_eq!((x1.namespace(), x1.local_name()), (None, "argumentElement"));
/// let class = x1.class().expect("x1 has a type");
/// assert_eq!((class.namespace(), class.name()), ("urn:example:profile", "Situation"));
/// let Some(PreservedChild::Element(text)) = x1.children().next() else { panic!("x1 holds p:text") };
/// assert_eq!(text.local_name(), "text");
/// # Ok::<(), xmi::ReadError>(())
/// ```
#[derive(Clone)]
pub struct PreservedElement<'a> {
    /// The SACM element whose preserved content holds it; `None` for the document's own.
    holder: Option<SacmElement<'a>>,
    /// Its name.
    name: &'a QName,
    /// The bindings its start tag declares.
    namespaces: &'a [(Option<String>, String)],
    /// Its attributes, in input order.
    attributes: &'a [Attr],
    /// Its content: the events strictly between its start and its matching end.
    content: &'a [Event],
    /// Where it stands towards the content XMI.xsd leaves open.
    region: Region,
    /// Where its children stand.
    below: Scope,
    /// The bindings the kept elements around it declare, innermost first.
    outer: Option<Arc<Declared<'a>>>,
}

impl fmt::Debug for PreservedElement<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreservedElement")
            .field("namespace", &self.namespace())
            .field("local_name", &self.local_name())
            .field("id", &self.id())
            .field("holder", &self.holder.map(|holder| holder.id().as_str()))
            .finish_non_exhaustive()
    }
}

impl<'a> PreservedElement<'a> {
    /// The view of the element that starts `fragment`, held by `holder`; `None` when its
    /// first event is no start tag.
    fn top(holder: Option<SacmElement<'a>>, fragment: &'a Fragment) -> Option<Self> {
        let (first, rest) = fragment.events.split_first()?;
        // A fragment ends with its start's matching end: no scan to find it.
        let content = match rest.split_last() {
            Some((Event::End, inner)) => inner,
            _ => content_of(rest).0,
        };
        Self::at(holder, first, content, Scope::default(), None)
    }

    /// The view of the element whose start is `start` and whose content is `content`,
    /// standing in `scope` under the bindings `outer`; `None` when `start` is no start tag.
    fn at(
        holder: Option<SacmElement<'a>>,
        start: &'a Event,
        content: &'a [Event],
        scope: Scope,
        outer: Option<Arc<Declared<'a>>>,
    ) -> Option<Self> {
        let Event::Start {
            name,
            namespaces,
            attributes,
        } = start
        else {
            return None;
        };
        let (region, below) = scope.enter(
            name.namespace.as_deref(),
            &name.local,
            matches!(name.namespace.as_deref(), Some(XMI_NS | EMF_XMI_NS)),
        );
        Some(Self {
            holder,
            name,
            namespaces,
            attributes,
            content,
            region,
            below,
            outer,
        })
    }

    /// The SACM element whose preserved content holds it, at any depth; `None` when the
    /// document holds it outside its elements, beside the roots.
    #[must_use]
    pub fn holder(&self) -> Option<SacmElement<'a>> {
        self.holder
    }

    /// Its namespace URI, or `None` for an element in no namespace.
    #[must_use]
    pub fn namespace(&self) -> Option<&'a str> {
        self.name.namespace.as_deref()
    }

    /// Its local name, such as `argumentElement`. Not a SACM name: a `name` child is among
    /// its children.
    #[must_use]
    pub fn local_name(&self) -> &'a str {
        &self.name.local
    }

    /// The `xmi:id` the document's id space holds for it, or `None` (ADR 0044 amendment 3
    /// D11).
    ///
    /// - **As the reader reads it:** `id` in XMI 2.5.1's namespace or, where XMI.xsd's
    ///   content is not open, in EMF's when it carries none in XMI 2.5.1's. Inside an
    ///   `xmi:Extension` only XMI 2.5.1's counts, and nothing in a Difference's `target` is
    ///   an id (SACM23-XMI-031).
    /// - **An empty one is none.** An id with XML white space at its ends that is an
    ///   `NCName` without it is given without it, as the id space holds it.
    /// - Every id it gives is in use ([`Document::is_id_in_use`]), and
    ///   [`Document::preserved_element`] finds this element by it.
    ///
    /// [`Document::is_id_in_use`]: super::Document::is_id_in_use
    /// [`Document::preserved_element`]: super::Document::preserved_element
    #[must_use]
    pub fn id(&self) -> Option<&'a str> {
        id_in(self.region, self.attributes)
    }

    /// The class its type attribute names, or `None` (XMI 2.5.1 §7.6.3, §9.5.2 rule 2g; ADR
    /// 0044 amendment 3 D10).
    ///
    /// - **Which type attribute:** `type` in XMI 2.5.1's namespace, else, where XMI.xsd's
    ///   content is not open, `type` in EMF's, else `xsi:type`.
    /// - **Its value** is trimmed of XML white space and split at its first `:`: a prefix
    ///   and the class's name. No prefix is the default namespace.
    /// - **Resolved where it is written:** in the bindings the element declares, then those
    ///   of each kept element around it, innermost first. `sacm` and `xmi`, unless bound
    ///   there, name SACM 2.3's and XMI 2.5.1's namespaces, as every write binds them, even
    ///   where the input left them unbound.
    /// - **`None`** with no type attribute, an empty prefix or name, the prefix `xml` or
    ///   `xmlns`, or a prefix bound nowhere or to no namespace.
    /// - **Cost.** Proportional to the depth and the bindings declared around it.
    #[must_use]
    pub fn class(&self) -> Option<ClassName<'a>> {
        let value = self.type_value()?.trim_matches(is_xml_space);
        let (prefix, name) = match value.split_once(':') {
            Some((prefix, name)) => (Some(prefix), name),
            None => (None, value),
        };
        if name.is_empty() || prefix.is_some_and(|prefix| matches!(prefix, "" | "xml" | "xmlns")) {
            return None;
        }
        let namespace = match self.resolve(prefix) {
            // Bound to no namespace, as `xmlns=""` binds the default.
            Some("") => return None,
            Some(uri) => uri,
            None => match prefix {
                Some("sacm") => SACM_NS,
                Some("xmi") => XMI_NS,
                _ => return None,
            },
        };
        Some(ClassName { namespace, name })
    }

    /// Every attribute as written, `xmi:id` and type attributes included, in input order.
    ///
    /// Namespace declarations are no attributes: none is given.
    pub fn attributes(&self) -> impl Iterator<Item = PreservedAttribute<'a>> + use<'a> {
        let attributes = self.attributes;
        attributes.iter().map(PreservedAttribute::of)
    }

    /// Its content in document order: each element, with everything inside it, and text
    /// exactly as read, white space included, adjacent pieces joined.
    ///
    /// **Cost.** Proportional to its content, so a walk of every element through it is
    /// proportional to the elements times their depth.
    pub fn children(&self) -> impl Iterator<Item = PreservedChild<'a>> + use<'a> {
        let outer = if self.namespaces.is_empty() {
            self.outer.clone()
        } else {
            Some(Arc::new(Declared {
                namespaces: self.namespaces,
                outer: self.outer.clone(),
            }))
        };
        Children {
            holder: self.holder,
            rest: self.content,
            scope: self.below,
            outer,
        }
    }

    /// The value of the type attribute [`class`](Self::class) reads, if it carries one.
    fn type_value(&self) -> Option<&'a str> {
        let named = |namespace: &str| {
            self.attributes
                .iter()
                .find(|attr| {
                    attr.name.local == "type" && attr.name.namespace.as_deref() == Some(namespace)
                })
                .map(|attr| attr.value.as_str())
        };
        let emf = || {
            if self.region == Region::Closed {
                named(EMF_XMI_NS)
            } else {
                None
            }
        };
        named(XMI_NS).or_else(emf).or_else(|| named(XSI_NS))
    }

    /// The URI `prefix` (`None` for the default namespace) is bound to where the element is
    /// written, if a kept element binds it: its own declarations, then those around it.
    fn resolve(&self, prefix: Option<&str>) -> Option<&'a str> {
        if let Some(uri) = bound(self.namespaces, prefix) {
            return Some(uri);
        }
        let mut next = self.outer.as_deref();
        while let Some(declared) = next {
            if let Some(uri) = bound(declared.namespaces, prefix) {
                return Some(uri);
            }
            next = declared.outer.as_deref();
        }
        None
    }
}

/// The URI `namespaces` binds `prefix` to, if it binds it.
fn bound<'a>(namespaces: &'a [(Option<String>, String)], prefix: Option<&str>) -> Option<&'a str> {
    namespaces
        .iter()
        .find(|(declared, _)| declared.as_deref() == prefix)
        .map(|(_, uri)| uri.as_str())
}

/// The id an element standing in `region` with `attributes` has in the document's id
/// space, by the reader's rule: none in a Difference's `target`; XMI 2.5.1's `id` in open
/// content; XMI 2.5.1's, else EMF's, elsewhere. Empty is none; one that is an `NCName`
/// without XML white space at its ends is held without it (SACM23-XMI-025).
fn id_in(region: Region, attributes: &[Attr]) -> Option<&str> {
    let named = |namespace: &str| {
        attributes.iter().find(|attr| {
            attr.name.local == "id" && attr.name.namespace.as_deref() == Some(namespace)
        })
    };
    let attr = match region {
        Region::Skip => None,
        Region::Lax => named(XMI_NS),
        Region::Closed => named(XMI_NS).or_else(|| named(EMF_XMI_NS)),
    }?;
    let raw = attr.value.as_str();
    if raw.is_empty() {
        return None;
    }
    let trimmed = raw.trim_matches(is_xml_space);
    Some(if is_ncname(trimmed) { trimmed } else { raw })
}

/// The content of the element whose start precedes `rest`, and what follows its end: the
/// events up to its matching end, and those after it. With no matching end, all of `rest`.
fn content_of(rest: &[Event]) -> (&[Event], &[Event]) {
    let mut depth = 0_usize;
    for (at, event) in rest.iter().enumerate() {
        match event {
            Event::Start { .. } => depth = depth.saturating_add(1),
            Event::End if depth == 0 => {
                let content = rest.get(..at).unwrap_or_default();
                let after = rest.get(at.saturating_add(1)..).unwrap_or_default();
                return (content, after);
            }
            Event::End => depth = depth.saturating_sub(1),
            Event::Text(_) => {}
        }
    }
    (rest, &[])
}

/// One child a read kept: an element, or text.
///
/// From [`SacmElement::preserved_children`] and [`PreservedElement::children`].
///
/// # Examples
///
/// ```
/// use sacm::model::PreservedChild;
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor" xmi:id="p">
///   <name content="P"/>
///   <v:note>See <v:em>this</v:em></v:note>
/// </sacm:ArgumentPackage>"#;
/// let document = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let note = document.preserved_elements().next().expect("p keeps v:note");
/// for child in note.children() {
///     match child {
///         PreservedChild::Text(text) => assert_eq!(text, "See "),
///         PreservedChild::Element(element) => assert_eq!(element.local_name(), "em"),
///         _ => {}
///     }
/// }
/// # Ok::<(), xmi::ReadError>(())
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum PreservedChild<'a> {
    /// An element, with everything inside it.
    Element(PreservedElement<'a>),
    /// Text. Under a SACM element: trimmed of XML white space, adjacent pieces joined with
    /// LF. Inside a kept element: exactly as read, white space included.
    Text(&'a str),
}

/// The iterator of [`PreservedElement::children`].
struct Children<'a> {
    holder: Option<SacmElement<'a>>,
    /// The content not yet given.
    rest: &'a [Event],
    /// Where the children stand.
    scope: Scope,
    /// The bindings around the children.
    outer: Option<Arc<Declared<'a>>>,
}

impl<'a> Iterator for Children<'a> {
    type Item = PreservedChild<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (first, rest) = self.rest.split_first()?;
            match first {
                Event::Text(text) => {
                    self.rest = rest;
                    return Some(PreservedChild::Text(text));
                }
                Event::Start { .. } => {
                    let (content, after) = content_of(rest);
                    self.rest = after;
                    return PreservedElement::at(
                        self.holder,
                        first,
                        content,
                        self.scope,
                        self.outer.clone(),
                    )
                    .map(PreservedChild::Element);
                }
                // No end stands at the top of a content slice; skipped if one did.
                Event::End => self.rest = rest,
            }
        }
    }
}

/// The attributes `preserved` holds, in input order.
pub(crate) fn attributes_of(
    preserved: Option<&Preserved>,
) -> impl Iterator<Item = PreservedAttribute<'_>> {
    preserved
        .into_iter()
        .flat_map(|preserved| preserved.attributes.iter().map(PreservedAttribute::of))
}

/// The children `preserved`, held by `holder`, holds, in held order: each element kept
/// whole, and each piece of text. A fragment whose first event is no start tag is skipped.
pub(crate) fn children_of<'a>(
    holder: Option<SacmElement<'a>>,
    preserved: Option<&'a Preserved>,
) -> impl Iterator<Item = PreservedChild<'a>> + use<'a> {
    preserved
        .into_iter()
        .flat_map(|preserved| preserved.children.iter())
        .filter_map(move |placed| match &placed.item {
            Item::Text(text) => Some(PreservedChild::Text(text)),
            Item::Element(fragment) => {
                PreservedElement::top(holder, fragment).map(PreservedChild::Element)
            }
        })
}

/// The elements kept whole among the children `preserved`, held by `holder`, holds.
pub(crate) fn elements_of<'a>(
    holder: Option<SacmElement<'a>>,
    preserved: Option<&'a Preserved>,
) -> impl Iterator<Item = PreservedElement<'a>> + use<'a> {
    children_of(holder, preserved).filter_map(|child| match child {
        PreservedChild::Element(element) => Some(element),
        PreservedChild::Text(_) => None,
    })
}

/// The kept element, at any depth among the children `preserved`, held by `holder`, holds,
/// whose [`id`](PreservedElement::id) is `id`.
///
/// One pass over each fragment's events, with a stack as deep as the fragment of where each
/// open element's children stand and the bindings around them; the element found is then
/// viewed with one more pass over its own content.
pub(crate) fn find<'a>(
    holder: Option<SacmElement<'a>>,
    preserved: &'a Preserved,
    id: &str,
) -> Option<PreservedElement<'a>> {
    for placed in &preserved.children {
        let Item::Element(fragment) = &placed.item else {
            continue;
        };
        if !matches!(fragment.events.first(), Some(Event::Start { .. })) {
            continue;
        }
        let mut open: Vec<(Scope, Option<Arc<Declared<'a>>>)> = Vec::new();
        let mut events = fragment.events.as_slice();
        while let Some((event, rest)) = events.split_first() {
            events = rest;
            match event {
                Event::Start {
                    name,
                    namespaces,
                    attributes,
                } => {
                    let (scope, outer) = open.last().cloned().unwrap_or_default();
                    let (region, below) = scope.enter(
                        name.namespace.as_deref(),
                        &name.local,
                        matches!(name.namespace.as_deref(), Some(XMI_NS | EMF_XMI_NS)),
                    );
                    if id_in(region, attributes) == Some(id) {
                        let (content, _) = content_of(rest);
                        return PreservedElement::at(holder, event, content, scope, outer);
                    }
                    let inner = if namespaces.is_empty() {
                        outer
                    } else {
                        Some(Arc::new(Declared { namespaces, outer }))
                    };
                    open.push((below, inner));
                }
                Event::End => {
                    open.pop();
                }
                Event::Text(_) => {}
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{PreservedChild, PreservedElement};
    use crate::model::Document;
    use crate::xmi::{self, Mode, ReadOptions};

    /// The document `body`, the content of a package `p` that binds `p`, `v`, `emf` and
    /// `xsi`, read tolerantly.
    fn read(body: &str) -> Document {
        let input = format!(
            "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
             xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
             xmlns:emf=\"http://www.omg.org/XMI\" \
             xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
             xmlns:p=\"urn:p\" xmlns:v=\"urn:v\" xmi:id=\"p0\"><name content=\"P\"/>{body}\
             </sacm:ArgumentPackage>"
        );
        xmi::read(
            input.as_bytes(),
            &ReadOptions::default().with_mode(Mode::Tolerant),
        )
        .expect("the test input reads")
        .into_document()
    }

    /// Every kept element of `doc`, at any depth, in pre-order, through `children`.
    fn every(doc: &Document) -> Vec<PreservedElement<'_>> {
        let mut found = Vec::new();
        let mut pending: Vec<PreservedElement<'_>> = doc.preserved_elements().collect();
        pending.reverse();
        while let Some(element) = pending.pop() {
            let mut inner: Vec<PreservedElement<'_>> = element
                .children()
                .filter_map(|child| match child {
                    PreservedChild::Element(element) => Some(element),
                    PreservedChild::Text(_) => None,
                })
                .collect();
            inner.reverse();
            pending.extend(inner);
            found.push(element);
        }
        found
    }

    /// The class of the kept element `id` of `doc`, as found by `preserved_element`.
    fn class_of(doc: &Document, id: &str) -> Option<(String, String)> {
        doc.preserved_element(id)
            .unwrap_or_else(|| panic!("{id} is kept"))
            .class()
            .map(|class| (class.namespace().to_owned(), class.name().to_owned()))
    }

    fn class(namespace: &str, name: &str) -> (String, String) {
        (namespace.to_owned(), name.to_owned())
    }

    #[test]
    fn emf_s_type_counts_outside_open_content_after_xmi_s_and_before_xsi_s() {
        let doc = read(
            "<v:a emf:type=\"p:A\" xmi:id=\"u1\"/>\
             <v:b xmi:type=\"p:X\" emf:type=\"p:Y\" xmi:id=\"u2\"/>\
             <v:c emf:type=\"p:Y\" xsi:type=\"p:Z\" xmi:id=\"u3\"/>\
             <v:g><xmi:Extension><v:d emf:type=\"p:A\" xsi:type=\"p:B\" xmi:id=\"u4\"/>\
             </xmi:Extension></v:g>",
        );
        assert_eq!(class_of(&doc, "u1"), Some(class("urn:p", "A")));
        assert_eq!(class_of(&doc, "u2"), Some(class("urn:p", "X")));
        assert_eq!(class_of(&doc, "u3"), Some(class("urn:p", "Y")));
        assert_eq!(class_of(&doc, "u4"), Some(class("urn:p", "B")));
    }

    #[test]
    fn a_value_that_names_no_namespace_names_no_class() {
        let doc = read(
            "<v:w xmlns=\"urn:dflt\" xmi:id=\"w\">\
             <v:e xmlns=\"\" xmi:type=\"Bare\" xmi:id=\"u5\"/>\
             <v:f xmi:type=\"Bare\" xmi:id=\"u6\"/>\
             <v:h xmi:type=\"xml:Foo\" xmi:id=\"u7\"/>\
             <v:i xmi:type=\":Foo\" xmi:id=\"u8\"/>\
             <v:j xmi:type=\"p:\" xmi:id=\"u9\"/>\
             <v:k xmi:type=\"xmi:Extension\" xmi:id=\"u10\"/>\
             </v:w>",
        );
        assert_eq!(class_of(&doc, "u5"), None, "undeclared default namespace");
        assert_eq!(class_of(&doc, "u6"), Some(class("urn:dflt", "Bare")));
        assert_eq!(class_of(&doc, "u7"), None, "the xml prefix");
        assert_eq!(class_of(&doc, "u8"), None, "an empty prefix");
        assert_eq!(class_of(&doc, "u9"), None, "an empty name");
        assert_eq!(
            class_of(&doc, "u10"),
            Some(class("http://www.omg.org/spec/XMI/20131001", "Extension")),
            "xmi, bound by the document"
        );
    }

    #[test]
    fn an_id_is_held_trimmed_as_the_id_space_holds_it() {
        let doc = read("<v:t xmi:id=\" t1 \"/>");
        assert!(doc.is_id_in_use("t1"));
        let found = doc.preserved_element("t1").expect("t1 is kept");
        assert_eq!(found.id(), Some("t1"));
    }

    #[test]
    fn the_lookup_gives_the_view_the_walk_gives() {
        let doc = read(
            "<v:w xmlns:q=\"urn:q1\" xmi:id=\"w\"><v:x xsi:type=\"q:T\" xmi:id=\"x\">\
             <v:y xmlns:q=\"urn:q2\"><v:z xsi:type=\"q:T\" xmi:id=\"z\"/></v:y>\
             <v:g><xmi:Extension><v:k emf:id=\"no\"/><v:m xmi:id=\"m\" xsi:type=\"q:T\"/>\
             </xmi:Extension></v:g>\
             <v:y2 xmlns:r=\"urn:r\"><v:z2 xsi:type=\"q:T\" xmi:id=\"z2\"/></v:y2></v:x></v:w>",
        );
        let walked = every(&doc);
        let ids: Vec<&str> = walked.iter().filter_map(PreservedElement::id).collect();
        assert_eq!(ids, ["w", "x", "z", "m", "z2"]);
        for element in &walked {
            let Some(id) = element.id() else { continue };
            let found = doc.preserved_element(id).expect("each id is found");
            assert_eq!(format!("{found:?}"), format!("{element:?}"));
            assert_eq!(found.class(), element.class(), "{id}");
            let inner = |of: &PreservedElement<'_>| {
                of.children()
                    .filter_map(|child| match child {
                        PreservedChild::Element(element) => {
                            Some(format!("{:?} {:?}", element.id(), element.class()))
                        }
                        PreservedChild::Text(_) => None,
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(inner(&found), inner(element), "{id}");
        }
        assert_eq!(class_of(&doc, "z"), Some(class("urn:q2", "T")));
        assert_eq!(class_of(&doc, "m"), Some(class("urn:q1", "T")));
        // Bound two declaring levels up: past y2's own `r`.
        assert_eq!(class_of(&doc, "z2"), Some(class("urn:q1", "T")));
        let z2 = walked
            .iter()
            .find(|element| element.id() == Some("z2"))
            .expect("z2 is walked");
        assert_eq!(
            z2.class().map(|class| (class.namespace(), class.name())),
            Some(("urn:q1", "T"))
        );
        assert!(doc.preserved_element("no").is_none());
    }
}
