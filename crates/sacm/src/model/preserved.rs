//! Preserved content: what an element read from XMI, or the document outside its
//! elements, holds as written instead of read.
//!
//! - **What it is.** Content that is not SACM 2.3 where it stands (LIB-COMPAT-003,
//!   ADR 0033) or, in tolerant mode, a construct a strict read refuses, such as a value
//!   that is no literal (ADR 0035).
//! - **XMI metadata is not preserved content.** `xmi:uuid` or an `xmi:Extension` is held
//!   in the same shape, apart from it. It conforms, so both saves write it back
//!   (SACM23-XMI-019, ADR 0042).
//! - **Only [`xmi::read`](crate::xmi::read) makes it.**
//! - **What the public API sees:**
//!   [`SacmElement::has_preserved_content`](super::SacmElement::has_preserved_content),
//!   [`Document::has_preserved_content`](super::Document::has_preserved_content), a
//!   strict write's refusal and a comparison's difference.
//! - **Held parsed, not as XML text.** So it compares exactly and can declare the
//!   namespaces it needs wherever it is written.
//! - **No recursion.** A fragment is a flat list of pre-order events, so cloning,
//!   comparing, dropping and writing one never recurses, however deep it is.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::href::is_xml_space;
use super::{ElementId, ReferenceEnd};

/// The pinned SACM 2.3 namespace (D-NS-PIN), which the writer binds to `sacm`.
pub(crate) const SACM_NS: &str = "http://www.omg.org/spec/SACM/20220301";

/// The XMI 2.5.1 namespace, of `xmi:uuid`, `xmi:label` and the XMI elements.
pub(crate) const XMI_NS: &str = "http://www.omg.org/spec/XMI/20131001";

/// The XMI namespace EMF writes (`ExtendedMetaData.XMI_URI`), which is no
/// XMI version's (XMI 2.5.1 §7.5.3): a tolerant read reads the XMI element
/// and the attributes `id`, `type`, `idref`, `version`, `uuid` and `label`
/// in it as XMI 2.5.1's (LIB-COMPAT-002, ADR 0044 D1).
pub(crate) const EMF_XMI_NS: &str = "http://www.omg.org/XMI";

/// The XML Schema instance namespace, of `xsi:type` and `xsi:nil`, which are
/// read but never written (ADR 0017 T1; SACM23-XMI-026).
pub(crate) const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Where an element stands towards the content XMI.xsd leaves open (ADR 0044
/// D1; ADR 0042 amendment 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Region {
    /// Content XMI.xsd or the SACM schema types.
    #[default]
    Closed,
    /// Inside an `xmi:Extension` or `xmi:extension` (`processContents="lax"`):
    /// any name may stand there, and an `xmi:id` is an id.
    Lax,
    /// A Difference's `target`, its attributes and all it holds
    /// (`processContents="skip"`): nothing there is an id (SACM23-XMI-031).
    Skip,
}

/// Where an element's children stand.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Scope {
    /// The region of the children, unless a child starts a new one.
    region: Region,
    /// Whether the element is a Difference, whose unqualified `target` child
    /// is [`Region::Skip`].
    difference: bool,
}

impl Scope {
    /// The region of a child (`namespace`, `local`) of an element whose
    /// children stand in `self`, and the scope of that child's own children.
    ///
    /// - **`Skip`:** an unqualified `target` of a Difference, and everything
    ///   in it: a child stands where its parent's children do, and `Skip`
    ///   starts no other region.
    /// - **A Difference:** `xmi:Difference`, `xmi:difference`, `xmi:Add`,
    ///   `xmi:Replace` or `xmi:Delete`, or an unqualified `difference` or
    ///   `container` in one. Inside `Skip` it changes nothing.
    /// - **`Lax`:** the children of an Extension in `Closed` content. An
    ///   Extension counts when `extension_namespace` says its namespace is
    ///   an XMI one.
    pub(crate) fn enter(
        self,
        namespace: Option<&str>,
        local: &str,
        extension_namespace: bool,
    ) -> (Region, Self) {
        let unqualified = namespace.is_none_or(str::is_empty);
        let region = if unqualified && self.difference && local == "target" {
            Region::Skip
        } else {
            self.region
        };
        let difference = (namespace == Some(XMI_NS)
            && matches!(
                local,
                "Difference" | "difference" | "Add" | "Replace" | "Delete"
            ))
            || (unqualified && self.difference && matches!(local, "difference" | "container"));
        let children = if region == Region::Closed
            && extension_namespace
            && matches!(local, "extension" | "Extension")
        {
            Region::Lax
        } else {
            region
        };
        (
            region,
            Self {
                region: children,
                difference,
            },
        )
    }
}

/// The XMI.xsd type of an element of XMI metadata, which says which of its
/// attributes are `IDREF` or `IDREFS` and which of its children are walked.
/// The one table the strict save's check (SACM23-XMI-019), the edits'
/// checks (LIB-EDIT-026) and the ids generated ids skip (LIB-COMPAT-026)
/// read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetadataType {
    /// `documentation` or `Documentation`.
    Documentation,
    /// `extension` or `Extension`.
    Extension,
    /// `difference`, `Difference` or `Delete`.
    Difference,
    /// `Add`.
    Add,
    /// `Replace`.
    Replace,
}

impl MetadataType {
    /// Every metadata type, in declaration order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Documentation,
        Self::Extension,
        Self::Difference,
        Self::Add,
        Self::Replace,
    ];

    /// The type of the XMI element `name`, if it is one of XMI.xsd's.
    pub(crate) fn of_xmi(name: &QName) -> Option<Self> {
        if name.namespace.as_deref() != Some(XMI_NS) {
            return None;
        }
        match name.local.as_str() {
            "documentation" | "Documentation" => Some(Self::Documentation),
            "extension" | "Extension" => Some(Self::Extension),
            "difference" | "Difference" | "Delete" => Some(Self::Difference),
            "Add" => Some(Self::Add),
            "Replace" => Some(Self::Replace),
            _ => None,
        }
    }

    /// The type of the child `name` of an element of this type, if it is
    /// walked: an `xmi:Extension` in a Documentation or a Difference, an XMI
    /// element in an Extension, and an unqualified `difference` or
    /// `container` in a Difference. A Difference's `target` never is.
    pub(crate) fn child(self, name: &QName) -> Option<Self> {
        let is_extension = name.namespace.as_deref() == Some(XMI_NS) && name.local == "Extension";
        match self {
            Self::Documentation => is_extension.then_some(Self::Extension),
            Self::Extension => Self::of_xmi(name),
            Self::Difference | Self::Add | Self::Replace => {
                if is_extension {
                    Some(Self::Extension)
                } else if name.namespace.is_none()
                    && matches!(name.local.as_str(), "difference" | "container")
                {
                    Some(Self::Difference)
                } else {
                    None
                }
            }
        }
    }

    /// The attributes in no namespace that XMI.xsd types `IDREFS` on this
    /// type: `target` and `container` on a Difference, with `addition` on an
    /// Add and `replacement` on a Replace.
    pub(crate) const fn unqualified_idrefs(self) -> &'static [&'static str] {
        match self {
            Self::Documentation | Self::Extension => &[],
            Self::Difference => &["target", "container"],
            Self::Add => &["target", "container", "addition"],
            Self::Replace => &["target", "container", "replacement"],
        }
    }

    /// Whether `attr` of an element of this type is an `IDREF` or `IDREFS`
    /// attribute of XMI.xsd: `xmi:idref` (XMI 2.5.1's namespace) on each,
    /// and the [`unqualified_idrefs`](Self::unqualified_idrefs) of the type.
    pub(crate) fn is_reference(self, attr: &Attr) -> bool {
        match attr.name.namespace.as_deref() {
            Some(XMI_NS) => attr.name.local == "idref",
            Some(_) => false,
            None => self
                .unqualified_idrefs()
                .contains(&attr.name.local.as_str()),
        }
    }
}

