---
slice: 0100
name: validate-one-walk
state: done
step: close
rows: [LIB-PERF-003]
mode: pr
---

# Slice 0100 — Validation walks the document once

## Scope

`validation::validate` ran its 22 rules one after another, each walking every element;
since 0.5.1 every walk waits on memory for every element, so `validate` cost about 2.4
times what it did in 0.5.0. This slice runs all rules in one walk, and the strict write's
schema check (3 rules) in one walk too. It leaves out the writer's other walks, `hold`'s
id hashing and the delete cost (later M8 slices).

## Basis

Quality row: acceptance by the lead. Base: `main` at d705ba0 (slice 0099 merged).

Evidence: slice 0099's profiles (`validate` and `xmi::write` about 2x per walk, uniformly);
Fable 5.2's review (fuse the walks). Every rule but `gid::duplicate_gid` and
`metadata::unwritten` is a plain `for element in document.elements()` loop with
self-contained work; no rule walks the document inside another walk.

## Design

No public API change. Design fixed by the lead for the builder:

- A rule becomes a check of one element:
  `fn(&Document, SacmElement<'_>, &mut Vec<Diagnostic>)`, its body the old loop body
  (`continue` becomes `return`, unless it continues an inner loop).
- `duplicate_gid` collects `(gid, element)` during the walk and reports after it, as now.
- `metadata::unwritten`: its document part (`document_metadata`) runs before the walk; its
  element part (`metadata_parts`) per element.
- Each rule pushes into its own buffer; the buffers are joined in today's rule order, then
  stable-sorted as now, so the output is identical, ties included.
- Tests (`tests/validate_one_walk.rs`) use seams of the unstable `test-support` feature:
  a per-thread walk counter in `Document::elements` (`Document::take_walks_started`),
  `validation::schema_check`, and the reference runners `validate_rule_by_rule` and
  `schema_check_rule_by_rule`, which run the same checks rule by rule.

## Log

- 2026-12-05 design: row filed `analyzed`; design and acceptance by the lead.
- 2026-12-05 tests: builder step 1. The matrix gate refuses traced tests under `src`, so the
  lead approved moving them to `tests/validate_one_walk.rs` behind `test-support` seams; the
  walk test's metadata pre-checks now go through the public API (SACM-REF-001 for each
  metadata `xmi:idref`), a strengthening. Red confirmed by the lead: (22, 3); the equivalence
  test passes on 81 of 83 files (two are refused as SACM-XMI-001), as expected before the
  change. Snapshot `red-0100.tar` in the session scratchpad. Step 2 may adapt the bodies of
  the two reference runners to the new rule type, keeping rule-major order.
- 2026-12-05 implementation: builder step 2. One walk in `run`, per-rule buffers joined in
  rule order, then the stable sort; both tests pass (1, 1). Hand mutations: the gid rule
  walking on its own and skipping the document-level metadata part are caught; reversing or
  merging the buffers is equivalent, because `Diagnostic`'s `Ord` is total and agrees with
  `Eq`. Bench (busy machine): `validate` at 35,520 elements 48.3 → 26.9 ms.
- 2026-12-05 verification: PASS (`docs/verification/0100-validate-one-walk.md`). Byte-identical
  `validate` and strict-write output against `main` on 97 files and 7 built documents. One fix
  round for the non-blocking findings, using the verifier's text. LIB-PERF-003 verified.
