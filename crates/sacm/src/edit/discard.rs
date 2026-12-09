//! The operation that discards an element's preserved content, and what it
//! reports it removed (LIB-EDIT-016, ADR 0033, ADR 0044 amendment 2).

use super::EditError;
use super::ReferenceDeletePolicy;
use super::delete::discard_removal;
use super::plan::{Discard, Plan};
use crate::model::{Document, ElementId, Event, Item, Preserved, Subclass};

/// Removes all of one element's preserved content (ADR 0033): its subclass, and the
/// attributes and children a read kept.
///
/// The element itself stays (kind, id, features, references, children, XMI metadata).
/// Ask first with [`preview`](fn@super::preview): its
/// [`Mutation::discarded`](super::Mutation::discarded) says what goes.
///
/// - **For.** A strict write refuses preserved content (SACM-XMI-006). Discarding it from
///   each element that holds some lets a strict write accept the document, unless the
///   document holds content outside its elements. Nothing is dropped unless asked for
///   (D-PRESERVE).
/// - **All or nothing per element.** Its subclass, every kept attribute and every kept
///   child, text included, go; the content of its parent and of its children stays.
/// - **Freed ids.** The `xmi:id`s inside the content leave the id space, so they no
///   longer block a create or id generation.
/// - **A reference to a freed id** goes to the [`ReferenceDeletePolicy`], as for a delete:
///   refuse (the default), scrub it, or delete the relationship that holds it. A crossing
///   reference goes to it too; an interface or binding it deletes for its bound must hold
///   only `UtilityElement`s.
/// - **Preserved references are not checked.** Only typed references and XMI metadata
///   are checked when an id is freed: a reference inside another element's preserved
///   content, such as `href="#n1"`, is kept, and resolves to whatever later takes the id.
/// - **The [`Mutation`](super::Mutation)** lists the element as changed, unless its
///   policy deletes it, with what the policy changes and deletes, as a delete lists them.
///   An element that holds no preserved content gives an empty mutation.
/// - **A strict read keeps some content too:** a value spelled as SACM 2.3 does not
///   spell it (SACM-XMI-013). It is SACM 2.3 a tolerant read reads. To keep it, read the
///   file tolerantly before discarding.
/// - **Refusals.** [`apply`](super::apply#discards) lists the checks, in order.
/// - **Cost.** The content, and the references to its ids; no walk of the document. Each
///   holder's ends are read once, however many of the ids it names (LIB-SEC-029).
///
/// # Examples
///
/// ```
/// use sacm::edit::{self, DiscardPreservedContent, Operation};
/// use sacm::model::ElementKind;
/// use sacm::xmi::{self, Mode, ReadOptions, WriteOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:p="urn:example:profile"
///     xmi:id="arguments">
///   <argumentElement xmi:type="p:Proposition" xmi:id="c1" status="open">
///     <name content="C1"/>
///   </argumentElement>
/// </sacm:ArgumentPackage>"#;
/// let options = ReadOptions::default()
///     .with_mode(Mode::Tolerant)
///     .with_subclass("urn:example:profile", "Proposition", ElementKind::Claim);
/// let mut doc = xmi::read(input, &options)?.into_document();
/// assert!(xmi::write(&doc, &WriteOptions::default()).is_err()); // strict refuses it
///
/// // See what goes, then discard it.
/// let discard = Operation::from(DiscardPreservedContent::new("c1"));
/// let preview = edit::preview(&doc, &discard)?;
/// let [content] = preview.mutation().discarded() else { panic!("one element's content") };
/// assert_eq!(content.subclass().map(|class| class.name()), Some("Proposition"));
/// assert_eq!(content.attributes()[0].name(), "status");
/// edit::apply_preview(&mut doc, &preview)?;
///
/// let c1 = doc.get("c1").expect("the element stays");
/// assert_eq!(c1.kind(), ElementKind::Claim);
/// assert!(!c1.has_preserved_content());
/// assert!(xmi::write(&doc, &WriteOptions::default()).is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct DiscardPreservedContent {
    element: ElementId,
    #[cfg_attr(feature = "serde", serde(default))]
    reference_policy: ReferenceDeletePolicy,
}

