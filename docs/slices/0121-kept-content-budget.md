---
slice: 0121
name: kept-content-budget
state: done
step: closed
rows: [LIB-SEC-023]
mode: pr
---

# Slice 0121 — What preserved content takes is counted in the read budget

Base: `main` at c086ffe (the merge of #166).

## Scope

LIB-SEC-023: each element preserved content keeps counts 240 bytes against the size limit
and each kept attribute 96, besides their namespace text, in both modes, with a new refusal
template `SACM-SEC-003/kept-content`. Breaking. One row: the last open row of M9.

## Basis

No SACM or XMI clause: a resource limit (OWASP ASVS 5.0 V15.2.2). ADR 0041 amendment 5,
accepted by the maintainer on 2026-12-09, on the designer's measurement (`target/scratch/s0121`;
the full design, with every changed test and doc text, in `target/slice-0121-design.md`).

## Design

No new public Rust item. Private `KEPT_ELEMENT_BYTES = 240` and `KEPT_ATTRIBUTE_BYTES = 96`
beside `DIAGNOSTIC_BYTES` in `xmi/limits.rs`, and `Budget::keep_content(elements, attributes,
namespace_text, offset)`, called in `preserve::start` and for each attribute kept on a SACM
element or `xmi:XMI` (`take_attribute`, the EMF branch of `take_metadata_attribute`). New
template `SEC_003_KEPT_CONTENT` before `SEC_003_KEPT_NAMESPACES`.

## Acceptance details (both modes give the same refusal, `==`; numbers verified on the prototype)

1. `lib_sec_023_each_kept_element_counts_240_bytes_and_each_kept_attribute_96`.
   `R` = the 133-byte pinned root `p` of `diagnostic_budget.rs`; `E` = `ROOT_END`. Each input is
   one preserved `<x>` holding ten `<y…>`; `x` charged 240 at column 134, then its element-kept
   diagnostic (178) at column 134 after the subtree.
   - Input E = `R<x>`+10×`<y/>`+`</x>E`, 203 bytes: 239 → kept-content col 134; 240 → kept-content
     col 137; 479 → kept-content col 137; 480 → kept-content col 141; 2,639 → kept-content col 173;
     2,640 → kept-text col 134; 2,817 → kept-text col 134; 2,818 → reads, 1 element-kept.
   - Input A (`<y a=""/>`), 253 bytes: 575 → kept-content col 137; 576 → kept-content col 146;
     3,599 → kept-content col 218; 3,600 → kept-text col 134; 3,777 → kept-text col 134; 3,778 → reads.
   - Input A2 (`<y a="" b=""/>`), 303 bytes: 671 → kept-content col 137; 672 → kept-content col 151;
     4,559 → kept-content col 263; 4,560 → kept-text col 134; 4,737 → kept-text col 134; 4,738 → reads.
   - Display at 239: `the elements, attributes and namespace text that preserved content keeps come to more than the size limit of 239 bytes at line 1, column 134`;
     code `SACM-SEC-003`, arguments `[max]`.
2. `lib_sec_023_each_attribute_kept_on_a_sacm_element_counts_96_bytes`.
   Input H = `R<argumentElement xmi:type="sacm:Claim" xmi:id="c" a="" b="" … j=""/>E`, 257 bytes,
   ten attributes; attribute k's name at column 184 + 5(k−1). Each: 96 (kept-content), then its
   attribute-kept diagnostic 160 + 8 (kept-text). 263 → kept-text col 184; 264 → kept-content
   col 189; 359 → kept-content col 189; 360 → kept-text col 189; 2,471 → kept-content col 229;
   2,472 → kept-text col 229; 2,639 → kept-text col 229; 2,640 → reads, 10 attribute-kept.
3. `lib_sec_023_text_and_bindings_have_no_fixed_cost`.
   Input T = `R<x>`+10×`<y/>t`+`</x>E`, 213 bytes: 2,817 → kept-text col 134; 2,818 reads.
   Input N = `R<x xmlns:q="urn:q"/>E`, 176 bytes (240 + 16 + 178 = 434): 255 → kept-content col 134;
   256 → kept-text col 134; 433 → kept-text col 134; 434 → reads.
