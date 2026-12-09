//! What an operation's checks computed, and the one change that applies it
//! (LIB-EDIT-013, ADR 0019 amendment 3).
//!
//! - **One code path.** [`check`](super::check), [`preview`](fn@super::preview) and
//!   [`apply`](super::apply) share it: each operation's `plan` runs every check, builds
//!   every refusal and returns a [`Plan`].
//! - **What a `Plan` knows.** The ids the change creates, changes and deletes
//!   ([`Plan::outcome`]) and, for a delete, the references it leaves dangling.
//! - **What each does with it.** `check` drops it; `preview` reports it; `apply` hands
//!   it to [`Plan::commit`], which cannot fail. So `preview` and `apply` agree by
//!   construction (ADR 0031).
//! - **Borrows.** A `Plan` borrows the operation, never the document, so `commit` can
//!   take the document mutably.

use super::set::ASSERTION_DECLARATION;
use super::{DanglingReference, DiscardedContent};
use std::borrow::Cow;
use std::collections::BTreeSet;

use crate::model::{
    AssertionDeclaration, Document, ElementId, ElementKind, Flag, Href, LangString,
    MultiLangString, ReferenceEnd, Snapshot, StringAttribute, Text, TextRole,
};

/// The ids a change creates, changes and deletes, in the order a
/// [`Mutation`](super::Mutation) reports them.
#[derive(Debug, Default)]
pub(super) struct Outcome {
    /// The ids created, in creation order.
    pub(super) created: Vec<ElementId>,
    /// The ids changed, in pre-order after the change.
    pub(super) changed: Vec<ElementId>,
    /// The ids deleted, in pre-order before the change.
    pub(super) deleted: Vec<ElementId>,
    /// The preserved content discarded: one entry for a discard that removes some.
    pub(super) discarded: Vec<DiscardedContent>,
}