/// Whether `local`, the name of an attribute in no namespace, is typed
/// `IDREFS` on some metadata type ([`MetadataType::unqualified_idrefs`]), so
/// that generated ids skip its tokens (LIB-COMPAT-026).
pub(crate) fn is_metadata_idref_name(local: &str) -> bool {
    MetadataType::ALL
        .iter()
        .any(|kind| kind.unqualified_idrefs().contains(&local))
}

/// Whether the tokens of an attribute in no namespace named `local` are ids a
/// reference may name: it is named after a reference end, or typed `IDREFS`
/// on some XMI metadata type ([`is_metadata_idref_name`]). The reader counts
/// them, and [`Preserved::remove_unqualified`] releases them, by this one
/// predicate, so the two cannot drift (LIB-COMPAT-026).
pub(crate) fn names_reference_tokens(local: &str) -> bool {
    ReferenceEnd::ALL.iter().any(|end| end.name() == local) || is_metadata_idref_name(local)
}

/// The preserved content of one element, its holder, or of the document
/// outside its elements: attributes after the typed ones (for the document,
/// on `xmi:XMI`), in input order, and children placed among its typed
/// children (for the document, among the roots), and, for an element read
/// as a declared subclass of its kind, that class (LIB-COMPAT-017).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Preserved {
    /// The class outside SACM 2.3 that a tolerant read read the holder as a
    /// subclass of its kind (LIB-COMPAT-017); the binding of its prefix is
    /// in `namespaces` unless the writer binds it. Its namespace and its
    /// prefix are always `Some`.
    pub(crate) subclass: Option<QName>,
    /// The namespace bindings the holder's start tag declares for
    /// `attributes` and `subclass`: each prefix they use, and the prefix a
    /// kept type attribute's value names (LIB-COMPAT-019), other than `xml`,
    /// and `sacm` and `xmi` bound to the SACM 2.3 and XMI 2.5.1 namespaces,
    /// which the document element declares. Sorted by prefix.
    pub(crate) namespaces: Vec<(String, String)>,
    /// The attributes, in input order.
    pub(crate) attributes: Vec<Attr>,
    /// The children, in input order.
    pub(crate) children: Vec<Placed>,
    /// Derived from the rest: the `xmi:id` value of every element of the
    /// fragments, which stays in the document's id space.
    pub(crate) ids: Vec<ElementId>,
    /// Derived from the rest: every id an `xmi:idref`, an `href="#id"`, an
    /// attribute named after a reference end or an attribute XMI.xsd types
    /// `IDREFS` on some XMI metadata type (`target`, `container`, `addition`,
    /// `replacement`) may name, so that no id is generated that it would
    /// then resolve to.
    pub(crate) references: Vec<ElementId>,
}

/// A preserved child, with its place among the holder's typed children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    /// Written before the typed child at this index of the holder's
    /// children; at the number of typed children, after the last.
    pub(crate) index: usize,
    /// The child.
    pub(crate) item: Item,
}

/// A preserved child: text or an element with its subtree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    /// Text in element-only content, trimmed of XML white space; adjacent
    /// pieces joined with LF.
    Text(String),
    /// An element with its subtree.
    Element(Fragment),
}

/// An element with its subtree, as pre-order events: a `Start`, its
/// content, and the matching `End`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fragment {
    /// The events, in document order.
    pub(crate) events: Vec<Event>,
}

/// One event of a [`Fragment`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A start tag.
    Start {
        /// The element's name.
        name: QName,
        /// The namespace bindings it declares, the default one (`None`) first, then by prefix.
        ///
        /// The outermost element declares every binding in scope where it is written, other
        /// than `xml` and `sacm` and `xmi` bound to SACM 2.3 and XMI 2.5.1: those in scope
        /// where it was read, and those the start tags around it declare for kept content
        /// (LIB-COMPAT-022).
        namespaces: Vec<(Option<String>, String)>,
        /// Its attributes, in input order.
        attributes: Vec<Attr>,
    },
    /// Character data, exactly as XML gives it; adjacent pieces joined.
    Text(String),
    /// The end tag of the innermost open element.
    End,
}

/// A name as written: its namespace URI, its prefix and its local part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QName {
    /// The namespace URI; `None` for no namespace.
    pub(crate) namespace: Option<String>,
    /// The prefix written; `None` for none.
    pub(crate) prefix: Option<String>,
    /// The local part.
    pub(crate) local: String,
}

/// An attribute: its name and its value after XML normalisation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Attr {
    /// The attribute's name.
    pub(crate) name: QName,
    /// Its value.
    pub(crate) value: String,
}

impl Preserved {
    /// Whether it holds nothing: no subclass, no attribute and no child.
    pub(crate) fn is_empty(&self) -> bool {
        self.subclass.is_none() && self.attributes.is_empty() && self.children.is_empty()
    }

    /// Whether it holds an attribute `local` in no namespace.
    pub(crate) fn has_unqualified(&self, local: &str) -> bool {
        self.attributes
            .iter()
            .any(|attr| attr.name.namespace.is_none() && attr.name.local == local)
    }

    /// Removes the attribute `local` in no namespace, if it holds one, and
    /// returns the ids it named as a reference, each once per time
    /// [`references`](Self::references) counted it, which it no longer
    /// counts.
    ///
    /// An edit that sets the property of that name removes it: a reference
    /// end, which the reader keeps as an attribute when it holds no id, or a
    /// single-valued end given two ids in a tolerant read (`target="c2
    /// c3"`), or a flag or `assertionDeclaration` whose value is no literal
    /// (ADR 0033, ADR 0035).
    pub(crate) fn remove_unqualified(&mut self, local: &str) -> Vec<ElementId> {
        let names_ids = names_reference_tokens(local);
        let mut tokens = Vec::new();
        self.attributes.retain(|attr| {
            let removed = attr.name.namespace.is_none() && attr.name.local == local;
            if removed && names_ids {
                tokens.extend(
                    attr.value
                        .split([' ', '\t', '\n', '\r'])
                        .filter(|token| !token.is_empty())
                        .map(ElementId::new),
                );
            }
            !removed
        });
        if tokens.is_empty() {
            return tokens;
        }
        // One pass over the tokens and one over `references`, however many
        // there are (LIB-SEC-013). Per id: the tokens still to match, and the
        // occurrences dropped for them.
        let mut counts: HashMap<&str, (usize, usize)> = HashMap::with_capacity(tokens.len());
        for id in &tokens {
            let (wanted, _) = counts.entry(id.as_str()).or_default();
            *wanted = wanted.saturating_add(1);
        }
        // Of each id, as many of the first occurrences go as tokens name it.
        self.references
            .retain(|held| match counts.get_mut(held.as_str()) {
                Some((wanted, dropped)) if *wanted > 0 => {
                    *wanted -= 1;
                    *dropped = dropped.saturating_add(1);
                    false
                }
                _ => true,
            });
        // Released: of each id, as many of its first tokens as occurrences
        // went, in token order.
        let released: Vec<bool> = tokens
            .iter()
            .map(|id| match counts.get_mut(id.as_str()) {
                Some((_, dropped)) if *dropped > 0 => {
                    *dropped -= 1;
                    true
                }
                _ => false,
            })
            .collect();
        let mut released = released.into_iter();
        tokens.retain(|_| released.next().unwrap_or(false));
        tokens
    }

