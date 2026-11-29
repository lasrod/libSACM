---
slice: 0094
name: written-limits
state: done
step: close
rows: [LIB-COMPAT-024]
mode: pr
---

# Slice 0094 — A read accepts only what its write reads back under the same element limits

Base: `main` (after PR #128).

## Scope

A read checks its own written form against the depth, namespace-binding and attribute limits,
so whatever it accepts writes and reads back under the same limits (LIB-COMPAT-024). The size
and node limits stay each file's own. Last open row of M7.

## Basis

D-RT; LIB-SEC-003; LIB-SEC-007; ADR 0041 D3 and amendment 3; XMI 2.5.1 §7.10.1 (p. 23).

## Design

No public API change. After `roots::read`, the parse tree is dropped and the tolerant plan is
emitted without indentation into a sink that runs the pre-parse scan's per-tag checks
(`output::emit`, `Layout::Flat`, `Sink`; `limits::check_written`, `Places`), refusing at the
input start tag of the element written. New read refusals in both modes; CHANGELOG under
Changed.

## Log

- 2026-11-29 design: the designer's brief; the maintainer decided to refuse up front in both
  modes and to keep the size and node limits each file's own; ADR 0041 amendment 3 accepted;
  row `analyzed`.
- 2026-11-29 tests (builder step 1): `written_limits.rs` tests 1 to 6, inputs generated in the
  test; every column matches the design. Red confirmed by the lead: tests 1 to 5 fail on the
  missing check (test 5: 22 of 564 written forms, 9 fixture reads and A to G); test 6 pins the
  size and node policy and passes. `tests-failing`. Approved change to two step-1 tests of
  slice 0093: `lib_compat_022_a_chain_of_roots_with_many_bindings_reads_in_linear_time` reads
  under `with_max_namespace_bindings(30_003)` and
  `lib_compat_022_text_values_below_a_chain_of_roots_read_in_linear_time` under
  `with_max_namespace_bindings(15_003)`, exactly what their writes need (LIB-COMPAT-024).
- 2026-11-29 implementation (builder step 2): `output::emit` with a flat layout and a sink,
  `limits::check_written` sharing the scan's walk and checks (a running binding count),
  `Places`; the docs and CHANGELOG. Disputed step-1 test, decided by the lead: in test 2 the
  breach under 14 bindings is at Claim `c0` (column 975), not at `last` (923), because the
  written `last` declares no `q` and each Claim declares it; the builder changes exactly that
  case. The three peak-memory rows in xmi.rs are re-baselined (they no longer reproduced
  before this slice). Follow-up from slice 0093's mutation run: a control for the name filter
  in `complete_element`, and triage for eight cost-only mutants.
- 2026-11-29 implementation follow-up: test 2's 14-binding case located at `c0` (975); the
  peak-memory rows re-baselined; the 0093 survivor in `complete_element` measured as cost-only
  (at most 6% slower, bounded by the counted completion), so no control can separate it; nine
  cost-only mutants triaged at their line and column. LIB-COMPAT-024 `implemented`.
- 2026-11-29 verification: FAIL. Blocking: `xmi::write`'s round-trip docs promised the read's
  limits after edits too (an edit can nest or name an element past them); two of the nine
  triaged 0093 mutants (`&&` with `||` in `Text::lacks_scope` and `Node::lacks_scope`) are not
  cost-only, since a move then reports a descendant as changed. Fix round: the docs (builder);
  a LIB-COMPAT-023 control for the move's changed ids (builder); the two exclusions removed, a
  `Deref` mutant triaged, ADR 0041 D11 wording (lead).
- 2026-11-29 re-verification of the fix round (a4ab5ee): LIB-COMPAT-024 PASS
  ([record](../verification/0094-written-limits.md)); LIB-COMPAT-023 stays verified with its new
  control.
