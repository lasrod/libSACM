# Evidence index of the security case

This page holds the detail behind the security assurance case,
[assurance.sacm](assurance.sacm). The case is short on purpose: each Solution names a work
product in a few words and links one section here, at a pinned commit. Each section names
the Solution it serves and the goals that Solution supports, says what the evidence shows,
and lists the files, tests, rows and facts to check.

How to read it:

- **Rows** are in the [functionality matrix](../matrix/functionality-matrix.md). A row is
  `verified` unless its status is given.
- **Tests** are named after their row. `lib_sec_001_*` (12) means twelve tests with that
  prefix in the file named.
- **Settings** read from GitHub or crates.io carry the date they were read. Re-read them
  with `gh api` or the crates.io API; A4 assumes they stay in place.
- **Goals** added by the revision that answers review R2 are G28, G29, G31 and G32.

## Threat model

Serves Sn1, under G2 (the threats are identified and the model is kept current). It shows
that the threats, trust and boundaries are written down; it does not show that the list is
complete.

- File: [docs/threat-model.md](../threat-model.md). Sections: "What libSACM trusts", "What
  it does not trust", "Trust boundaries" (six), "Defences against hostile input", "Supply
  chain", "Verifying a release", "Out of scope", "Residual risk", "OpenSSF Scorecard".
- How the threats were found: the introduction's third paragraph. The dependencies it
  trusts on the input path: a row of "What libSACM trusts". The shared state: a bullet of
  "Defences against hostile input".
- Re-review trigger: the model's introduction, and [releasing.md](../releasing.md), "Steps"
  ("A minor release (X.Y.0) needs a security review first").