    /// The value of the attribute `local` in the XMI namespace, if it holds
    /// one: `uuid` or `label` of XMI metadata (SACM23-XMI-019).
    pub(crate) fn xmi_attribute(&self, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attr| attr.name.namespace.as_deref() == Some(XMI_NS) && attr.name.local == local)
            .map(|attr| attr.value.as_str())
    }

    /// The type attribute it keeps that only a root can carry, if any: the
    /// first, in input order, that is `type` in XMI 2.5.1's namespace or
    /// `xsi:type` (LIB-COMPAT-019, D-ROOT-NAME). On a child a type attribute
    /// gives the class (XMI 2.5.1 §9.5.2 rule 2g), so an element holding one
    /// cannot be made a child.
    pub(crate) fn kept_type(&self) -> Option<&Attr> {
        self.attributes.iter().find(|attr| attr.is_root_only_type())
    }

    /// Whether the holder must be written with its own `xmi:type`: it keeps
    /// a `type` in EMF's XMI namespace or an `xsi:type` (only a root keeps
    /// one), and none in XMI 2.5.1's. A read of what is written then reads
    /// that `xmi:type` and keeps the other again, so the kept one is never
    /// read as the holder's type, nor as a declared subclass (LIB-COMPAT-019,
    /// ADR 0044 amendment 1).
    pub(crate) fn needs_written_type(&self) -> bool {
        let keeps_type_in = |namespace: &str| {
            self.attributes.iter().any(|attr| {
                attr.name.local == "type" && attr.name.namespace.as_deref() == Some(namespace)
            })
        };
        (keeps_type_in(EMF_XMI_NS) || keeps_type_in(XSI_NS)) && !keeps_type_in(XMI_NS)
    }

    /// A copy without its `xmi:uuid`, or `None` if nothing else is left: what
    /// a copy of an element keeps of its XMI metadata (XMI 2.5.1 §7.6.1:
    /// elements with one `xmi:uuid` "are all deemed to reference the same MOF
    /// element"; ADR 0042). A `uuid` holds no id and names none, so the derived fields stay
    /// right. A binding only the `uuid` used goes with it: the copy keeps the bindings its
    /// subclass and its other attributes use (LIB-COMPAT-023).
    pub(crate) fn without_uuid(&self) -> Option<Box<Self>> {
        let mut copy = self.clone();
        copy.attributes.retain(|attr| {
            !(attr.name.namespace.as_deref() == Some(XMI_NS) && attr.name.local == "uuid")
        });
        let used: Vec<bool> = copy
            .namespaces
            .iter()
            .map(|(prefix, _)| copy.uses_prefix(prefix))
            .collect();
        let mut used = used.into_iter();
        copy.namespaces.retain(|_| used.next().unwrap_or(true));
        (!copy.is_empty()).then(|| Box::new(copy))
    }

    /// Whether its start tag needs a binding of `prefix`: its subclass's prefix, the prefix
    /// of an attribute's name, or the prefix a type attribute's value names (`type` in XMI
    /// 2.5.1's or EMF's XMI namespace, or `xsi:type`; LIB-COMPAT-019), before the first
    /// `:` of the value trimmed of XML white space.
    fn uses_prefix(&self, prefix: &str) -> bool {
        let named = |name: &QName| name.prefix.as_deref() == Some(prefix);
        self.subclass.as_ref().is_some_and(named)
            || self.attributes.iter().any(|attr| {
                named(&attr.name)
                    || (attr.name.local == "type"
                        && matches!(
                            attr.name.namespace.as_deref(),
                            Some(XMI_NS | EMF_XMI_NS | XSI_NS)
                        )
                        && attr
                            .value
                            .trim_matches(is_xml_space)
                            .split_once(':')
                            .is_some_and(|(value_prefix, _)| value_prefix == prefix))
            })
    }

    /// Whether a fragment among its children lacks a binding of `scope`, those in scope
    /// where they are written ([`Fragment::lacks_scope`], LIB-COMPAT-023).
    pub(crate) fn lacks_scope(&self, scope: &[(String, String)]) -> bool {
        self.children.iter().any(|placed| match &placed.item {
            Item::Element(fragment) => fragment.lacks_scope(scope),
            Item::Text(_) => false,
        })
    }

    /// Completes each fragment among its children with `scope`, those in scope where they
    /// are written ([`Fragment::complete_scope`]), and returns whether one gained a binding
    /// (LIB-COMPAT-023).
    pub(crate) fn complete_scope(&mut self, scope: &[(String, String)]) -> bool {
        let mut changed = false;
        for placed in &mut self.children {
            if let Item::Element(fragment) = &mut placed.item {
                changed |= !fragment.complete_scope(scope).is_empty();
            }
        }
        changed
    }

    /// The number of preserved child elements: text and attributes do not
    /// count (the maintainer, 2026-11-15).
    pub(crate) fn element_count(&self) -> usize {
        self.children
            .iter()
            .filter(|placed| matches!(placed.item, Item::Element(_)))
            .count()
    }

    /// Whether a child is placed after the typed child at `index`: whether
    /// removing or inserting a typed child there moves it.
    pub(crate) fn places_after(&self, index: usize) -> bool {
        self.children.iter().any(|placed| placed.index > index)
    }

    /// Places the children again after a typed child is inserted at `index`
    /// of their holder's children (ADR 0036 D1): each child placed after the
    /// typed child it followed, so an index above `index` rises by one, and
    /// one at `index` stays in front of the new child.
    pub(crate) fn make_room(&mut self, index: usize) {
        for placed in &mut self.children {
            if placed.index > index {
                placed.index = placed.index.saturating_add(1);
            }
        }
    }

    /// Places the children again after the typed children of their holder
    /// changed from `before` to those of `before` that `kept` says survive:
    /// each index becomes the number of surviving typed children before it,
    /// and text that is now next to text at the same place is joined with LF,
    /// as a read of the written output would join it.
    pub(crate) fn shift(&mut self, kept: &[bool]) {
        let mut survivors = Vec::with_capacity(kept.len().saturating_add(1));
        let mut count = 0_usize;
        survivors.push(0);
        for &alive in kept {
            if alive {
                count = count.saturating_add(1);
            }
            survivors.push(count);
        }
        let children = std::mem::take(&mut self.children);
        for mut placed in children {
            placed.index = survivors.get(placed.index).copied().unwrap_or(count);
            if let (
                Item::Text(text),
                Some(Placed {
                    index,
                    item: Item::Text(last),
                }),
            ) = (&placed.item, self.children.last_mut())
            {
                if *index == placed.index {
                    last.push('\n');
                    last.push_str(text);
                    continue;
                }
            }
            self.children.push(placed);
        }
    }
}

