//! The copy operation (LIB-EDIT-018; ADR 0036 D2).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use super::EditError;
use super::plan::{Copied, Plan};
use super::references::distinct_count;
use crate::model::{
    CapturedElement, Document, ElementId, ElementKind, ReferenceEnd, SacmElement, Snapshot, admits,
    is_ncname,
};

/// Copies elements of a source [`Document`], each with everything it contains, into a
/// target: so that an application can accept a draft built in another document.
///
/// - **Where.** Under a parent of the target ([`new`](Self::new)) or as roots
///   ([`root`](Self::root)), after the last child or root, in the order given.
/// - **Captured when built.** The source may change or go afterwards. An element listed
///   twice, or inside another listed element, is copied once.
/// - **Apply it** with [`edit::apply`](super::apply) to the target, which may be the
///   source itself. [`apply`](super::apply#copies) lists the checks, in order.
/// - **The [`Mutation`](super::Mutation)** lists the created ids in
///   [`source_ids`](Self::source_ids) order, and changes and deletes nothing.
/// - **Not serialized,** the one operation that is not: with the `serde` feature,
///   serializing it, or anything that holds one, is an error (ADR 0030 amendment 2). A
///   JSON client builds a draft with creates instead.
///
/// What a copy keeps:
///
/// - **Its id,** when that is an XML `NCName` free in the target: no element, name,
///   `content`, `key`, `location`, `value`, preserved content or XMI metadata holds
///   it, and no reference names it.
/// - **A generated id otherwise,** such as `claim_3`, that avoids every id the copy keeps
///   or names and every reserved id ([`Document::reserve_ids`]).
/// - **A part's `xmi:id`** (a name, `content`, `key`, `location` or `value`), when it is
///   an `NCName` free in the target. Otherwise the part is copied without one.
/// - **Reserved ids.** By default the copy keeps an element's or a part's id that is
///   reserved but free in the target, as cut and paste needs.
///   [`avoiding_reserved`](Self::avoiding_reserved) treats a reserved id as taken.
/// - **References.** A reference to a copied element names its copy; every other
///   reference is kept as written.
/// - **Everything else, exactly,** preserved content and the gid included. So a copy
///   within one document repeats each gid, which
///   [`validate`](crate::validation::validate) reports (SACM-ID-003).
/// - **Namespace bindings.** Preserved content and XMI metadata gain the namespace
///   bindings declared around their new place that they lack, as a read of the written
///   file records them (LIB-COMPAT-023); none is removed. XMI metadata keeps no binding
///   only its dropped `xmi:uuid` used.
/// - **Cost.** Proportional to the elements copied, plus the preserved and metadata
///   elements copied times the bindings declared around the new place.
/// - **Texts are not checked.** A source document holds only text that `xmi::read` or an
///   edit accepted (LIB-EDIT-025).
/// - **A strict write refuses what it copies** where it would refuse the source:
///   preserved content, or XMI metadata whose `xmi:id` is no `NCName`
///   ([`xmi::write`](crate::xmi::write#round-trip)).
/// - **Metadata names an id of the target.** Each `IDREF` token of copied XMI metadata
///   must name an `xmi:id` of the target after the copy; otherwise it is
///   [`EditError::MetadataReference`], naming the copy (LIB-EDIT-026).
///
/// # Examples
///
/// Accept a draft of a claim and its inference, built in a scratch document,
/// into a package whose ids clash:
///
/// ```
/// use sacm::edit::{self, CopyElements, CreateArgumentPackage, CreateAssertedInference, CreateClaim};
/// use sacm::model::{Document, LangString};
///
/// let name = LangString::new;
/// let mut target = Document::new();
/// edit::apply(&mut target, CreateArgumentPackage::root(name("Arguments")).with_id("p"))?;
/// edit::apply(&mut target, CreateClaim::new("p", name("The system is safe")).with_id("top"))?;
/// edit::apply(&mut target, CreateClaim::new("p", name("Taken")).with_id("h1"))?;
///
/// let mut draft = Document::new();
/// edit::apply(&mut draft, CreateArgumentPackage::root(name("Draft")).with_id("d"))?;
/// edit::apply(&mut draft, CreateClaim::new("d", name("H1 is mitigated")).with_id("h1"))?;
/// edit::apply(&mut draft, CreateClaim::new("d", name("Placeholder")).with_id("top"))?;
/// edit::apply(&mut draft, CreateAssertedInference::new("d", name("I1"), ["h1"], "top").with_id("i1"))?;
///
/// // `top` is not copied, so the inference's target is the target's `top`.
/// let copy = CopyElements::new(&draft, ["h1", "i1"], "p")?;
/// let mutation = edit::apply(&mut target, copy.clone())?;
/// let mapping: Vec<(&str, &str)> = copy
///     .source_ids()
///     .iter()
///     .zip(mutation.created_ids())
///     .map(|(from, to)| (from.as_str(), to.as_str()))
///     .collect();
/// assert_eq!(mapping, [("h1", "claim_1"), ("i1", "i1")]);
/// let inference = target.get("i1").expect("copied");
/// assert_eq!(inference.sources()[0].as_str(), "claim_1");
/// assert_eq!(inference.target().map(|id| id.as_str()), Some("top"));
/// # Ok::<(), sacm::edit::EditError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct CopyElements {
    parent: Option<ElementId>,
    copied: Arc<Snapshot>,
    /// Whether reserved ids of the target count as taken ([`Self::avoiding_reserved`]).
    avoid_reserved: bool,
}

