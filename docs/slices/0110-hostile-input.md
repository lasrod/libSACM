---
slice: 0110
name: hostile-input
state: done
step: closed
rows: [LIB-SEC-012, LIB-SEC-013, LIB-SEC-014, LIB-QA-026, LIB-QA-027, LIB-SEC-015, LIB-SEC-016]
mode: pr
---

# Slice 0110 — Hostile input beyond the read

## Scope

The library findings of the 2026-12-07 security review, the first slice of M9:
- validation output is bounded (F1, high: 247 KB of input gave 131 MB of findings);
- two edits take linear time (F2, and a second path the designer found);
- displayed diagnostics and refusals escape control and format characters (F7);
- clippy denies panicking constructs and the rest of the platform APIs (F8, F14);
- the threat model says what is bounded beyond the read, and what is accepted (F6).

Left for later M9 slices: the CLI (F3, F5, F15), CI and release (F4, F9 to F12), the OWASP
page, and two candidates the designer found (the read's diagnostic budget undercounts;
delete previews copy the holder id per record).

## Basis

SACM 2.3 and XMI 2.5.1 set no resource limit, so every bound is the library's own.
LIB-SEC-003, ADR 0018, ADR 0041, ADR 0011. Base: `main` at the merge of slice 0109 (#152).

## Design

```rust
pub struct ValidateOptions { /* max_output_bytes: u64, default 64 MiB */ }
pub fn validate_with(document: &Document, options: &ValidateOptions) -> Vec<Diagnostic>;
pub const VALIDATION_OUTPUT_LIMIT: Code; // SACM-SEC-004
```

- `validate` is limited too: the safe default needs no opt-in. A cut result ends with one
  SACM-SEC-004 Error, so it never reads as "no errors".
- `Display` escapes as `{:?}` does, tabs included; accessors and JSON are unchanged.
- ADR 0018 amendment 2 and ADR 0011 amendment 6.

## Log

- 2026-12-07 choose: six rows from the security review; milestone M9 added.
- 2026-12-07 design: `sacm-designer`. All six findings confirmed, F1 by running it. The lead
  took its eight recommendations. Rows `analyzed`.
- 2026-12-07 tests: builder step 1, two builders on disjoint files. Red as designed:
  - LIB-SEC-012: three files do not compile for the missing API. Against a no-limit stub the
    expected values hold; unfixed, the two recipes hold 525 MB and 266 MB live.
  - LIB-SEC-013: both time tests miss the 60 s deadline; the two behaviour pins pass today.
  - LIB-SEC-014: all four fail on raw characters. LIB-QA-026, LIB-QA-027 and LIB-SEC-015: the
    checks of the real files fail, and their controls on synthetic text pass.
  - Snapshot `red-0110.tar`. Rows `tests-failing`.
- 2026-12-07 the lead's changes to the designed tests, before the snapshot:
  - LIB-SEC-012 test 3 uses ids `zz` and `aa`: with one-byte ids a finding counts 576, not 579.
  - LIB-SEC-013 time test 1 uses 400,000 ids per end: at 200,000 the unfixed code missed the
    deadline by 1.85 times only (84 s and 25 s).
  - `lib_diag_001_display_writes_tabs_quotes_and_backslashes_unchanged` is renamed without
    `tabs` and loses its tab, as designed.
- 2026-12-07 found by the tooling builder: since slice 0109, `validation.rs` re-exports
  `walk_document` for test-support only, so a build without that feature warns. Fixed in
  step 2; a clippy run on the default features goes to the CI slice.
- 2026-12-07 implementation, part X (LIB-SEC-012, LIB-SEC-014): as designed. 24 hand mutants,
  all killed. The holder recipe now holds 90 MB live at the default limit (525 MB before) and
  1.6 MB at a 1 MiB limit. The catalog has 47 codes and 219 templates. The `walk_document`
  re-export is gated on `test-support`.
- 2026-12-07 approved changes to existing tests (the lead, on part X's findings):
  - `sacm23_arg_007_validate_is_linear_in_the_missing_ids_of_one_source` and
    `sacm23_arg_004_validate_is_linear_in_the_missing_ids_of_one_meta_claim` validate with no
    limit: 150,000 dangling ids pass the default limit (about 98,000 such findings).
  - `lib_api_004_diagnostic_accessors_and_display_keep_odd_strings` expects `Display` escaped;
    its accessor assertions are unchanged.
  - The catalog pins (codes, templates, `LIVE`, `CONSTANTS`) take the new code and template;
    `diagnostic_templates.rs` gains a `ValidateLimited` step for SACM-SEC-004.
  - `display_escaping.rs`: one import is gated on `serde`; no assertion changed.
- 2026-12-07 the maintainer: "We want to build evidence for security so please ensure to
  document this properly." Added `docs/security/` (an index and the review record of
  2026-12-07, with every finding, how it was confirmed and its disposition) and row
  LIB-SEC-016, whose tests keep the record and the matrix in step.
- 2026-12-08 implementation, part Y (LIB-SEC-013, LIB-QA-027, LIB-SEC-015): as designed.
  - Time test 1 runs in 7 to 10 s (unfixed: 84 s at half the size); time test 2 in about 5 s
    (unfixed: 126 s at a tenth of the size).
  - A third quadratic path was found and fixed under the same row: deleting one element that
    many surviving holders name. Unfixed 27 s at 100,000 holders; fixed 2.6 s. A delete now
    releases its references in one batch at its end.
  - Nothing observes the order of an element's referrer list, so `retain` replaces
    `swap_remove` with no visible change.
  - `lib_sec_013_a_replaced_kept_attribute_releases_each_id_once` killed none of the
    first-occurrence mutants; a unit test does. Part Z adds a public-API pin and a time test
    for the third path.
  - `clippy.toml` is outside the builder's write scope; the lead applied the 18 methods and 9
    types from the design brief. Every path resolves on 1.85 and stable.
  - Clippy 0.1.85 itself reports three lints that stable's does not; the gate checks, not
    lints, on 1.85, so nothing changes.
- 2026-12-08 implementation, part Z (LIB-QA-026, tests for LIB-SEC-016 and LIB-SEC-013):
  - LIB-QA-026: 18 `#[expect]` sites (14 `expect_used`, 3 `indexing_slicing`, 1
    `string_slice`), each with its invariant; 8 index sites rewritten. No site lacked an
    invariant.
  - Two deviations from the design, accepted by the lead. The writer's `escape_runs_into`
    keeps its two string slices under an `expect`: a `.get()` fallback would drop text
    silently. `ReferenceEnd::first_declaration` is an `expect`: the declarations are
    constant, non-empty slices and there is no fallback value.
  - LIB-SEC-016: the three tests pass on the real record and index; the control reports
    each of the five defects.
  - LIB-SEC-013, two tests added after the fix, each shown red in a scratch copy:
    - the third path: 100,000 holders naming `x` eight times; the delete takes 2.8 s fixed
      and 507 s unfixed against the 60 s deadline;
    - a public pin for first-occurrence release; it kills "drops every occurrence" and
      "drops last, not first".
  - The mutant "releases every token" survives the public pin and is accepted as
    equivalent through the public API: every reader path counts each kept token, so no
    reachable document holds a token without an occurrence. The unit test
    `a_removed_end_releases_the_first_occurrence_of_each_token_and_no_more` kills it.
- 2026-12-08 verification, round 1: LIB-SEC-012 FAIL on two test gaps (a Count argument's
  cost; rule order within an element), the other six rows PASS. Fix round: two controls in
  `validation_limit.rs`, each shown to kill its mutant; the verifier's wording applied in
  `validation.rs`, `diagnostic.rs`, `GUIDE.md`, the threat model and the row's source.
  The "Open findings" line sits under "Out of scope", the page's section for what is left
  to the user.
- 2026-12-08 verification, round 2: PASS for LIB-SEC-012 and the slice
  (`docs/verification/0110-hostile-input.md`). All seven rows are `verified`.