/// The namespace bindings the start tag of a holder declares for its XMI
/// metadata `metadata` and its preserved content `preserved`: those both
/// need, sorted by prefix, once per prefix, the first by URI where two
/// share one. The writer declares exactly these, and the reader completes
/// the fragments written inside the holder with them (LIB-COMPAT-022).
pub(crate) fn declared_bindings<'p>(
    metadata: Option<&'p Preserved>,
    preserved: Option<&'p Preserved>,
) -> Vec<&'p (String, String)> {
    let mut bindings: Vec<&(String, String)> = metadata
        .into_iter()
        .chain(preserved)
        .flat_map(|kept| &kept.namespaces)
        .collect();
    bindings.sort();
    bindings.dedup_by(|later, earlier| later.0 == earlier.0);
    bindings
}

/// Namespace bindings in scope for kept content where content is written: those the start
/// tags around it declare for XMI metadata and preserved content ([`declared_bindings`]),
/// one per prefix, the innermost, sorted by prefix. Shared, so that the children of an
/// element do not copy it (LIB-COMPAT-022, LIB-COMPAT-023).
pub(crate) type Bindings = Rc<[(String, String)]>;

/// Whether laying `declared` over `outer` changes it: `declared` binds a prefix that
/// `outer` does not bind, or binds one to another URI. Both are sorted by prefix, one per
/// prefix.
pub(crate) fn changes_scope(outer: &[(String, String)], declared: &[&(String, String)]) -> bool {
    declared.iter().any(|(prefix, uri)| {
        outer
            .binary_search_by(|(held, _)| held.cmp(prefix))
            .ok()
            .and_then(|index| outer.get(index))
            .is_none_or(|(_, held)| held != uri)
    })
}

/// `outer` with the bindings `declared` laid over it, innermost wins: each of `declared`,
/// and each of `outer` whose prefix `declared` does not bind, sorted by prefix. Both are
/// sorted by prefix, one per prefix: the scope of the content of an element whose start
/// tag declares `declared` for kept content ([`declared_bindings`]), written where
/// `outer` is in scope (LIB-COMPAT-022, LIB-COMPAT-023).
pub(crate) fn overlay(
    outer: &[(String, String)],
    declared: &[&(String, String)],
) -> Vec<(String, String)> {
    let mut merged: Vec<(String, String)> = Vec::with_capacity(outer.len() + declared.len());
    let mut outer = outer.iter().peekable();
    for &binding in declared {
        while let Some(held) = outer.next_if(|(held, _)| *held < binding.0) {
            merged.push(held.clone());
        }
        // The outer binding of the same prefix is shadowed.
        let _ = outer.next_if(|(held, _)| *held == binding.0);
        merged.push(binding.clone());
    }
    merged.extend(outer.cloned());
    merged
}

/// [`overlay`], borrowing `outer` when `declared` does not change it
/// ([`changes_scope`]), so that an element that declares nothing new copies no scope.
pub(crate) fn scope_with<'s>(
    outer: &'s [(String, String)],
    declared: &[&(String, String)],
) -> Cow<'s, [(String, String)]> {
    if changes_scope(outer, declared) {
        Cow::Owned(overlay(outer, declared))
    } else {
        Cow::Borrowed(outer)
    }
}

impl Fragment {
    /// Whether its outermost element binds no prefix of `scope`, for some prefix: whether
    /// [`complete_scope`](Self::complete_scope) with `scope` adds a binding. `false` for a
    /// fragment whose first event is no start tag (LIB-COMPAT-023).
    pub(crate) fn lacks_scope(&self, scope: &[(String, String)]) -> bool {
        let Some(Event::Start { namespaces, .. }) = self.events.first() else {
            return false;
        };
        scope.iter().any(|(prefix, _)| {
            namespaces
                .binary_search_by(|(own, _)| own.as_deref().cmp(&Some(prefix.as_str())))
                .is_err()
        })
    }

    /// Completes the bindings its outermost element declares with `scope`,
    /// the bindings declared for kept content by the start tags written
    /// around it, innermost first: one per prefix. For each prefix of
    /// `scope` that the outermost element does not bind, it adds the first
    /// binding `scope` gives it, so that it declares every binding in scope
    /// where it is written, as a read of the written document records it
    /// (LIB-COMPAT-022, ADR 0033 amendment 3). A binding it has of its own
    /// for a prefix is kept, and its order stays the default first, then by
    /// prefix.
    ///
    /// Then each declaration of a prefix inside it that repeats the binding
    /// in scope at its parent where it is written is dropped, as a read of
    /// the written document drops it: `sacm` and `xmi` bound to SACM 2.3 and
    /// XMI 2.5.1, which the document element binds, and the outermost
    /// element's bindings, those added included ([`drop_repeated`](Self::drop_repeated)).
    ///
    /// Returns the bindings added, by prefix, for the caller to count
    /// against the read's size limit. A fragment whose first event is no
    /// start tag is left as it is, and nothing is added.
    pub(crate) fn complete_scope<'s>(
        &mut self,
        scope: &'s [(String, String)],
    ) -> Vec<&'s (String, String)> {
        let added = self.add_scope(scope);
        self.drop_repeated();
        added
    }

    /// The first half of [`complete_scope`](Self::complete_scope): adds to
    /// the outermost element each binding of `scope` whose prefix it does
    /// not bind, and returns those added.
    fn add_scope<'s>(&mut self, scope: &'s [(String, String)]) -> Vec<&'s (String, String)> {
        let Some(Event::Start { namespaces, .. }) = self.events.first_mut() else {
            return Vec::new();
        };
        // The outermost element's bindings are sorted by prefix, each prefix
        // once (no start tag declares one twice), so a search finds each.
        let mut added: Vec<&'s (String, String)> = scope
            .iter()
            .filter(|(prefix, _)| {
                namespaces
                    .binary_search_by(|(own, _)| own.as_deref().cmp(&Some(prefix.as_str())))
                    .is_err()
            })
            .collect();
        // A stable sort, so that of a prefix `scope` gives twice the first
        // stays.
        added.sort_by(|a, b| a.0.cmp(&b.0));
        added.dedup_by(|later, earlier| later.0 == earlier.0);
        namespaces.extend(
            added
                .iter()
                .map(|(prefix, uri)| (Some(prefix.clone()), uri.clone())),
        );
        namespaces.sort();
        added
    }

    /// Drops each declaration of a prefix by an element inside the fragment
    /// that binds it to the URI it has at that element's parent where the
    /// fragment is written: the scope there is `sacm` and `xmi` bound to
    /// SACM 2.3 and XMI 2.5.1, then the outermost element's own bindings of
    /// a prefix, then those of the elements inside. A read of the written
    /// fragment records only declarations that change the scope
    /// (`preserve::declared`), so this keeps it equal to that read. A
    /// default namespace declaration is left as it is.
    ///
    /// The walk is flat: a stack of URIs per prefix, and a frame per open
    /// element of the prefixes it pushed, so it never recurses.
    fn drop_repeated(&mut self) {
        let mut events = self.events.iter_mut();
        let Some(Event::Start { namespaces, .. }) = events.next() else {
            return;
        };
        // The URIs bound to each prefix, the innermost last.
        let mut bound: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (prefix, uri) in [("sacm", SACM_NS), ("xmi", XMI_NS)] {
            bound.insert(prefix.to_owned(), vec![uri.to_owned()]);
        }
        for (prefix, uri) in namespaces.iter() {
            if let Some(prefix) = prefix {
                bound.entry(prefix.clone()).or_default().push(uri.clone());
            }
        }
        // The prefixes each open element inside pushed, the innermost last.
        let mut open: Vec<Vec<String>> = Vec::new();
        for event in events {
            match event {
                Event::Start { namespaces, .. } => {
                    namespaces.retain(|(prefix, uri)| {
                        prefix.as_ref().is_none_or(|prefix| {
                            bound.get(prefix).and_then(|uris| uris.last()) != Some(uri)
                        })
                    });
                    let mut pushed = Vec::new();
                    for (prefix, uri) in namespaces.iter() {
                        if let Some(prefix) = prefix {
                            bound.entry(prefix.clone()).or_default().push(uri.clone());
                            pushed.push(prefix.clone());
                        }
                    }
                    open.push(pushed);
                }
                Event::End => {
                    // The outermost element's end has no frame.
                    for prefix in open.pop().unwrap_or_default() {
                        if let Some(uris) = bound.get_mut(&prefix) {
                            uris.pop();
                        }
                    }
                }
                Event::Text(_) => {}
            }
        }
    }
}

