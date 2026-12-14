//! The operation that deletes an element, under explicit policies
//! (LIB-EDIT-004 to LIB-EDIT-006, LIB-EDIT-019, D-POLICY, ADR 0031, ADR
//! 0039).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use super::plan::{Plan, Removal};
use super::{DanglingReference, EditError};
use crate::model::{
    AbstractClass, Document, ElementId, Href, Preserved, ReferenceEnd, SacmElement,
};

/// Deletes an element, everything it contains, and whatever its policies
/// allow, so that no typed reference is left dangling.
///
/// - **Three policies, each refusing by default,** so a delete never cascades unless
///   asked to (D-POLICY). SACM 2.3 says nothing about editing, so they follow the
///   assurance-forge C++ library (ADR 0031).
/// - **Ask first.** [`edit::preview`](fn@super::preview) shows what it would do;
///   [`edit::apply_preview`](super::apply_preview) applies that preview.
/// - **Refusals.** [`apply`](super::apply#deletes) lists the checks, in order.
/// - **Names that stay.** Then, under every policy, it refuses a reference end of a
///   remaining element that names the `xmi:id` of a deleted name or text
///   ([`EditError::PartReference`]), and XMI metadata outside the deleted elements that
///   names an id they held ([`EditError::MetadataReference`]) (LIB-EDIT-026).
/// - **Ask first, cheaply.** [`Document::metadata_named_elements`] lists the elements
///   whose removal XMI metadata can block.
/// - **Cost.** A delete costs about what it removes, not the size of the document: it looks
///   at the deleted elements, the references to them (through the index behind
///   [`Document::referrers`]), their parents' child lists, and the XMI metadata of each
///   element whose metadata holds a child element.
/// - **Each holder's ends are read once,** however many of the ids it names (LIB-SEC-029).
///
/// | Policy | Decides | Refusal (default) |
/// |---|---|---|
/// | [`with_reference_policy`](Self::with_reference_policy), a [`ReferenceDeletePolicy`] | what happens to a reference to a deleted element, held outside the element's subtree | SACM-CMD-002 |
/// | [`with_package_policy`](Self::with_package_policy), a [`PackageDeletePolicy`] | whether an element that contains other elements is deleted with them; `UtilityElement`s go with their owner and do not count | SACM-CMD-006 |
/// | [`with_cross_package_policy`](Self::with_cross_package_policy), a [`CrossPackageReferencePolicy`] | whether a dangling reference held in another package than the element it names goes to the reference policy | SACM-CMD-007 |
///
/// # What `deleted_ids()` lists
///
/// [`Mutation::deleted_ids`](super::Mutation::deleted_ids) lists every deleted
/// element once, in the document's pre-order before the delete:
///
/// | Policy | Lists |
/// |---|---|
/// | any | the element, and everything it contains at any depth |
/// | [`RejectIfNonEmpty`](PackageDeletePolicy::RejectIfNonEmpty) | of what the element contains, only `UtilityElement`s: with anything else the delete is refused, as is one that would remove a non-empty interface or binding for its bound |
/// | [`DeleteRecursively`](PackageDeletePolicy::DeleteRecursively) | nothing more: it only allows the element to contain other elements |
/// | [`RejectIfReferenced`](ReferenceDeletePolicy::RejectIfReferenced) | nothing more: a reference to a listed element, held outside the element's subtree, refuses the delete |
/// | [`DeleteReferencingRelationships`](ReferenceDeletePolicy::DeleteReferencingRelationships) | also each asserted relationship whose `source`, `target` or `reasoning`, and each `ArtifactAssetRelationship` whose `source` or `target`, names a listed element |
/// | [`ScrubReferences`](ReferenceDeletePolicy::ScrubReferences) | also each relationship of either class that loses the id of a listed element and is left with no `source` or no `target` |
/// | either of those two | also each interface that loses such an id and is left with no `implements`, and each binding left with fewer than two distinct participants (LIB-EDIT-019) |
/// | a [`CrossPackageReferencePolicy`] | nothing of its own: it only decides whether a crossing reference refuses the delete |
///
/// - **With its contents, to a fixpoint.** Each relationship, interface or binding listed
///   for a reference is listed with everything it contains, and counts as a listed
///   element in turn: a relationship can be the source or target of another.
/// - **Not listed: an element that only loses a reference.** It survives, and is in
///   [`changed_ids`](super::Mutation::changed_ids), with each element whose preserved
///   child moved to a lower index because a child before it was deleted (ADR 0033).
/// - **Not listed: the ids of preserved content,** which identify no element.
/// - **Nothing is created,** and the parent is not changed otherwise.
///
/// # What happens to references
///
/// - **A surviving end** loses the deleted ids and keeps the rest, in order.
/// - **A relationship** is deleted rather than left without a `source` or `target`
///   (§11.13, §12.14). An `ArgumentGroup` or `ArtifactGroup` that loses its members stays.
/// - **A reference that named no element** before the delete is not touched.
/// - **Preserved content** (ADR 0033) goes with the element that holds it, and its ids
///   are freed. A reference to one of them, held outside the deleted subtree, is a
///   dangling reference like one to a deleted element.
/// - **Preserved references are not checked.** Only typed references and XMI metadata
///   are checked when an id is freed: a reference inside another element's preserved
///   content, such as `href="#n1"`, is kept, and resolves to whatever later takes the id.
/// - **Its package,** for the cross-package policy, is that of the element that held it.
///
/// # Ids afterwards
///
/// - **The counter is not rewound.** The next generated id is still the smallest unused
///   number above the per-kind counter, so generation stays deterministic.
/// - **A freed id may be used again.** A caller may give it with `with_id`, and a freed
///   id the caller gave may be generated later. An application that needs ids unique
///   across its history gives its own, or reserves the ids it has used
///   ([`Document::reserve_ids`]).
///
/// # Examples
///
/// ```
/// use sacm::diagnostic::Code;
/// use sacm::edit::{self, CreateArgumentPackage, CreateAssertedInference, CreateClaim, DeleteElement};
/// use sacm::edit::{Operation, ReferenceDeletePolicy};
/// use sacm::model::{Document, ElementId, LangString, ReferenceEnd};
///
/// let mut doc = Document::new();
/// let name = LangString::new;
/// edit::apply(&mut doc, CreateArgumentPackage::root(name("Arguments")).with_id("p"))?;
/// edit::apply(&mut doc, CreateClaim::new("p", name("Top")).with_id("top"))?;
/// edit::apply(&mut doc, CreateClaim::new("p", name("Sub")).with_id("sub"))?;
/// edit::apply(&mut doc, CreateAssertedInference::new("p", name("I"), ["sub"], "top").with_id("i"))?;
///
/// // `i` names `sub` as its source, so the default refuses.
/// let refused = edit::apply(&mut doc, DeleteElement::new("sub")).unwrap_err();
/// assert_eq!(refused.code(), Code::CMD_DELETE_REFERENCED);
///
/// // Deleting the referencing relationships deletes `i` too. Preview it first:
/// // the preview lists the reference `i` holds to `sub`, and changes nothing.
/// let delete = Operation::from(
///     DeleteElement::new("sub")
///         .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships),
/// );
/// let preview = edit::preview(&doc, &delete)?;
/// let dangling = &preview.dangling_references()[0];
/// assert_eq!(dangling.holder().as_str(), "i");
/// assert_eq!(dangling.end(), ReferenceEnd::Source);
/// assert_eq!(dangling.id().as_str(), "sub");
/// assert!(doc.contains("sub"));
///
/// // Apply what was previewed.
/// let mutation = edit::apply_preview(&mut doc, &preview)?;
/// assert_eq!(mutation.deleted_ids(), [ElementId::from("sub"), ElementId::from("i")]);
/// assert!(!doc.contains("i"));
/// # Ok::<(), sacm::edit::EditError>(())
/// ```
///
/// What `deleted_ids()` and `changed_ids()` list under each policy:
///
/// ```
/// use sacm::edit::{self, CreateArgumentPackage, CreateAssertedInference, CreateClaim};
/// use sacm::edit::{CreateDescription, DeleteElement, EditError, Mutation};
/// use sacm::edit::{PackageDeletePolicy, ReferenceDeletePolicy};
/// use sacm::model::{Document, ElementId, LangString};
///
/// let mut doc = Document::new();
/// let name = LangString::new;
/// edit::apply(&mut doc, CreateArgumentPackage::root(name("Arguments")).with_id("p"))?;
/// edit::apply(&mut doc, CreateClaim::new("p", name("Top")).with_id("top"))?;
/// edit::apply(&mut doc, CreateClaim::new("p", name("Sub")).with_id("sub"))?;
/// edit::apply(&mut doc, CreateDescription::new("sub", name("About Sub")).with_id("d"))?;
/// edit::apply(&mut doc, CreateClaim::new("p", name("Other")).with_id("other"))?;
/// // `one` has `sub` as its only source; `two` has another source too.
/// edit::apply(&mut doc, CreateAssertedInference::new("p", name("1"), ["sub"], "top").with_id("one"))?;
/// let two = CreateAssertedInference::new("p", name("2"), ["sub", "other"], "top").with_id("two");
/// edit::apply(&mut doc, two)?;
///
/// // What a delete would do, without changing the document.
/// let would = |delete: DeleteElement| -> Result<Mutation, EditError> {
///     Ok(edit::preview(&doc, &delete.into())?.mutation().clone())
/// };
/// let ids = |ids: &[ElementId]| ids.iter().map(ElementId::as_str).collect::<Vec<_>>().join(" ");
///
/// // RejectIfReferenced, the default: `one` and `two` name `sub`, so it refuses.
/// assert!(matches!(would(DeleteElement::new("sub")), Err(EditError::Referenced { .. })));
///
/// // DeleteReferencingRelationships: `sub`, its description, and both inferences.
/// let delete = DeleteElement::new("sub")
///     .with_reference_policy(ReferenceDeletePolicy::DeleteReferencingRelationships);
/// let mutation = would(delete)?;
/// assert_eq!(ids(mutation.deleted_ids()), "sub d one two");
/// assert_eq!(ids(mutation.changed_ids()), "");
///
/// // ScrubReferences: `one` is left with no source, so it goes; `two` only loses `sub`.
/// let delete = DeleteElement::new("sub").with_reference_policy(ReferenceDeletePolicy::ScrubReferences);
/// let mutation = would(delete)?;
/// assert_eq!(ids(mutation.deleted_ids()), "sub d one");
/// assert_eq!(ids(mutation.changed_ids()), "two");
///
/// // RejectIfNonEmpty, the default: `p` contains claims, so it refuses.
/// assert!(matches!(would(DeleteElement::new("p")), Err(EditError::NotEmpty { .. })));
///
/// // DeleteRecursively: `p` and everything it contains, in pre-order.
/// let delete = DeleteElement::new("p").with_package_policy(PackageDeletePolicy::DeleteRecursively);
/// assert_eq!(ids(would(delete)?.deleted_ids()), "p top sub d other one two");
/// # Ok::<(), EditError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct DeleteElement {
    element: ElementId,
    #[cfg_attr(feature = "serde", serde(default))]
    reference_policy: ReferenceDeletePolicy,
    #[cfg_attr(feature = "serde", serde(default))]
    package_policy: PackageDeletePolicy,
    #[cfg_attr(feature = "serde", serde(default))]
    cross_package_policy: CrossPackageReferencePolicy,
}

