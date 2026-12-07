//! The delete planner and the LIB-EDIT-026 delete checks of 0.5.2, which walk
//! the whole document: the reference that `edit::preview_delete_by_walk` gives
//! a test to compare [`edit::preview`](fn@super::preview) of a delete with
//! (LIB-PERF-005).
//!
//! Kept verbatim but for the policies, read through `DeleteElement`'s getters.
//! Only built with the `test-support` feature.
#![expect(
    clippy::indexing_slicing,
    reason = "invariant: a handle or walk position this module made indexes the arena or \
              table it was made for"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::ControlFlow;
use std::sync::Arc;

use super::delete::is_bound_end;
use super::named::part_ids;
use super::plan::{Plan, Removal};
use super::{
    CrossPackageReferencePolicy, DanglingReference, DeleteElement, EditError, PackageDeletePolicy,
    ReferenceDeletePolicy,
};
use crate::model::{
    AbstractClass, Document, ElementId, Href, Preserved, ReferenceEnd, SacmElement,
};
use crate::validation::{Found, tokens, walk_document, walk_fragments};

/// Runs every check of `delete` as 0.5.2 did, and returns what it removes.
pub(super) fn plan(
    delete: &DeleteElement,
    document: &Document,
) -> Result<Plan<'static>, EditError> {
    let Some(target) = document.get(delete.element()) else {
        return Err(EditError::ElementNotFound {
            element: delete.element().clone(),
        });
    };
    let tree = Tree::of(document);
    let Some(start) = tree.position(target.id()) else {
        return Err(EditError::ElementNotFound {
            element: delete.element().clone(),
        });
    };
    let subtree = tree.subtree(start);
    let rejects_non_empty = delete.package_policy() == PackageDeletePolicy::RejectIfNonEmpty;
    if rejects_non_empty {
        let contained = tree.contained(start);
        if contained > 0 {
            return Err(EditError::NotEmpty {
                element: delete.element().clone(),
                contained,
            });
        }
    }

    let (deleted, mut holders) = tree.deleted(subtree.clone(), delete.reference_policy());
    let dangling = tree.dangling(&subtree, &deleted);
    for reference in &dangling {
        if reference.crosses_package()
            && delete.cross_package_policy()
                == CrossPackageReferencePolicy::RejectIfExternalReferencesExist
        {
            return Err(EditError::CrossPackageReference {
                holder: reference.holder().clone(),
                end: reference.end().name(),
                id: reference.id().clone(),
            });
        }
        if delete.reference_policy() == ReferenceDeletePolicy::RejectIfReferenced {
            return Err(EditError::Referenced {
                holder: reference.holder().clone(),
                end: reference.end().name(),
                id: reference.id().clone(),
            });
        }
    }
    // Check 4 (LIB-EDIT-019, ADR 0039 D5): the package policy guards each
    // interface or binding the delete removes for its bound: the first in
    // pre-order that contains more than `UtilityElement`s refuses.
    if rejects_non_empty {
        holders.sort_unstable();
        if let Some((holder, contained)) = holders
            .iter()
            .map(|&holder| (holder, tree.contained(holder)))
            .find(|&(_, contained)| contained > 0)
        {
            return Err(EditError::NotEmpty {
                element: tree.elements[holder].id().clone(),
                contained,
            });
        }
    }

    // The holders that survive lose the deleted ids, and a survivor whose
    // preserved child comes after a deleted child of it has that child
    // moved to a lower index (ADR 0033): both change, in pre-order.
    let mut is_changed = vec![false; tree.elements.len()];
    for reference in &dangling {
        if let Some(position) = tree.position(reference.holder()) {
            is_changed[position] = true;
        }
    }
    for (position, element) in tree.elements.iter().enumerate() {
        if !deleted[position] && tree.moves_preserved(*element, &deleted) {
            is_changed[position] = true;
        }
    }
    let changed: Vec<ElementId> = tree
        .elements
        .iter()
        .enumerate()
        .filter(|&(position, _)| is_changed[position] && !deleted[position])
        .map(|(_, element)| element.id().clone())
        .collect();
    let deleted = tree
        .elements
        .iter()
        .zip(&deleted)
        .filter(|(_, gone)| **gone)
        .map(|(element, _)| element.id().clone())
        .collect();
    Ok(Plan::Delete(Removal {
        deleted,
        changed,
        dangling,
    }))
}