impl DiscardPreservedContent {
    /// Discards the preserved content of `element`, refusing it if a typed reference
    /// names an id the content frees ([`ReferenceDeletePolicy::RejectIfReferenced`]).
    #[must_use]
    pub fn new(element: impl Into<ElementId>) -> Self {
        Self {
            element: element.into(),
            reference_policy: ReferenceDeletePolicy::default(),
        }
    }

    /// Sets what happens to a typed reference to an id the content frees.
    #[must_use]
    pub fn with_reference_policy(mut self, policy: ReferenceDeletePolicy) -> Self {
        self.reference_policy = policy;
        self
    }

    /// The id of the element whose preserved content goes.
    #[must_use]
    pub fn element(&self) -> &ElementId {
        &self.element
    }

    /// What happens to a typed reference to an id the content frees.
    #[must_use]
    pub fn reference_policy(&self) -> ReferenceDeletePolicy {
        self.reference_policy
    }

    /// Runs every check of the operation but the named-id checks, which
    /// [`named::check`](super::named::check) runs on the plan, and returns
    /// what it removes.
    pub(super) fn plan<'o>(&'o self, document: &Document) -> Result<Plan<'o>, EditError> {
        // 1. The element is in the document.
        let Some(element) = document.get(&self.element) else {
            return Err(EditError::ElementNotFound {
                element: self.element.clone(),
            });
        };
        // An element without preserved content changes nothing, and nothing
        // else is checked.
        let Some(preserved) = element.preserved() else {
            return Ok(Plan::Unchanged);
        };
        // 2. and 3.
        let removal = discard_removal(document, element, self.reference_policy)?;
        Ok(Plan::Discard(Discard {
            element: &self.element,
            removal,
            content: DiscardedContent::of(&self.element, preserved),
        }))
    }
}

/// What a [`DiscardPreservedContent`] removed from one element.
///
/// - **From** [`Mutation::discarded`](super::Mutation::discarded): of a preview, what
///   would go; of an applied discard, what went.
/// - **As read.** Names by namespace URI and local name, not by prefix; values as XML
///   gave them after normalisation.
/// - **A summary, not the content.** A child element is reported by its name; what it
///   holds goes with it. To keep the content, keep a clone of the document.
///
/// # Examples
///
/// ```
/// use sacm::edit::{self, DiscardPreservedContent, Operation};
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor"
///     xmi:id="p" v:colour="red">
///   <name content="P"/>
///   <v:note>kept</v:note>
/// </sacm:ArgumentPackage>"#;
/// let doc = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let preview = edit::preview(&doc, &Operation::from(DiscardPreservedContent::new("p")))?;
/// let [content] = preview.mutation().discarded() else { panic!("one element's content") };
/// assert_eq!(content.element().as_str(), "p");
/// assert_eq!(content.subclass(), None);
/// assert_eq!((content.attributes().len(), content.children().len()), (1, 1));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct DiscardedContent {
    element: ElementId,
    #[cfg_attr(
        feature = "serde",
        serde(deserialize_with = "serde::Deserialize::deserialize")
    )]
    subclass: Option<ClassName>,
    attributes: Vec<DiscardedAttribute>,
    children: Vec<DiscardedChild>,
}

/// A class outside SACM 2.3, held by name: what [`Subclass`] borrows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
struct ClassName {
    namespace: String,
    name: String,
}

impl DiscardedContent {
    /// What discarding `preserved`, the content of `element`, removes.
    fn of(element: &ElementId, preserved: &Preserved) -> Self {
        let subclass = preserved.subclass.as_ref().map(|class| ClassName {
            namespace: class.namespace.clone().unwrap_or_default(),
            name: class.local.clone(),
        });
        let attributes = preserved
            .attributes
            .iter()
            .map(|attr| DiscardedAttribute {
                namespace: attr.name.namespace.clone(),
                name: attr.name.local.clone(),
                value: attr.value.clone(),
            })
            .collect();
        let children = preserved
            .children
            .iter()
            .filter_map(|placed| match &placed.item {
                Item::Text(text) => Some(DiscardedChild::Text { text: text.clone() }),
                Item::Element(fragment) => fragment.events.first().and_then(|event| match event {
                    Event::Start { name, .. } => Some(DiscardedChild::Element {
                        namespace: name.namespace.clone(),
                        name: name.local.clone(),
                    }),
                    _ => None,
                }),
            })
            .collect();
        Self {
            element: element.clone(),
            subclass,
            attributes,
            children,
        }
    }