/// What a delete, or a discard of preserved content, does with a reference to a deleted
/// element or a freed id, held outside the deleted element's subtree (ADR 0031).
///
/// A [`DiscardPreservedContent`](super::DiscardPreservedContent) frees the ids of the
/// content it removes, and takes this policy for the references to them (ADR 0044
/// amendment 2).
///
/// # Examples
///
/// ```
/// use sacm::edit::ReferenceDeletePolicy;
///
/// assert_eq!(ReferenceDeletePolicy::default(), ReferenceDeletePolicy::RejectIfReferenced);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum ReferenceDeletePolicy {
    /// Refuse the delete if any such reference exists
    /// ([`EditError::Referenced`], SACM-CMD-002). The default.
    #[default]
    RejectIfReferenced,
    /// Delete each relationship that names a deleted element, and remove the id from
    /// every other end.
    ///
    /// - **Relationships deleted:** each asserted relationship whose `source`, `target`
    ///   or `reasoning` names a deleted element, and each `ArtifactAssetRelationship`
    ///   whose `source` or `target` does, with its contents, to a fixpoint.
    /// - **Ids removed** from every other end: `citedElement`, `abstractForm`,
    ///   `metaClaim`, `structure`, `referencedArtifactElement`, a group's
    ///   `argumentElement` or `artifactElement` and a package's `interface`. None of
    ///   them has a lower bound.
    /// - **Interfaces and bindings.** An interface left with no `implements`, or a
    ///   binding left with fewer than two distinct `participantPackage` ids, is deleted
    ///   with its contents, as under `ScrubReferences` (LIB-EDIT-019).
    DeleteReferencingRelationships,
    /// Remove every such id from its end, and delete an element left below an end's
    /// lower bound, with its contents.
    ///
    /// | Deleted when left with | SACM |
    /// |---|---|
    /// | a relationship: no `source` or no `target` | §11.13, §12.14 |
    /// | an interface: no `implements` | §9.3, §10.5, §11.6, §12.5 |
    /// | a binding: fewer than two distinct participants | §9.4, §10.6, §11.5, §12.4 |
    ///
    /// - **Under `RejectIfNonEmpty`,** such an interface or binding that contains
    ///   elements refuses the delete as `NotEmpty`.
    /// - **One that loses no id stays,** even below its bound.
    ScrubReferences,
}

