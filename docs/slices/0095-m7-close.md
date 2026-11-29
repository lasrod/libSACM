---
slice: 0095
name: m7-close
state: done
step: close
rows: [LIB-SEC-002]
mode: pr
---

# Slice 0095 — M7 close

Base: `main` (after PR #129).

## Scope

The close of M7: the matrix-steward's audit applied (wording of rows whose guarantees later
slices qualified or amended; five candidate rows from the follow-ups); `docs/follow-ups.md`
cleared; the deep-chain timing test fixed so the full mutation run has a baseline; release
docs (CHANGELOG placement of new read refusals, the release checklist, the CLI's limits).
No library behaviour changes.

## Basis

Quality row: acceptance by the lead. M7 close audit of 2026-11-29.

## Log

- 2026-11-29 lead: M7 at 39/39 verified. The audit found no code defect; 17 wording, citation
  and dependency findings, applied to the matrix by the lead. Five follow-ups became candidate
  rows, four were closed as done. The first full `fuzz.yml` run was dispatched on main (run
  46213079522).
- 2026-11-29 builder: the deep-chain test's deadline is 60 s (was 15 s), below the mutants
  profile's 120 s termination, so a hang still fails the test; the CHANGELOG moves the new
  read refusals (LIB-COMPAT-024, SACM23-XMI-032's template change) to Breaking, and the lead
  states that rule in its preamble; releasing.md lists GUIDE.md and PRIMER.md; the CLI README
  says it reads with the default limits.
- 2026-11-29 verification: PASS (LIB-SEC-002, and the matrix and docs changes); ten wording
  refinements applied with the verifier's text ([record](../verification/0095-m7-close.md)).
