# Follow-ups

Non-blocking findings from verification, docs review and Copilot (ADR 0006 amendment 3).
A docs slice clears them every few slices; add new ones at the end.

Cleared at M5's close (slice 0071): every earlier item was done, decided, or moved to a matrix row (LIB-EDIT-020); see `docs/verification/0071-m5-close.md`. Cleared in part at M6's close (slice 0080): see `docs/verification/0080-m6-close.md`.

At M7's close (slice 0095, 2026-11-29): four items were done (edit atomicity over href forms, the mutants job's spec fetch, the long `xmi` docs, `ScrubReferences` after random edits, in LIB-RT-004's properties 1 and 6), the deep-chain test deadline was fixed, and five became candidate rows (SACM23-XMI-033, LIB-COMPAT-025, LIB-API-027, LIB-API-028, LIB-DIAG-007); the version bump and the release-tag links are release steps.

Cleared at slice 0105 (2026-12-06), all 24: twelve were done in the slice (docs, comments,
test names and xtask checks), four became candidate rows (LIB-PERF-006, LIB-PERF-007,
LIB-SEC-011, LIB-RT-006), and eight were closed as done, decided, covered elsewhere or
release steps. Each disposition is in `docs/slices/0105-docs.md`.

| Source | Where | Finding |
|---|---|---|
| Slice 0105 verification (LIB-DOC-016) | `xtask/tests/docs_style.rs` | The white-space normalisation in `lib_doc_016_the_qualified_toolchain_page_says_libsacm_is_not_qualified` has no control for a phrase wrapped across lines (a mutant reading line by line survives). |
| Slice 0105 verification (LIB-DOC-016, LIB-SEC-009) | `docs/style.md` | Its "By test" list does not name the four-line checks of `docs/threat-model.md` and `docs/qualified-toolchain.md`. |
| Slice 0105 verification (LIB-SEC-010) | `xtask/tests/supply_chain.rs` | The test does not check that the Scorecard section dates the result it explains, as the requirement says; the date is there today. |
| Slice 0106 verification (LIB-COMPAT-026) | `crates/sacm/src/model/preserved.rs` | `Preserved::remove_unqualified` releases tokens only for reference-end names, not for `is_metadata_idref_name`; latent while no SACM property is named `container`, `addition` or `replacement`, but the two predicates could drift. |
| Slice 0108 verification (LIB-RT-006) | `crates/sacm/tests/properties.rs` | The strict half of property 9 catches neither seeded completion defect: `STRICT_BOUND` has no `xmi:XMI` wrapper with namespace declarations, so nothing around a root's place is completed. A strict target under `xmi:XMI` with declarations would cover it. |
| Slice 0108 verification | `xtask/tests/repo_checks.rs` | No check verifies that a pinned `exclude_re` line and column in `.cargo/mutants.toml` still name their mutant; the `complete_element` pin drifted in slices 0106 and 0108 and was caught only by review. |
| Slice 0110 verification (LIB-QA-026) | `xtask/tests/repo_checks.rs` | `without_line_comments` cuts at `//` inside string literals too, so an `expect` reason containing `//` would be read truncated. |
| Slice 0110 verification (LIB-QA-026) | `crates/sacm/src/model/document.rs` | The 53 index sites sit under one file-level `expect` with one invariant; a per-site invariant, or a checked accessor, would be stronger. |
| Slice 0110 PR-diff mutants (LIB-SEC-014) | `crates/sacm/src/diagnostic.rs` | `is_escaped`: `>` to `>=` survives. Believed equivalent (a character whose escaped form is itself is written the same); triage it in `docs/quality/mutants-triage.md`. |
| Slice 0110 PR-diff mutants (LIB-SEC-013) | `crates/sacm/src/model/document.rs` | `Released::add`: the guard `*last == holder` as `false` survives. Believed equivalent (entries are released separately with the same result); triage it. |
| Slice 0111 verification (LIB-CLI-008) | `crates/sacm-cli/src/main.rs` | Run as root on Unix, the write probe succeeds on a read-only file, so `lib_cli_008_a_read_only_output_is_refused_and_kept` and the read-only unit test would fail there. CI does not run as root. |
| Slice 0111 verification (LIB-CLI-008) | `crates/sacm-cli/tests/hardening.rs` | A failed rename (as opposed to a failed write) has no automated test; checked by hand on Windows with the output held open. |
| Slice 0111 verification (LIB-CLI-008) | `crates/sacm-cli/README.md` | On Windows, `-o file:stream` (an alternate data stream) is now refused; `fs::write` wrote it. Not documented. |
| Slice 0111 verification (LIB-CLI-009, LIB-SEC-014) | `crates/sacm-cli/README.md`, `crates/sacm/src/diagnostic.rs` | The escaping rule also escapes combining marks, so a decomposed name prints with a `` escape; the CLI docs say "control and format characters". |
| Slice 0111 verification (LIB-CLI-008) | `crates/sacm-cli/src/main.rs` | The order in `fill` (permissions before content) has no control: `a_replaced_file_keeps_its_permissions` checks only the final mode. Read the mode inside the writer closure. |
| Slice 0112 build (LIB-SEC-004) | `xtask/tests/repo_checks.rs` | The weekly `fuzz.yml` commands are pinned only by needles, not as whole lines like the smoke commands; a lost space in one passed every test and was caught by reading the diff. Pin the whole lines. |
| Slice 0113 verification (LIB-TOOL-025) | `xtask/src/main.rs`, `xtask/tests/fetch.rs` | The wiring of the fetch commands to the limited `curl_download` has no control: an unlimited downloader there passes every test. No test shows that `--proto =https` refuses a redirect. |
| Slice 0112 verification (LIB-QA-030) | `xtask/tests/repo_checks.rs` | `continue-on-error: true` on a clippy step is not reported by the LIB-QA-030 check. |
| Slice 0114 verification (LIB-SEC-021) | `crates/sacm/tests/xinclude.rs` | The test shows nothing of an include target reaches the document or the output; a reader that opened the file and discarded it would pass. That rests on LIB-QA-017 and LIB-QA-027. |
| Slice 0114 verification (LIB-QA-035) | `xtask/tests/repo_checks.rs` | The check does not look for `--cap-lints` or `rustflags` in `.cargo/config.toml`, which could neutralise `forbid`. |
| Slice 0114 verification (LIB-SEC-019) | `xtask/tests/supply_chain.rs` | The ASVS ids inside the "Rest of" lines are checked by chapter only, and the URL check covers `/blob/main/` and `/tree/main/` only. |
| Slice 0114 verification | `docs/security/review-2026-12-07.md` | The `copilot` environment exists unprotected and is not in the record's "Settings checked". |
| Slice 0112 (LIB-QA-030) | `CLAUDE.md`, `.claude/agents/`, `.claude/skills/rust-library-craft/` | The gate lists there do not carry `cargo clippy -p sacm -- -D warnings`; CI and `CONTRIBUTING.md` do. Adding it needs the maintainer's go (asked 2026-12-08). |
