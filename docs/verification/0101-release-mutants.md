# Verification 0101: 0.5.2 release mutation run

- Date: 2026-12-05
- Row verdict: LIB-QA-007: PASS
- Row verdict: LIB-PERF-003: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: f628395
- Evidence: the full mutation run 47478091125 on 0258000, and PR #140
- Slice brief: [docs/slices/0101-release-mutants.md](../slices/0101-release-mutants.md)

## Result

The release run tested 3,719 mutants. It caught 3,718, with no timeouts; the one it missed was:

`take_walks_started -> 1`

That mutant replaces the test-only walk counter with a constant 1. A control in the walk test now kills it. The verifier confirmed this with a hand mutation; against the old test the mutant still passes.

The control also catches these variants of the counter:

- returning 0;
- never resetting;
- capping the count at 1;
- counting each walk twice.

No production code changed.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| non-blocking | LIB-PERF-003 | The test's doc comment did not mention the control. | Changed to the verifier's text. |