impl CopyElements {
    /// Copies `elements` of `source`, each with everything it contains, as
    /// the last children of `parent`, in the order given.
    ///
    /// # Errors
    ///
    /// [`EditError::ElementNotFound`] for the first id, in order, that names no element of
    /// `source`. The id of a name, `content`, `key`, `location` or `value` names no
    /// element.
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::edit::{self, CopyElements, CreateArgumentPackage, CreateClaim, EditError};
    /// use sacm::model::Document;
    ///
    /// let mut draft = Document::new();
    /// edit::apply(&mut draft, CreateArgumentPackage::root("Draft").with_id("d"))?;
    /// edit::apply(&mut draft, CreateClaim::new("d", "The brake is safe").with_id("c1"))?;
    /// let mut target = Document::new();
    /// edit::apply(&mut target, CreateArgumentPackage::root("Arguments").with_id("p"))?;
    ///
    /// // The draft has no `c2`: refused when the copy is built.
    /// let error = CopyElements::new(&draft, ["c1", "c2"], "p").unwrap_err();
    /// assert_eq!(error.to_string(), "the document has no element \"c2\" to edit");
    ///
    /// let copy = CopyElements::new(&draft, ["c1"], "p")?;
    /// let mutation = edit::apply(&mut target, copy)?;
    /// assert_eq!(mutation.created_ids()[0].as_str(), "c1");
    /// let parent = target.get("c1").and_then(|claim| claim.parent());
    /// assert_eq!(parent.map(|parent| parent.id().as_str()), Some("p"));
    /// # Ok::<(), EditError>(())
    /// ```
    pub fn new(
        source: &Document,
        elements: impl IntoIterator<Item = impl Into<ElementId>>,
        parent: impl Into<ElementId>,
    ) -> Result<Self, EditError> {
        Self::captured(source, elements, Some(parent.into()))
    }

