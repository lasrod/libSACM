# Follow-ups

Non-blocking findings from verification, docs review and Copilot (ADR 0006 amendment 3).
A docs slice clears them every few slices; add new ones at the end.

Cleared at M5's close (slice 0071): every earlier item was done, decided, or moved to a matrix row (LIB-EDIT-020); see `docs/verification/0071-m5-close.md`. Cleared in part at M6's close (slice 0080): see `docs/verification/0080-m6-close.md`.

At M7's close (slice 0095, 2026-11-29): four items were done (edit atomicity over href forms, the mutants job's spec fetch, the long `xmi` docs, `ScrubReferences` after random edits, in LIB-RT-004's properties 1 and 6), the deep-chain test deadline was fixed, and five became candidate rows (SACM23-XMI-033, LIB-COMPAT-025, LIB-API-027, LIB-API-028, LIB-DIAG-007); the version bump and the release-tag links are release steps.

Cleared at slice 0105 (2026-12-06), all 24: twelve were done in the slice (docs, comments,
test names and xtask checks), four became candidate rows (LIB-PERF-006, LIB-PERF-007,
LIB-SEC-011, LIB-RT-006), and eight were closed as done, decided, covered elsewhere or
release steps. Each disposition is in `docs/slices/0105-docs.md`.

At M9's close (slice 0116, 2026-12-08), eight were done: the style guide's "By test" list,
the dated Scorecard result, the two equivalent mutants (triaged), the CLI README's
alternate data stream and combining marks, the XInclude test's reliance on the no-I/O rows
(now in LIB-SEC-021's `depends_on`), and the advisory scan's header. The rest stay; each
reason is in `docs/slices/0116-m9-close.md`.

Cleared at slice 0123 (2026-12-09), all 23: eighteen were done (stronger tests and
repository checks, one shared predicate in `preserved.rs`, re-pinned mutant exclusions),
one was recorded by the lead (the `copilot` environment), and four were closed: an
invariant already documented at its `expect`, a root-only failure now documented, a failed
rename with no portable test, and the link check's limits; the redirect half of a fifth needs
a network. Each disposition is in
`docs/slices/0123-follow-ups.md`.

| Source | Where | Finding |
|---|---|---|
| Slice 0123 verification (LIB-QA-007) | `xtask/tests/repo_checks.rs` | The pin check compares operator and function, not which occurrence: a pin that drifts exactly onto another same-operator site in the same function passes (the one that matters: `move_changes` 2423:45, the non-equivalent `<`). |
| Slice 0123 verification (LIB-QA-007) | `docs/quality/mutants-triage.md` | Wildcard rows quote old positions (`legacy_shape` 791:48, `check_preserved_ids` 1353:5 and others). |
| Slice 0123 verification (LIB-TOOL-025) | `xtask/tests/fetch.rs` | `without_comments` cuts at `//` inside string literals, as `without_line_comments` did before slice 0123; latent while the three command bodies hold no such literal. |
| Slice 0124 verification (LIB-QA-038) | `xtask/tests/release.rs` | `sbom_scan_dating_problems` has a control only for the 2.8 date; its "release after 0.6.0", threat-model row and "(not yet verified)" branches could be dropped unnoticed. One reverted-line control per branch would kill them. |
| Release 0.7.0 (LIB-QA-006) | `xtask/src/semver.rs` | Between the version bump and the publish, `cargo xtask semver` fails because the baseline is not on crates.io yet, and blames "a breaking change CHANGELOG.md does not list"; a registry error should say so. |
| Slice 0123 verification (LIB-QA-026) | `xtask/tests/repo_checks.rs` | `without_line_comments` does not skip block comments, so a `"` inside `/* */` would open a string. |
| Slice 0125 verification (LIB-QA-042) | `.github/workflows/release.yml` | The release gate matches required checks by name only: a check run of the same name from another GitHub App would count, while branch protection binds app 15368 (GitHub Actions). |
| Slice 0127 (LIB-QA-041) | CodeQL alerts on `main` | Since local sources were turned on, CodeQL reports 95 path injections and 5 log injections in tests and xtask, where they list or log the repository's own files; none in shipped code. On 2026-12-11, 243 are open (195 path injection, 41 unsafe deserialization, 5 log injection, 2 command-line injection), 2 of them in a test module of a shipped source file. Now row LIB-QA-043. |
| M12 audit (LIB-RT-007) | `crates/sacm/tests/properties.rs` | The preserved-views property never checks its `tally`, unlike property 7: assert that DiscardPreservedContent, MoveElement, DeleteElement and CopyElements are each accepted at least once per start, and add that to the row's acceptance. |
| M12 audit (LIB-RT-007) | `crates/sacm/tests/common/preserved_views.rs` | Invariant 2's identity check does not compare `class()` or children, though `find` builds its own binding chain; compare `kept(&found) == kept(&element)`. |
| M12 audit (LIB-EDIT-029) | `crates/sacm/tests/preserved_reads.rs` | The "under other bindings" move goes into packages built by edits, which declare no bindings; add a move into a read package that rebinds the type's prefix. |
| Slice 0127 verification | `crates/sacm/src/model/document.rs` | `use` statements in the middle of the file, above the preserved-view methods. |
| Release 0.7.1 (LIB-QA-005) | `docs/releasing.md`, docs tests | Dating the CHANGELOG broke `lib_doc_025`, which looked only under `[Unreleased]` (fixed in #175, by also reading `[0.7.1]`). A test that pins a CHANGELOG entry should find it in `[Unreleased]` or in the newest dated section, through one shared helper; and step 2 of `docs/releasing.md` should say to run the tests after dating, before the release PR. |
| Release 0.7.1 (agent roles) | `.claude/hooks/` write scopes | The write-scope hook resolves paths against the main tree, so no agent can write in a worktree such as `target/wt-release`: a test fix found on the release branch had to go through `main` (#175). Either let the hook resolve the worktree's root, or say in `docs/releasing.md` that release-branch fixes go through `main`. |
| Release 0.7.1 (LIB-QA-005) | `docs/releasing.md` step 3 | The full mutation run started on the slice branch before its fix round, which rewrote `PreservedElement::top`; the PR-diff runs covered that change (see `docs/verification/0127-preserved-reads.md`). Say in step 3 whether a full run started before the last change to the candidate counts when the PR-diff runs cover the change, or that it must run again on the merge commit. |
| Slice 0128 verification | `crates/sacm/src/model/document.rs` (`IdGenerator`) | The tolerant reader's id generator calls the ids a read already holds `reserved`, which now overlaps with the caller's reserved ids (`Document::reserve_ids`); rename it to `taken`. |
| Slice 0129 verification | `crates/sacm/src/edit/copy.rs` | A copy's `Mutation` does not report the part `xmi:id`s it dropped (ADR 0036 D2; now more often with `CopyElements::avoiding_reserved`). Add it if Assurance Forge needs to know. |
| Release 0.7.3 (LIB-QA-006) | `xtask/src/semver.rs` | The baseline is the highest `v*` tag, so CI's `semver checks` on the release commit fails when the release tag is pushed before it runs: it compares against a version not yet on crates.io. When the highest tag equals the workspace version, compare against the tag before it. Until then, push the tag only after `main`'s CI on the merge commit is green. |
