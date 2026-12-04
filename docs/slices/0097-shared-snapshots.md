---
slice: 0097
name: shared-snapshots
state: done
step: close
rows: [LIB-EDIT-027]
mode: pr
---

# Slice 0097 — Undo snapshots share what did not change

## Scope

GitHub issue #133: Assurance Forge keeps 100 `Document` clones for undo (LIB-EDIT-011),
and each costs a whole document (1.63 GB at 17,730 elements). This slice makes a clone
share what a later edit does not change, so a step costs memory in proportion to what it
changed. The recipe, the public API and every LIB-EDIT-011 guarantee stay as they are.
Inverse operations stay out (ADR 0037). Fewer than four rows: nothing else in M8 is ready.

## Basis

Quality row: acceptance by the lead, from the designer's brief. The standard says nothing
about editing.

## Design

No public API change. A private module `model/shared.rs` holds copy-on-write storage on
`std::sync::Arc`: `Arena<T>` (elements in shared chunks of 64, each element shared, slots
beside the elements) and `Shards<V>` (each id index in 256 shared shards). `Document` keeps
its fields; `nodes`, `index`, `other_ids` use them, and the document's own preserved content
and metadata become `Option<Arc<Preserved>>`. Deletes no longer compact the arena. ADR 0037
amendment 1 and ADR 0036 amendment 2. Tests count memory with the `cap` dev-dependency.

## Log

- 2026-12-04 choose: base `main` (6d23d48), no open slice PRs. New milestone M8 and row
  LIB-EDIT-027 from issue #133.
- 2026-12-04 design: sacm-designer brief; the maintainer accepted ADR 0037 amendment 1,
  ADR 0036 amendment 2 and the `cap` dev-dependency. Row analyzed; LIB-EDIT-011's cost
  sentence now points to LIB-EDIT-027 (re-check in this slice).
- 2026-12-04 tests: red confirmed by the lead. snapshot_memory fails at the text phase's
  step 0 (held 1,094,753 B > bound 24,320 B); shared_snapshots' three tests pass today and
  guard the refactor. Approved deviation from the design: the history's step 9 adds
  `with_cross_package_policy(ApplyReferencePolicy)`, because step 5 moved `g` to another
  package and the default policy refuses (SACM-CMD-007).
- 2026-12-04 implementation: builder step 2; snapshot_memory passes (text ~6-7 KB per step,
  ratios 1.11 text and 1.44 structure). The design's 5-line Cost bullet broke the 4-line
  docs-style limit (lib_doc_011): split into "Cost." and "Clone and depth." (lead's wording).
- 2026-12-04 verification: PASS (LIB-EDIT-027; LIB-EDIT-011 re-checked), no blocking
  findings. Fix round by the lead: mutants exclusions re-pinned and `release_holder`
  unexcluded, ADR 0031 note, read cost recorded in ADR 0037 amendment 1; three follow-ups.
