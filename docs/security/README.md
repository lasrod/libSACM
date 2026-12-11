# Security evidence

Where to find what libSACM claims about security, and the evidence for each claim.

| Question | Where |
|---|---|
| What does libSACM trust, defend and leave to me? | [threat-model.md](../threat-model.md) |
| How do I report a vulnerability? | [SECURITY.md](../../SECURITY.md) |
| How do I verify a release? | [threat-model.md](../threat-model.md), "Verifying a release" |
| What has been reviewed, and what was found? | The review records below |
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

## How evidence is kept

- **One finding, one disposition.** Each finding is fixed under a matrix row, accepted with
  the reason in the threat model, or planned. The review record lists which.
- **A fix starts with a failing test.** The test reproduces the finding before the code
  changes, and an independent verifier checks the fix against it.
- **Records are history.** A review record is not rewritten: afterwards only its
  dispositions table is brought up to date as rows are verified, and its "Also found while
  fixing" list gains items.
