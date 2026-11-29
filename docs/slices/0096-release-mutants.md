---
slice: 0096
name: release-mutants
state: in-progress
step: verification
rows: [LIB-QA-007, LIB-COMPAT-004, SACM23-XMI-020, SACM23-XMI-025]
mode: pr
---

# Slice 0096 — release mutation run

Base: `main` (after PR #130).

## Scope

The 0.5.0 release gate: every survivor of the full mutation run 46216703112 on `main`
(99a1e90) killed or triaged, and the timing test whose deadline failed shard 8's baseline
made robust under the mutants runner's load. No library behaviour changes.

## Basis

Quality rows: acceptance by the lead. docs/releasing.md step 3; ADR 0006 amendment 6.

## Log

- 2026-11-29 lead: run 46216703112 finished; 27 shards passed, 4 missed one mutant each, and
  shard 8 tested nothing: its baseline failed in `lib_compat_004_type_checks_are_linear`
  (60,000 types: "a Tolerant read did not return within 5s"). Shard 8 rerun on the same
  commit.
- 2026-11-29 lead: the four survivors are cost-only or equivalent mutants whose earlier
  exclusions no longer matched after slice 0094 moved the code (`4826:38` → `4827:9`,
  `4900:49` → `4903:49`, `scan` renamed `walk`), plus `Node::complete_scope`'s `>`. Triaged
  in `.cargo/mutants.toml` and docs/quality/mutants-triage.md, at any position where the
  function has one such mutant. Every `exclude_re` now matches a current mutant
  (`cargo mutants --list --no-config`); the two `|=` entries match every `|=` of their
  function, as their rows now say.
- 2026-11-29 builder: no deadline alone separates the type-check test's defect from load (at
  4 MB, a per-type comparison takes about 12 s against 2 s), so its URI is 14 MB (still within
  the default size limit; 3.5 s correct, about 70 s defective) under a 30 s deadline. The
  padded-ids and missing-ids linear tests also go from 5 s to 30 s (defective: 240 s, 54 s
  and 134 s). Every other 5 s deadline guards a read of 0.3 s or less and stays. The
  root-classification test's comment now says what it catches. Accepted by the lead.
