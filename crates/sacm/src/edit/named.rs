//! The checks that no edit removes an `xmi:id` that is still named, and that
//! no copy brings in XMI metadata naming an id the target lacks
//! (LIB-EDIT-026; XML Schema Part 1 §3.3.4 clause 1).
//!
//! - **After the operation's own checks,** before LIB-EDIT-025's text check.
//! - **Typed references first** ([`EditError::PartReference`]): by holder in
//!   pre-order, then by end in [`ReferenceEnd::ALL`] order, then by position.
//! - **Then XMI metadata** ([`EditError::MetadataReference`]): the
//!   document's, then each remaining element's in pre-order, with the tokens
//!   a strict write checks (SACM23-XMI-019), through the same walk.
//! - **Only when an id is freed.** A delete always frees some; a text set
//!   only when it drops a value or the text; a discard of preserved content
//!   when the content holds an `xmi:id` or its policy deletes an element.

use std::collections::{BTreeSet, HashSet};
use std::ops::ControlFlow;

use super::EditError;
use super::plan::{Copied, Discard, Plan, Removal, Value};
use crate::model::{
    CapturedElement, Document, ElementId, LangString, Preserved, ReferenceEnd, SacmElement, Text,
    TextRole,
};
use crate::validation::{Found, tokens, walk_fragments, walk_held};

/// Refuses `plan` if it removes an `xmi:id` that a remaining reference end
/// or XMI metadata names, or, for a copy, brings in metadata naming no id of
/// the target.
pub(super) fn check(document: &Document, plan: &Plan<'_>) -> Result<(), EditError> {
    match plan {
        Plan::Delete(removal) => check_delete(document, removal, None),
        Plan::Discard(Discard {
            element, removal, ..
        }) => check_delete(document, removal, document.get(element)),
        Plan::Set {
            element,
            value: Value::Text(role, text),
        } => check_text(document, element, *role, text.as_ref()),
        Plan::Copy(copied) => check_copy(document, copied),
        _ => Ok(()),
    }
}

/// Delete checks 5 and 6: no remaining reference end names the `xmi:id` of a
/// deleted name or text, and no XMI metadata outside the deleted elements
/// names an id they held. A reference to a deleted element, or to the id of
/// its preserved content or metadata, is the delete policies' (check 3).
///
/// For a discard (checks 4 and 5), `discarding` is the element whose
/// preserved content goes: the ids of that content are freed too, and the
/// element's own XMI metadata is looked at unless its policy deletes it.
fn check_delete(
    document: &Document,
    removal: &Removal,
    discarding: Option<SacmElement<'_>>,
) -> Result<(), EditError> {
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
        .chain(
            discarding
                .and_then(SacmElement::preserved)
                .into_iter()
                .flat_map(|held| &held.ids),
        )
        .map(ElementId::as_str)
        .collect();
    // A discard whose content holds no `xmi:id` and whose policy deletes
    // nothing frees no id.
    if freed.is_empty() {
        return Ok(());
    }
    first_metadata(document, &freed, |element| {
        (!deleted.contains(element.id())).then(|| element.metadata_parts().collect())
    })
}

/// The text-set check: `SetContent`, `SetKey`, `SetLocation` and
/// `SetTaggedValue` free the ids of the values beyond the new length, and of
/// their metadata, and a removal frees all of the text's.
fn check_text(
    document: &Document,
    element: &ElementId,
    role: TextRole,
    new: Option<&Text>,
) -> Result<(), EditError> {
    let Some(target) = document.get(element) else {
        return Ok(());
    };
    let Some(held) = target.text(role) else {
        return Ok(());
    };
    let kept: BTreeSet<&str> = new.into_iter().flat_map(text_ids).collect();
    let freed: BTreeSet<&str> = text_ids(held).filter(|id| !kept.contains(id)).collect();
    if freed.is_empty() {
        return Ok(());
    }
    // The edited element's `expression`s as the set leaves them: its name's,
    // its other texts', and the new text's. One of the text it replaces goes
    // with it.
    let expressions: BTreeSet<&str> = target
        .name()
        .into_iter()
        .chain(TextRole::ALL.into_iter().flat_map(|other| {
            let text = if other == role {
                new
            } else {
                target.text(other)
            };
            text.into_iter().flat_map(|text| text.value().values())
        }))
        .filter_map(LangString::expression)
        .map(ElementId::as_str)
        .collect();
    first_referrer(document, &freed, |holder, end, id| {
        holder != element || end != ReferenceEnd::Expression || expressions.contains(id)
    })?;
    // The target's metadata is in `fragment_holders` already when it holds a child (LIB-PERF-005).
    first_metadata(document, &freed, |found| {
        if found.id() != element {
            return Some(found.metadata_parts().collect());
        }
        // The edited element's metadata as the set leaves it: the metadata
        // of removed values goes with them.
        let texts = TextRole::ALL.into_iter().flat_map(|other| {
            let text = if other == role {
                new
            } else {
                found.text(other)
            };
            text.into_iter().flat_map(Text::metadata)
        });
        Some(
            found
                .metadata()
                .into_iter()
                .chain(found.name_metadata())
                .chain(texts)
                .collect(),
        )
    })
}

