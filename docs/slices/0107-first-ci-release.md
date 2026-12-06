---
slice: 0107
name: first-ci-release
state: done
step: closed
rows: [LIB-QA-025]
mode: pr
---

# Slice 0107 — The first release from CI

## Scope

Closes LIB-QA-025. Release 0.5.3 was published by `release.yml` on 2026-12-06. Afterwards the
maintainer turned on *Trusted Publishing only* for both crates and revoked the API token that
had published by hand. The slice records those facts and corrects the two docs that still
describe the token era: the threat model's Publishing row, and `docs/releasing.md`'s one-time
setup and its "Without the workflow" fallback. The fallback now has to turn *Trusted
Publishing only* off and use a new token. No library change.

## Basis

Quality row: acceptance by the lead. The maintainer, 2026-12-05 (item 2), and 2026-12-06 (the
token revoked, `cargo logout`). Base: `main` at 37dde1b (release 0.5.3).

## Log

- 2026-12-06 design: acceptance by the lead; facts gathered (run 47635883405, crates.io,
  GitHub release, attestations, docs.rs, `trustpub_only`).
- 2026-12-06 tests: builder step 1, in `xtask/tests/release.rs`. The docs test is red, with four
  problems. The CHANGELOG pin is green by design, as LIB-QA-019's is, and so is the extraction
  control. LIB-QA-019's test is refactored onto a shared helper, with unchanged checks and
  messages. Snapshot `red-0107.tar`. Row `tests-failing`.
- 2026-12-06 implementation: builder step 2 (docs). The threat model's Publishing row and
  `docs/releasing.md`'s one-time setup state the current setting, and the "Without the
  workflow" fallback is a break-glass procedure: turn *Trusted Publishing only* off, use a
  short-lived token, then revoke it, `cargo logout`, and turn the setting back on. No CHANGELOG
  entry: nothing changes for library users. Row `implemented`.
- 2026-12-06 verification: PASS (`docs/verification/0107-first-ci-release.md`). Four wording
  findings were fixed with the verifier's text: the break-glass item, the Publishing row, the
  Scorecard rows Packaging and Signed-Releases, and the one-time setup. Row `verified`.
