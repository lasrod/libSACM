# Verification 0130 — the CodeQL alerts on main

- Date: 2026-12-15
- Row verdict: LIB-QA-043: PASS
- Row verdict: LIB-QA-045: PASS
- Verifier: `sacm-verifier` (independent; read-only), two rounds
- Commit: ca0b592 (round 1 at a25178c); evidence: CI 49455609490 and 49457923047, CodeQL
  49455609333 and 49457923133; GitHub code-scanning API, read 2026-12-15
- Slice brief: [docs/slices/0130-codeql-alerts.md](../slices/0130-codeql-alerts.md)

## Result

Every one of the 243 CodeQL alerts open on 2026-12-15 is in exactly one group of
[codeql-alerts-2026-12-15.md](../security/codeql-alerts-2026-12-15.md). The verifier read
each alert from the GitHub API: each matches its group's query and place, and each is
dismissed with its group's reason and a comment that names the record. No CodeQL alert is
open. The PR shows that CodeQL honours `paths-ignore` for Rust: its extractor read 80
inputs against 286 on `main`, and the 206 it skipped are exactly the `.rs` files in
`crates/*/tests` and `xtask/tests`. The PR analysis's result count is not evidence on its
own, because PR analyses are diff-informed. The tests match the red snapshot, apart from
one control case that round 1 asked for. 12 hand mutations: the checks the acceptance asks
for are each killed.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-QA-043 | `evidence.md` counted 216 alerts in the test folders, not 214 | Fixed with the verifier's text |
| Blocking | LIB-QA-043 | The record said the matrix TOML changes "only by a reviewed commit"; no review is required | Fixed with the verifier's text |
| Non-blocking | LIB-QA-043 | No control case for counts adding up to more than 243 (mutant `==` → `>=` survived) | A 244 case was added; it kills the mutant |
| Non-blocking | LIB-QA-045 | The matrix source and the brief said 216 alerts were in the test folders | Fixed: 214 |
| Non-blocking | LIB-QA-043 | `openssf-best-practices.md` `static_analysis_fixed` gave no evidence for the dismissals | Fixed with the verifier's text |
| Non-blocking | LIB-QA-043 | No control case for a duplicated table row, for the README table's header, or for alert number 0 | `docs/follow-ups.md` |