    /// The id of the element the content was removed from.
    #[must_use]
    pub fn element(&self) -> &ElementId {
        &self.element
    }

    /// The class outside SACM 2.3 the element was read as an instance of, if it was read
    /// as a declared subclass of its kind.
    ///
    /// What [`SacmElement::subclass`](crate::model::SacmElement::subclass) gave before the
    /// discard.
    #[must_use]
    pub fn subclass(&self) -> Option<Subclass<'_>> {
        self.subclass
            .as_ref()
            .map(|class| Subclass::new(&class.namespace, &class.name))
    }

    /// The kept attributes, in input order.
    #[must_use]
    pub fn attributes(&self) -> &[DiscardedAttribute] {
        &self.attributes
    }

    /// The kept children, in the order the element held them.
    #[must_use]
    pub fn children(&self) -> &[DiscardedChild] {
        &self.children
    }
}

/// One kept attribute: namespace URI (`None` for none), local name, value as read.
///
/// # Examples
///
/// ```
/// use sacm::edit::{self, DiscardPreservedContent, Operation};
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor"
///     xmi:id="p" v:colour="red">
///   <name content="P"/>
///   <v:note>kept</v:note>
/// </sacm:ArgumentPackage>"#;
/// let doc = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let preview = edit::preview(&doc, &Operation::from(DiscardPreservedContent::new("p")))?;
/// let [content] = preview.mutation().discarded() else { panic!("one element's content") };
/// let colour = &content.attributes()[0];
/// assert_eq!(colour.namespace(), Some("urn:vendor"));
/// assert_eq!((colour.name(), colour.value()), ("colour", "red"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct DiscardedAttribute {
    #[cfg_attr(
        feature = "serde",
        serde(deserialize_with = "serde::Deserialize::deserialize")
    )]
    namespace: Option<String>,
    name: String,
    value: String,
}

impl DiscardedAttribute {
    /// The attribute's namespace URI, or `None` for an attribute in no namespace.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The attribute's local name, without a prefix.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The attribute's value, as read after XML normalisation.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// One kept child.
///
/// - **Non-exhaustive.** A `match` needs a wildcard arm, and each variant `..`.
///
/// # Examples
///
/// ```
/// use sacm::edit::{self, DiscardPreservedContent, DiscardedChild, Operation};
/// use sacm::xmi::{self, Mode, ReadOptions};
///
/// let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
///     xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor"
///     xmi:id="p" v:colour="red">
///   <name content="P"/>
///   <v:note>kept</v:note>
/// </sacm:ArgumentPackage>"#;
/// let doc = xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant))?.into_document();
/// let preview = edit::preview(&doc, &Operation::from(DiscardPreservedContent::new("p")))?;
/// let [content] = preview.mutation().discarded() else { panic!("one element's content") };
/// match &content.children()[0] {
///     DiscardedChild::Element { namespace, name, .. } => {
///         assert_eq!((namespace.as_deref(), name.as_str()), (Some("urn:vendor"), "note"));
///     }
///     other => panic!("not the element v:note: {other:?}"),
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "type", deny_unknown_fields)
)]
#[non_exhaustive]
pub enum DiscardedChild {
    /// A child element, with everything inside it.
    #[non_exhaustive]
    Element {
        /// Its namespace URI, or `None` for an element in no namespace.
        #[cfg_attr(
            feature = "serde",
            serde(deserialize_with = "serde::Deserialize::deserialize")
        )]
        namespace: Option<String>,
        /// Its local name, without a prefix.
        name: String,
    },
    /// Text in element-only content, trimmed of XML white space.
    #[non_exhaustive]
    Text {
        /// The text; adjacent pieces joined with LF.
        text: String,
    },
}
