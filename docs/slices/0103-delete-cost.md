---
slice: 0103
name: delete-cost
state: done
step: closed
rows: [LIB-PERF-005]
mode: pr
---

# Slice 0103 — Deleting an element costs what it removes

## Scope

Deleting one unreferenced Claim takes about 5 ms at 17,760 elements and 23-25 ms at 35,520,
while adding one takes 0.001 ms. The delete planner walks the whole document several times
for every delete. This slice makes a delete cost what it removes. It leaves out deleting under
a parent with very many children, which is still linear in that parent's children (a later
row if needed).

## Basis

Quality row: design by `sacm-designer` (2026-12-06), acceptance by the lead. Base: `main` at
6848f50 (after slice 0102).

Where the time goes (n elements, k deleted, r referrers, c siblings):

| Step | Code | Cost |
|---|---|---|
| `Tree::of`: every element into a map, with parents, packages and subtree ends | `edit/delete.rs:355, 478-530` | O(n) |
| cascade triggers for the two cascading policies, every element x 7 ends | `delete.rs:578, 605-628` | O(7n) |
| `Tree::dangling`: every element x 20 ends | `delete.rs:708-735` | O(20n) |
| `moves_preserved` on every surviving element, two more collecting passes | `delete.rs:414-438` | O(n) |
| `named::check_delete` → `first_metadata`: a walk of every element | `edit/named.rs:241-277` | O(n log k) |
| `first_referrer` on a refusal: a map of the whole document | `named.rs:214-218` | O(n log n) |
| `remove_elements`: `vec![false; handles]` | `model/document.rs:1401` | O(n) |
| unlink references, children, release | `document.rs:1412-1463, 1530-1619` | O(r + c + k) |

## Design

No public API change beyond one unstable `test-support` function. Output unchanged.

**A. `model/document.rs`**

1. New field `fragment_holders: Arc<BTreeSet<usize>>`: the handles of elements whose XMI
   metadata (of the element, its name or a text) holds a child element (ADR 0042). Derived
   from `nodes`; clones share it until one writes. `Default` is empty; add it to the
   exhaustive destructuring near `document.rs:1860` as derived.
2. `fn refresh_fragment_holder(&mut self, node: usize)`: the node belongs in the set when
   `self.nodes.get(node).is_some_and(|n| n.metadata_parts().any(|m| !m.children.is_empty()))`.
   It writes through `Arc::make_mut` only when membership changes (read with `contains`
   first). Called in `set_metadata` (after the assignment), `set_text`, `remove_text` (after
   the take), `insert_copy` (after the metadata is set) and `release_node` (after the free).
   These are every write of a node's metadata parts.
3. `pub(crate) fn metadata_fragment_holders(&self) -> Vec<SacmElement<'_>>`, in document
   pre-order (sorted by `slot_path`).
4. `#[cfg(debug_assertions)] fn check_fragment_holders(&self)`: membership equals the rule in
   step 2 for every handle; called from `check_handles`.
5. `SacmElement::pre_order_key(self) -> Vec<usize>` (crate-private): the element's slot path;
   sorting views by it gives document pre-order.
6. `remove_elements` uses a `HashSet<usize>` of doomed handles, built from `deleted`, instead
   of `vec![false; handles]`; `remove_children` and `drop_references_to` take it. No hash set
   is iterated.

**B. `edit/delete.rs`** replaces `Tree` with `Removed`, built from the deleted element's
subtree and `Document::referrers`. Identity is `&ElementId`; order comes only from `Vec`s and
`pre_order_key`; no `HashMap` or `HashSet` is iterated.

- `held_ids(e)`: the element's id, its preserved content's ids and its XMI metadata's ids.
- `removed()` keeps today's order exactly: seed `pending` with the subtree in pre-order;
  return under `RejectIfReferenced`; the same `ends` list as today (Source, Target,
  ArtifactSource, ArtifactTarget, Reasoning under `DeleteReferencingRelationships` only,
  Implements, ParticipantPackage); `remaining` counts filled lazily; LIFO `pending.pop()`;
  for each popped element, the triggers from `referrers(id)` for each held id (consecutive
  repeats dropped), then today's body for each trigger.
- `plan()` keeps its check order: ElementNotFound; NotEmpty; dangling references
  (CrossPackage, then Referenced); NotEmpty for the first bound holder in pre-order.
- `dangling()`: candidate holders from `referrers` of every held id of every removed element,
  outside the original subtree, deduplicated, sorted by `pre_order_key`; for each, the ends
  of `ReferenceEnd::ALL` in order with a per-end set of distinct ids;
  `crosses_package` = the nearest packages of owner and holder differ.
- `changed` = dangling holders not removed, plus each surviving parent of a removed element
  for which `moves_preserved` holds; deduplicated and sorted by `pre_order_key`. `deleted` =
  the removed elements sorted by `pre_order_key`.

**C. `edit/named.rs`**

- `first_referrer`: `min_by_key((holder.pre_order_key(), rank(end), position))` instead of a
  whole-document map.
- `first_metadata(document, freed, metadata_of)`: the document's own metadata first, as
  today, then `document.metadata_fragment_holders()`. (The design's `extra` parameter for
  `check_text` was dropped in step 2: a text set keeps a subset of the old text's metadata, so
  the target is already in the set when its metadata holds a child.) Elements outside the set have no metadata children, so the result is unchanged. Side
  effect: `SetContent`, `SetKey`, `SetLocation` and `SetTaggedValue` that free ids stop
  walking the document too.

