# Verification 0099 — Opening a file takes memory in proportion to the document

- Date: 2026-12-05
- Row verdict: LIB-PERF-001: PASS
- Row verdict: LIB-PERF-002: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 7d6e441 (code at 0272011); evidence: CI run 47457393908, PR #137
- Slice brief: [docs/slices/0099-read-memory.md](../slices/0099-read-memory.md)

## Result

Boxing the reader's pending records changes no behaviour: 1,900 reads of the repository's
95 XMI files (whole and truncated, strict and tolerant, five limit sets) gave byte-identical
output before and after. `lib_perf_001_…` catches three hand mutations (unboxing in `hold`,
the `open` stack by value, the 0.5.1 reader). The benchmark runs at the default sizes and
with `-- 4440`; its memory figures match `docs/performance.md` exactly.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| blocking | LIB-PERF-001 | The requirement claimed the bounds for every document; a package of Claims alone allocates about 6.3 times. | Requirement states the shape checked and that ratio (verifier's text), 7d6e441. |
| non-blocking | LIB-PERF-001 | The `complete_element` equivalent mutant moved to 4915:49. | Re-pinned in `.cargo/mutants.toml` and the triage, 7d6e441. |
| non-blocking | LIB-PERF-001/002 | Wording: "standard library only", "read peak", the CHANGELOG's scope. | Verifier's text, 7d6e441. |
| non-blocking | LIB-PERF-002 | Negative sizes taken as flags; "best of 1 runs". | `docs/follow-ups.md`. |