/// What every check of one operation computed: what [`commit`](Self::commit)
/// changes. Only a `plan` builds one, once every check has passed.
#[derive(Debug)]
pub(super) enum Plan<'o> {
    /// A create: the element to add.
    Create(NewElement<'o>),
    /// An operation that changes an element and sets the value held: it
    /// changes nothing.
    Unchanged,
    /// An operation that changes a feature of `element` to `value`.
    Set {
        /// The element to change: the operation's, or one the plan found, such as the
        /// tagged value a [`SetTaggedValue`](super::SetTaggedValue) sets.
        element: Cow<'o, ElementId>,
        /// The new value of the feature.
        value: Value<'o>,
    },
    /// A reorder of the children of `parent`, or of the roots for `None`.
    Reorder {
        /// The parent, or `None` for the roots.
        parent: Option<&'o ElementId>,
        /// The ids to move, in their new order: each once, each a child of
        /// `parent` (or a root).
        order: &'o [ElementId],
        /// Whether the order changes: the ids `order` names are not in this
        /// order now.
        changes: bool,
    },
    /// A delete (ADR 0031).
    Delete(Removal),
    /// A discard of an element's preserved content that holds some (LIB-EDIT-016).
    Discard(Discard<'o>),
    /// A move to another place (ADR 0036 D1).
    Move {
        /// The element to move.
        element: &'o ElementId,
        /// The new parent, or `None` for the roots.
        parent: Option<&'o ElementId>,
        /// Its index among the parent's children (or the roots) after the
        /// move.
        position: usize,
        /// The ids the move changes, in pre-order after it.
        changed: Vec<ElementId>,
    },
    /// A copy (ADR 0036 D2).
    Copy(Copied<'o>),
}

/// What a copy adds, once its checks have passed (ADR 0036 D2).
#[derive(Debug)]
pub(super) struct Copied<'o> {
    /// The parent of the tops, or `None` for the roots.
    pub(super) parent: Option<&'o ElementId>,
    /// The captured elements.
    pub(super) snapshot: &'o Snapshot,
    /// The id of each copy, in the snapshot's order.
    pub(super) ids: Vec<ElementId>,
    /// The part ids the copies keep.
    pub(super) kept: BTreeSet<ElementId>,
    /// The last `n` generated for each kind that had one generated.
    pub(super) generated: Vec<(ElementKind, u64)>,
}

impl Plan<'_> {
    /// The ids the change creates, changes and deletes, as `commit` will
    /// make them: what [`Mutation`](super::Mutation) reports.
    pub(super) fn outcome(&self) -> Outcome {
        match self {
            Self::Create(new) => Outcome {
                created: vec![new.id.clone()],
                ..Outcome::default()
            },
            Self::Unchanged => Outcome::default(),
            Self::Set { element, .. } => Outcome {
                changed: vec![element.as_ref().clone()],
                ..Outcome::default()
            },
            // The roots' order is the document's, not an element's.
            Self::Reorder {
                parent, changes, ..
            } => Outcome {
                changed: parent.filter(|_| *changes).into_iter().cloned().collect(),
                ..Outcome::default()
            },
            Self::Delete(removal) => Outcome {
                changed: removal.changed.clone(),
                deleted: removal.deleted.clone(),
                ..Outcome::default()
            },
            Self::Discard(discard) => Outcome {
                changed: discard.removal.changed.clone(),
                deleted: discard.removal.deleted.clone(),
                discarded: vec![discard.content.clone()],
                ..Outcome::default()
            },
            Self::Move { changed, .. } => Outcome {
                changed: changed.clone(),
                ..Outcome::default()
            },
            Self::Copy(copied) => Outcome {
                created: copied.ids.clone(),
                ..Outcome::default()
            },
        }
    }

    /// The references the change leaves dangling, which it removes: only a
    /// delete and a discard have any.
    pub(super) fn dangling_references(&self) -> &[DanglingReference] {
        match self {
            Self::Delete(removal) | Self::Discard(Discard { removal, .. }) => &removal.dangling,
            _ => &[],
        }
    }

    /// Makes the change.
    ///
    /// It cannot fail: everything it relies on, the plan's checks
    /// established against the same document, which nothing has changed
    /// since.
    pub(super) fn commit(self, document: &mut Document) {
        match self {
            Self::Create(new) => new.commit(document),
            Self::Unchanged => {}
            Self::Set { element, value } => value.commit(document, &element),
            Self::Reorder {
                parent,
                order,
                changes,
            } => {
                let changed = document.reorder(parent, order);
                debug_assert_eq!(
                    changed, changes,
                    "the plan computed whether the order changes"
                );
            }
            Self::Delete(removal) => document.remove_elements(&removal.deleted, &removal.changed),
            Self::Discard(discard) => document.discard_preserved(
                discard.element,
                &discard.removal.deleted,
                &discard.removal.changed,
            ),
            Self::Move {
                element,
                parent,
                position,
                changed,
            } => {
                document.move_element(element, parent, position);
                // The fragments moved gain the bindings declared around their
                // new place (LIB-COMPAT-023): the plan listed each element
                // whose fragments do.
                let completed = document.complete_scopes(element);
                debug_assert!(
                    completed.iter().all(|id| changed.contains(id)),
                    "the plan listed each element whose fragments the move completes"
                );
            }
            Self::Copy(copied) => {
                document.insert_copy(copied.parent, copied.snapshot, &copied.ids, &copied.kept);
                // Each top's copy, with everything it contains, gains the
                // bindings declared around its place (LIB-COMPAT-023). A copy
                // is created, so no id is reported changed.
                for (_, id) in copied
                    .snapshot
                    .elements()
                    .zip(&copied.ids)
                    .filter(|(element, _)| element.is_top())
                {
                    let _ = document.complete_scopes(id);
                }
                for (kind, n) in copied.generated {
                    document.commit_generated_id(kind, n);
                }
            }
        }
    }
}

