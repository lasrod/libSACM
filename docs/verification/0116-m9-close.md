# Verification 0116: M9 close

- Date: 2026-12-08
- Row verdict: LIB-SEC-010: PASS
- Rounds: two; the first failed on one sentence of LIB-QA-031 and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 8fa6ba5, then 59f083c (the fix round, with `main` merged)
- Evidence: PR #160; the live Scorecard result (2026-12-08T09:54Z, 7.7, on `main` at
  0b83a63); bestpractices.dev project 17722; branch protection read with `gh api`; local
  gate at both heads
- Slice brief: [docs/slices/0116-m9-close.md](../slices/0116-m9-close.md)

## Result

- **LIB-SEC-010.** The threat model's Scorecard section matches the live result: the date,
  the total and all five checks below 10, each with a true reason; none at 10 is listed.
  The new check requires a dated line before the table; its two controls fail without it.
- **Audit edits.** Each changed claim was read against the code, tests and records. F16
  applies in either mode: SACM-XMI-003 content is kept in both, one diagnostic each. The
  CHANGELOG moves follow its own legend. The CLI refuses `-o file:stream` with exit 2, seen
  on Windows. The advisory scan's header matches SECURITY.md and its golden.
- **Matrix.** The changed rows stay true for a verified row; LIB-QA-023's added acceptance
  is met by its test; LIB-TOOL-025's by-review acceptance holds (one `curl` call site). The
  four candidates are well formed and accurately sourced.
- **Mutants.** Both triaged mutants are equivalent, confirmed by hand; each `exclude_re`
  matches only its mutant (`cargo mutants --list`). The CLI's own `is_escaped` `>=` mutant
  is not equivalent, stays in scope, and is killed by two `json` tests.
- **Follow-ups.** The eight removed are done; the reasons for those that stay are fair.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-QA-031 | The lead's new wording said no later step can push with the job's token; a step given it through `env:` can (`release.yml`) | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-010 | `source` cited the superseded result | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-014, LIB-CLI-009 | The escaping lists left out separators and unassigned code points, then quotes and backslashes, which the rule keeps | Fixed with the verifier's text (CHANGELOG, CLI README) |
| Non-blocking | LIB-SEC-019 | V15.2.2 overstated LIB-SEC-013's linear time | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-020 | The site records `vulnerability_report_response` as Met; the page answers N/A | A "By hand" step for the maintainer |
| Non-blocking | LIB-SEC-010 | Hand mutants survive outside the two controls: impossible days, a dated line after the table, `On ` not at the line start | `docs/follow-ups.md` |
| Non-blocking | LIB-SEC-003 | The rustdoc cites "finding F16" with no link | `docs/follow-ups.md` |

## Second pass (2026-12-09, after slices 0117 to 0121)

`matrix-steward` audited the five rows added since this close (LIB-SEC-022, LIB-QA-037,
LIB-TOOL-026, LIB-QA-036, LIB-SEC-023) and the rows they changed, on `main` at 3bacd7f. No
code defect; the lead fixed each finding in slice 0122's branch with the steward's text.

| Row | Finding | Resolution |
|---|---|---|
| LIB-SEC-022 | Requirement and acceptance still gave 0.6.0's inputs, limits and templates | Rewritten to the totals the tests pin since LIB-SEC-023 |
| LIB-SEC-003 | Requirement said "everything it keeps"; three acceptance items gave pre-0121 totals | Rewritten; what is not counted is named |
| LIB-QA-036 | Never ran in a release, yet SCVS 2.8 and the threat model said it does | Dated "from the release after 0.6.0"; LIB-QA-038 (M10) records its first run |
| LIB-SEC-023 | The requirement stated a bound for every input; the test bounds two | The requirement names the tested inputs and calls 120 MiB the measured bound |
| LIB-COMPAT-022 | Item 6 said both forms refuse as kept namespaces | Nested form: `kept-content` |
| V15.2.2, SACM-SEC-003, `Limits` | "Everything a read keeps is counted" | Reworded; `Limits` rustdoc in slice 0122's step 2 |
| LIB-TOOL-026, LIB-QA-036 | Missing dependencies on LIB-TOOL-013 and LIB-QA-003 | Added |
| Review 2026-12-07 | A default-features clippy run "is planned" | Done since slice 0112 |
