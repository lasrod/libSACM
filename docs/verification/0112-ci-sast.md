# Verification 0112: CI and SAST

- Date: 2026-12-08
- Row verdict: LIB-QA-028: PASS
- Row verdict: LIB-QA-029: PASS
- Row verdict: LIB-QA-030: PASS
- Row verdict: LIB-QA-031: PASS
- Row verdict: LIB-QA-032: PASS
- Rounds: two; LIB-QA-029 failed the first and passed after the pin comments were fixed,
  and LIB-QA-030 was narrowed by the lead and verified alone
- Verifier: `sacm-verifier` (independent; read-only), with the lead's record of the
  repository settings and runs
- Commit: 40628d1, then 3830e51 (LIB-QA-030); merged as 55955f4 (PR #155)
- Evidence: PR #155; on its head, CI run 47935933094 and CodeQL run 47935933227, all
  green; on `main`, CodeQL run 47940089591 and advisories run 47940234647, both green
- Slice brief: [docs/slices/0112-ci-sast.md](../slices/0112-ci-sast.md)
- Security review: [docs/security/review-2026-12-07.md](../security/review-2026-12-07.md)

## Result

- **LIB-QA-028.** CodeQL runs from `codeql.yml` with the extended security queries, on
  Actions, Python and Rust. GitHub's default setup is off (2026-12-08), so the workflow's
  results upload. The three `Analyze` checks are required on `main`. A ruleset ("main code
  scanning", no bypass) requires CodeQL results with no new alert of high severity or
  above. `main` has no open CodeQL alert.
- **LIB-QA-029.** zizmor runs on every pull request and is required on `main`. Its online
  audits found 17 `ref-version-mismatch` findings in round 1. The `dtolnay/rust-toolchain`
  comments now name the tag `v1`, and zizmor is green.
- **LIB-QA-030.** CI's `clippy` job and the gate in `CONTRIBUTING.md` run
  `cargo clippy -p sacm -- -D warnings`. 17 of 19 hand mutations fail a test; the two
  that survive are outside the acceptance. The line is in `CLAUDE.md` too, since the
  maintainer agreed on 2026-12-08.
- **LIB-QA-031.** No checkout keeps the token, and no `run:` script expands a workflow
  expression.
- **LIB-QA-032.** The daily advisory scan checks both lockfiles. The run dispatched on
  `main` passed on both. Dependabot waits seven days after a release.

## Settings changed by the lead (2026-12-08)

1. CodeQL default setup: off.
2. Branch protection on `main`: `Analyze (actions)`, `Analyze (python)`, `Analyze (rust)`
   and `zizmor` added to the required checks, now 16, all from GitHub Actions.
3. Ruleset "main code scanning" on the default branch: CodeQL, security alerts at high or
   higher, alerts at errors; no bypass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-QA-029 | zizmor's online audits: the toolchain pin's comment named `master`, not the tag `v1` | Comments fixed in every workflow and the golden |
| Non-blocking | LIB-QA-030 | The test required the line in `CLAUDE.md`, which needed the maintainer | Row narrowed to CI and `CONTRIBUTING.md`; the maintainer then agreed, and the line is in |
| Non-blocking | LIB-QA-030 | A step-level `if: false` or `continue-on-error: true` on a clippy step is not reported | `docs/follow-ups.md` |
| Non-blocking | LIB-QA-030 | The test job hid other test binaries behind one failure | `--no-fail-fast` in CI |
