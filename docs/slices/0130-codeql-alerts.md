---
slice: 0130
name: codeql-alerts
state: done
step: close
rows: [LIB-QA-043, LIB-QA-045]
mode: pr
---

# Slice 0130 — the CodeQL alerts on main

## Scope

Since LIB-QA-041 turned on local sources, CodeQL has reported 243 alerts on `main`. None
is reachable by untrusted input: each flagged path, command or JSON text comes from the
developer, from CI or from the repository's own files. This slice records a disposition
for every alert and dismisses them in GitHub (LIB-QA-043). It also stops CodeQL scanning
the test folders, where 214 of the alerts were, so new tests no longer raise alerts that
block a merge (LIB-QA-045). It leaves out the Scorecard `Maintained` alert, which clears
itself 90 days after the repository was created (2027-02-04).

Base: `main` (no open slice PR).

## Basis

Quality rows: acceptance by the lead. The maintainer, 2026-12-15, chose both:

- dismiss all 243: tests as `used in tests`; xtask and the agent write guard as
  `false positive` (their inputs are `CARGO`, `XTASK_ROOT`, `GITHUB_STEP_SUMMARY`,
  command-line arguments and the repository's own files);
- skip the test folders in CodeQL from now on.

The groups (alerts open on 2026-12-15):

| Query | Where | Count | GitHub reason |
|---|---|---|---|
| rust/path-injection | `crates/*/tests`, `xtask/tests` | 169 | used in tests |
| rust/unsafe-deserialization | `crates/*/tests`, `xtask/tests` | 40 | used in tests |
| rust/log-injection | `crates/sacm-cli/tests`, `xtask/tests` | 5 | used in tests |
| rust/path-injection | `crates/sacm/src/validation/metadata.rs`, `#[cfg(test)]` module | 2 | used in tests |
| rust/path-injection | `xtask/src` | 22 | false positive |
| rust/command-line-injection | `xtask/src` (`CARGO`; the archive name `fetch-spec` passes to `tar`) | 2 | false positive |
| rust/unsafe-deserialization | `xtask/src/matrix.rs` (the matrix TOML) | 1 | false positive |
| py/path-injection | `.claude/hooks/agent_write_guard.py` | 2 | false positive |

## Log

- 2026-12-15 design: rows written by the lead. LIB-QA-043's requirement no longer asks for
  no alert in a shipped *file*: the two in `metadata.rs` are in a `#[cfg(test)]` module
  that uses private items, so they cannot move to an integration test; the row now asks for
  none in code a build compiles.
- 2026-12-15 tests: step 1 red confirmed by the lead (2 real-file tests fail, controls pass); snapshot red-0130.tar.
- 2026-12-15 implementation: step 2 by the builder; all 243 alerts dismissed by the lead in GitHub before it (216 used in tests, 27 false positive).
- 2026-12-15 verification: round 1 LIB-QA-045 PASS, LIB-QA-043 FAIL (2 wrong sentences); fix round: the verifier's exact text, a 244 control case (kills `==` → `>=`), the OpenSSF evidence link; 3 small test gaps to follow-ups.
- 2026-12-15 verification: round 2 PASS for both rows; record docs/verification/0130-codeql-alerts.md.