/// The document in pre-order, with what a delete needs to know of each
/// element by its position: the end of its subtree and its nearest package.
/// Built in linear time.
struct Tree<'d> {
    /// Every element, in pre-order.
    elements: Vec<SacmElement<'d>>,
    /// The position of each element, by id. Only looked up.
    ///
    /// A preserved id (ADR 0033) has the position of the element whose preserved content
    /// holds it, which goes with it.
    positions: HashMap<&'d ElementId, usize>,
    /// The position after the last element of each element's subtree: a
    /// subtree is a range of the pre-order.
    ends: Vec<usize>,
    /// The position of each element's nearest package: itself or its
    /// closest ancestor of a package kind (every root is one).
    packages: Vec<Option<usize>>,
}

impl<'d> Tree<'d> {
    /// The tree of `document`.
    fn of(document: &'d Document) -> Self {
        let elements: Vec<SacmElement<'d>> = document.elements().collect();
        let positions: HashMap<&'d ElementId, usize> = elements
            .iter()
            .enumerate()
            .flat_map(|(position, element)| {
                let preserved = element
                    .preserved()
                    .map_or(&[][..], |held| held.ids.as_slice());
                // The ids of its XMI metadata are its own too (ADR 0042 D5).
                let metadata = element.metadata_parts().flat_map(|held| held.ids.iter());
                std::iter::once(element.id())
                    .chain(preserved)
                    .chain(metadata)
                    .map(move |id| (id, position))
            })
            .collect();
        let parents: Vec<Option<usize>> = elements
            .iter()
            .map(|element| {
                element
                    .parent()
                    .and_then(|parent| positions.get(parent.id()).copied())
            })
            .collect();
        // A parent precedes its children, so each element's package is known
        // when it is reached, and each subtree's end once its last element
        // is: the subtree of a parent ends where its last child's ends.
        let mut packages: Vec<Option<usize>> = Vec::with_capacity(elements.len());
        for (position, element) in elements.iter().enumerate() {
            let package = if element.kind().is_package() {
                Some(position)
            } else {
                parents[position].and_then(|parent| packages.get(parent).copied().flatten())
            };
            packages.push(package);
        }
        let mut ends: Vec<usize> = (1..=elements.len()).collect();
        for position in (0..elements.len()).rev() {
            if let Some(parent) = parents[position] {
                let end = ends[position];
                if let Some(parent_end) = ends.get_mut(parent) {
                    *parent_end = (*parent_end).max(end);
                }
            }
        }
        Self {
            elements,
            positions,
            ends,
            packages,
        }
    }

    /// The position of the element `id`, if the document has it.
    fn position(&self, id: &ElementId) -> Option<usize> {
        self.positions.get(id).copied()
    }

    /// The positions of the subtree of the element at `position`.
    fn subtree(&self, position: usize) -> std::ops::Range<usize> {
        position..self.ends.get(position).copied().unwrap_or(position)
    }

    /// Whether deleting `deleted` moves a preserved child of `element` to a
    /// lower index among its children: whether a child of it before its last
    /// preserved child is deleted (ADR 0033).
    fn moves_preserved(&self, element: SacmElement<'_>, deleted: &[bool]) -> bool {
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
            .any(|child| self.is_deleted(deleted, child.id()))
    }

    /// Whether `id` names an element of `deleted`.
    fn is_deleted(&self, deleted: &[bool], id: &ElementId) -> bool {
        self.position(id)
            .is_some_and(|position| deleted.get(position).copied().unwrap_or(false))
    }