/// Whether a delete may remove an element that contains other elements
/// (ADR 0031).
///
/// - **Non-empty** is an element that contains, at any depth, an element that is not a
///   `UtilityElement`, or that holds, itself or in an element it contains, a preserved
///   child element (ADR 0033; preserved attributes and text do not count).
/// - **A proxy counts too:** a child held in another document
///   ([`Proxy`](crate::model::Proxy); ADR 0040 amendment 1).
/// - **`UtilityElement`s go with their owner** under either policy: descriptions,
///   implementation constraints, notes and tagged values.
///
/// # Examples
///
/// ```
/// use sacm::edit::PackageDeletePolicy;
///
/// assert_eq!(PackageDeletePolicy::default(), PackageDeletePolicy::RejectIfNonEmpty);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum PackageDeletePolicy {
    /// Refuse to delete a non-empty element ([`EditError::NotEmpty`],
    /// SACM-CMD-006). The default.
    #[default]
    RejectIfNonEmpty,
    /// Delete the element and everything it contains.
    DeleteRecursively,
}

/// What a delete does with a dangling reference that crosses a package
/// boundary (ADR 0031).
///
/// - **Crossing.** A reference crosses one when the holder's nearest package is not the
///   nearest package of the element it names.
/// - **Nearest package.** The element itself, if it is a package, an interface or a
///   binding, and otherwise its closest ancestor that is one. So a nested package is
///   another package than its parent.
///
/// # Examples
///
/// ```
/// use sacm::edit::CrossPackageReferencePolicy;
///
/// assert_eq!(
///     CrossPackageReferencePolicy::default(),
///     CrossPackageReferencePolicy::RejectIfExternalReferencesExist
/// );
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum CrossPackageReferencePolicy {
    /// Refuse the delete if a dangling reference crosses a package boundary, whatever the
    /// reference policy ([`EditError::CrossPackageReference`], SACM-CMD-007). The default.
    #[default]
    RejectIfExternalReferencesExist,
    /// Treat a crossing reference as any other: the reference policy decides.
    ApplyReferencePolicy,
}

