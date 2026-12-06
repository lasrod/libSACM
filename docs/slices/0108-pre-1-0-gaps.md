---
slice: 0108
name: pre-1-0-gaps
state: done
step: closed
rows: [LIB-API-027, LIB-SEC-011, LIB-RT-006, SACM23-XMI-033, LIB-PERF-007]
mode: pr
---

# Slice 0108 — Gaps to close before 1.0

## Scope

Five candidate rows the lead promoted after release 0.5.3. They need no scope or policy
decision, and none waits for a consumer. Two pins matter before 1.0:
- the auto traits of every returned iterator (LIB-API-027);
- the template id of the refusal of a root in EMF's namespace (SACM23-XMI-033).

Three close test or tooling gaps:
- a same-file proxy chain is read in linear time (LIB-SEC-011);
- property 7 also copies from another document (LIB-RT-006);
- the benchmark refuses arguments it does not use (LIB-PERF-007).

Left as candidates:
- SACM23-XMI-034, by the maintainer's decision;
- the rows that wait for a consumer or the stable API: LIB-API-028, LIB-EDIT-021, LIB-EDIT-022, LIB-API-026, LIB-DIAG-007, LIB-API-007, LIB-CLI-005 and LIB-CLI-006;
- LIB-COMPAT-021 and LIB-COMPAT-025, which no corpus file needs yet;
- LIB-PERF-006, which changes golden bytes.

## Basis

Rust API Guidelines C-SEND-SYNC; `docs/sacm/diagnostics.md` (Stability); LIB-SEC-007,
LIB-COMPAT-023 and LIB-PERF-002. Base: `main` at 596ddde (after slice 0107, release 0.5.3).

## Log

- 2026-12-06 choose: five candidate rows promoted to `planned` by the lead.
- 2026-12-06 design: `sacm-designer`. Only SACM23-XMI-033 changes library code: a new template,
  `SACM-XMI-001/emf-xmi-namespace-root`, which is breaking, so the next release is 0.6.0. The
  other four rows close test or tooling gaps. The lead's choice: LIB-SEC-011 reads a chain of
  100,000 roots rather than the full size limit (242,054), to keep the gate's cost down. Rows
  `analyzed`.
- 2026-12-06 tests: builder step 1.
  - Red, as designed: SACM23-XMI-033's template and catalog tests, the C15 pin of
    LIB-COMPAT-002, and the template-count pins in four files. LIB-PERF-007's file does not
    compile until its module exists.
  - Green by design (test gaps), each catching its seeded defects:
    - LIB-API-027: an `Rc` closure fails to compile, an unlisted function fails the scan, a
      missing pin fails the list.
    - LIB-SEC-011: normal reads take 5.5 s; M1 takes 241 s and M2 294 s against the 60 s
      deadline.
    - LIB-RT-006: D1 and D2 are caught, and property 7 still passes.
  - LIB-RT-006 found no defect.
  - The 60 s deadline is kept: about 10x headroom for a slow runner, and a 4x margin over M1.
  - Snapshot `red-0108.tar`. Rows `tests-failing`.
- 2026-12-06 implementation: builder step 2, as designed.
  - SACM23-XMI-033: the new template, the split arm in `classify`, the regenerated catalog,
    `diagnostics.md`, and CHANGELOG entries under Breaking and Added.
  - LIB-PERF-007: `benches/large_cases/arguments.rs`, used by `main.rs`, and
    `docs/performance.md`. The refusals were also checked by hand.
  - Hand mutations: all killed except the arm-order swap, which is equivalent because the
    two patterns never match the same input.
  - LIB-COMPAT-002's row notes the moved C15 pin. Gate green. Rows `implemented`.
- 2026-12-07 verification: PASS for all five rows (`docs/verification/0108-pre-1-0-gaps.md`).
  - Fixed after the PASS: the `complete_element` mutants pin, re-pinned to `4940:49`, and the
    verifier's text in `xmi.rs`, `docs/performance.md` and the bench's module doc.
  - Logged as follow-ups: two.
  - Rows `verified`.
