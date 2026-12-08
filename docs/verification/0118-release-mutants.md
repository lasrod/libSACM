# Verification 0118: 0.6.0 release mutation run

- Date: 2026-12-09
- Row verdict: LIB-QA-007: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 2ca2def
- Evidence: the full mutation run 48079291918 on `release/0.6.0` at d73adb0 (the same
  `crates/` tree as `main` 2bfbc62), and PR #164
- Slice brief: [docs/slices/0118-release-mutants.md](../slices/0118-release-mutants.md)

## Result

The release run tested 4,744 mutants: 3,888 caught, 844 unviable, no timeouts, 12 missed.

- **Ten moved pins.** Triaged equivalents whose exact line M9's slices moved; the old pins
  matched no mutant, so they excluded nothing else. Each reason was re-read at its new line
  and holds; each exact pin matches one mutant, and its non-equivalent siblings are caught.
- **Two killed.** `preserved.rs:388:30` `-=` to `+=` and to `/=`: the unit test
  `a_removed_end_releases_an_id_no_more_often_than_it_was_counted` (backs LIB-SEC-013) fails
  under each, run by hand in a scratch copy.
- **No behaviour change.** The `crates/sacm/src` diff adds only the test. The gate, including
  the config and triage cross-check, passes.
- **Earlier run.** The full run on `main` (48076842398) failed its unmutated baseline:
  LIB-DOC-017's link test needs `.git`, which cargo-mutants does not copy. Both mutants jobs
  pass `--copy-vcs true` since d73adb0.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-QA-007 | The `move_changes` triage row named its sibling at the stale `1984:45` | Fixed with the verifier's text |
| Non-blocking | LIB-QA-007 | The `complete_element` triage row named its sibling at the stale `4894:38` | Fixed with the verifier's text |
| Non-blocking | LIB-QA-007 | Three wildcard rows quote stale positions (cosmetic; their exclusions are not pinned) | `docs/follow-ups.md` |