/// Copy check 7: each copied element, in pre-order, each `IDREF` token of its
/// XMI metadata names an `xmi:id` of the target after the copy.
fn check_copy(document: &Document, copied: &Copied<'_>) -> Result<(), EditError> {
    let elements = || copied.snapshot.elements();
    let brought: BTreeSet<&str> = copied
        .ids
        .iter()
        .chain(&copied.kept)
        .chain(elements().flat_map(CapturedElement::preserved_ids))
        .chain(elements().flat_map(CapturedElement::metadata_ids))
        .map(ElementId::as_str)
        .collect();
    let names = |token: &str| document.is_id_in_use(token) || brought.contains(token);
    for (element, id) in elements().zip(&copied.ids) {
        for metadata in element.metadata() {
            let found = walk_fragments(metadata, &mut |item| match item {
                Found::Reference { carrier, attribute } => {
                    match tokens(&attribute.value).find(|token| !names(token)) {
                        Some(token) => ControlFlow::Break(EditError::MetadataReference {
                            holder: Some(id.clone()),
                            element: carrier.written(),
                            attribute: attribute.name.written(),
                            id: ElementId::new(token),
                        }),
                        None => ControlFlow::Continue(()),
                    }
                }
                Found::Id { .. } => ControlFlow::Continue(()),
            });
            if let ControlFlow::Break(error) = found {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// The ids of the name, `content`, `key` and `location` of `element`, and of
/// their values.
pub(super) fn part_ids(element: SacmElement<'_>) -> impl Iterator<Item = &ElementId> {
    element.name_id().into_iter().chain(
        TextRole::ALL
            .into_iter()
            .filter_map(move |role| element.text(role))
            .flat_map(Text::ids),
    )
}

/// The ids of `text`, its values and its metadata.
fn text_ids(text: &Text) -> impl Iterator<Item = &str> {
    text.ids()
        .chain(text.metadata().flat_map(|metadata| &metadata.ids))
        .map(ElementId::as_str)
}

/// Refuses as [`EditError::PartReference`] the first reference that names an
/// id of `freed` and that `keeps` (given its holder, end and id) counts: by
/// holder in pre-order, then by end in [`ReferenceEnd::ALL`] order, then by
/// position. The holders are ordered by their slot paths, not by a walk of
/// the document (LIB-PERF-005), and each holder's ends are read once, however
/// many of the ids it names (LIB-SEC-029).
fn first_referrer(
    document: &Document,
    freed: &BTreeSet<&str>,
    keeps: impl Fn(&ElementId, ReferenceEnd, &str) -> bool,
) -> Result<(), EditError> {
    // Each holder once; only looked up.
    let mut seen: HashSet<&ElementId> = HashSet::new();
    let mut holders: Vec<(Vec<usize>, SacmElement<'_>)> = Vec::new();
    for id in freed {
        for holder in document.holders_of(id) {
            if seen.insert(holder.id()) {
                holders.push((holder.pre_order_key(), holder));
            }
        }
    }
    holders.sort_by(|(a, _), (b, _)| a.cmp(b));
    for (_, holder) in holders {
        for &end in ReferenceEnd::ALL {
            let first = holder.references(end).iter().find(|held| {
                freed.contains(held.as_str()) && keeps(holder.id(), end, held.as_str())
            });
            if let Some(held) = first {
                return Err(EditError::PartReference {
                    holder: holder.id().clone(),
                    end: end.name(),
                    id: held.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Refuses as [`EditError::MetadataReference`] the first token of XMI
/// metadata that names an id of `freed`: the document's own metadata first,
/// then each element's in pre-order, as `metadata_of` gives it (`None`
/// skips the element), in event, attribute and token order.
///
/// Only a child element of metadata can name an id, so the elements visited
/// are those whose metadata holds a child, not every element of the document
/// (LIB-PERF-005).
fn first_metadata<'d>(
    document: &'d Document,
    freed: &BTreeSet<&str>,
    metadata_of: impl Fn(SacmElement<'d>) -> Option<Vec<&'d Preserved>>,
) -> Result<(), EditError> {
    let mut named = |holder: Option<&ElementId>, item: Found<'_>| match item {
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
    // The walk `Document::metadata_named_elements` reads too (LIB-API-030).
    let holders = document.metadata_fragment_holders();
    match walk_held(document, holders, metadata_of, &mut named) {
        ControlFlow::Break(error) => Err(error),
        ControlFlow::Continue(()) => Ok(()),
    }
}