    /// Copies `elements` of `source`, each with everything it contains, as
    /// the last roots, in the order given. Each must be a package.
    ///
    /// # Errors
    ///
    /// [`EditError::ElementNotFound`] for the first id, in order, that names no element of
    /// `source`.
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::edit::{self, CopyElements, CreateArgumentPackage, CreateClaim, EditError};
    /// use sacm::model::Document;
    ///
    /// let mut draft = Document::new();
    /// edit::apply(&mut draft, CreateArgumentPackage::root("Draft").with_id("d"))?;
    /// edit::apply(&mut draft, CreateClaim::new("d", "The brake is safe").with_id("c1"))?;
    ///
    /// // The package comes with the claim it contains.
    /// let mut target = Document::new();
    /// let copy = CopyElements::root(&draft, ["d"])?;
    /// let mutation = edit::apply(&mut target, copy)?;
    /// let created: Vec<&str> = mutation.created_ids().iter().map(|id| id.as_str()).collect();
    /// assert_eq!(created, ["d", "c1"]);
    /// assert_eq!(target.roots().count(), 1);
    ///
    /// // A claim is no package, so it cannot be a root: refused when applied.
    /// let claim = CopyElements::root(&draft, ["c1"])?;
    /// let error = edit::apply(&mut target, claim).unwrap_err();
    /// assert!(matches!(error, EditError::InvalidRoot { .. }));
    /// # Ok::<(), EditError>(())
    /// ```
    pub fn root(
        source: &Document,
        elements: impl IntoIterator<Item = impl Into<ElementId>>,
    ) -> Result<Self, EditError> {
        Self::captured(source, elements, None)
    }

    /// Makes the copy treat each id reserved in the target ([`Document::reserve_ids`]) as
    /// taken, so that no copied element or part keeps one.
    ///
    /// It is for a pattern copied into a document whose ids an application has reserved.
    ///
    /// - **Element ids.** A copied element whose id is reserved gets a generated id, and
    ///   references within the copy name it, as for an id that is not free.
    /// - **Part ids.** A name, `content`, `key`, `location` or `value` whose `xmi:id` is
    ///   reserved is copied without one.
    /// - **Preserved content and XMI metadata** keep their ids, reserved or not. A reference in
    ///   them to a reserved id the copy changes or drops refuses it: [`EditError::DuplicateId`].
    /// - **Default.** Without it a copy keeps a reserved id that is free in the target, so cut
    ///   and paste keeps an element's id (ADR 0019 amendments 6 and 7).
    ///
    /// # Examples
    ///
    /// ```
    /// use sacm::edit::{self, CopyElements, CreateArgumentPackage, CreateClaim};
    /// use sacm::edit::CreateAssertedInference;
    /// use sacm::model::Document;
    ///
    /// let mut pattern = Document::new();
    /// edit::apply(&mut pattern, CreateArgumentPackage::root("Pattern").with_id("d"))?;
    /// edit::apply(&mut pattern, CreateClaim::new("d", "Hazard H is mitigated").with_id("g1"))?;
    /// edit::apply(&mut pattern, CreateClaim::new("d", "The system is safe").with_id("g0"))?;
    /// let inference = CreateAssertedInference::new("d", "I", ["g1"], "g0").with_id("i1");
    /// edit::apply(&mut pattern, inference)?;
    ///
    /// let mut case = Document::new();
    /// edit::apply(&mut case, CreateArgumentPackage::root("Arguments").with_id("p"))?;
    /// case.reserve_ids(["g1"]); // a review names g1
    ///
    /// let copy = CopyElements::new(&pattern, ["g1", "g0", "i1"], "p")?.avoiding_reserved();
    /// let mutation = edit::apply(&mut case, copy)?;
    /// let created: Vec<&str> = mutation.created_ids().iter().map(|id| id.as_str()).collect();
    /// assert_eq!(created, ["claim_1", "g0", "i1"]);
    /// assert_eq!(case.get("i1").expect("copied").sources()[0].as_str(), "claim_1");
    /// assert!(!case.contains("g1"));
    /// # Ok::<(), sacm::edit::EditError>(())
    /// ```
    #[must_use]
    pub fn avoiding_reserved(mut self) -> Self {
        self.avoid_reserved = true;
        self
    }

    /// The copy of `elements` of `source` under `parent`.
    fn captured(
        source: &Document,
        elements: impl IntoIterator<Item = impl Into<ElementId>>,
        parent: Option<ElementId>,
    ) -> Result<Self, EditError> {
        let listed: Vec<ElementId> = elements.into_iter().map(Into::into).collect();
        let snapshot = source
            .snapshot(&listed)
            .map_err(|element| EditError::ElementNotFound { element })?;
        Ok(Self {
            parent,
            copied: Arc::new(snapshot),
            avoid_reserved: false,
        })
    }

