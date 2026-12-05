---
slice: 0101
name: release-mutants
state: done
step: close
rows: [LIB-QA-007, LIB-PERF-003]
mode: pr
---

# Slice 0101 — 0.5.2 release mutation run

Base: `main` (0258000, after PR #138).

## Scope

The 0.5.2 release gate: every survivor of the full mutation run 47478091125 (on 0258000)
killed or triaged. No library behaviour changes.

## Basis

Quality rows: acceptance by the lead. docs/releasing.md step 3; ADR 0006 amendment 6.

## Log

- 2026-12-05 lead: one survivor of 3,719 mutants, no timeouts:
  `document.rs:477:9 replace Document::take_walks_started -> usize with 1`. A test gap that
  slice 0100 opened: the walk test only ever expects one walk, so a counter that always says 1
  passes. Kill it with a control in the walk test: a known number of walks other than one is
  counted as that number, and taking the count resets it.
- 2026-12-05 builder: control added to the walk test (three walks started differently count
  3; a second take gives 0). Hand mutations: bodies `1`, `0` and "counts but never resets"
  each fail the test.
- 2026-12-05 verification: PASS for both rows (`docs/verification/0101-release-mutants.md`).
  Test doc comment changed to the verifier's text.
