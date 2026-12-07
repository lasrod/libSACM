---
slice: 0109
name: id-lookups
state: done
step: closed
rows: [LIB-API-029, LIB-API-030]
mode: pr
---

# Slice 0109 — Id lookups

## Scope

Two requests from Assurance Forge, as three read-only `Document` queries:
- whether a reference or XMI metadata names an id, and whether an id is free (#150);
- the elements that hold an id XMI metadata names, without walking the document (#151).

No edit changes. A create's `with_id` still accepts an id that is only referenced: the
result conforms, and it is the one-step repair of a dangling reference (LIB-API-013).
Two rows only: nothing else related is ready.

## Basis

Library API where the standard is silent. What "metadata names an id" means is XMI.xsd's
typing (`target`, `container`, `addition` and `replacement` are `xsd:IDREFS` on Difference,
Add and Replace) and XMI 2.5.1 §7.5.6 and §7.6.2. Rows LIB-COMPAT-026, LIB-EDIT-026 and
LIB-PERF-005; ADR 0026; ADR 0042 D5. Base: `main` at the merge of #142.

## Design

```rust
impl Document {
    pub fn is_id_referenced<Q: AsRef<str> + ?Sized>(&self, id: &Q) -> bool;
    pub fn is_id_free<Q: AsRef<str> + ?Sized>(&self, id: &Q) -> bool;
    pub fn metadata_named_elements(&self) -> BTreeSet<ElementId>;
}
```

- "Referenced" and "named by metadata" differ, so there are two lookups: generated ids skip
  the first set, and a delete is refused only for the second, which is a subset of it.
- The set holds elements, not raw ids: a delete is also refused for the `xmi:id` of a name,
  a text or kept content, which a caller cannot enumerate.
- ADR 0026 amendment 1 and ADR 0042 amendment 5.

## Log

- 2026-12-07 choose: issues #150 and #151; rows LIB-API-029 and LIB-API-030 added.
- 2026-12-07 design: `sacm-designer`. Additive; creates stay permissive. Rows `analyzed`.
- 2026-12-07 tests: builder step 1, `tests/id_lookups.rs`, 15 tests. Red as designed: the three
  functions do not exist (43 E0599). In a scratch copy the builder ran the tests against
  throwaway functions: all expected values hold, and the repository walk compared 39 refusals
  in 85 files. Snapshot `red-0109.tar`. Rows `tests-failing`.
- 2026-12-07 approved change to step-1 tests (the lead, on the builder's finding): sample M
  gains a Claim `c5` named only through its name's `xmi:id` (`replacement="c1_name c5_name"`),
  so the owner mapping has a direct test; the sets become `{c1, c2, c3, c5}` and so on.
- 2026-12-07 wording (the builder's finding): "a miss is a guarantee" holds for the elements
  a delete removes, not only the one it names; the rustdoc says so.
- 2026-12-07 implementation: builder step 2, as designed. `validation::metadata::walk_held` is
  the one walk behind the lookup and LIB-EDIT-026's check. Ten hand mutants, all killed. Rows
  `implemented`.
- 2026-12-07 gate (the lead): `serde_json` 1.0.154 to 1.0.157 in both lockfiles, for
  RUSTSEC-2026-0649 and RUSTSEC-2026-0650, which `cargo deny` reports on `main` too.
- 2026-12-07 verification: `sacm-verifier`. LIB-API-029 PASS; LIB-API-030 FAIL on a false claim
  about `SetTaggedValue` (it names the holder, and is refused for the tagged value it changes)
  and a surviving mutant in `walk_held` (a `break` after a holder's first metadata part).
- 2026-12-07 fix round: builder, tests and wording only. Two tests added,
  `lib_api_030_a_text_edit_is_refused_only_for_an_element_in_the_set` and
  `lib_api_030_metadata_of_a_name_or_a_text_names_an_element_too`; the verifier's wording in
  the rustdoc, CHANGELOG and both rows. No behaviour changed.
- 2026-12-07 re-verification: PASS on both rows at acf7175. Rows `verified`.