    /// The parent's id, or `None` for the roots.
    #[must_use]
    pub fn parent(&self) -> Option<&ElementId> {
        self.parent.as_ref()
    }

    /// The ids of the elements copied, as they are in the source.
    ///
    /// - **Order.** The elements listed, in the order given, each once and none inside
    ///   another, each followed by everything it contains, in pre-order.
    /// - **Pairs with the result.** The i-th created id of the
    ///   [`Mutation`](super::Mutation) is the copy of the i-th.
    #[must_use]
    pub fn source_ids(&self) -> &[ElementId] {
        self.copied.ids()
    }

    /// Runs every check of the operation, in the order of ADR 0036 D2, and
    /// returns what it adds.
    #[expect(
        clippy::too_many_lines,
        reason = "the checks of ADR 0036 D2 read best in their order, as one list"
    )]
    pub(super) fn plan<'o>(&'o self, document: &Document) -> Result<Plan<'o>, EditError> {
        let snapshot: &Snapshot = &self.copied;
        // 1. The parent is in the target.
        let parent_kind = match &self.parent {
            Some(parent) => match document.get(parent) {
                Some(found) => Some(found.kind()),
                None => {
                    return Err(EditError::ParentNotFound {
                        parent: parent.clone(),
                    });
                }
            },
            None => None,
        };
        if snapshot.ids().is_empty() {
            return Ok(Plan::Unchanged);
        }
        // 2. Each top, in list order, can be held by the parent and keeps no
        //    type attribute that only a root can carry (LIB-COMPAT-019), or
        //    is a package for the roots.
        for top in snapshot.elements().filter(|element| element.is_top()) {
            match (&self.parent, parent_kind) {
                (Some(parent), Some(parent_kind)) => {
                    if !admits(parent_kind, top.kind()) {
                        return Err(EditError::InvalidParent {
                            parent: parent.clone(),
                            parent_kind,
                            kind: top.kind(),
                        });
                    }
                    if let Some(attr) = top.kept_type() {
                        return Err(EditError::KeptRootType {
                            element: top.id().clone(),
                            attribute: attr.name.written(),
                            value: attr.value.clone(),
                        });
                    }
                }
                _ => {
                    if !top.kind().is_package() {
                        return Err(EditError::InvalidRoot {
                            element: top.id().clone(),
                            kind: top.kind(),
                        });
                    }
                }
            }
        }
        // The ids the copy keeps: an element's or a part's id that is an
        // NCName and free in the target, and not reserved when the copy
        // avoids reserved ids (ADR 0019 amendment 7).
        let keeps = |id: &ElementId| {
            is_ncname(id.as_str())
                && document.is_id_free(id.as_str())
                && !(self.avoid_reserved && document.is_id_reserved(id.as_str()))
        };
        let copied: BTreeMap<&ElementId, ElementKind> = snapshot
            .elements()
            .map(|element| (element.id(), element.kind()))
            .collect();
        let changes = |id: &ElementId| copied.contains_key(id) && !keeps(id);
        let mut kept: BTreeSet<ElementId> = BTreeSet::new();
        let mut dropped: BTreeSet<&ElementId> = BTreeSet::new();
        for part in snapshot.elements().flat_map(CapturedElement::part_ids) {
            if keeps(part) {
                kept.insert(part.clone());
            } else {
                dropped.insert(part);
            }
        }
        // 3. Preserved content and XMI metadata are copied verbatim: their
        //    ids must be free, and they may not name an id the copy changes
        //    or drops (ADR 0042 D5, D6).
        for element in snapshot.elements() {
            if let Some(id) = element
                .preserved_ids()
                .iter()
                .chain(element.metadata_ids())
                .find(|id| !document.is_id_free(id.as_str()))
            {
                return Err(EditError::DuplicateId { id: id.clone() });
            }
            if let Some(id) = element
                .preserved_references()
                .iter()
                .chain(element.metadata_references())
                .find(|id| changes(id) || dropped.contains(id))
            {
                return Err(EditError::DuplicateId { id: id.clone() });
            }
        }
        // 4. Each end holds at least the ids it needs.
        for element in snapshot.elements() {
            for &end in ReferenceEnd::ALL {
                if let Some((required, _)) = end.bounds(element.kind()) {
                    // A lower bound counts distinct values, ids and
                    // cross-document references (ADR 0039 D3, ADR 0040 D5).
                    let given = distinct_count(element.references(end), element.hrefs(end));
                    if given < required {
                        return Err(EditError::TooFewReferences {
                            end: end.name(),
                            given,
                            required,
                        });
                    }
                }
            }
            // §8.4 `expression[1]`: an ExpressionLangString with no
            // expression is not copied (SACM23-BASE-009, ADR 0038 D3).
            if element.has_missing_expression() {
                return Err(EditError::TooFewReferences {
                    end: ReferenceEnd::Expression.name(),
                    given: 0,
                    required: 1,
                });
            }
        }
        // 5 and 6, each over every reference in turn, as a create's: every id
        // names an element of the target or a copied one, then every id
        // names an element of a kind its end admits. A typed end never holds
        // an id with white space, so no id is refused for it.
        let references = || {
            snapshot.elements().flat_map(|element| {
                ReferenceEnd::ALL.iter().flat_map(move |&end| {
                    element
                        .references(end)
                        .iter()
                        .map(move |id| (element.kind(), end, id))
                })
            })
        };
        for (_, end, id) in references() {
            if !copied.contains_key(id) && !document.contains(id) {
                return Err(EditError::ReferenceNotFound {
                    end: end.name(),
                    id: id.clone(),
                });
            }
        }
        for (holder, end, id) in references() {
            let kind = match copied.get(id) {
                Some(&kind) => Some(kind),
                None => document.get(id).map(SacmElement::kind),
            };
            // The type the end declares on the holder's kind (ADR 0039 D1).
            let Some(declared) = end.target_on(holder) else {
                continue;
            };
            if let Some(kind) = kind.filter(|&kind| !declared.admits(kind)) {
                return Err(EditError::WrongReferenceType {
                    end: end.name(),
                    id: id.clone(),
                    kind,
                    expected: declared.name(),
                });
            }
        }
        // The ids: kept, or generated in pre-order, avoiding every id the
        // copy keeps or names.
        let mut avoid: BTreeSet<ElementId> = kept.clone();
        for element in snapshot.elements() {
            if keeps(element.id()) {
                avoid.insert(element.id().clone());
            }
            avoid.extend(element.preserved_ids().iter().cloned());
            avoid.extend(element.preserved_references().iter().cloned());
            avoid.extend(element.metadata_ids().cloned());
            avoid.extend(element.metadata_references().cloned());
            for &end in ReferenceEnd::ALL {
                avoid.extend(element.references(end).iter().cloned());
            }
        }
        let mut last: BTreeMap<ElementKind, u64> = BTreeMap::new();
        let mut ids = Vec::with_capacity(snapshot.ids().len());
        for element in snapshot.elements() {
            if keeps(element.id()) {
                ids.push(element.id().clone());
            } else {
                let kind = element.kind();
                let (id, n) =
                    document.generated_id_avoiding(kind, last.get(&kind).copied(), &avoid);
                last.insert(kind, n);
                ids.push(id);
            }
        }
        Ok(Plan::Copy(Copied {
            parent: self.parent.as_ref(),
            snapshot,
            ids,
            kept,
            generated: last.into_iter().collect(),
        }))
    }
}

impl fmt::Debug for CopyElements {
    /// Shows the parent, the source ids and whether reserved ids are avoided, not the captured
    /// elements.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CopyElements")
            .field("parent", &self.parent)
            .field("source_ids", &self.source_ids())
            .field("avoid_reserved", &self.avoid_reserved)
            .finish_non_exhaustive()
    }
}