impl Attr {
    /// Whether it is a type attribute that only a root can carry: `type` in
    /// XMI 2.5.1's namespace or `xsi:type` (LIB-COMPAT-019, LIB-COMPAT-020,
    /// D-ROOT-NAME). On a child a type attribute gives the class (XMI 2.5.1
    /// §9.5.2 rule 2g); a `type` in EMF's XMI namespace is not one, as the
    /// holder is written with its own `xmi:type`.
    pub(crate) fn is_root_only_type(&self) -> bool {
        self.name.local == "type" && matches!(self.name.namespace.as_deref(), Some(XMI_NS | XSI_NS))
    }
}

impl QName {
    /// The name as written: `prefix:local`, or `local`.
    pub(crate) fn written(&self) -> String {
        match &self.prefix {
            Some(prefix) => format!("{prefix}:{}", self.local),
            None => self.local.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Attr, Event, Fragment, Item, Placed, Preserved, QName, Region, Scope, XMI_NS, XSI_NS,
        changes_scope, declared_bindings, overlay, scope_with,
    };
    use crate::model::ElementId;

    fn text(index: usize, text: &str) -> Placed {
        Placed {
            index,
            item: Item::Text(text.to_owned()),
        }
    }

    /// No bindings.
    const NONE: [&(String, String); 0] = [];

    /// A start tag `foo` declaring `namespaces`, then its end tag.
    fn empty_element(namespaces: &[(Option<&str>, &str)]) -> Fragment {
        Fragment {
            events: vec![
                Event::Start {
                    name: QName {
                        namespace: None,
                        prefix: None,
                        local: "foo".to_owned(),
                    },
                    namespaces: namespaces
                        .iter()
                        .map(|(prefix, uri)| (prefix.map(str::to_owned), (*uri).to_owned()))
                        .collect(),
                    attributes: Vec::new(),
                },
                Event::End,
            ],
        }
    }

    #[test]
    fn a_completed_scope_adds_each_prefix_the_fragment_does_not_bind_and_keeps_its_own() {
        let mut fragment = empty_element(&[(None, "urn:d"), (Some("b"), "urn:own")]);
        let scope: Vec<(String, String)> = [("a", "urn:a"), ("b", "urn:b"), ("c", "urn:c")]
            .iter()
            .map(|(prefix, uri)| ((*prefix).to_owned(), (*uri).to_owned()))
            .collect();
        let added: Vec<(String, String)> = fragment
            .complete_scope(&scope)
            .into_iter()
            .cloned()
            .collect();
        assert_eq!(
            added,
            [
                ("a".to_owned(), "urn:a".to_owned()),
                ("c".to_owned(), "urn:c".to_owned())
            ],
            "LIB-COMPAT-022: the bindings added"
        );
        assert_eq!(
            fragment,
            empty_element(&[
                (None, "urn:d"),
                (Some("a"), "urn:a"),
                (Some("b"), "urn:own"),
                (Some("c"), "urn:c"),
            ]),
            "LIB-COMPAT-022: the default first, then by prefix, its own b kept"
        );
        // Completed again, it has every prefix: nothing is added.
        assert_eq!(fragment.complete_scope(&scope), NONE);

        // Of a prefix given twice, the first binding is added.
        let mut fragment = empty_element(&[]);
        let twice = [
            ("v".to_owned(), "urn:first".to_owned()),
            ("v".to_owned(), "urn:second".to_owned()),
        ];
        assert_eq!(fragment.complete_scope(&twice).len(), 1);
        assert_eq!(fragment, empty_element(&[(Some("v"), "urn:first")]));

        // A fragment that starts with no start tag is left as it is.
        let mut text = Fragment {
            events: vec![Event::Text("t".to_owned())],
        };
        assert_eq!(text.complete_scope(&scope), NONE);
        assert_eq!(text.events, [Event::Text("t".to_owned())]);
    }

    /// The start tag of `local`, declaring `namespaces`.
    fn start(local: &str, namespaces: &[(Option<&str>, &str)]) -> Event {
        let Some(Event::Start {
            name, namespaces, ..
        }) = empty_element(namespaces).events.into_iter().next()
        else {
            unreachable!("empty_element starts with a start tag");
        };
        Event::Start {
            name: QName {
                local: local.to_owned(),
                ..name
            },
            namespaces,
            attributes: Vec::new(),
        }
    }

    #[test]
    fn a_completed_scope_drops_each_inner_declaration_its_parent_already_has() {
        // foo (v = urn:a) holds a (sacm, xmi and v repeated, w new, the
        // default kept), which holds b (v = urn:b), which holds c (v = urn:a
        // again: kept, b changed it); then d after a (w is no longer bound
        // there: kept; v = urn:a is: dropped).
        let sacm = "http://www.omg.org/spec/SACM/20220301";
        let mut fragment = Fragment {
            events: vec![
                start("foo", &[(Some("v"), "urn:a")]),
                start(
                    "a",
                    &[
                        (None, "urn:d"),
                        (Some("sacm"), sacm),
                        (Some("v"), "urn:a"),
                        (Some("w"), "urn:w"),
                        (Some("xmi"), XMI_NS),
                    ],
                ),
                start("b", &[(Some("v"), "urn:b"), (Some("w"), "urn:w")]),
                start("c", &[(Some("v"), "urn:a")]),
                Event::End,
                Event::End,
                Event::End,
                start("d", &[(Some("v"), "urn:a"), (Some("w"), "urn:w")]),
                Event::End,
                Event::End,
            ],
        };
        assert_eq!(fragment.complete_scope(&[]), NONE);
        assert_eq!(
            fragment.events,
            [
                start("foo", &[(Some("v"), "urn:a")]),
                start("a", &[(None, "urn:d"), (Some("w"), "urn:w")]),
                start("b", &[(Some("v"), "urn:b")]),
                start("c", &[(Some("v"), "urn:a")]),
                Event::End,
                Event::End,
                Event::End,
                start("d", &[(Some("w"), "urn:w")]),
                Event::End,
                Event::End,
            ],
            "LIB-COMPAT-022: the declarations inside that repeat their parent's scope"
        );

        // A binding the outermost element gains makes the same declaration
        // inside it repeated; its own binding of sacm makes a declaration of
        // SACM 2.3 inside it a change.
        let mut fragment = Fragment {
            events: vec![
                start("foo", &[(Some("sacm"), "urn:other")]),
                start("a", &[(Some("ns1"), "urn:x"), (Some("sacm"), sacm)]),
                Event::End,
                Event::End,
            ],
        };
        let scope = [("ns1".to_owned(), "urn:x".to_owned())];
        assert_eq!(fragment.complete_scope(&scope).len(), 1);
        assert_eq!(
            fragment.events,
            [
                start(
                    "foo",
                    &[(Some("ns1"), "urn:x"), (Some("sacm"), "urn:other")]
                ),
                start("a", &[(Some("sacm"), sacm)]),
                Event::End,
                Event::End,
            ],
            "LIB-COMPAT-022: the gained binding repeated inside is dropped"
        );
    }

    /// The bindings `pairs`, each `(prefix, uri)`.
    fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(prefix, uri)| ((*prefix).to_owned(), (*uri).to_owned()))
            .collect()
    }

    /// An attribute `prefix:local` in `namespace` with `value`.
    fn attr(namespace: &str, prefix: &str, local: &str, value: &str) -> Attr {
        Attr {
            name: QName {
                namespace: Some(namespace.to_owned()),
                prefix: Some(prefix.to_owned()),
                local: local.to_owned(),
            },
            value: value.to_owned(),
        }
    }

    #[test]
    fn an_overlay_lets_the_declared_binding_of_a_prefix_win_and_borrows_an_unchanged_scope() {
        let outer = pairs(&[("a", "1"), ("b", "1"), ("d", "1")]);
        let declared = pairs(&[("b", "2"), ("c", "2"), ("e", "2")]);
        let declared: Vec<&(String, String)> = declared.iter().collect();
        assert!(changes_scope(&outer, &declared));
        assert_eq!(
            overlay(&outer, &declared),
            pairs(&[("a", "1"), ("b", "2"), ("c", "2"), ("d", "1"), ("e", "2")]),
            "LIB-COMPAT-023: the declared bindings win, merged by prefix"
        );
        let same = pairs(&[("b", "1")]);
        let same: Vec<&(String, String)> = same.iter().collect();
        assert!(!changes_scope(&outer, &same));
        assert!(matches!(
            scope_with(&outer, &same),
            std::borrow::Cow::Borrowed(_)
        ));
        assert!(matches!(
            scope_with(&outer, &declared),
            std::borrow::Cow::Owned(_)
        ));
    }

    #[test]
    fn the_prefixes_a_holder_uses_are_its_subclass_its_attribute_names_and_its_type_values() {
        let held = Preserved {
            subclass: Some(QName {
                namespace: Some("urn:s".to_owned()),
                prefix: Some("s".to_owned()),
                local: "Proposition".to_owned(),
            }),
            attributes: vec![
                attr("urn:a", "a", "x", "z:Foo"),
                attr(XSI_NS, "xsi", "type", " t:Foo "),
                attr(XMI_NS, "x2", "type", "u"),
            ],
            ..Preserved::default()
        };
        for (prefix, used) in [
            ("s", true),
            ("a", true),
            ("xsi", true),
            ("t", true),
            ("x2", true),
            ("z", false),
            ("u", false),
        ] {
            assert_eq!(
                held.uses_prefix(prefix),
                used,
                "LIB-COMPAT-023: whether the holder uses {prefix}"
            );
        }
    }

    #[test]
    fn a_copy_without_its_uuid_keeps_only_the_bindings_its_other_attributes_use() {
        let held = Preserved {
            namespaces: pairs(&[("x2", XMI_NS), ("x3", XMI_NS)]),
            attributes: vec![
                attr(XMI_NS, "x2", "uuid", "u1"),
                attr(XMI_NS, "x3", "label", "l"),
            ],
            ..Preserved::default()
        };
        let copy = held.without_uuid();
        assert_eq!(
            copy.as_deref().map(|copy| copy.namespaces.clone()),
            Some(pairs(&[("x3", XMI_NS)])),
            "LIB-COMPAT-023: the uuid's binding goes with it"
        );
        let only_uuid = Preserved {
            namespaces: pairs(&[("x2", XMI_NS)]),
            attributes: vec![attr(XMI_NS, "x2", "uuid", "u1")],
            ..Preserved::default()
        };
        assert!(only_uuid.without_uuid().is_none());
    }

    /// An attribute `local` in no namespace with `value`.
    fn unqualified(local: &str, value: &str) -> Attr {
        Attr {
            name: QName {
                namespace: None,
                prefix: None,
                local: local.to_owned(),
            },
            value: value.to_owned(),
        }
    }

    #[test]
    fn a_removed_end_releases_the_first_occurrence_of_each_token_and_no_more() {
        let ids =
            |ids: &[&str]| -> Vec<ElementId> { ids.iter().copied().map(ElementId::new).collect() };
        // `reasoning` names k and t, `target` k twice and x, which
        // `references` does not count, and `metaClaim` m and k.
        let mut held = Preserved {
            attributes: vec![
                unqualified("reasoning", "k t"),
                unqualified("target", "k\tk  x"),
                unqualified("metaClaim", "m k"),
            ],
            references: ids(&["k", "t", "k", "k", "m", "k"]),
            ..Preserved::default()
        };
        assert_eq!(
            held.remove_unqualified("target"),
            ids(&["k", "k"]),
            "LIB-SEC-013: the ids released, once per occurrence that went, in token order"
        );
        assert_eq!(
            held.references,
            ids(&["t", "k", "m", "k"]),
            "LIB-SEC-013: the first two k go; the rest stays, in order"
        );
        assert_eq!(
            held.attributes,
            [
                unqualified("reasoning", "k t"),
                unqualified("metaClaim", "m k")
            ]
        );

        // An attribute it does not hold, and one that is no reference end.
        assert_eq!(held.remove_unqualified("target"), ids(&[]));
        held.attributes.push(unqualified("isCounter", "k"));
        assert_eq!(
            held.remove_unqualified("isCounter"),
            ids(&[]),
            "LIB-SEC-013: a flag names no id"
        );
        assert_eq!(held.references, ids(&["t", "k", "m", "k"]));

        // Each token releases the first occurrence left of its id.
        assert_eq!(held.remove_unqualified("reasoning"), ids(&["k", "t"]));
        assert_eq!(held.references, ids(&["m", "k"]));
        assert_eq!(held.remove_unqualified("metaClaim"), ids(&["m", "k"]));
        assert!(held.references.is_empty() && held.is_empty());
    }

    /// An id named by more tokens than `references` counts is released once
    /// per occurrence that went, by its first tokens, and no more: the
    /// document's count of its references then drops only by what the
    /// holder counted. Backs LIB-SEC-013.
    #[test]
    fn a_removed_end_releases_an_id_no_more_often_than_it_was_counted() {
        let ids =
            |ids: &[&str]| -> Vec<ElementId> { ids.iter().copied().map(ElementId::new).collect() };
        // `target` names k three times and m twice; `references` counts k
        // once and m twice.
        let mut held = Preserved {
            attributes: vec![unqualified("target", "k m k m k")],
            references: ids(&["m", "k", "m"]),
            ..Preserved::default()
        };
        assert_eq!(
            held.remove_unqualified("target"),
            ids(&["k", "m", "m"]),
            "LIB-SEC-013: k is released once, by its first token, and m twice"
        );
        assert!(
            held.references.is_empty() && held.is_empty(),
            "LIB-SEC-013: every occurrence counted went with the attribute"
        );
    }

    /// An attribute named as an `IDREFS` of some XMI metadata type, which the
    /// reader counts in `references` whatever element carries it, releases
    /// its tokens when an edit removes it, as a reference end does: the
    /// reader and the edit read one predicate. Backs LIB-COMPAT-026.
    #[test]
    fn a_removed_metadata_idrefs_name_releases_its_tokens_as_an_end_does() {
        let ids =
            |ids: &[&str]| -> Vec<ElementId> { ids.iter().copied().map(ElementId::new).collect() };
        for name in ["container", "addition", "replacement"] {
            let mut held = Preserved {
                attributes: vec![unqualified(name, "a b")],
                references: ids(&["a", "b"]),
                ..Preserved::default()
            };
            assert_eq!(
                held.remove_unqualified(name),
                ids(&["a", "b"]),
                "LIB-COMPAT-026: removing {name:?} releases the ids the reader counted for it"
            );
            assert!(
                held.references.is_empty() && held.is_empty(),
                "LIB-COMPAT-026: nothing of {name:?} stays counted"
            );
        }
    }

    /// The one predicate the reader and [`Preserved::remove_unqualified`]
    /// read: a reference end's name, or an `IDREFS` of some XMI metadata
    /// type. Backs LIB-COMPAT-026.
    #[test]
    fn the_names_whose_tokens_are_ids_are_the_ends_and_the_metadata_idrefs() {
        use super::names_reference_tokens;

        for name in [
            "container",
            "addition",
            "replacement",
            "target",
            "reasoning",
        ] {
            assert!(
                names_reference_tokens(name),
                "LIB-COMPAT-026: the tokens of {name:?} are counted and released"
            );
        }
        for name in ["isCounter", "content", "href", "idref", ""] {
            assert!(
                !names_reference_tokens(name),
                "LIB-COMPAT-026: {name:?} names no id"
            );
        }
    }

    #[test]
    fn a_holder_lacks_a_scope_when_a_child_fragment_does_and_completes_each() {
        let mut held = Preserved {
            children: vec![
                Placed {
                    index: 0,
                    item: Item::Text("t".to_owned()),
                },
                Placed {
                    index: 0,
                    item: Item::Element(empty_element(&[(Some("v"), "urn:own")])),
                },
                Placed {
                    index: 1,
                    item: Item::Element(empty_element(&[])),
                },
            ],
            ..Preserved::default()
        };
        let scope = pairs(&[("v", "urn:v")]);
        assert!(
            held.lacks_scope(&scope),
            "LIB-COMPAT-023: the second fragment lacks v"
        );
        assert!(held.complete_scope(&scope));
        assert!(!held.lacks_scope(&scope));
        assert!(
            !held.complete_scope(&scope),
            "LIB-COMPAT-023: completed, nothing changes"
        );
        let fragments: Vec<&Fragment> = held
            .children
            .iter()
            .filter_map(|placed| match &placed.item {
                Item::Element(fragment) => Some(fragment),
                Item::Text(_) => None,
            })
            .collect();
        assert_eq!(
            fragments,
            [
                &empty_element(&[(Some("v"), "urn:own")]),
                &empty_element(&[(Some("v"), "urn:v")])
            ],
            "LIB-COMPAT-023: its own binding is kept"
        );
        assert!(!empty_element(&[]).lacks_scope(&[]));
        let text = Fragment {
            events: vec![Event::Text("t".to_owned())],
        };
        assert!(!text.lacks_scope(&scope));
    }

    #[test]
    fn the_declared_bindings_are_sorted_and_once_per_prefix() {
        let held = |pairs: &[(&str, &str)]| Preserved {
            namespaces: pairs
                .iter()
                .map(|(prefix, uri)| ((*prefix).to_owned(), (*uri).to_owned()))
                .collect(),
            ..Preserved::default()
        };
        let metadata = held(&[("b", "urn:b"), ("x", "urn:x")]);
        let preserved = held(&[("a", "urn:a"), ("b", "urn:b")]);
        let declared: Vec<&str> = declared_bindings(Some(&metadata), Some(&preserved))
            .into_iter()
            .map(|(prefix, _)| prefix.as_str())
            .collect();
        assert_eq!(declared, ["a", "b", "x"], "LIB-COMPAT-022");
        assert_eq!(declared_bindings(None, None), NONE);
    }

    #[test]
    fn a_shift_counts_the_surviving_children_before_each_index_and_joins_text() {
        let mut preserved = Preserved {
            children: vec![text(0, "a"), text(1, "b"), text(2, "c"), text(3, "d")],
            ..Preserved::default()
        };
        // Of three typed children, the second is deleted.
        preserved.shift(&[true, false, true]);
        assert_eq!(
            preserved.children,
            [text(0, "a"), text(1, "b\nc"), text(2, "d")]
        );
        assert_eq!(preserved.element_count(), 0);
    }

    /// The region of each element of `path`, entered in turn from `start`:
    /// each step is the child of the one before. An element counts as an
    /// Extension's namespace exactly when it is in the XMI namespace, as the
    /// reader passes it for XMI 2.5.1.
    fn regions(start: Scope, path: &[(Option<&str>, &str)]) -> Vec<Region> {
        let mut scope = start;
        let mut found = Vec::with_capacity(path.len());
        for &(namespace, local) in path {
            let (region, below) = scope.enter(namespace, local, namespace == Some(XMI_NS));
            found.push(region);
            scope = below;
        }
        found
    }

    const XMI: Option<&str> = Some(XMI_NS);
    const SACM: Option<&str> = Some("http://www.omg.org/spec/SACM/20220301");

    /// A case of [`regions`]: what it is, the path from the top, and the
    /// region of each element along it.
    type Case = (
        &'static str,
        Vec<(Option<&'static str>, &'static str)>,
        Vec<Region>,
    );

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the cases of one acceptance item read best as one list"
    )]
    fn a_difference_target_and_all_it_holds_are_skip() {
        use Region::{Closed, Lax, Skip};
        let cases: [Case; 12] = [
            (
                "a target under xmi:Difference under xmi:XMI, and an xmi:Extension and an \
                 xmi:Difference with its own target inside it",
                vec![
                    (XMI, "XMI"),
                    (XMI, "Difference"),
                    (None, "target"),
                    (None, "x"),
                    (XMI, "Extension"),
                    (XMI, "Difference"),
                    (None, "target"),
                    (SACM, "Claim"),
                ],
                vec![Closed, Closed, Skip, Skip, Skip, Skip, Skip, Skip],
            ),
            (
                "an xmi:Extension directly in a target",
                vec![
                    (XMI, "Difference"),
                    (None, "target"),
                    (XMI, "Extension"),
                    (None, "y"),
                ],
                vec![Closed, Skip, Skip, Skip],
            ),
            (
                "a target under xmi:Add",
                vec![(XMI, "Add"), (None, "target"), (None, "x")],
                vec![Closed, Skip, Skip],
            ),
            (
                "a target under xmi:Replace",
                vec![(XMI, "Replace"), (None, "target"), (None, "x")],
                vec![Closed, Skip, Skip],
            ),
            (
                "a target under xmi:Delete",
                vec![(XMI, "Delete"), (None, "target"), (None, "x")],
                vec![Closed, Skip, Skip],
            ),
            (
                "a target under xmi:difference",
                vec![(XMI, "difference"), (None, "target"), (None, "x")],
                vec![Closed, Skip, Skip],
            ),
            (
                "a target in an unqualified difference in an xmi:Difference",
                vec![(XMI, "Difference"), (None, "difference"), (None, "target")],
                vec![Closed, Closed, Skip],
            ),
            (
                "a target in an unqualified container in an xmi:Add",
                vec![(XMI, "Add"), (None, "container"), (None, "target")],
                vec![Closed, Closed, Skip],
            ),
            (
                "a target in a difference in a container in an xmi:Replace",
                vec![
                    (XMI, "Replace"),
                    (None, "container"),
                    (None, "difference"),
                    (None, "target"),
                ],
                vec![Closed, Closed, Closed, Skip],
            ),
            (
                "a target in the empty namespace",
                vec![(XMI, "Delete"), (Some(""), "target")],
                vec![Closed, Skip],
            ),
            (
                "a target of an xmi:Difference in an element in an xmi:Extension (Lax)",
                vec![
                    (XMI, "Extension"),
                    (None, "foo"),
                    (XMI, "Difference"),
                    (None, "target"),
                    (None, "x"),
                ],
                vec![Closed, Lax, Lax, Skip, Skip],
            ),
            (
                "a target of an xmi:Replace's container in an xmi:Extension of an xmi:Add",
                vec![
                    (XMI, "Add"),
                    (XMI, "Extension"),
                    (XMI, "Replace"),
                    (None, "container"),
                    (None, "target"),
                    (None, "x"),
                ],
                vec![Closed, Closed, Lax, Lax, Skip, Skip],
            ),
        ];
        for (what, path, expected) in cases {
            assert_eq!(
                regions(Scope::default(), &path),
                expected,
                "SACM23-XMI-031: {what}: the regions along {path:?}"
            );
        }
    }

    #[test]
    fn only_an_unqualified_target_of_a_difference_is_skip() {
        use Region::{Closed, Lax};
        let cases: [Case; 14] = [
            (
                "a target in an unqualified container that is in no Difference",
                vec![(XMI, "Extension"), (None, "container"), (None, "target")],
                vec![Closed, Lax, Lax],
            ),
            (
                "a target in an unqualified difference under xmi:XMI",
                vec![(XMI, "XMI"), (None, "difference"), (None, "target")],
                vec![Closed, Closed, Closed],
            ),
            (
                "a target in a qualified container or difference in an xmi:Difference",
                vec![(XMI, "Difference"), (SACM, "container"), (None, "target")],
                vec![Closed, Closed, Closed],
            ),
            (
                "the children of an Extension in no namespace",
                vec![(None, "Extension"), (None, "x")],
                vec![Closed, Closed],
            ),
            (
                "the children of an Extension in the SACM namespace",
                vec![(SACM, "Extension"), (None, "x")],
                vec![Closed, Closed],
            ),
            (
                "an xmi:target in an xmi:Difference",
                vec![(XMI, "Difference"), (XMI, "target")],
                vec![Closed, Closed],
            ),
            (
                "a target in the SACM namespace in an xmi:Difference",
                vec![(XMI, "Difference"), (SACM, "target")],
                vec![Closed, Closed],
            ),
            (
                "a target in an xmi:Extension",
                vec![(XMI, "Extension"), (None, "target")],
                vec![Closed, Lax],
            ),
            (
                "a target in an xmi:Extension under xmi:XMI",
                vec![
                    (XMI, "XMI"),
                    (XMI, "Extension"),
                    (None, "target"),
                    (None, "x"),
                ],
                vec![Closed, Closed, Lax, Lax],
            ),
            (
                "an xmi:Difference itself, under xmi:XMI",
                vec![(XMI, "XMI"), (XMI, "Difference")],
                vec![Closed, Closed],
            ),
            (
                "an xmi:Difference itself, in an xmi:Extension",
                vec![(XMI, "Extension"), (XMI, "Difference")],
                vec![Closed, Lax],
            ),
            (
                "a difference or a container itself, in an xmi:Difference",
                vec![
                    (XMI, "Difference"),
                    (None, "difference"),
                    (None, "container"),
                ],
                vec![Closed, Closed, Closed],
            ),
            (
                "a target in an element that is no Difference, in an xmi:Difference",
                vec![(XMI, "Difference"), (None, "foo"), (None, "target")],
                vec![Closed, Closed, Closed],
            ),
            (
                "a target in a SACM element",
                vec![(SACM, "ArgumentPackage"), (None, "target")],
                vec![Closed, Closed],
            ),
        ];
        for (what, path, expected) in cases {
            assert_eq!(
                regions(Scope::default(), &path),
                expected,
                "SACM23-XMI-031: {what}: the regions along {path:?}"
            );
        }
        assert_eq!(
            regions(
                Scope::default(),
                &[(XMI, "Documentation"), (None, "target")]
            ),
            [Closed, Closed],
            "SACM23-XMI-031: a target in an xmi:Documentation is not Skip"
        );
    }

    /// The one table of XMI.xsd's IDREFS attributes in no namespace, by
    /// metadata type (complexTypes `Documentation`, `Extension`,
    /// `Difference`, `Add`, `Replace`), and the names any type gives, which
    /// generated ids skip. Backs LIB-COMPAT-026.
    #[test]
    fn the_reserved_names_are_the_idrefs_xmi_xsd_gives_each_metadata_type() {
        use super::{MetadataType, is_metadata_idref_name};

        let expected: [(MetadataType, &[&str]); 5] = [
            (MetadataType::Documentation, &[]),
            (MetadataType::Extension, &[]),
            (MetadataType::Difference, &["target", "container"]),
            (MetadataType::Add, &["target", "container", "addition"]),
            (
                MetadataType::Replace,
                &["target", "container", "replacement"],
            ),
        ];
        assert_eq!(
            MetadataType::ALL.to_vec(),
            expected.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            "LIB-COMPAT-026: MetadataType::ALL is not every metadata type, in order"
        );
        for (kind, names) in expected {
            assert_eq!(
                kind.unqualified_idrefs(),
                names,
                "LIB-COMPAT-026: the IDREFS attributes XMI.xsd gives {kind:?}"
            );
        }
        for name in ["target", "container", "addition", "replacement"] {
            assert!(
                is_metadata_idref_name(name),
                "LIB-COMPAT-026: {name:?} is typed IDREFS on some metadata type"
            );
        }
        for name in [
            "position",
            "extender",
            "extenderID",
            "href",
            "idref",
            "id",
            "type",
            "uuid",
            "label",
            "",
        ] {
            assert!(
                !is_metadata_idref_name(name),
                "LIB-COMPAT-026: {name:?} is typed IDREFS in no namespace on no metadata type"
            );
        }
    }
}