impl DeleteElement {
    /// Deletes the element `element`, with every policy at its default: refusing a
    /// referenced element, a non-empty one and a crossing reference.
    #[must_use]
    pub fn new(element: impl Into<ElementId>) -> Self {
        Self {
            element: element.into(),
            reference_policy: ReferenceDeletePolicy::default(),
            package_policy: PackageDeletePolicy::default(),
            cross_package_policy: CrossPackageReferencePolicy::default(),
        }
    }

    /// Sets what happens to a reference to a deleted element.
    #[must_use]
    pub fn with_reference_policy(mut self, policy: ReferenceDeletePolicy) -> Self {
        self.reference_policy = policy;
        self
    }

    /// Sets whether a non-empty element may be deleted.
    #[must_use]
    pub fn with_package_policy(mut self, policy: PackageDeletePolicy) -> Self {
        self.package_policy = policy;
        self
    }

    /// Sets what happens to a dangling reference across a package boundary.
    #[must_use]
    pub fn with_cross_package_policy(mut self, policy: CrossPackageReferencePolicy) -> Self {
        self.cross_package_policy = policy;
        self
    }

    /// The id of the element to delete.
    #[must_use]
    pub fn element(&self) -> &ElementId {
        &self.element
    }

    /// What happens to a reference to a deleted element.
    #[must_use]
    pub fn reference_policy(&self) -> ReferenceDeletePolicy {
        self.reference_policy
    }

    /// Whether a non-empty element may be deleted.
    #[must_use]
    pub fn package_policy(&self) -> PackageDeletePolicy {
        self.package_policy
    }

    /// What happens to a dangling reference across a package boundary.
    #[must_use]
    pub fn cross_package_policy(&self) -> CrossPackageReferencePolicy {
        self.cross_package_policy
    }

    /// Runs every check of the operation, and returns what it removes.
    ///
    /// It looks only at the deleted elements, the references to them, through the index
    /// behind [`Document::referrers`], and their parents: never at the whole document
    /// (LIB-PERF-005).
    pub(super) fn plan<'o>(&'o self, document: &Document) -> Result<Plan<'o>, EditError> {
        let Some(target) = document.get(&self.element) else {
            return Err(EditError::ElementNotFound {
                element: self.element.clone(),
            });
        };
        let subtree: Vec<SacmElement<'_>> = subtree_of(target).collect();
        let rejects_non_empty = self.package_policy == PackageDeletePolicy::RejectIfNonEmpty;
        if rejects_non_empty {
            let contained = contained(target);
            if contained > 0 {
                return Err(EditError::NotEmpty {
                    element: self.element.clone(),
                    contained,
                });
            }
        }

        let removed = Removed::of(document, &subtree, self.reference_policy);
        let dangling = removed.dangling(document, &subtree);
        for reference in &dangling {
            if reference.crosses_package()
                && self.cross_package_policy
                    == CrossPackageReferencePolicy::RejectIfExternalReferencesExist
            {
                return Err(EditError::CrossPackageReference {
                    holder: reference.holder().clone(),
                    end: reference.end().name(),
                    id: reference.id().clone(),
                });
            }
            if self.reference_policy == ReferenceDeletePolicy::RejectIfReferenced {
                return Err(EditError::Referenced {
                    holder: reference.holder().clone(),
                    end: reference.end().name(),
                    id: reference.id().clone(),
                });
            }
        }
        // Check 4 (LIB-EDIT-019, ADR 0039 D5).
        if rejects_non_empty {
            removed.check_holders()?;
        }
        let changed = removed.changed(document, &dangling, None);
        let deleted = removed.in_pre_order();
        Ok(Plan::Delete(Removal {
            deleted,
            changed,
            dangling,
        }))
    }
}

