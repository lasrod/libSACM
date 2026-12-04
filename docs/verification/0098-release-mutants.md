# Verification 0098 — 0.5.1 release mutation run

- Date: 2026-12-05
- Row verdict: LIB-QA-007: PASS
- Row verdict: LIB-COMPAT-003: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 53e4d0a; evidence: full mutants run 47343029917 on caba44c (library source identical to 53e4d0a)
- Slice brief: [docs/slices/0098-release-mutants.md](../slices/0098-release-mutants.md)

## Result

All 11 survivors of the release run are accounted for. Seven are the line-pinned equivalents
that slice 0097 re-pinned; the run used the old pins. One, `delete ! in IdUse::is_unused`, is
killed by a new LIB-COMPAT-003 test (confirmed by a hand mutation). Three are equivalent and
excluded: `&&` to `||` in `remove_elements`, and the debug-only `Shards::values` and
`check_handles`. Each exclusion was checked to match only its own mutant.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-QA-007 | At 25c3f0a the `remove_elements` exclusion in the triage was escaped as `\|\|`, so the config check failed. | Fixed in 53e4d0a. |
| non-blocking | LIB-QA-007 | Wording of the `remove_elements` reason, and stale positions in the `Text::complete_scope_with` row. | Fixed with the verifier's text. |
