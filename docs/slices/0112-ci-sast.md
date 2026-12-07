---
slice: 0112
name: ci-sast
state: done
step: closed
rows: [LIB-QA-028, LIB-QA-029, LIB-QA-030, LIB-QA-031, LIB-QA-032]
mode: pr
---

# Slice 0112 — CI and SAST

## Scope

Static analysis as reviewed, versioned and required checks, and the CI findings of the
2026-12-07 security review:
- CodeQL runs from `codeql.yml` with the extended security queries (LIB-QA-028);
- zizmor audits the workflows on every pull request, and a finding fails (LIB-QA-029);
- clippy also runs on the default features of `sacm` (LIB-QA-030, the gate gap);
- no checkout keeps the token, and no script expands a workflow expression (F9);
- a daily advisory scan of both lockfiles, and a seven-day Dependabot cooldown (F10).

Left for slice 0113: the release workflow (F4, F12), `fetch-spec` (F11) and the agent
write guard (F13). Their rows are in the matrix as `planned`.

## Basis

The project's own rules; SACM 2.3 and XMI 2.5.1 are silent. Sources are quoted in the
rows: GitHub's CodeQL and Dependabot documentation, the zizmor and `actions/checkout`
documentation, and the OWASP Top 10 CI/CD Security Risks. Base: `slice/0111-cli-hardening`
(#154), verified; `main` once it merges.

## Design

No library change and no new dependency. Two new workflows (`codeql.yml`,
`advisories.yml`), one new CI job (`zizmor`), one new clippy step, and edits to every
checkout. Each is checked by a static test over the workflow text, with a control on
synthetic text.

Actions are pinned by commit: `github/codeql-action` v4.39.5, `zizmorcore/zizmor-action`
v0.9.2 (zizmor 1.33.1, locked by hash inside the action).

## Repository settings (the lead, in this order)

1. Open the draft pull request. The `Analyze` jobs fail at upload while GitHub's default
   setup is on; that blocks nothing yet.
2. When the slice is otherwise ready, turn default setup off.
3. Re-run `CodeQL` on the pull request: all three `Analyze` checks and `zizmor` green.
4. Merge the same day. Wait for the push run on `main`.
5. Make `Analyze (actions)`, `Analyze (python)`, `Analyze (rust)` and `zizmor` required
   on `main`, and require code scanning results (CodeQL, high or higher).
6. Run `advisories.yml` once by hand and record the run.

## Log

- 2026-12-08 design: nine rows, split into slices 0112 and 0113. zizmor was not run by
  the designer; its findings on the current workflows are predicted, not observed.
- 2026-12-08 decisions, the designer's recommendations, reported to the maintainer:
  required SAST also blocks on a new alert of high severity or above; F13 is accepted and
  documented; the full mutation run is at the close of M9.
- 2026-12-08 red confirmed by the lead: the seven tests on the real files fail for the
  designed reasons (18 checkouts keep the token, 7 scripts expand an expression, no
  `codeql.yml`, `advisories.yml`, `zizmor` job or cooldown). The five controls pass, and
  `lib_qa_029_every_zizmor_ignore_gives_its_reason` passes because no ignore exists.
  Snapshot: `red-0112.tar`.
- 2026-12-08 the tests are stricter than the acceptance in small ways (an `if:` on a step,
  quoted `"false"`, `.yaml` configuration names); accepted. Step 2 also makes the
  advisories check refuse `if:` and `needs:` on its job, as the other two do.
- 2026-12-08 implementation: as designed; LIB-QA-028, -029, -031 and -032 are
  `implemented`.
  - zizmor 1.33.1, run locally and offline: 21 findings before (18 `artipacked`, 3
    `dependabot-cooldown`), none after, and no inline ignore. The online audits first run
    in CI.
  - Changes to existing tests: the LIB-SEC-004 expected fuzz commands take the new lines;
    the advisories check also refuses `if:` and `needs:`, with three control cases.
  - No CHANGELOG entry: CI-only rows have none.
- 2026-12-08 LIB-QA-030 stays `tests-failing`: its test also requires the gate line in
  `CLAUDE.md`, the maintainer's file, and the lead has asked before editing it. The CI
  step and the `CONTRIBUTING.md` line are in.
- 2026-12-08 verification, round 1 (with slice 0113): LIB-QA-028, -031 and -032 PASS;
  LIB-QA-029 FAIL; LIB-QA-030 partial, as expected.
  - zizmor's online audits, which the offline local run skips, report 17
    `ref-version-mismatch` findings: the `dtolnay/rust-toolchain` pin is the tag `v1`, not
    the head of `master`. Fix by the lead (workflow text): the comment is `# v1`.
  - `CONTRIBUTING.md` gives the local command with a token, so the online audits run.
  - CI's test job runs with `--no-fail-fast`, so one red test no longer hides the other
    test binaries.
  - LIB-QA-028 and LIB-QA-032 become `verified` once the lead records the settings and
    the runs; LIB-QA-029 once `zizmor` is green on the pull request.
- 2026-12-08 LIB-QA-030 narrowed by the lead (a disputed test): the row and its test
  cover CI and `CONTRIBUTING.md` only. `CLAUDE.md` is no longer checked and was not
  edited; adding the line there waits for the maintainer and is in `docs/follow-ups.md`.
  The builder dropped the `CLAUDE.md` half of the check and its controls, nothing else;
  removing the line from `CONTRIBUTING.md` or from `ci.yml` still fails the test.
- 2026-12-08 settings done in order: default setup off; PR #155 green on every check;
  merged as 55955f4; the push run of CodeQL on `main` green (47940089591); the four checks
  required; ruleset "main code scanning" added; `advisories.yml` run 47940234647 green.
  All five rows `verified`: [0112-ci-sast.md](../verification/0112-ci-sast.md).