/// What discarding the preserved content of `owner` removes under `policy`, once the
/// discard's checks 2 and 3 have passed (LIB-EDIT-016, ADR 0044 amendment 2).
///
/// - **Freed ids.** The ids of the content leave the id space, as a delete frees them; a
///   typed reference to one dangles, and goes to `policy` as a delete's would.
/// - **Fixed policies.** Every dangling reference goes to `policy`, whatever the
///   packages (`ApplyReferencePolicy`), and an interface or binding `policy` deletes for
///   its bound must hold only `UtilityElement`s (`RejectIfNonEmpty`).
/// - **Changed.** `owner`, unless `policy` deletes it, with what a delete would change.
/// - **Cost.** The content, and the references to its ids and to what `policy` deletes,
///   through the index behind [`Document::referrers`]; no walk of the document
///   (LIB-PERF-005). Each holder's ends are read once, however many of the ids it names
///   (LIB-SEC-029).
pub(super) fn discard_removal(
    document: &Document,
    owner: SacmElement<'_>,
    policy: ReferenceDeletePolicy,
) -> Result<Removal, EditError> {
    let freed: Vec<&ElementId> = owner
        .preserved()
        .map_or(&[][..], |held| held.ids.as_slice())
        .iter()
        .collect();
    let removed = Removed::freeing(document, owner, &freed, policy);
    let dangling = removed.dangling(document, &[]);
    // Check 2: under `RejectIfReferenced`, the first dangling reference.
    if policy == ReferenceDeletePolicy::RejectIfReferenced {
        if let Some(reference) = dangling.first() {
            return Err(EditError::Referenced {
                holder: reference.holder().clone(),
                end: reference.end().name(),
                id: reference.id().clone(),
            });
        }
    }
    // Check 3: the interfaces and bindings deleted for their bound.
    removed.check_holders()?;
    let changed = removed.changed(document, &dangling, Some(owner));
    Ok(Removal {
        deleted: removed.in_pre_order(),
        changed,
        dangling,
    })
}

/// Whether `end` deletes its holder by the bound rule under both non-reject
/// reference policies: an interface's `implements` and a binding's
/// `participantPackage` (LIB-EDIT-019, ADR 0039 D5).
pub(super) const fn is_bound_end(end: ReferenceEnd) -> bool {
    matches!(
        end,
        ReferenceEnd::Implements | ReferenceEnd::ParticipantPackage
    )
}

/// `element` and everything it contains, in pre-order.
fn subtree_of(element: SacmElement<'_>) -> impl Iterator<Item = SacmElement<'_>> {
    std::iter::once(element).chain(element.descendants().map(|(inner, _)| inner))
}

/// The ids a deleted element takes with it: its own, those of its preserved content (ADR
/// 0033) and those of its XMI metadata (ADR 0042 D5). A reference to any of them, held
/// outside the deleted elements, dangles.
fn held_ids(element: SacmElement<'_>) -> impl Iterator<Item = &ElementId> {
    let preserved = element
        .preserved()
        .map_or(&[][..], |held| held.ids.as_slice());
    let metadata = element.metadata_parts().flat_map(|held| held.ids.iter());
    std::iter::once(element.id())
        .chain(preserved)
        .chain(metadata)
}

/// The nearest package of `element`: itself, if it is of a package kind, or else its
/// closest ancestor that is.
fn nearest_package(element: SacmElement<'_>) -> Option<&ElementId> {
    std::iter::once(element)
        .chain(element.ancestors())
        .find(|inner| inner.kind().is_package())
        .map(SacmElement::id)
}

/// How many elements deleting `element` removes that
/// [`PackageDeletePolicy::RejectIfNonEmpty`] refuses: each element of its subtree but
/// itself that is no `UtilityElement`, each preserved child element anywhere in its
/// subtree (ADR 0033; preserved attributes and text do not count), and each proxy
/// anywhere in its subtree, a child held in another document (ADR 0040 amendment 1, A4).
fn contained(element: SacmElement<'_>) -> usize {
    let held = |inner: SacmElement<'_>| {
        inner
            .preserved()
            .map_or(0, Preserved::element_count)
            .saturating_add(inner.proxies().len())
    };
    element
        .descendants()
        .fold(held(element), |count, (inner, _)| {
            let own = usize::from(!inner.kind().is_a(AbstractClass::UtilityElement));
            count.saturating_add(own).saturating_add(held(inner))
        })
}