- Rows and tests: `LIB-SEC-009`,
  `lib_sec_009_the_threat_model_covers_each_defence_and_the_supply_chain`
  (`xtask/tests/supply_chain.rs`); `LIB-SEC-031`,
  `lib_sec_031_the_threat_model_says_how_threats_were_found_and_what_risk_remains`
  (`xtask/tests/supply_chain.rs`); `LIB-SEC-024` (this case's row),
  `lib_sec_024_the_threat_model_names_its_trust_boundaries` (`xtask/tests/docs_style.rs`).

## Security reviews

Serves Sn2, under G2. The case at `1f839f9` cites the first two reviews (C4).
This working index also records the later review of changes through `b779821`.
AI agents performed all three reviews. The top claim and the case's 30 evidence links
remain at `1f839f9`.

| Record | Scope | Findings |
|---|---|---|
| [review-2026-12-07.md](review-2026-12-07.md) | Library, CLI, build and release chain, repository tooling | 1 high, 4 medium, 10 low, 3 informational |
| [review-2026-12-10.md](review-2026-12-10.md) | Changes from 0.5.3 (`0ad6c32`) to `3125817` | 2 medium, 4 low, 5 informational |
| [review-2026-12-26.md](review-2026-12-26.md) | Changes from `3125817` to `b779821` | 3 informational |

- Every finding has one disposition: `LIB-SEC-016`, `lib_sec_016_*` (3) in
  `xtask/tests/supply_chain.rs`.
- The fixes of the second review are verified in
  [0125-af-review-fixes.md](../verification/0125-af-review-fixes.md).
- The later review covers the changes after `3125817` through `b779821`, including
  [0127](../verification/0127-preserved-reads.md) and
  [0134](../verification/0134-security-review-080.md). Its
  [release follow-up](review-2026-12-26.md#before-release) covers the remaining work.

## Input refusal and read limits

Serves Sn3, under G29 (a read is refused or bounded and resolves no external entity), G17
(no external entities), G18 (bounded resources) and G10 (limits on by default).

| Row | File in `crates/sacm/tests/` | Tests |
|---|---|---|
| `LIB-SEC-001` | `xmi_read.rs` | `lib_sec_001_*` (12) |
| `LIB-SEC-002` | `xmi_read.rs`, `xmi_roots.rs` | `lib_sec_002_*` (18 and 2) |
| `LIB-SEC-003` | `limits.rs` | `lib_sec_003_*` (17) |

- DOCTYPE, external DTD, XXE and entity expansion are refused with SACM-SEC-001 before
  anything is resolved: `lib_sec_001_external_dtd_is_refused_at_its_location`,
  `lib_sec_001_xxe_naming_an_existing_file_is_not_resolved`,
  `lib_sec_001_billion_laughs_is_refused_without_expansion`,
  `lib_sec_001_doctype_with_entity_declarations_is_refused_at_its_location`.
- Malformed input: `lib_sec_002_every_proper_prefix_of_a_document_is_malformed`,
  `lib_sec_002_invalid_utf8_is_malformed_at_the_first_invalid_byte`,
  `lib_sec_002_each_kind_of_malformed_xml_is_refused_with_a_location`,
  `lib_sec_002_deep_nesting_returns_without_recursion`,
  `lib_sec_002_prefixes_and_byte_replacements_never_panic`.
- Limits: 32 MiB of input, depth 256, 1,000,000 nodes, 256 namespace bindings, 256
  attributes per element, 512 bytes per namespace URI (the last two are `LIB-SEC-007` and
  `LIB-SEC-033`, in [Read budget and time](#read-budget-and-time)).
- Limit tests: `lib_sec_003_limits_have_the_stated_defaults_and_setters`,
  `lib_sec_003_the_input_size_is_checked_first_on_the_bytes`,
  `lib_sec_003_a_breach_is_the_same_in_both_modes`.
- Records: [0019](../verification/0019-m1-xml-input-safety.md),
  [0038](../verification/0038-m1-audit-fixes.md),
  [0072](../verification/0072-reader-front-end.md).

## Fuzzing

Serves Sn4, under G29 and G16 (panics on input are guarded against). It shows a search for
inputs no test foresaw. It finds failures; it does not prove there are none, and its inputs
are far smaller than the read limits.

- Targets: `fuzz/fuzz_targets/xmi_read.rs` and `fuzz/fuzz_targets/serde_records.rs`, run
  with cargo-fuzz 0.13.2 on `nightly-2026-11-25`.
- Each pull request: job `fuzz (smoke)` of `ci.yml`, 60 s and 30 s. It is a required check
  (`LIB-QA-040`, `lib_qa_040_the_fuzz_smoke_job_is_not_advisory` in
  `xtask/tests/repo_checks.rs`).
- Weekly: `fuzz.yml`, 1,200 s per target, `-max_len=65536` (`xmi_read`) and `16384`
  (`serde_records`), `-timeout=10`, `-rss_limit_mb=2048`. Last scheduled run read on
  2026-12-11: 47606473202, 2026-12-06, success.
- A crash becomes an input of `crates/sacm/tests/fuzz_regressions.rs`: `lib_sec_004_*` (5).
- The workflows are checked by `lib_sec_004_ci_runs_a_fuzz_smoke_on_pull_requests` and
  `lib_sec_004_the_weekly_workflow_fuzzes_both_targets` (`xtask/tests/repo_checks.rs`).
- Reserved ids and preserved views, `LIB-SEC-039`: the `xmi_read` target walks every preserved
  view and reserves ids before an edit
  (`lib_sec_039_the_xmi_fuzz_target_walks_the_preserved_views_and_reserves_ids`,
  `xtask/tests/repo_checks.rs`), and random edits never create a reserved id
  (`lib_sec_039_no_create_and_no_avoiding_copy_gives_a_reserved_id`,
  `crates/sacm/tests/properties.rs`).
- Rows: `LIB-SEC-004`, `LIB-SEC-039`.

## XML conformance

Serves Sn5, under G29. It shows that the reader refuses what XML 1.0 calls not well-formed,
measured against the W3C's own suite.

- File: `crates/sacm/tests/w3c_xml_conformance.rs`, `lib_sec_006_*` (7).
- Suite: the W3C XML Conformance Test Suite 20130923, fetched by `cargo xtask fetch-spec`
  and pinned by SHA-256 (`xtask/src/fetch.rs`). It has 2,585 cases in 21 catalogs.
- Selected: 1,017 not-well-formed cases (993 XML 1.0, 24 Namespaces 1.0). Each is refused:
  `lib_sec_006_every_selected_not_well_formed_case_is_refused`.
- Excluded by name: 484 (309 that only editions 1 to 4 call not well-formed, 172 for XML 1.1
  or Namespaces 1.1, 3 Namespaces 1.0 errors). The counts are pinned by
  `lib_sec_006_the_selection_and_the_named_exclusions_have_their_pinned_counts`.
- CI fails when the suite is absent:
  `lib_sec_006_an_absent_suite_fails_under_ci_and_is_skipped_locally`.
- Checks the parser does not make: `crates/sacm/tests/xml_wellformedness.rs`,
  `lib_sec_005_*` (37) and `lib_sec_008_*` (6).
- Rows: `LIB-SEC-006`, `LIB-SEC-005`, `LIB-SEC-008`.

## Validation and edit cost

Serves Sn6, under G18 (resource consumption is bounded). It covers what happens after a
read: validating and editing a document that was within the read limits. `LIB-SEC-037` is not
about cost: a preview taken before a caller's iterator panicked is refused, not applied.

| Row | File in `crates/sacm/tests/` | Tests |
|---|---|---|
| `LIB-SEC-012` | `validation_limit.rs`, `validate_memory.rs`, `serde_diagnostics.rs` | `lib_sec_012_*` (7, 1 and 1) |
| `LIB-SEC-028` | `validation_limit.rs` | `lib_sec_028_*` (2) |
| `LIB-SEC-013` | `edit_time.rs` | `lib_sec_013_*` (6) |
| `LIB-SEC-029` | `freed_ids_time.rs` | `lib_sec_029_*` (3) |
| `LIB-SEC-017` | `delete_memory.rs` | `lib_sec_017_*` (1) |
| `LIB-SEC-037` | `caller_reserved_ids.rs` | `lib_sec_037_a_panicking_iterator_leaves_a_fresh_revision` |

- Records: [0110](../verification/0110-hostile-input.md) (`LIB-SEC-012`, `LIB-SEC-013`),
  [0111](../verification/0111-cli-hardening.md) (`LIB-SEC-017`),
  [0125](../verification/0125-af-review-fixes.md) (`LIB-SEC-028`, `LIB-SEC-029`).

## Display escaping

Serves Sn7, under G19 (control and format characters from input are escaped in diagnostics,
refusals and differences). It covers the types listed, not every value the library returns.

- File: `crates/sacm/tests/display_escaping.rs`.
- Escaped, `LIB-SEC-014`, `lib_sec_014_*` (4): `Diagnostic`; `ReadError`, `WriteError`,
  `EditError` and `BatchError` in `lib_sec_014_refusals_display_escaped`; and
  `lib_sec_014_display_never_writes_a_character_debug_would_escape`.
- Escaped, `LIB-SEC-026`: every `Difference`, in
  `lib_sec_026_every_difference_displays_its_values_escaped`.
- Raw by design: `Display` of `ElementId` (`crates/sacm/src/model/id.rs`), `Href`
  (`crates/sacm/src/model/href.rs`) and `ArgumentValue` (`crates/sacm/src/diagnostic.rs`).
  Their rustdoc says the caller escapes: `lib_sec_026_the_raw_displays_say_the_caller_escapes`.
- The caller's part is assumption A3 and the threat model, "Out of scope", "Values returned
  as text".
- Records: [0110](../verification/0110-hostile-input.md),
  [0125](../verification/0125-af-review-fixes.md).

## Serde records

Serves Sn8, under G25 (JSON input cannot create a document or bypass the checks on edits).

- File: `crates/sacm/tests/serde.rs`, `lib_api_006_*` (33) and `lib_edit_014_*` (5).
- A deserialized operation is checked like a constructed one:
  `lib_api_006_a_deserialized_operation_equals_its_constructed_twin`,
  `lib_api_006_check_and_apply_refuse_an_invalid_deserialized_operation_as_its_twin`.
- The set of record types is closed: `lib_api_006_an_unknown_type_is_refused`,
  `lib_api_006_an_unknown_key_is_refused`.
- An id is read unchecked and checked when applied:
  `lib_api_006_an_element_id_is_a_string_read_unchecked`.
- A `Document` cannot be deserialized: the `compile_fail` doctests on `Document`
  (`crates/sacm/src/model/document.rs`) and on `Preview` (`crates/sacm/src/edit/preview.rs`).
  CI runs them with `cargo test --workspace --all-features`.
- Fuzz target `serde_records`: see [Fuzzing](#fuzzing).
- Rows: `LIB-API-006`, `LIB-EDIT-014`.

## CLI hardening

Serves Sn9, under G8 (`sacm` opens only its argument paths and replaces a file whole or not
at all) and G19 (what the CLI prints is escaped).

| Row | File in `crates/sacm-cli/tests/` | Tests |
|---|---|---|
| `LIB-CLI-007` | `hardening.rs` | `lib_cli_007_*` (3): reads at most one byte past the size limit |
| `LIB-CLI-008` | `hardening.rs` | `lib_cli_008_*` (6): `-o` replaces whole or not at all |
| `LIB-CLI-009` | `hardening.rs` | `lib_cli_009_*` (5): names and arguments are escaped |
| `LIB-CLI-010` | `hardening.rs` | `lib_cli_010_*` (1): output over the read limits is "not checked" |
| `LIB-CLI-011` | `os_errors.rs` | `lib_cli_011_operating_system_error_text_is_escaped` |
| `LIB-CLI-012` | `hardening.rs` | `lib_cli_012_a_replaced_output_does_not_keep_setuid_or_setgid` |
| `LIB-CLI-013` | `hardening.rs` | `lib_cli_013_an_argument_cannot_forge_a_line_of_a_usage_error` |

- Records: [0111](../verification/0111-cli-hardening.md) (`LIB-CLI-007` to `LIB-CLI-010`),
  [0125](../verification/0125-af-review-fixes.md) (`LIB-CLI-011`, `LIB-CLI-012`),
  [0134](../verification/0134-security-review-080.md) (`LIB-CLI-013`).

## Release workflow checks

Serves Sn10, under G9 (each release was built by `release.yml` from a signed tag on main, in
an approved run) and G20 (no dependency with a known vulnerability is shipped). The tests
check the workflow at the revision under test. The rows from
[0134](../verification/0134-security-review-080.md) postdate the case's pinned commit.
What each release run did is in [Releases](#releases).

| Row | Test | File in `xtask/tests/` |
|---|---|---|
| `LIB-QA-021` | `lib_qa_021_the_release_workflow_publishes_by_trusted_publishing` | `supply_chain.rs` |
| `LIB-QA-022` | `lib_qa_022_a_release_needs_a_signed_tag_on_main` | `supply_chain.rs` |
| `LIB-QA-042` | `lib_qa_042_the_release_checks_ci_on_the_tagged_commit_before_publishing` | `supply_chain.rs` |
| `LIB-QA-033` | `lib_qa_033_*` (2 and 1) | `supply_chain.rs`, `repo_checks.rs` |
| `LIB-QA-034` | `lib_qa_034_*` (3) | `supply_chain.rs` |
| `LIB-QA-023` | `lib_qa_023_*` (2) | `supply_chain.rs` |
| `LIB-QA-036` | `lib_qa_036_*` (8): each SBOM is scanned before it is recorded | `release.rs` |
| `LIB-QA-046` | `lib_qa_046_*` (2) check the push to main and its documentation | `supply_chain.rs` |
| `LIB-QA-048` | `lib_qa_048_the_release_installs_rust_with_the_runners_rustup` | `supply_chain.rs` |

The related API check has four `lib_qa_047_*` tests in `xtask/tests/semver.rs`.
They distinguish a declared API break from a behavior change.

## Releases

Serves Sn11, under G9 and G20. It shows, for each release from 0.5.3 to 0.7.1, the run, the
approval, the signed tag, the publishing and the published bytes.

Read on 2026-12-11 from the GitHub API (run, approvals, tag object, release assets) and the
crates.io API (`trustpub_data`, `published_by`, checksum):

| Release | Run | Tagged commit, on main | Tag object | `sacm` SHA-256 | `sacm-cli` SHA-256 |
|---|---|---|---|---|---|
| 0.5.3 | 47635883405, 2026-12-06 | `37dde1b` | `32c4cd7` | `4e54d949…` | `ab09ddd2…` |
| 0.6.0 | 48133986624, 2026-12-08 | `f2ce207` | `8dae778` | `edc49e24…` | `0e7dc981…` |
| 0.7.0 | 48301559662, 2026-12-09 | `0618b02` | `0fecc6c` | `3536bd24…` | `702fda89…` |
| 0.7.1 | 48492988917, 2026-12-10 | `c9606a9` | `f730e44` | `8133dab8…` | `4104d10c…` |

For every one of the four:

- The run's jobs `release checks`, `publish to crates.io` and `GitHub release` succeeded.
- The approvals API shows one approval of the `release` environment, by `lasrod`.
- The tag object is reported `verified: true`, reason `valid`, and its commit is an
  ancestor of `main`.
- crates.io records both crates as published by trusted publishing (`trustpub_data`:
  provider `github`, repository `lasrod/libSACM`, this run, this commit) with no
  `published_by` user.
- The crates.io checksum of each crate equals the SHA-256 digest of the release's `.crate`
  asset.

Also:

- Records made at the time: [0107](../verification/0107-first-ci-release.md) (0.5.3),
  [0119](../verification/0119-release-060-evidence.md) (0.6.0, first SBOM attestations),
  [0124](../verification/0124-release-070-evidence.md) (0.7.0, first SBOM scan).
- 0.7.1 is the first release whose workflow checks CI on the tagged commit (`LIB-QA-042`):
  `release.yml` has the step at `c9606a9` and not at `0618b02`.
- In each run the `GitHub release` job downloads each `.crate` from static.crates.io and
  compares it with the SHA-256 the `release checks` job made (step "Every file is what
  `release checks` made"; `lib_qa_033_the_release_compares_every_file_with_what_the_check_job_made`).
- Publishing by hand is refused while *Trusted Publishing only* is on: both crates gave
  `trustpub_only: true` on 2026-12-11 ([releasing.md](../releasing.md), "Without the
  workflow").

## Load and save modes

Serves Sn12, under G10 (the library is strict unless asked and its limits are on, and the
CLI writes only output a strict reload confirms).

- Library: `ReadOptions::default()` and `WriteOptions::default()` are strict
  (`crates/sacm/src/xmi.rs`). File `crates/sacm/tests/load_and_save_modes.rs`:
  `lib_api_020_read_options_default_to_strict_as_write_options_do`,
  `lib_api_020_a_default_read_refuses_what_only_a_tolerant_read_opens`, `lib_compat_001_*`
  (19).
- Limits on by default: `lib_sec_003_limits_have_the_stated_defaults_and_setters`
  (`crates/sacm/tests/limits.rs`).
- `sacm validate` reads strictly unless `--tolerant`:
  `lib_cli_002_xsi_type_is_an_error_by_default_and_a_warning_with_tolerant`
  (`crates/sacm-cli/tests/validate.rs`).
- `sacm roundtrip` reads tolerantly unless `--strict`, and `sacm convert` always reads
  tolerantly, by design ([ADR 0023](../adr/0023-command-line.md)). Both write only after a
  strict write, a strict reload and a semantic comparison:
  `lib_cli_003_o_writes_the_strict_output_byte_for_byte_and_identically_across_runs`,
  `lib_cli_003_a_refused_strict_save_exits_1_with_each_error_and_writes_no_output`
  (`roundtrip.rs`),
  `lib_cli_004_content_strict_output_would_lose_is_refused_with_its_reasons` (`convert.rs`).
- Rows: `LIB-API-020`, `LIB-COMPAT-001`, `LIB-SEC-003`, `LIB-CLI-002`, `LIB-CLI-003`,
  `LIB-CLI-004`.

## Dependency policy

Serves Sn13, under G20. It shows what cargo-deny is told to refuse; the scan that finds new
advisories is in [Vulnerability response](#vulnerability-response).

- File: `deny.toml`. Permissive licences only; crates.io is the only registry, unknown
  registries and git sources are denied; advisories and yanked crates are denied.
- The policy file is checked by `lib_qa_003_*` (9) in `xtask/tests/repo_checks.rs`.
- `cargo-deny` is a required check of `main` (see
  [Repository settings](#repository-settings)).
- Row: `LIB-QA-003`. The daily scan is `LIB-QA-032`.
- At `b779821`, three `lib_qa_049_*` tests in `xtask/tests/supply_chain.rs` also
  check the reviewed package names in both lockfiles, their sources and the policy
  in the threat model (LIB-QA-049).

## No I/O deny-list

Serves Sn14, under G31 (the library's own code calls none of the denied APIs) and G24
(references to other files are never followed). It covers `sacm`'s own code outside tests;
dependencies are trusted, not linted (A2).

- File: `clippy.toml`, 87 disallowed paths under `std::fs` (24), `std::env` (13),
  `std::thread` (11), `std::path` (10), `std::io`, `std::os`, `std::process` and `std::time`
  (6 each), `std::net` (4) and `std::backtrace` (1). They include the Unix socket types and
  the symlink functions.
- `crates/sacm/src/lib.rs` denies `clippy::disallowed_methods` and
  `clippy::disallowed_types`, and `clippy::print_stdout`, `print_stderr`, `dbg_macro` and
  `exit`, under `cfg_attr(not(test))`.
- Tests in `xtask/tests/repo_checks.rs`: `lib_qa_017_*` (7, two of them on the wasm32
  build), `lib_qa_027_*` (3),
  `lib_sec_025_clippy_toml_disallows_the_unix_sockets_and_the_symlink_functions`; in
  `xtask/tests/docs_style.rs`:
  `lib_sec_025_the_threat_model_says_dependencies_are_trusted_not_linted`.
- Enforced by the `clippy` job of `ci.yml`, a required check.
- Rows: `LIB-QA-017`, `LIB-QA-027`, `LIB-SEC-025`.

## Workflow permissions

Serves Sn15, under G32 (CI tokens are read-only by default, and only jobs that publish or
upload results get a write scope). The top level is tested; the job-level list below is a
reading of the seven workflows on 2026-12-11, and no test checks it.

- Top level: read-only in every workflow (`permissions: {}` in `scorecard.yml`):
  `lib_qa_020_every_workflow_has_read_only_top_level_permissions`.
- Actions pinned to a commit SHA: `lib_qa_020_every_action_is_pinned_to_a_commit_sha`.
- No checkout keeps the token, and no script expands a workflow expression: `lib_qa_031_*`
  (3). All in `xtask/tests/supply_chain.rs`.

| Workflow, job | Write scope | Why |
|---|---|---|
| `release.yml`, `publish` | `id-token` | Exchanged for a 30-minute crates.io token |
| `release.yml`, `github-release` | `contents` | Create the release and upload its assets |
| `release.yml`, `github-release` | `id-token`, `attestations`, `artifact-metadata` | Sign and store the attestations |
| `codeql.yml`, `analyze` | `security-events` | Upload results to code scanning |
| `scorecard.yml`, `analysis` | `security-events`, `id-token` | Upload the SARIF; sign the published results |

- Read-only extras: `release.yml` `check` has `checks: read`; `ci.yml` `changes` has
  `actions: read`.
- At `b779821`, the release check also needs `actions: read` to associate check runs
  with workflow runs triggered by pushes to main (LIB-QA-046).
- Rows: `LIB-QA-020`, `LIB-QA-031`.

## Edit atomicity

Serves Sn16, under G13 (every change is checked first, and a refused change leaves the
document unchanged).

- `crates/sacm/tests/edit_atomic.rs`, `lib_edit_002_*` (4), among them
  `lib_edit_002_every_refused_operation_leaves_the_document_equal_with_the_same_next_ids`.
- `crates/sacm/tests/batch.rs`, `lib_edit_014_*` (19).
- Outside the claim: the `test-support` feature, which changes a document without the
  checks (threat model, "Out of scope").
- Rows: `LIB-EDIT-002`, `LIB-EDIT-014`.

## Property tests

Serves Sn17, under G13. It shows the same properties on generated documents and edits, not
only on the written cases.

- File: `crates/sacm/tests/properties.rs`. `lib_rt_004_*` (6), among them
  `lib_rt_004_a_refused_edit_changes_nothing`, `lib_rt_004_apply_all_is_all_or_nothing` and
  `lib_rt_004_a_batch_that_returns_an_error_changes_nothing`; one test each for `LIB-RT-006`
  and `LIB-RT-007`.
- Runs: with a fixed seed and each property's own case count in `cargo test`; weekly with
  4,096 cases and a new seed (job `properties` of `fuzz.yml`), with overflow checks on
  ([Overflow checks](#overflow-checks)).
- Rows: `LIB-RT-004`, `LIB-RT-006`, `LIB-RT-007`.

## Public repository

Serves Sn18, under G14 (the design, code and defences are public; security rests on keys and
credentials, not on a secret design).

- The repository is public (API `visibility: public`, read 2026-12-11) under the MIT
  licence.
- Public in it: the code, [architecture.md](../architecture.md), [the ADRs](../adr/), the
  [threat model](../threat-model.md) and this page.
- What is secret: the maintainer's tag-signing key and GitHub account, and the 30-minute
  crates.io token a release run is given. No credential is stored in the repository.

## No unsafe

Serves Sn19, under G15 (memory-safety weaknesses are excluded in libSACM's own code).
Dependencies may use `unsafe` (A2).

- `Cargo.toml`: `[workspace.lints.rust]` has `unsafe_code = "forbid"`.
- Tests in `xtask/tests/repo_checks.rs`, `lib_qa_035_*` (3): every member inherits the
  lints, the check reports a weakened one, and no Cargo configuration caps lints or sets
  `rustflags`.
- Row: `LIB-QA-035`.

## Panic lints

Serves Sn20, under G16. It shows that the main panicking constructs cannot enter the
library unnoticed. It does not exclude every panic.

- `crates/sacm/src/lib.rs` denies eight lints under `cfg_attr(not(test))`: `unwrap_used`,
  `expect_used`, `panic`, `unreachable`, `todo`, `unimplemented`, `indexing_slicing`,
  `string_slice`.
- Scope: the `sacm` crate outside tests. Not `sacm-cli`, and not the dependencies.
- Not covered: integer overflow (see [Overflow checks](#overflow-checks)), `split_at`,
  `RefCell` borrows, allocation failure, and panics in dependencies.
- One exception: an `#[expect(clippy::expect_used)]` in `crates/sacm/src/edit/plan.rs`,
  which names its invariant.
- CI: job `clippy` of `ci.yml` runs
  `cargo clippy --workspace --all-targets --all-features -- -D warnings` and
  `cargo clippy -p sacm -- -D warnings`. `clippy` is a required check.
- Tests: `lib_qa_026_*` (3) in `xtask/tests/repo_checks.rs`. Row: `LIB-QA-026`. Record:
  [0110](../verification/0110-hostile-input.md).

## Static analysis

Serves Sn21, under G21 (other weaknesses are searched for by static analysis on every pull
request).

- CodeQL: `.github/workflows/codeql.yml`, for Rust, Python and the workflows, with the
  `security-extended` queries and local sources (`threat-models: local`). Tests:
  `lib_qa_028_*` (2), `lib_qa_041_codeql_models_local_sources`.
- CodeQL does not scan the test folders, `crates/*/tests` and `xtask/tests`: they are not
  shipped, and they run in CI with a read-only token. Test:
  `lib_qa_045_codeql_skips_only_the_test_folders`.
- zizmor on the workflows: job `zizmor` of `ci.yml`. Tests: `lib_qa_029_*` (3). All in
  `xtask/tests/supply_chain.rs`.
- Required checks: `Analyze (actions)`, `Analyze (python)`, `Analyze (rust)` and `zizmor`.
  The ruleset "main code scanning" is active and blocks on CodeQL alerts of level error, or
  security alerts high or higher (read 2026-12-11).
- CodeQL alerts on `main`: the 243 raised after local sources were turned on were each
  given a disposition and dismissed on 2026-12-15, with the maintainer's approval. None is
  reachable by untrusted input, and none is in code a build of `sacm` or `sacm-cli`
  compiles. Record: [codeql-alerts-2026-12-15.md](codeql-alerts-2026-12-15.md). Test:
  `lib_qa_043_the_codeql_record_gives_each_alert_one_disposition`.
- By place: 214 in the test folders, 2 in the `#[cfg(test)]` module of
  `crates/sacm/src/validation/metadata.rs`, 25 in `xtask/src` and 2 in `.claude/hooks`.
- Open code-scanning alerts, read 2026-12-15: none from CodeQL. One from Scorecard,
  `Maintained`: the repository was created on 2026-11-06, and the alert clears 90 days
  later.
- Rows: `LIB-QA-028`, `LIB-QA-029`, `LIB-QA-041`, `LIB-QA-043`, `LIB-QA-045`.

## Residual risk

Serves Sn22, under G22 (the risks libSACM accepts are stated, each with its reason, where
users read them). The threat model's "Residual risk" section is where users read them; the
maintainer accepted those without a source of their own on 2026-12-11. The list below
gathers every accepted or open risk with its source.

| Risk | Status | Source |
|---|---|---|
| Truth of claims, document integrity, unbounded writes, long values, chosen ids, hash seeds on wasm32, `test-support`, repository tooling, side channels | Out of scope | [Threat model](../threat-model.md), "Out of scope" |
| Text returned raw (ids, names, argument values, preserved content) | The caller escapes (A3) | Threat model, "Out of scope"; [Display escaping](#display-escaping) |
| No second person reviews a merge or approves a release (CICD-SEC-1, Medium) | Accepted: one maintainer | [owasp.md](owasp.md), "Gaps"; Scorecard Code-Review 0, Contributors 0, Branch-Protection 3 (run of 2026-12-10) |
| The four other gaps of the OWASP mapping (all Low) | Accepted, or later | [owasp.md](owasp.md), "Gaps" |
| AI agents made the security reviews and this case | C4 covers the two reviews at the case revision. The later review has its own scope and limits. | [Security reviews](#security-reviews) |
| A merged commit is not checked before it lands (`strict: false`) | Accepted; a release checks its tagged commit (`LIB-QA-042`) | [Repository settings](#repository-settings) |
| Changes before 2026-12-09 reached `main` without a required pull request | Accepted; G9 covers what was released | Threat model, "OpenSSF Scorecard" |
| CodeQL does not scan the test folders; the 243 alerts in tests and repository tooling were dismissed as not reachable by untrusted input | Accepted, `LIB-QA-043`, `LIB-QA-045` | [Static analysis](#static-analysis); [codeql-alerts-2026-12-15.md](codeql-alerts-2026-12-15.md) |
| Release builds wrap on integer overflow | Accepted; tests and fuzzing check what they reach | [Overflow checks](#overflow-checks) |
| A freed id that only preserved content names is not reported | Documented, `LIB-DOC-023` | [review-2026-12-10.md](review-2026-12-10.md), E3 |
| A replaced output takes a new file's owner, group and access-control list | Documented, `LIB-CLI-012` | [review-2026-12-10.md](review-2026-12-10.md), C1 |
| `sacm` writes in place to a device, a FIFO or a link to nothing, and a killed `sacm` can leave a `.sacm-*.tmp` file | Accepted | [CLI file handling](#cli-file-handling) |
| The revision counter is shared by the whole process | Accepted | [Shared state](#shared-state) |
| Only the latest minor version gets security fixes | Policy | [SECURITY.md](../../SECURITY.md) |

- File: [docs/threat-model.md](../threat-model.md), "Residual risk". Row and test:
  `LIB-SEC-031`,
  `lib_sec_031_the_threat_model_says_how_threats_were_found_and_what_risk_remains`
  (`xtask/tests/supply_chain.rs`), which requires the section.

## Vulnerability response

Serves Sn23, under G23 (vulnerabilities found after a release are reported privately and
handled as the policy sets out) and G20. One advisory has been handled so far, in a tooling
dependency; no vulnerability in libSACM itself has been reported.

- Policy: [SECURITY.md](../../SECURITY.md). Private report; acknowledgement within a week; a
  fix timeline once confirmed; a RustSec advisory for a dependency handled within 14 days;
  fixes for the latest minor version only.
- Private vulnerability reporting: `enabled: true` (read 2026-12-11).
- Daily scan: `.github/workflows/advisories.yml`, cron `30 5 * * *`, cargo-deny on the
  lockfiles of the workspace and of `fuzz/`; a failed run notifies the maintainer. Tests:
  `lib_qa_032_*` (3) in `xtask/tests/supply_chain.rs`. Row: `LIB-QA-032`.
- Last scheduled runs read on 2026-12-11: 48481176657 (2026-12-10) and 48237554437
  (2026-12-09), both success.
- Handled: RUSTSEC-2026-0649 and RUSTSEC-2026-0650 on `serde_json` 1.0.154, a dev and
  tooling dependency; both lockfiles moved to 1.0.157 in #152
  ([review-2026-12-07.md](review-2026-12-07.md), "Also found while fixing").
- Repository security advisories published: 0 (read 2026-12-11).

## Read budget and time

Serves Sn24, under G29 and G18. It shows that the preserved content and diagnostics a read
keeps are counted against the size limit before they are copied, and that the read paths found
slow in review are linear. What the limits leave, both measured in the `xmi::read` docs:

- **Time.** A file at the size limit made of attributes in long namespace URIs, up to 512
  bytes each, takes about four times as long as plain Claims.
- **Memory.** The budget does not count SACM elements or lists of ids. The size and node
  limits alone bound them: 1,000,000 small elements and an id list, 33.6 MB in all, peaked at
  2,774 MiB, the highest measured.

| Row | File in `crates/sacm/tests/` | Tests |
|---|---|---|
| `LIB-SEC-007` | `attribute_limit.rs` | `lib_sec_007_*` (10) |
| `LIB-SEC-011` | `proxy_chain_time.rs` | `lib_sec_011_*` (2) |
| `LIB-SEC-022` | `diagnostic_budget.rs`, `diagnostic_budget_memory.rs` | `lib_sec_022_*` (6 and 1) |
| `LIB-SEC-023` | `preserved_budget.rs`, `preserved_budget_memory.rs` | `lib_sec_023_*` (6 and 1) |
| `LIB-SEC-027` | `preserved_bindings_time.rs` | `lib_sec_027_preserved_content_under_252_bindings_reads_in_time` |
| `LIB-SEC-033` | `namespace_uri_limit.rs` | `lib_sec_033_*` (6) |
| `LIB-SEC-034` | `start_tag_memory.rs` | `lib_sec_034_a_kept_start_tag_is_charged_before_it_is_copied` |
| `LIB-SEC-035` | `preserved_bindings_time.rs` | `lib_sec_035_*` (2) |
| `LIB-SEC-036` | `preserved_reads.rs` | `lib_sec_036_a_view_under_100000_bindings_drops_on_an_ordinary_stack` |
| `LIB-SEC-038` | `parser_reserve_memory.rs` | `lib_sec_038_a_comment_of_8_mb_of_markup_characters_peaks_within_256_mib` |
| `LIB-SEC-040` | `spelling_time.rs` | `lib_sec_040_*` (4) |

## References

Serves Sn25, under G24 (references to other files are kept as text and never followed). The
tests show the names are held as written; that nothing is opened rests on the
[No I/O deny-list](#no-io-deny-list).

- XInclude, `LIB-SEC-021`: `crates/sacm/tests/xinclude.rs`,
  `lib_sec_021_an_xinclude_element_is_kept_as_written_and_its_target_is_never_read`,
  `lib_sec_021_an_xinclude_root_is_refused_as_no_sacm_package`.
- `href`, `SACM23-XMI-027`: `cross_document_references.rs`, `sacm23_xmi_027_*` (17), among
  them `sacm23_xmi_027_an_href_is_never_dangling_typed_or_a_referrer` and
  `sacm23_xmi_027_the_value_is_held_trimmed_and_split_at_its_hash`.
- XPointer, type-prefixed hrefs, proxies and `expression` hrefs, `SACM23-XMI-029`:
  `cross_document_links.rs` (9) and `cross_document_link_details.rs` (12).
- `schemaLocation`, `SACM23-XMI-019`: `xmi_metadata.rs`,
  `sacm23_xmi_019_wrapper_attributes_are_metadata`,
  `sacm23_xmi_019_both_saves_write_metadata_where_it_stood`.
- Design: [ADR 0040](../adr/0040-cross-document-references.md).

## CLI file handling

Serves Sn26, under G8. No test can show "only these paths"; this is a reading of
`crates/sacm-cli/src/main.rs` on 2026-12-11, at `0d7a919`, with the review findings behind
it.

- Reading: `read_input` opens the input path with `File::open`. It is the only read.
- Writing: `replace_file` works on the `-o` path only: `fs::metadata`,
  `fs::symlink_metadata`, `File::create`, `OpenOptions::open`, `fs::canonicalize`; a
  temporary file `.sacm-<process id>-<n>.tmp` created in the target's directory;
  `fs::rename` over the target; `fs::remove_file` of the temporary file on failure.
- No path comes from the environment: clap is built with `features = ["derive"]`, without
  `env`, and `std::env::args_os` is read only for the usage text.
- A link is followed: its target is replaced
  (`lib_cli_008_an_output_that_is_a_link_or_a_device_is_written_through`).
- Written in place, not by a rename: a device, a FIFO, a directory, a link to a file that
  does not exist, and a path that cannot be examined (such as `NUL` on Windows).
- Not handled: a killed process can leave the temporary file, and the other names of a hard
  link keep the old content.
- Findings and rows: [review-2026-12-07.md](review-2026-12-07.md) F3 (`LIB-CLI-007`), F5
  (`LIB-CLI-008`), F7 (`LIB-CLI-009`), F15 (`LIB-CLI-010`);
  [review-2026-12-10.md](review-2026-12-10.md) C1 (`LIB-CLI-012`). Tests:
  [CLI hardening](#cli-hardening).

## Repository settings

Serves Sn27, under G26 (since 2026-12-09, changes reach main only through pull requests that
pass the required checks). All read on 2026-12-11 with `gh api`; A4 assumes they stay.

- Branch protection of `main`: a pull request is required, with 0 approvals; administrators
  are included; force pushes and deletion are off; `strict: false`, so a branch need not be
  up to date before it merges.
- 17 required checks, each bound to app 15368 (GitHub Actions): `rustfmt`, `clippy`,
  `test (ubuntu-latest)`, `test (windows-latest)`, `test (macos-latest)`, `MSRV`, `rustdoc`,
  `functionality matrix`, `cargo-deny`, `agent hook tests`, `SACM XML Schema`,
  `semver checks`, `Analyze (actions)`, `Analyze (python)`, `Analyze (rust)`, `zizmor`,
  `fuzz (smoke)`.
- A pull request has been required since 2026-12-09 (threat model, "OpenSSF Scorecard").
- Rulesets, both active: "main code scanning" (see [Static analysis](#static-analysis)) and
  "tag-ruleset" on `refs/tags/v*` (restricts creation, update, deletion and non-fast-forward).
- Environment `release`: required reviewer `lasrod`; custom deployment policy, tags `v*`.
- Secret scanning and push protection: enabled. Private vulnerability reporting: enabled.
- crates.io: `trustpub_only: true` for `sacm` and `sacm-cli`.

## Overflow checks

Serves Sn28, under G27 (every test and fuzz build checks integer overflow).

- `cargo test` (job `test` of `ci.yml`): the workspace `Cargo.toml` has no `[profile.dev]`
  or `[profile.test]`, so Cargo's default holds and overflow checks are on.
- Job `properties` of `fuzz.yml` runs `cargo test ... --release` with
  `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: "true"`, so an overflow fails there too.
- Every `cargo fuzz run` (`ci.yml`, `fuzz.yml` and the commands in
  [fuzz/README.md](../../fuzz/README.md)) passes `--debug-assertions`, which turns on debug
  assertions and overflow checks.
- Rows and tests: `LIB-QA-044`, `lib_qa_044_every_test_and_fuzz_build_checks_overflow` and
  `lib_qa_044_the_check_reports_each_build_without_overflow_checks`
  (`xtask/tests/supply_chain.rs`); `LIB-SEC-004`, whose tests in
  `xtask/tests/repo_checks.rs` require the exact fuzz commands, flag included.
- Limits: release builds, and `cargo install --locked sacm-cli`, wrap on overflow
  (`[profile.release]` sets only `lto = "thin"`); accepted in the threat model's "Residual
  risk". Fuzz inputs are at most 64 KiB, far below the read limits. The read budget's sums
  saturate (`crates/sacm/src/xmi/limits.rs`).

## Dependency trees

Serves Sn35, under G11 (one XML parser and a small dependency tree). The lists are from
`cargo tree -e normal --target all [--all-features] -p <crate> --prefix none` at `0d7a919`.
`Cargo.lock` has 72 packages; the rest are dev and tooling dependencies.

| Build | Crates besides itself |
|---|---|
| `sacm`, default features | 2: `roxmltree`, `memchr` |
| `sacm`, all features | 9: those, and `serde`, `serde_core`, `serde_derive`, `proc-macro2`, `quote`, `syn`, `unicode-ident` |
| `sacm-cli` | 24: `sacm`, `roxmltree`, `memchr`, `clap`, `clap_builder`, `clap_derive`, `clap_lex`, `anstream`, `anstyle`, `anstyle-parse`, `anstyle-query`, `anstyle-wincon`, `colorchoice`, `heck`, `is_terminal_polyfill`, `once_cell_polyfill`, `strsim`, `utf8parse`, `windows-link`, `windows-sys`, `proc-macro2`, `quote`, `syn`, `unicode-ident` |

- `crates/sacm/Cargo.toml`: `roxmltree` 0.21.3 with `default-features = false` and the
  features `std` and `positions`; `serde` is optional, behind the `serde` feature.
- `crates/sacm-cli/Cargo.toml`: `sacm`, and `clap` with the feature `derive`.
- Where the crates may come from is the [Dependency policy](#dependency-policy).

## Preservation

Serves Sn36, under G28 (conforming content is kept or refused on read and write, never
dropped silently). The rule is D-PRESERVE in [decisions.md](../sacm/decisions.md).

| Row | File in `crates/sacm/tests/` | Tests |
|---|---|---|
| `LIB-COMPAT-003` | `preserved_content.rs`, `preserved_edits.rs`, `unread_content.rs`, `xmi_read_locations.rs` | `lib_compat_003_*` (40, 34, 8 and 1) |
| `LIB-RT-002` | `round_trip.rs` | `lib_rt_002_every_valid_fixture_reads_writes_reads_back_equal_and_writes_the_same_bytes`, `lib_rt_002_every_golden_file_writes_back_to_its_own_bytes` |
| `SACM23-XMI-008` | `strict_save_preserved.rs` | `sacm23_xmi_008_*` (14): a strict save refuses preserved content, a tolerant save keeps it |
| `LIB-RT-004` | `properties.rs` | `lib_rt_004_a_built_document_writes_and_reads_back_equal_in_both_modes` |
| `LIB-COMPAT-027` | `preserved_reads.rs` | `lib_compat_027_*` (4) |
| `LIB-RT-007` | `preserved_reads.rs`, `properties.rs` | `lib_rt_007_*` (1 and 1) |
| `SACM23-XMI-019` | `xmi_metadata.rs` | `sacm23_xmi_019_both_saves_write_metadata_where_it_stood` |

## CWE Top 25

Serves context C5 of S4. Each entry of the
[2024 CWE Top 25](https://cwe.mitre.org/top25/archive/2024/2024_cwe_top25.html) (list read
2026-12-11) has the goal that argues it, or the reason it cannot apply (J3).

| # | CWE | Entry | Goal or reason |
|---|---|---|---|
| 1 | 79 | Cross-site scripting | No server and no web output |
| 2 | 787 | Out-of-bounds write | G15, with A2 for dependencies |
| 3 | 89 | SQL injection | No database |
| 4 | 352 | Cross-site request forgery | No server and no accounts |
| 5 | 22 | Path traversal | G8 (CLI), G24 and G31 (the library opens nothing) |
| 6 | 125 | Out-of-bounds read | G15, with A2 |
| 7 | 78 | OS command injection | Runs no command: `std::process` is on the deny-list (G31) |
| 8 | 416 | Use after free | G15, with A2 |
| 9 | 862 | Missing authorization | No accounts; access control is the application's (C6) |
| 10 | 434 | Unrestricted upload of a dangerous file | No server |
| 11 | 94 | Code injection | Evaluates no code |
| 12 | 20 | Improper input validation | G16, G29 |
| 13 | 77 | Command injection | Runs no command (G31) |
| 14 | 287 | Improper authentication | No accounts (C6) |
| 15 | 269 | Improper privilege management | G8 (setuid and setgid are not carried, `LIB-CLI-012`) and G32 |
| 16 | 502 | Deserialization of untrusted data | G25 |
| 17 | 200 | Exposure of sensitive information | Holds no secret; what it reports is the caller's own input |
| 18 | 863 | Incorrect authorization | No accounts (C6) |
| 19 | 918 | Server-side request forgery | G24, G31 |
| 20 | 119 | Operations outside a memory buffer | G15, with A2 |
| 21 | 476 | NULL pointer dereference | G15, with A2 |
| 22 | 798 | Hard-coded credentials | None in the code or the repository; crates.io by trusted publishing (G9) |
| 23 | 190 | Integer overflow or wraparound | G27 |
| 24 | 400 | Uncontrolled resource consumption | G18 |
| 25 | 306 | Missing authentication for a critical function | No accounts (C6) |

Argued beyond the list: CWE-611 and CWE-776 (G17), CWE-150 (G19), CWE-1395 (G20), and
whatever static analysis finds (G21).

## Coverage

Serves context C11 of S1. It maps each requirement of the
[threat model](../threat-model.md) to the goal that argues it, so a reader can check that
none is left out (J1).

| Threat model, "Defences against hostile input" | Goals |
|---|---|
| External entities, entity expansion | G17, G29 |
| Malformed, truncated or non-UTF-8 input | G29, G16 |
| Memory and time exhaustion by a read | G29, G18 |
| Memory exhaustion by validation; time exhaustion by an edit; memory exhaustion by a delete | G18 |
| Text that forges terminal or log lines; operating-system error text; file names | G19 |
| A file larger than the size limit given to the CLI | G8, G18 |
| An output lost by a failed or in-place write; privileges carried to a replaced output | G8 |
| A panic on input | G16 |
| Inputs no test foresaw | G16, G29 |
| Well-formedness the parser misses; drift from XML 1.0 | G29 |
| A document changed silently on load or save | G28 |
| No I/O | G31, G24 |
| No `unsafe` | G15 |

| Threat model, "Supply chain" | Goals |
|---|---|
| Dependencies | G11, G20 |
| Your dependencies | A5 |
| CI | G32, G21 |
| Static analysis | G21 |
| Release tags; publishing; release contents | G9 |
| Release scan | G20 |
| Posture | G22 |

| Other parts | Where |
|---|---|
| Trust boundaries (six) | The six goals under S2: G6 input bytes, G24 references, G25 JSON records, G8 the CLI's files, G26 code reaching main, G9 the release chain |
| What libSACM trusts | A1, A2, A3, A4, A5 |
| Out of scope | C6 |
| Residual risk | G22 |

## Shared state

Serves context C12 of S3 (J2: callers share no document state). It is a reading of
`crates/sacm/src` on 2026-12-11, at `0d7a919`: a search for `static`, `thread_local!` and
atomics outside test modules finds the three below; `static TEMPLATES` stands for the
immutable `static` of each template, which a macro writes. No test checks the list. The threat model states
it too ("Defences against hostile input", Shared state).

| Item | Where | What it holds |
|---|---|---|
| `static NEXT: AtomicU64` | `model/revision.rs` | The next revision number of the process. No document content |
| `thread_local! WALKS_STARTED` | `model/document.rs` | A per-thread counter, only with the `test-support` feature |
| `static TEMPLATES` | `diagnostic/template.rs` | The message templates. Immutable |

- What the counter leaks: a caller can infer how many revisions other callers in the same
  process made. Accepted; see [Residual risk](#residual-risk).