    /// The elements to delete, by position: the subtree `subtree`, plus each
    /// relationship, interface and binding `policy` deletes, with its
    /// subtree, to a fixpoint; and the positions of the interfaces and
    /// bindings it deletes for their bound, which the package policy guards
    /// (LIB-EDIT-019, ADR 0039 D5).
    fn deleted(
        &self,
        subtree: std::ops::Range<usize>,
        policy: ReferenceDeletePolicy,
    ) -> (Vec<bool>, Vec<usize>) {
        let mut deleted = vec![false; self.elements.len()];
        let mut pending: Vec<usize> = Vec::new();
        let mut holders: Vec<usize> = Vec::new();
        for position in subtree {
            deleted[position] = true;
            pending.push(position);
        }
        if policy == ReferenceDeletePolicy::RejectIfReferenced {
            return (deleted, holders);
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
        // and each of these ends, the distinct ids not yet deleted, and each
        // distinct id is one trigger, so each reference is looked at once and
        // the fixpoint is linear in the number of references.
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
        let mut triggers: HashMap<&ElementId, Vec<(usize, ReferenceEnd)>> = HashMap::new();
        let mut remaining: HashMap<(usize, ReferenceEnd), usize> = HashMap::new();
        for (position, element) in self.elements.iter().enumerate() {
            for &end in ends.iter().filter(|end| end.applies_to(element.kind())) {
                let distinct: BTreeSet<&ElementId> = element.references(end).iter().collect();
                // A cross-document reference counts toward the bound and is
                // never deleted with an element (ADR 0040 D5, D7).
                let hrefs: BTreeSet<&Href> = element.hrefs(end).iter().collect();
                remaining.insert((position, end), distinct.len() + hrefs.len());
                for id in distinct {
                    triggers.entry(id).or_default().push((position, end));
                }
            }
        }
        // Each element enters `pending` once, when it is first deleted; the
        // ids of its preserved content go with it (ADR 0033).
        while let Some(position) = pending.pop() {
            let element = self.elements[position];
            let preserved = element
                .preserved()
                .map_or(&[][..], |held| held.ids.as_slice());
            let metadata = element.metadata_parts().flat_map(|held| held.ids.iter());
            let held = std::iter::once(element.id())
                .chain(preserved)
                .chain(metadata)
                .filter_map(|id| triggers.get(id))
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            for (holder, end) in held {
                if deleted[holder] {
                    continue;
                }
                let goes = match remaining.get_mut(&(holder, end)) {
                    // The bound rule: the holder goes once the end is left
                    // below its lower bound. Each end keeps its own count.
                    Some(left) if by_bound(end) => {
                        *left = left.saturating_sub(1);
                        *left < end.lower_bound()
                    }
                    // Any id of a deleted element in a cascading end.
                    _ => true,
                };
                if !goes {
                    continue;
                }
                if is_bound_end(end) {
                    holders.push(holder);
                }
                for inner in self.subtree(holder) {
                    if !deleted[inner] {
                        deleted[inner] = true;
                        pending.push(inner);
                    }
                }
            }
        }
        (deleted, holders)
    }

    /// How many elements deleting the element at `position` removes that
    /// [`PackageDeletePolicy::RejectIfNonEmpty`] refuses: each element of its
    /// subtree but itself that is no `UtilityElement`, each preserved child
    /// element anywhere in its subtree (ADR 0033; preserved attributes and
    /// text do not count), and each proxy anywhere in its subtree, a child
    /// held in another document (ADR 0040 amendment 1, A4).
    fn contained(&self, position: usize) -> usize {
        let subtree = self.subtree(position);
        let preserved: usize = subtree
            .clone()
            .map(|inner| {
                let element = self.elements[inner];
                element
                    .preserved()
                    .map_or(0, Preserved::element_count)
                    .saturating_add(element.proxies().len())
            })
            .sum();
        subtree
            .skip(1)
            .filter(|&inner| {
                !self.elements[inner]
                    .kind()
                    .is_a(AbstractClass::UtilityElement)
            })
            .count()
            .saturating_add(preserved)
    }

    /// Every reference held by an element outside `subtree` that names an
    /// element of `deleted`: by holder in pre-order, then by end in the
    /// order of [`ReferenceEnd`], then by first position, one per distinct
    /// id and end.
    fn dangling(
        &self,
        subtree: &std::ops::Range<usize>,
        deleted: &[bool],
    ) -> Vec<DanglingReference> {
        let mut dangling = Vec::new();
        for (position, holder) in self.elements.iter().enumerate() {
            if subtree.contains(&position) {
                continue;
            }
            // One copy of the holder's id, however many of its references
            // dangle, made for the first that does (LIB-SEC-017).
            let mut shared: Option<Arc<ElementId>> = None;
            for &end in ReferenceEnd::ALL {
                let mut seen: BTreeSet<&ElementId> = BTreeSet::new();
                for id in holder.references(end) {
                    if !self.is_deleted(deleted, id) || !seen.insert(id) {
                        continue;
                    }
                    let named = self.position(id).and_then(|named| self.packages[named]);
                    dangling.push(DanglingReference {
                        holder: Arc::clone(
                            shared.get_or_insert_with(|| Arc::new(holder.id().clone())),
                        ),
                        end,
                        id: id.clone(),
                        crosses_package: named != self.packages[position],
                    });
                }
            }
        }
        dangling
    }
}

/// Delete checks 5 and 6: no remaining reference end names the `xmi:id` of a
/// deleted name or text, and no XMI metadata outside the deleted elements
/// names an id they held. A reference to a deleted element, or to the id of
/// its preserved content or metadata, is the delete policies' (check 3).
pub(super) fn check_delete(document: &Document, removal: &Removal) -> Result<(), EditError> {
    let deleted: BTreeSet<&ElementId> = removal.deleted.iter().collect();
    let elements: Vec<SacmElement<'_>> = removal
        .deleted
        .iter()
        .filter_map(|id| document.get(id))
        .collect();
    let parts: BTreeSet<&str> = elements
        .iter()
        .flat_map(|element| part_ids(*element))
        .map(ElementId::as_str)
        .collect();
    first_referrer(document, &parts, |holder, _, _| !deleted.contains(holder))?;
    let freed: BTreeSet<&str> = elements
        .iter()
        .flat_map(|&element| {
            std::iter::once(element.id())
                .chain(part_ids(element))
                .chain(element.preserved().into_iter().flat_map(|held| &held.ids))
                .chain(element.metadata_parts().flat_map(|held| &held.ids))
        })
        .map(ElementId::as_str)
        .collect();
    first_metadata(document, &freed, |element| {
        (!deleted.contains(element.id())).then(|| element.metadata_parts().collect())
    })
}

/// Refuses as [`EditError::PartReference`] the first reference that names an
/// id of `freed` and that `keeps` (given its holder, end and id) counts: by
/// holder in pre-order, then by end in [`ReferenceEnd::ALL`] order, then by
/// position.
fn first_referrer(
    document: &Document,
    freed: &BTreeSet<&str>,
    keeps: impl Fn(&ElementId, ReferenceEnd, &str) -> bool,
) -> Result<(), EditError> {
    let referrers: Vec<_> = freed
        .iter()
        .flat_map(|id| {
            document
                .referrers(id)
                .into_iter()
                .map(move |referrer| (referrer, *id))
        })
        .filter(|(referrer, id)| keeps(referrer.holder().id(), referrer.end(), id))
        .collect();
    if referrers.is_empty() {
        return Ok(());
    }
    let order: BTreeMap<&ElementId, usize> = document
        .elements()
        .enumerate()
        .map(|(index, element)| (element.id(), index))
        .collect();
    let rank = |end: ReferenceEnd| ReferenceEnd::ALL.iter().position(|other| *other == end);
    let first = referrers.into_iter().min_by_key(|(referrer, _)| {
        (
            order.get(referrer.holder().id()).copied(),
            rank(referrer.end()),
            referrer.position(),
        )
    });
    match first {
        Some((referrer, id)) => Err(EditError::PartReference {
            holder: referrer.holder().id().clone(),
            end: referrer.end().name(),
            id: ElementId::new(id),
        }),
        None => Ok(()),
    }
}

/// Refuses as [`EditError::MetadataReference`] the first token of XMI
/// metadata that names an id of `freed`: the document's own metadata first,
/// then each element's in pre-order, as `metadata_of` gives it (`None`
/// skips the element), in event, attribute and token order.
fn first_metadata<'d>(
    document: &'d Document,
    freed: &BTreeSet<&str>,
    metadata_of: impl Fn(SacmElement<'d>) -> Option<Vec<&'d Preserved>>,
) -> Result<(), EditError> {
    let named = |holder: Option<&ElementId>, item: Found<'_>| match item {
        Found::Reference { carrier, attribute } => {
            match tokens(&attribute.value).find(|token| freed.contains(token)) {
                Some(token) => ControlFlow::Break(EditError::MetadataReference {
                    holder: holder.cloned(),
                    element: carrier.written(),
                    attribute: attribute.name.written(),
                    id: ElementId::new(token),
                }),
                None => ControlFlow::Continue(()),
            }
        }
        Found::Id { .. } => ControlFlow::Continue(()),
    };
    if let Some(metadata) = document.document_metadata() {
        if let ControlFlow::Break(error) = walk_document(metadata, &mut |item| named(None, item)) {
            return Err(error);
        }
    }
    for element in document.elements() {
        let Some(parts) = metadata_of(element) else {
            continue;
        };
        for metadata in parts {
            let walked = walk_fragments(metadata, &mut |item| named(Some(element.id()), item));
            if let ControlFlow::Break(error) = walked {
                return Err(error);
            }
        }
    }
    Ok(())
}
