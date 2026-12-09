---
slice: 0125
name: af-review-fixes
state: done
step: close
rows: [LIB-SEC-026, LIB-SEC-027, LIB-SEC-028, LIB-SEC-029, LIB-SEC-030, LIB-DOC-022, LIB-DOC-023, LIB-QA-040, LIB-SEC-025, LIB-CLI-011, LIB-CLI-012, LIB-QA-041, LIB-QA-042, LIB-DOC-020]
mode: pr
---

# Slice 0125 — fixes from the first Assurance Forge review and the 0.7.0 security review

## Scope

Fixes what two reviews of 2026-12-10 found in the code, CI and docs, as opposed to the
argument of the security case:

- **The Assurance Forge review R1 of the security assurance case:** F41, F43, F48, F51,
  F64, F75, F76, F77 and F80.
- **The security review of the changes since 0.5.3:** R1–R3, C1–C5 and E1–E3. The
  reviewers' reports are in `target/security-review-2026-12-10/reviewers.md`.

Two parallel writers work on disjoint files:

- **Library:** the SEC-026 to SEC-030 rows, DOC-022 and DOC-023, designed first.
- **Tooling, CLI and docs:** QA-040, SEC-025, CLI-011, CLI-012, QA-041, QA-042 and DOC-020.

Out of scope: the review records (LIB-DOC-021, LIB-DOC-024) and the repair of the case
itself (LIB-SEC-024). Slice 0126 does those.

## Basis

Quality and security rows: acceptance by the lead, from the run evidence in the reports.
The maintainer, 2026-12-10: "Fix everyting we can fix", "Make the fuzzing a required
check". Base: `main` (3125817).

## Log

- 2026-12-10 lead: `fuzz (smoke)` added to main's required checks, now 17 (ADR 0046
  amendment 1). ADR 0022's decision text now says `Strict` since amendment 3.
- 2026-12-10 lead: the root `clippy.toml` is outside the builder's write scope, so the lead
  makes LIB-SEC-025's six entries there; the builder writes the test.
- 2026-12-10 design: `sacm-designer` brief for the library half (`target/slice-0125-design.md`).
  The lead accepted its six row corrections:
  - SEC-028 keeps findings only while they count at most the limit, which moves the LIB-SEC-012
    test boundaries (an approved change to a verified row's tests);
  - SEC-030's writer test is a unit test, since no public path builds the pair;
  - the timing tests use one size and a deadline;
  - DOC-022 measures `PeakWorkingSet64`;
  - SEC-027 is worded as a per-parent scope map;
  - SEC-029 adds `named.rs::first_referrer`.

  New code SACM-XML-004, `WriteError::DuplicateAttribute`.
- 2026-12-10 tests (tooling): 13 step-1 tests red, confirmed by the lead; snapshot
  `red-0125-tooling.tar`. Decisions:
  - LIB-CLI-011 tests `src/escape.rs` through `#[path]` from `tests/os_errors.rs`, because
    the gate refuses traced tests under `src/`.
  - LIB-CLI-012's acceptance now reads "special bits masked". It is red on Linux CI only.
  - `clippy.toml` entries carry `allow-invalid = true` for paths missing on a platform.
- 2026-12-10 implementation (tooling): 12 of 13 step-1 tests pass on Windows; LIB-CLI-012's
  Unix test first runs in CI. The release gate, run by hand against 0618b02 (v0.7.0), passes,
  and the negative controls fail with the check named. The lead accepted two decisions:
  - the new step goes into `RELEASE_GOLDEN` (`supply_chain.rs`), which must mirror
    `release.yml` (LIB-QA-033 and LIB-QA-034);
  - the gate fails on any run of a required check that is not a success or a skip.

  Not covered by a test: the `os_error` calls in `write_output` and `exit_code`, since a real
  operating-system message holds nothing to escape.
- 2026-12-10 tests (library): red confirmed by the lead; snapshot `red-0125.tar`, with
  `red-0125-output.rs` holding the unit test.
  - Timing tests: on today's code the SEC-027 test took 119 s against its 60 s deadline,
    and all three SEC-029 tests ran past theirs (at N = 10,000 they took 11.6 to 28.6 s).
  - `lib_sec_026_every_difference_displays_its_values_escaped` passes today. It is a
    regression guard for an untested path (F75, C4), and a hand change to `{}` fails it.
  - The writer refusal is tested by an untraced unit test in `xmi/output.rs`. SEC-030's
    acceptance now says a strict write refuses with SACM-XMI-006 first.
  - Approved for step 2: count and list updates for SACM-XML-004 in `catalog_json.rs`,
    `refusal_codes.rs`, `diagnostic_catalog.rs`, `serde.rs` and `serde_refusals.rs`, whose
    sample is built from JSON.
- 2026-12-10 implementation (library): the step-1 tests pass.
  - Debug times: SEC-027 now takes 12 s (119 s before); the three SEC-029 tests take
    5.0, 2.2 and 1.9 s.
  - Approved test fixes: the unit test's attribute count now skips the XML declaration,
    whose `version=` it had also counted. `validate_memory.rs`'s LIB-SEC-012 assertion now
    states LIB-SEC-028's rule (`counted <= max`).
  - Approved count updates forced by SACM-XML-004: `template.rs` and `message_templates.rs`.
  - The lead re-pinned seven `document.rs` mutants, and removed the `delete.rs:611:76` pin
    and its triage row, because the `rank` closure it pinned is gone. `AssertedInference`
    is added to `doc-valid-idents`.
- 2026-12-10 verification: `sacm-verifier` FAILed LIB-CLI-011 at dba02b4, on one blocking
  finding: LIB-CLI-009's sentence on operating-system error text was left unchanged. The
  other 13 rows passed. One fix round (cbef826) applied the verifier's text, and added the
  M11 test case, `checks: read` and a triaged equivalent mutant. Re-verification: PASS on
  all 14 rows ([record](../verification/0125-af-review-fixes.md)).
