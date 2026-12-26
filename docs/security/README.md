# Security evidence

Where to find what libSACM claims about security, and the evidence for each claim.

| Question | Where |
|---|---|
| What does libSACM trust, defend and leave to me? | [threat-model.md](../threat-model.md) |
| How do I report a vulnerability? | [SECURITY.md](../../SECURITY.md) |
| How do I verify a release? | [threat-model.md](../threat-model.md), "Verifying a release" |
| What has been reviewed, and what was found? | The review records below |
| Why were the CodeQL alerts on `main` dismissed? | [codeql-alerts-2026-12-15.md](codeql-alerts-2026-12-15.md) |
| Which OWASP guidance is met, not applicable or still open? | [owasp.md](owasp.md) |
| What does libSACM answer to the OpenSSF Best Practices criteria? | [openssf-best-practices.md](openssf-best-practices.md) |
| Which requirement covers a defence, and is it verified? | The rows the [threat model](../threat-model.md) and [owasp.md](owasp.md) cite, in the [functionality matrix](../matrix/functionality-matrix.md) |
| Which tests, rows and facts does each Solution of the security case rest on? | [evidence.md](evidence.md), one section per Solution of [assurance.sacm](assurance.sacm) |
| What shows a row is met? | Its tests, named in the row, and its record in [verification/](../verification/) |

## Review records

| Date | Scope | Findings | Record |
|---|---|---|---|
| 2026-12-07 | Library, CLI, build and release chain, repository tooling | 1 high, 4 medium, 10 low, 3 informational | [review-2026-12-07.md](review-2026-12-07.md) |
| 2026-12-10 | The changes from 0.5.3 to 0.7.0: library, CLI, CI and release, repository tooling | 2 medium, 4 low, 5 informational | [review-2026-12-10.md](review-2026-12-10.md) |
| 2026-12-26 | Changes from `3125817` to `b779821`, including the controls for 0.8.0 | 3 informational | [review-2026-12-26.md](review-2026-12-26.md) |

## How the security case is kept

The case, [assurance.sacm](assurance.sacm), is written and reviewed in Assurance Forge. One
round of the loop:

1. **Write the case at a high level.** A node states its claim in a line. Each Solution
   links one section of [evidence.md](evidence.md) at a pinned commit, and the detail stays
   there.
2. **Review it in Assurance Forge.** Reviewer agents work through every node. For each
   Solution they open the linked evidence at the pinned commit and ask whether it shows
   what the goal above it claims.
3. **Sort each finding.** It is answered by a change to the case, to a work product or to
   the repository, or by a reason in the review record.
4. **Fix, tests first.** A change to the repository gets a matrix row and a failing test
   before the fix. The case is then revised once, and cites the commit that holds the
   fixes.
5. **Review again.** The next review reads each earlier finding against the revised case
   and looks for new ones.

Two rounds are recorded in
[assurance-forge-review-2026-12-10.md](assurance-forge-review-2026-12-10.md): R1 gave 82
findings, and [R2](assurance-forge-review-2026-12-10.md#review-r2-2026-12-11) gave 37 more,
with worked examples of how a finding became a fix. AI agents write and review the case; the
maintainer directs them and accepts each revision.

## How evidence is kept

- **One finding, one disposition.** Each finding is fixed under a matrix row, accepted with
  the reason in the threat model, or planned. The review record lists which.
- **A fix starts with a failing test.** The test reproduces the finding before the code
  changes, and an independent verifier checks the fix against it.
- **Records are history.** A review record is not rewritten: afterwards only its
  dispositions table is brought up to date as rows are verified, and its "Also found while
  fixing" list gains items.