4. `lib_sec_023_preserved_content_is_refused_at_the_predicted_element_at_the_defaults` (defaults,
   both modes): `R<x>`+99,863×`<y a=""/>t`+`</x>E` (998,793 bytes) reads with 1 diagnostic;
   99,864 (998,803 bytes) refused kept-content col 998,767. `R`+1,342×(`<x`+256×` NN=""`+`/>`)+`E`
   (2,066,836 bytes) reads with 1,342 diagnostics; 1,343 refused kept-content col 2,066,814
   (names in 0117 order `aa`, `ab`, …). The 21,788-`<x>` input (33,553,676 bytes) refused at the
   same column.
5. `lib_sec_023_reads_whose_preserved_content_fills_the_budget_peak_within_160_mib`: new
   `crates/sacm/tests/preserved_budget_memory.rs`, one test, pattern of
   `diagnostic_budget_memory.rs`; reads the two accepted inputs of 4 strict then tolerant; peak
   ≤ 167,772,160. Expected 117 and 58 MiB. If either exceeds 140 MiB, report; do not raise.
6. Untraced unit tests in `limits.rs`: `the_fixed_costs_are_two_events_and_an_attribute_on_64_bit_targets`
   (on 64-bit: `2 * size_of::<Event>() == 240`, `size_of::<Attr>() == 96`, message
   "LIB-SEC-023: a change is a decision on the charge (ADR 0041 amendment 5)");
   `kept_content_is_its_elements_attributes_and_namespace_text_as_one_sum` (limit 341:
   `keep_content(1, 1, 5, 0)` Ok; then `keep_content(0, 0, 1, 0)` Err `SACM-SEC-003/kept-content`,
   `kept() == 342`).
7. Corpus: the LIB-COMPAT-015 report is unchanged.

## Log

- 2026-12-09 lead: ADR 0041 amendment 5 accepted (the maintainer, 2026-12-09); LIB-SEC-023
  analyzed from the designer's brief.
- 2026-12-09 tests: red confirmed by the lead (`preserved_budget.rs` criteria 1 to 3 fail on the
  missing charge; the lib tests do not compile without the constants and `keep_content`;
  LIB-SEC-003, LIB-SEC-022, LIB-COMPAT-019/022, template-count and message-template tests fail
  on the amended totals). Green before implementation, as expected: the memory tests (accepted
  inputs), `write_stays_within_the_documented_bound` (a looser pin) and the corpus. Beyond the
  design: `xtask/tests/catalog.rs` counts (219 to 220, ReadError carriers 97 to 98) and
  `template.rs`'s count test; extra boundary rows; input C (a gained binding stays
  `kept-namespaces`). LIB-SEC-022's Claims test renamed `…_at_the_predicted_attribute`. The
  memory test reads the smaller input first, so `cap`'s peak is not masked. Snapshot
  `red-0121.tar` (with the changed `src` test modules).
- 2026-12-09 lead: criterion 4's 33.5 MB input is read in tolerant mode only (95 s of debug
  build time in both modes); the two smaller inputs keep both modes.
- 2026-12-09 implementation: as designed. One test added after the implementation, so never
  red: `lib_sec_023_an_xmi_attribute_in_emf_s_namespace_counts_96_bytes`, because charging the
  EMF branch of `take_metadata_attribute` as `kept-namespaces` survived the suite (on the old
  code it fails on the template). The other hand mutations of the constants, the sum and the
  three call sites were killed. Doc paragraphs split for LIB-DOC-015, words unchanged. The
  `xmi::read` peak table was re-measured with `PeakWorkingSet64`, so 0.6.0 read the 33.6 MB
  `<x>` input at 1,046 MiB there and in the CHANGELOG; the ADR's 935 MiB is the counting
  allocator's, and says so. The binding row's input was rebuilt to its description: 282,108
  bytes.
- 2026-12-09 verify round 1 (1b8d4b9): FAIL on one blocking finding: a `lang` kept on a
  UtilityElement (`finish` in `roots.rs`) was not charged 96 bytes. Fix round: the charge added
  before its diagnostic; test `lib_sec_023_a_lang_attribute_kept_on_a_utility_element_counts_96_bytes`
  written first and red on 1b8d4b9 (refused at the 4th `lang`, expected the 2nd). Its table starts
  at the input's 534 bytes, not at 95 as prescribed: a lower limit is refused as `input-bytes`
  before anything kept is counted. Both named mutants killed. Wording fixed with the verifier's
  text (threat model line 31, the `xmi::read` "# Limits" paragraph, acceptance 3); the LIB-SEC-023
  disposition added to `docs/security/review-2026-12-07.md`.
- 2026-12-09 verify round 2 (28f67a4): PASS, no findings. LIB-SEC-023 verified; record
  `docs/verification/0121-kept-content-budget.md`.