/// What a delete removes, once its checks have passed (ADR 0031).
#[derive(Debug)]
pub(super) struct Removal {
    /// Every element to delete, in pre-order: closed under containment.
    pub(super) deleted: Vec<ElementId>,
    /// Every surviving element that holds the id of a deleted one, in
    /// pre-order: each loses those ids.
    pub(super) changed: Vec<ElementId>,
    /// The references held outside the deleted element's subtree that name
    /// a deleted element, in the order of ADR 0031.
    pub(super) dangling: Vec<DanglingReference>,
}

/// What a discard of preserved content removes, once its checks have passed
/// (LIB-EDIT-016, ADR 0044 amendment 2).
#[derive(Debug)]
pub(super) struct Discard<'o> {
    /// The element whose preserved content goes.
    pub(super) element: &'o ElementId,
    /// What the reference policy removes for the freed ids: `changed` lists the element
    /// unless the policy deletes it.
    pub(super) removal: Removal,
    /// What goes, as [`Mutation::discarded`](super::Mutation::discarded) reports it.
    pub(super) content: DiscardedContent,
}

/// A new element, once the create's checks have passed: its kind, place,
/// id and features.
#[derive(Debug)]
pub(super) struct NewElement<'o> {
    /// Its kind.
    pub(super) kind: ElementKind,
    /// Its parent, which holds a role for `kind`, or `None` for a root of a
    /// package kind.
    pub(super) parent: Option<&'o ElementId>,
    /// Its id: an `NCName` not in use, given or generated.
    pub(super) id: ElementId,
    /// The `n` of a generated id, which advances the kind's counter.
    pub(super) generated: Option<u64>,
    /// What it is given besides its id and place.
    pub(super) features: Features<'o>,
}

impl NewElement<'_> {
    /// Adds the element, and advances the counter for a generated id.
    fn commit(self, document: &mut Document) {
        let Self {
            kind,
            parent,
            id,
            generated,
            features,
        } = self;
        let inserted = match features {
            Features::Name(name) => {
                document.insert_element(parent, kind, id, Some(name.clone()), None, None)
            }
            Features::Texts { content, key } => document.insert_element(
                parent,
                kind,
                id,
                None,
                Some(content.clone()),
                key.map(Cow::into_owned),
            ),
            Features::Referencing {
                name,
                flags,
                references,
                hrefs,
            } => {
                let held = references
                    .into_iter()
                    .filter(|(_, targets)| !targets.is_empty())
                    .map(|(end, targets)| (end, targets.to_vec()))
                    .collect();
                let name = Some(name.clone());
                let inserted =
                    document.insert_with_references(parent, kind, id.clone(), name, &flags, held);
                if inserted.is_ok() {
                    if let Some((end, hrefs)) = hrefs {
                        #[expect(
                            clippy::expect_used,
                            reason = "invariant: the element was just added, its kind owns the \
                                      end, which is not derived, and the plan checked the end's \
                                      bounds"
                        )]
                        document.set_hrefs(&id, end, hrefs.to_vec()).expect(
                            "invariant: the element was just added, its kind owns the end, \
                             which is not derived, and the plan checked the end's bounds",
                        );
                    }
                }
                inserted
            }
            Features::Asset {
                name,
                strings,
                location,
            } => {
                let strings = strings
                    .into_iter()
                    .filter_map(|(attribute, value)| {
                        value.map(|value| (attribute, value.to_owned()))
                    })
                    .collect();
                document.insert_asset(parent, kind, id, name.clone(), strings, location.cloned())
            }
            Features::Terminology {
                name,
                strings,
                references,
            } => {
                let strings = strings
                    .into_iter()
                    .filter_map(|(attribute, value)| {
                        value.map(|value| (attribute, value.to_owned()))
                    })
                    .collect();
                let held = references
                    .into_iter()
                    .filter(|(_, targets)| !targets.is_empty())
                    .map(|(end, targets)| (end, targets.to_vec()))
                    .collect();
                document.insert_expression_element(parent, kind, id, name.clone(), strings, held)
            }
        };
        #[expect(
            clippy::expect_used,
            reason = "invariant: the plan found the parent, whose class holds the kind, or made \
                      a root of a package kind, gave a name only to a ModelElement kind, chose \
                      an NCName id not in use, and checked each reference end's bounds"
        )]
        inserted.expect(
            "invariant: the plan found the parent, whose class holds the kind, or made a root of a \
             package kind, gave a name only to a ModelElement kind, chose an NCName id not in use, \
             and checked each reference end's bounds",
        );
        if let Some(n) = generated {
            document.commit_generated_id(kind, n);
        }
    }
}