**D. Test seam.** `crates/sacm/src/edit/delete_by_walk.rs`, under `test-support`: today's
`Tree`, plan body and walk-based `check_delete`, `first_referrer` and `first_metadata`,
verbatim. In `edit.rs`:

```rust
/// What [`preview`] gives for `delete`, found the reference way: the pre-order walks of
/// 0.5.2 (LIB-PERF-005).
///
/// - **For.** A test compares [`preview`] of a delete with it: the same [`Preview`] or the
///   same [`EditError`].
/// - **Not part of the stable API.** Public only under the `test-support` feature; it may
///   change or disappear in any release.
#[cfg(feature = "test-support")]
#[cfg_attr(docsrs, doc(cfg(feature = "test-support")))]
pub fn preview_delete_by_walk(document: &Document, delete: &DeleteElement)
    -> Result<Preview, EditError>
```

Mention it with the other seams in `Cargo.toml`'s and `lib.rs`'s `test-support` comments.

**E. Docs.** `DeleteElement` gains: "**Cost.** A delete costs about what it removes: the
deleted elements, the references to them (through the index behind
[`Document::referrers`]), their parents' child lists and any XMI metadata that elements hold
as child elements, not the size of the document." `docs/performance.md` gets the figures.

**Memory.** `Node` and `IdUse` unchanged; `Document` gains one shared `Arc<BTreeSet>`, with
one entry per element whose metadata holds a child (none in the bench). Undo clones share it.

## Risks and hand mutations (step 2)

Each must make a test fail:

1. Seed `pending` in reverse, or process triggers in `ReferenceEnd::ALL` order instead of
   `ends` order (if it survives, add a fixture with a binding nested in a deleted interface).
2. Drop the skip of an already removed holder.
3. Drop preserved or metadata ids from `held_ids`.
4. Drop the per-end distinct-id set in `dangling`.
5. Compare `holder.parent()` instead of the nearest package.
6. Remove each `refresh_fragment_holder` call in turn.
7. Skip the pre-order sort in `metadata_fragment_holders`
   (`lib_edit_026_the_first_offender_is_named_in_document_order` must fail).
8. Report `deleted` in discovery order
   (`lib_edit_005_deleted_ids_are_in_pre_order_before_and_changed_ids_in_pre_order_after`
   must fail).
9. Drop the `moves_preserved` parents from `changed`.
10. (Dropped with `extra`.)
11. Put a `document.elements()` call back into the plan (the walk assertion must fail).
12. Put `vec![false; handles]` back into the commit (the allocation assertion must fail).

For the verifier, a suspected defect outside this row (designer, not confirmed):
`Preserved.references` (`xmi/roots.rs:1658-1678`) does not count `container`, `addition` and
`replacement`, which `validation/metadata.rs:85-92` treats as IDREFs, so a generated id might
resolve a dangling `xmi:Add addition`. Probe it; if confirmed, it gets its own row.

## Log

- 2026-12-06 design: `sacm-designer`; row filed `analyzed` by the lead.
- 2026-12-06 tests: builder step 1. `tests/delete_cost.rs` fails on walks (1-2 per delete) and
  allocation (LARGE 10-13x SMALL) in every scenario; `tests/delete_plan.rs` and the new
  `properties.rs` test fail to compile only for the missing `edit::preview_delete_by_walk`.
  Row S6 corrected (the default policy refuses on `p0_i0` first) and S7's changed ids
  (`p0_i0 p1_c0`). Snapshot `red-0103.tar` in the session scratchpad. Row `tests-failing`.
- 2026-12-06 implementation: builder step 2, as designed, with `extra` dropped (see C) and two
  private helpers shared with the seam. New fixture
  `validation/invalid/binding-in-interface-not-citation.sacm.xmi` (a binding inside a deleted
  interface) for the comparison test, with its 8 golden message lines. Hand mutations: 3-9, 11
  and 12 killed (7 by a new unit test only; 6c and 6e through the debug check); 1a, 1b and 2
  survive, argued equivalent (they change only which nested bound holders are listed, never
  the outcome). Bench vs main 6848f50: delete claim 6.46 -> 0.005 ms at 17,760 and 25.9 ->
  0.004 ms at 35,520. Gate green (builder and lead). Row `implemented`.
- 2026-12-06 verification: FAIL on one blocking test gap. CI mutant `delete.rs:597:60` (and hand
  mutation 13) survived at `PROPTEST_CASES=16`, and it loses data (`source="c1 c1 c2"`). The
  differential (199,536 deletes) was identical to 0.5.2, and the bench met the target.
- 2026-12-06 fix round: new test `lib_perf_005_an_id_held_twice_in_one_end_counts_once` (kills
  597:60 and mutation 13 at 16 cases); new fixture
  `validation/invalid/citation-of-parts-through-two-ends.sacm.xmi` (6 golden lines) kills the
  seam mutant `delete_by_walk.rs:465:85`; `delete.rs:579:76` and `check_fragment_holders` triaged
  equivalent; 7 `document.rs` exclusions re-pinned; the verifier's wording applied. The
  verifier's confirmed defect outside this row became LIB-COMPAT-026.
- 2026-12-06 re-verification: PASS on 1e0788c
  ([docs/verification/0103-delete-cost.md](../verification/0103-delete-cost.md)). Row `verified`.
