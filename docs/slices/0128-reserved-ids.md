---
slice: 0128
name: reserved-ids
state: done
step: close
rows: [LIB-EDIT-030]
mode: pr
---

# Slice 0128 — reserved ids

## Scope

Issue #179: a caller reserves ids the document never generates, so an id Assurance Forge
has recorded in a review is not handed out again to an unrelated element after an undo
(which restores earlier counters) or a reopen (which recomputes them). Only generation
changes: creates and copies skip reserved ids. A caller id may still name a reserved id,
and a copy may still keep one. Ids a tolerant read generates for an element without an
`xmi:id` are generated before the caller can reserve; this is documented, not changed.
One row: nothing else related is ready.

Base: `main` (no open slice PR).

## Basis

Library row, SACM is silent: XMI 2.5.1 §7.6.1 requires only uniqueness within a file.
Acceptance by the design brief; ADR 0019 (generated ids) amended.

## Design

In `impl Document` (document.rs), after `is_id_free`; ADR 0019 amendment 6 (accepted),
pointer in ADR 0031:

```rust
pub fn reserve_ids(&mut self, ids: impl IntoIterator<Item = impl Into<ElementId>>);
#[must_use]
pub fn is_id_reserved<Q: AsRef<str> + ?Sized>(&self, id: &Q) -> bool;
```

Private field `reserved: Arc<BTreeSet<ElementId>>`, skipped by `compared_roots`; both
generation paths (`next_generated_id`, `generated_id_avoiding`) skip reserved ids. A new
reservation renews the revision (a preview must apply with the id it showed). Tests in
`crates/sacm/tests/caller_reserved_ids.rs`.

## Log

- 2026-12-12 design: branch `slice/0128-reserved-ids` from `main`; row LIB-EDIT-030 and
  milestone M13 added.
- 2026-12-12 design: designer brief accepted, with one change from the lead's direction: a
  new reservation renews the revision (ADR 0031 preview contract). Row `analyzed`.
- 2026-12-12 tests: 12 tests in `caller_reserved_ids.rs`; red confirmed (only `reserve_ids`
  and `is_id_reserved` missing; the builder's stub run failed 11, the "not written" guard
  passes by nature). Row `tests-failing`; red snapshot `red-0128.tar`.
- 2026-12-12 implementation: row `implemented`; seven mutants exclusion pins in
  document.rs re-pinned (lines moved). ADR 0019 amendment 6 accepted by the maintainer, who
  added: a caller may set an id that was used before and is free now.
- 2026-12-12 verification: FAIL, two blocking test gaps (cumulative reservations; edits add
  no reservation: mutants M7, M11 survived). Lead approved strengthening two step-1 tests
  as prescribed: `lib_edit_030_equal_documents_with_equal_reservations_generate_equal_ids`
  (disjoint calls on `y`), `lib_edit_030_a_reserved_id_is_not_generated` (second call keeps
  the first), `lib_edit_030_edits_keep_the_reservations` (edits reserve nothing). Three
  wording fixes with the verifier's text.
- 2026-12-12 verification: PASS on 1d167c6 (M7, M11 and a new M13 killed); record
  `docs/verification/0128-reserved-ids.md`. Row `verified`.