/// What a create operation gives its new element besides its id and place.
#[derive(Debug)]
pub(super) enum Features<'o> {
    /// A `ModelElement`'s name.
    Name(&'o LangString),
    /// A `UtilityElement`'s `content`, and a `TaggedValue`'s `key`.
    Texts {
        /// The `content`.
        content: &'o MultiLangString,
        /// The `key`, given exactly for a `TaggedValue`: the operation's, or the one a
        /// [`SetTaggedValue`](super::SetTaggedValue) builds from its plain key.
        key: Option<Cow<'o, MultiLangString>>,
    },
    /// The name, flags and reference ends of an argumentation kind that
    /// references other elements.
    Referencing {
        /// The name.
        name: &'o LangString,
        /// The flags to set, each one the kind has.
        flags: Vec<(Flag, bool)>,
        /// Each end, one the kind owns, with the ids it holds, within its
        /// bounds; an end with none holds nothing.
        references: Vec<(ReferenceEnd, &'o [ElementId])>,
        /// The cross-document references of one of those ends, if the create gives any,
        /// within the end's bounds beside its ids (ADR 0040 amendment 1, A5).
        hrefs: Option<(ReferenceEnd, &'o [Href])>,
    },
    /// The name, string-valued attributes and `location` of an
    /// `ArtifactAsset` kind (ADR 0034 amendment 1).
    Asset {
        /// The name.
        name: &'o LangString,
        /// Each attribute, one the kind holds, each once, with its value
        /// held exactly, or `None` when it is not given.
        strings: Vec<(StringAttribute, Option<&'o str>)>,
        /// The `location`, given only for a `Resource`.
        location: Option<&'o MultiLangString>,
    },
    /// The name, string-valued attributes and reference ends of an
    /// `ExpressionElement` kind (ADR 0034 amendment 3).
    Terminology {
        /// The name.
        name: &'o LangString,
        /// Each attribute, one the kind holds, each once, with its value
        /// held exactly, or `None` when it is not given.
        strings: Vec<(StringAttribute, Option<&'o str>)>,
        /// Each end, one the kind owns, with the ids it holds, within its
        /// bounds; an end with none holds nothing.
        references: Vec<(ReferenceEnd, &'o [ElementId])>,
    },
}

/// The new value of one feature of an element, once the operation's checks
/// have passed and found it differs from the value held.
#[derive(Debug)]
pub(super) enum Value<'o> {
    /// The name of a `ModelElement`.
    Name(&'o LangString),
    /// The gid, or `None` to remove it.
    Gid(Option<&'o str>),
    /// A string-valued attribute the element's kind holds, or `None` to
    /// remove it.
    String(StringAttribute, Option<&'o str>),
    /// A flag the element's kind has.
    Flag(Flag, bool),
    /// The `assertionDeclaration` of an Assertion.
    Declaration(AssertionDeclaration),
    /// A role the element's kind holds, with the ids it keeps, or `None` to
    /// remove it.
    Text(TextRole, Option<Text>),
    /// The ids an end the element's kind owns is to hold, within its bounds;
    /// its cross-document references are kept.
    References(ReferenceEnd, Vec<ElementId>),
    /// The ids and the cross-document references an end the element's kind owns is to
    /// hold, within its bounds.
    ///
    /// It is what [`SetReferences`](super::SetReferences) sets, replacing both lists
    /// (ADR 0040 D7, amendment 1 A5).
    Replaced(ReferenceEnd, Vec<ElementId>, Vec<Href>),
    /// The cross-document references an end the element's kind owns is to
    /// hold, within its bounds; its ids are kept.
    Hrefs(ReferenceEnd, Vec<Href>),
}

impl Value<'_> {
    /// Sets the feature of `element`, which the plan found in the document.
    fn commit(self, document: &mut Document, element: &ElementId) {
        match self {
            Self::Name(name) => document.replace_name(element, name.clone()),
            #[expect(clippy::expect_used, reason = "invariant: the plan found the element")]
            Self::Gid(gid) => document
                .set_gid(element, gid.map(str::to_owned))
                .expect("invariant: the plan found the element"),
            #[expect(
                clippy::expect_used,
                reason = "invariant: the plan found the element, and its kind holds the attribute"
            )]
            Self::String(attribute, value) => document
                .set_string(element, attribute, value.map(str::to_owned))
                .expect("invariant: the plan found the element, and its kind holds the attribute"),
            Self::Flag(flag, value) => {
                #[expect(
                    clippy::expect_used,
                    reason = "invariant: the plan found the element, and its kind has the flag"
                )]
                document
                    .set_flag(element, flag, value)
                    .expect("invariant: the plan found the element, and its kind has the flag");
                // The flag is given now: it replaces an attribute of its name
                // kept as preserved content, whose value was no literal (ADR
                // 0035).
                document.replace_preserved_attribute(element, flag.name());
            }
            Self::Declaration(declaration) => {
                #[expect(
                    clippy::expect_used,
                    reason = "invariant: the plan found the element, and it is an Assertion"
                )]
                document
                    .set_declaration(element, declaration)
                    .expect("invariant: the plan found the element, and it is an Assertion");
                document.replace_preserved_attribute(element, ASSERTION_DECLARATION);
            }
            #[expect(
                clippy::expect_used,
                reason = "invariant: the plan found the element, its kind holds the role, and \
                          the text keeps only the role's own ids"
            )]
            Self::Text(role, Some(text)) => document.set_text(element, role, text).expect(
                "invariant: the plan found the element, its kind holds the role, and the text \
                 keeps only the role's own ids",
            ),
            Self::Text(role, None) => document.remove_text(element, role),
            Self::Replaced(end, ids, hrefs) => {
                // The ids first: the hrefs are counted against the ids the
                // end holds when they are set.
                Self::References(end, ids).commit(document, element);
                Self::Hrefs(end, hrefs).commit(document, element);
            }
            #[expect(
                clippy::expect_used,
                reason = "invariant: the plan found the element, its kind owns the end, which \
                          is not derived, and the ids and hrefs are within its bounds"
            )]
            Self::Hrefs(end, hrefs) => document.set_hrefs(element, end, hrefs).expect(
                "invariant: the plan found the element, its kind owns the end, which is not \
                 derived, and the ids and hrefs are within its bounds",
            ),
            Self::References(end, ids) => {
                let sets = !ids.is_empty();
                #[expect(
                    clippy::expect_used,
                    reason = "invariant: the plan found the element, its kind owns the end, and \
                              the ids are within its bounds and not empty"
                )]
                document.set_references(element, end, ids).expect(
                    "invariant: the plan found the element, its kind owns the end, and the ids \
                     are within its bounds and not empty",
                );
                // The end is given now: it replaces an attribute of its name
                // kept as preserved content, which held no id (ADR 0033).
                if sets {
                    document.replace_preserved_attribute(element, end.name());
                }
            }
        }
    }
}
