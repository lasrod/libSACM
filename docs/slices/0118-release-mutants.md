---
slice: 0118
name: release-mutants
state: done
step: closed
rows: [LIB-QA-007]
mode: pr
---

# Slice 0118 — 0.6.0 release mutation run

Base: `main` at 2bfbc62 (after PR #161).

## Scope

The 0.6.0 release gate: every survivor of the full mutation run 48079291918 (on
`release/0.6.0` at d73adb0, the same library code as 2bfbc62) killed or triaged. No library
behaviour changes.

## Basis

Quality rows: acceptance by the lead. docs/releasing.md step 3; ADR 0006 amendment 6.

## Log

- 2026-12-09 lead: the full run on `main` (48076842398) failed its unmutated baseline:
  LIB-DOC-017's link test runs `git ls-files`, and cargo-mutants builds in a copy without
  `.git`. Both mutants jobs pass `--copy-vcs true` (on `release/0.6.0`, PR #163). Run
  48079291918: 12 missed of 4,744, no timeouts. Eight are triaged equivalents whose pinned
  line moved: re-pinned by the lead (`document.rs` 2361:41, 2368:71, 5259:54, 5264:55,
  5276:65, 5307:41, 5389:38; `roots.rs` 4943:49). Four are new, for the builder: kill or
  show equivalent:
  - `edit/delete.rs:582:76: replace == with != in Removed<'d>::of`
  - `model/preserved.rs:388:30: replace -= with += in Preserved::remove_unqualified`
  - `model/preserved.rs:388:30: replace -= with /= in Preserved::remove_unqualified`
  - `validation/metadata.rs:115:71: replace == with != in walk_fragments`
- 2026-12-09 builder: `delete.rs:582:76` (LIB-PERF-005) and `metadata.rs:115:71`
  (SACM23-XMI-031) are triaged equivalents whose pin moved too; reasons re-checked against
  the code, re-pinned (lead in `mutants.toml`). Both `preserved.rs:388:30` mutants are killed
  by the unit test `a_removed_end_releases_an_id_no_more_often_than_it_was_counted` (backs
  LIB-SEC-013; a unit test, since through the reader the occurrences dropped always equal
  the tokens); kill confirmed by the lead under `+=`. Gate green.
- 2026-12-09 verification (2ca2def): PASS
  ([record](../verification/0118-release-mutants.md)); two stale sibling positions in triage
  reasons fixed with the verifier's text; three wildcard rows' stale positions to follow-ups.