/// The elements a delete removes, found from the deleted element's subtree and the
/// document's index of referrers, never by a walk of the document (LIB-PERF-005).
///
/// An element is known by its id; every order comes from a `Vec` or from
/// [`SacmElement::pre_order_key`], and no hash set or map is iterated.
struct Removed<'d> {
    /// Every element to delete, each once, in the order found: the subtree in pre-order,
    /// then each element a policy deletes, with its subtree.
    elements: Vec<SacmElement<'d>>,
    /// The ids of `elements`. Only looked up.
    ids: HashSet<&'d ElementId>,
    /// The interfaces and bindings deleted for their bound, which the package policy
    /// guards (LIB-EDIT-019, ADR 0039 D5), in the order found.
    holders: Vec<SacmElement<'d>>,
    /// For a discard (LIB-EDIT-016): each id of the discarded preserved content, with the
    /// element that held it, which is not deleted for it. Empty for a delete.
    freed: Vec<(&'d ElementId, SacmElement<'d>)>,
}

impl<'d> Removed<'d> {
    /// What deleting `subtree`, the deleted element's in pre-order, removes under
    /// `policy`: the subtree, plus each relationship, interface and binding the policy
    /// deletes, with its subtree, to a fixpoint.
    fn of(
        document: &'d Document,
        subtree: &[SacmElement<'d>],
        policy: ReferenceDeletePolicy,
    ) -> Self {
        Self::cascade(document, subtree, Vec::new(), policy)
    }

    /// What freeing `freed`, the ids of the preserved content of `owner`, removes under
    /// `policy`: each relationship, interface and binding the policy deletes for them,
    /// with its subtree, to a fixpoint, as a delete removes them (LIB-EDIT-016).
    fn freeing(
        document: &'d Document,
        owner: SacmElement<'d>,
        freed: &[&'d ElementId],
        policy: ReferenceDeletePolicy,
    ) -> Self {
        let freed = freed.iter().map(|&id| (id, owner)).collect();
        Self::cascade(document, &[], freed, policy)
    }

    /// The body of [`of`](Self::of) and [`freeing`](Self::freeing): `subtree` is deleted
    /// and `freed` is freed, then the policy cascades from both.
    fn cascade(
        document: &'d Document,
        subtree: &[SacmElement<'d>],
        freed: Vec<(&'d ElementId, SacmElement<'d>)>,
        policy: ReferenceDeletePolicy,
    ) -> Self {
        let mut removed = Self {
            elements: Vec::with_capacity(subtree.len()),
            ids: HashSet::with_capacity(subtree.len()),
            holders: Vec::new(),
            freed,
        };
        let mut pending: Vec<SacmElement<'d>> = Vec::with_capacity(subtree.len());
        for &element in subtree {
            removed.ids.insert(element.id());
            removed.elements.push(element);
            pending.push(element);
        }
        if policy == ReferenceDeletePolicy::RejectIfReferenced {
            return removed;
        }
        // The ends through which a delete cascades, each with its rule. Under
        // `DeleteReferencingRelationships` a relationship goes on any id of a
        // deleted element in its `source` or `target`, an asserted one's
        // (§11.13) or an ArtifactAssetRelationship's (§12.14), or in an
        // asserted one's `reasoning` (ADR 0034 amendment 2). Under
        // `ScrubReferences` those `source` and `target` ends follow the bound
        // rule, and so, under either, do an interface's `implements` and a
        // binding's `participantPackage` (ADR 0039 D5): a holder goes when it
        // loses an id there and is left below the end's lower bound, counting
        // distinct ids, so one already below it that loses no id stays. Each
        // end applies to its own classes. `remaining` counts, for each holder
        // and each of these ends, the distinct ids not yet deleted, from the
        // first time the end loses one, and each distinct id is one trigger.
        let by_bound = |end: ReferenceEnd| {
            policy == ReferenceDeletePolicy::ScrubReferences || is_bound_end(end)
        };
        let mut ends = vec![
            ReferenceEnd::Source,
            ReferenceEnd::Target,
            ReferenceEnd::ArtifactSource,
            ReferenceEnd::ArtifactTarget,
        ];
        if policy == ReferenceDeletePolicy::DeleteReferencingRelationships {
            ends.push(ReferenceEnd::Reasoning);
        }
        ends.extend([ReferenceEnd::Implements, ReferenceEnd::ParticipantPackage]);
        let mut remaining: HashMap<(&'d ElementId, ReferenceEnd), usize> = HashMap::new();
        // The freed ids of a discard first, then each element as it enters
        // `pending`, once, when it is first deleted; the ids of its preserved
        // content and its XMI metadata go with it (ADR 0033, ADR 0042 D5).
        let mut seeds: Option<Vec<&'d ElementId>> =
            Some(removed.freed.iter().map(|&(id, _)| id).collect());
        // Each id triggers once: a discard's element that the policy deletes
        // holds the freed ids again (LIB-EDIT-016). Only looked up.
        let mut run: HashSet<&'d ElementId> = HashSet::new();
        // Each holder's cascading ends, read once however many of the ids it
        // names (LIB-SEC-029). Only looked up.
        let mut held: HashMap<&'d ElementId, HeldEnds<'d>> = HashMap::new();
        loop {
            let ids: Vec<&'d ElementId> = match seeds.take() {
                Some(freed) => freed,
                None => match pending.pop() {
                    Some(element) => held_ids(element).collect(),
                    None => break,
                },
            };
            let mut triggers: Vec<(SacmElement<'d>, ReferenceEnd)> = Vec::new();
            for id in ids {
                if !run.insert(id) {
                    continue;
                }
                // By holder in pre-order, then by end in the order of `ends`:
                // one trigger per holder, end and distinct id.
                let holders = document.holders_of(id.as_str());
                for &holder in &holders {
                    held.entry(holder.id())
                        .or_insert_with(|| HeldEnds::read(holder, &ends));
                }
                let mut ordered: Vec<(&Vec<usize>, SacmElement<'d>, &[ReferenceEnd])> = holders
                    .into_iter()
                    .filter_map(|holder| {
                        let read = held.get(holder.id())?;
                        Some((&read.key, holder, read.ends.get(id)?.as_slice()))
                    })
                    .collect();
                ordered.sort_by_key(|&(key, ..)| key);
                for (_, holder, named) in ordered {
                    triggers.extend(named.iter().map(|&end| (holder, end)));
                }
            }
            for (holder, end) in triggers {
                if removed.contains(holder.id()) {
                    continue;
                }
                let goes = if by_bound(end) {
                    // The bound rule: the holder goes once the end is left
                    // below its lower bound. Each end keeps its own count.
                    let left = remaining
                        .entry((holder.id(), end))
                        .or_insert_with(|| distinct(holder, end));
                    *left = left.saturating_sub(1);
                    *left < end.lower_bound()
                } else {
                    // Any id of a deleted element in a cascading end.
                    true
                };
                if !goes {
                    continue;
                }
                if is_bound_end(end) {
                    removed.holders.push(holder);
                }
                for inner in subtree_of(holder) {
                    if removed.ids.insert(inner.id()) {
                        removed.elements.push(inner);
                        pending.push(inner);
                    }
                }
            }
        }
        removed
    }

    /// Whether the delete removes the element `id`.
    fn contains(&self, id: &ElementId) -> bool {
        self.ids.contains(id)
    }

    /// The check of [`PackageDeletePolicy::RejectIfNonEmpty`] on each interface or binding
    /// removed for its bound (LIB-EDIT-019, ADR 0039 D5): the first in pre-order that
    /// contains more than `UtilityElement`s refuses.
    fn check_holders(&self) -> Result<(), EditError> {
        let mut holders: Vec<(Vec<usize>, SacmElement<'_>)> = self
            .holders
            .iter()
            .map(|&holder| (holder.pre_order_key(), holder))
            .collect();
        holders.sort_by(|(a, _), (b, _)| a.cmp(b));
        match holders
            .iter()
            .map(|&(_, holder)| (holder, contained(holder)))
            .find(|&(_, contained)| contained > 0)
        {
            Some((holder, contained)) => Err(EditError::NotEmpty {
                element: holder.id().clone(),
                contained,
            }),
            None => Ok(()),
        }
    }

    /// The ids the change changes, in pre-order: `first` (a discard's element) unless it is
    /// removed, each surviving holder of a `dangling` reference, which loses the id, and
    /// each survivor whose preserved child comes after a removed child of it, which moves
    /// to a lower index (ADR 0033). Only a parent of a removed element can have such a
    /// child moved.
    fn changed(
        &self,
        document: &'d Document,
        dangling: &[DanglingReference],
        first: Option<SacmElement<'d>>,
    ) -> Vec<ElementId> {
        let mut changed: Vec<(Vec<usize>, SacmElement<'_>)> = Vec::new();
        let mut listed: HashSet<&ElementId> = HashSet::new();
        let holders = dangling
            .iter()
            .filter_map(|reference| document.get(reference.holder()));
        for holder in first.into_iter().chain(holders) {
            if !self.contains(holder.id()) && listed.insert(holder.id()) {
                changed.push((holder.pre_order_key(), holder));
            }
        }
        let mut looked_at: HashSet<&ElementId> = HashSet::new();
        for &element in &self.elements {
            let Some(parent) = element.parent() else {
                continue;
            };
            if self.contains(parent.id()) || !looked_at.insert(parent.id()) {
                continue;
            }
            if self.moves_preserved(parent) && listed.insert(parent.id()) {
                changed.push((parent.pre_order_key(), parent));
            }
        }
        changed.sort_by(|(a, _), (b, _)| a.cmp(b));
        changed
            .into_iter()
            .map(|(_, element)| element.id().clone())
            .collect()
    }

    /// The ids of the removed elements, in the document's pre-order.
    fn in_pre_order(&self) -> Vec<ElementId> {
        let mut ordered: Vec<(Vec<usize>, SacmElement<'d>)> = self
            .elements
            .iter()
            .map(|&element| (element.pre_order_key(), element))
            .collect();
        ordered.sort_by(|(a, _), (b, _)| a.cmp(b));
        ordered
            .into_iter()
            .map(|(_, element)| element.id().clone())
            .collect()
    }

    /// Whether the delete moves a preserved child of `element` to a lower index among its
    /// children: whether a child of it before its last preserved child is deleted (ADR
    /// 0033).
    fn moves_preserved(&self, element: SacmElement<'_>) -> bool {
        // Its XMI metadata children are placed the same way (ADR 0042).
        let Some(last) = element
            .preserved()
            .into_iter()
            .chain(element.metadata())
            .flat_map(|placed| placed.children.iter().map(|placed| placed.index))
            .max()
        else {
            return false;
        };
        element
            .children()
            .take(last)
            .any(|child| self.contains(child.id()))
    }

    /// Every reference held by an element outside `subtree`, the deleted element's, that
    /// names a removed element, an id it holds or a freed id: by holder in pre-order, then
    /// by end in the order of [`ReferenceEnd`], then by first position, one per distinct
    /// id and end.
    fn dangling(
        &self,
        document: &'d Document,
        subtree: &[SacmElement<'d>],
    ) -> Vec<DanglingReference> {
        let in_subtree: HashSet<&ElementId> = subtree.iter().map(|element| element.id()).collect();
        // The element that holds each id a reference may dangle on: a removed
        // one, or a discard's element for a freed id. Only looked up.
        let mut owners: HashMap<&'d ElementId, SacmElement<'d>> = HashMap::new();
        let mut holders: Vec<(Vec<usize>, SacmElement<'d>)> = Vec::new();
        let mut listed: HashSet<&'d ElementId> = HashSet::new();
        let freed = self.freed.iter().copied();
        let held = self
            .elements
            .iter()
            .flat_map(|&element| held_ids(element).map(move |id| (id, element)));
        for (id, element) in freed.chain(held) {
            owners.insert(id, element);
            for holder in document.holders_of(id.as_str()) {
                if !in_subtree.contains(holder.id()) && listed.insert(holder.id()) {
                    holders.push((holder.pre_order_key(), holder));
                }
            }
        }
        holders.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut dangling = Vec::new();
        for (_, holder) in holders {
            let package = nearest_package(holder);
            // One copy of the holder's id, however many of its references
            // dangle (LIB-SEC-017).
            let shared = Arc::new(holder.id().clone());
            for &end in ReferenceEnd::ALL {
                let mut seen: BTreeSet<&ElementId> = BTreeSet::new();
                for id in holder.references(end) {
                    let Some(&owner) = owners.get(id) else {
                        continue;
                    };
                    if !seen.insert(id) {
                        continue;
                    }
                    dangling.push(DanglingReference {
                        holder: Arc::clone(&shared),
                        end,
                        id: id.clone(),
                        crosses_package: nearest_package(owner) != package,
                    });
                }
            }
        }
        dangling
    }
}

/// The cascading ends of one holder, read once for all the ids it names (LIB-SEC-029).
struct HeldEnds<'d> {
    /// The holder's [`pre_order_key`](SacmElement::pre_order_key).
    key: Vec<usize>,
    /// For each id the holder names in a cascading end, those ends, each once, in the
    /// order of the cascade's ends. Only looked up.
    ends: HashMap<&'d ElementId, Vec<ReferenceEnd>>,
}

impl<'d> HeldEnds<'d> {
    /// The ends of `ends` that apply to `holder`, in that order, read once, by the ids
    /// they hold: an end is listed once for an id it holds twice.
    fn read(holder: SacmElement<'d>, ends: &[ReferenceEnd]) -> Self {
        let mut by_id: HashMap<&'d ElementId, Vec<ReferenceEnd>> = HashMap::new();
        for &end in ends.iter().filter(|end| end.applies_to(holder.kind())) {
            for id in holder.references(end) {
                let listed = by_id.entry(id).or_default();
                if listed.last() != Some(&end) {
                    listed.push(end);
                }
            }
        }
        Self {
            key: holder.pre_order_key(),
            ends: by_id,
        }
    }
}

/// The distinct ids `end` of `holder` holds, and its distinct cross-document references,
/// which count toward the bound and are never deleted with an element (ADR 0040 D5, D7).
fn distinct(holder: SacmElement<'_>, end: ReferenceEnd) -> usize {
    let ids: BTreeSet<&ElementId> = holder.references(end).iter().collect();
    let hrefs: BTreeSet<&Href> = holder.hrefs(end).iter().collect();
    ids.len().saturating_add(hrefs.len())
}
