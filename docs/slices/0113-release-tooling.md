---
slice: 0113
name: release-tooling
state: done
step: closed
rows: [LIB-QA-033, LIB-QA-034, LIB-TOOL-025, LIB-SEC-018]
mode: pr
---

# Slice 0113 — Release and tooling

## Scope

The release and tooling findings of the 2026-12-07 security review:
- the release publishes, attests and releases only what its own checks packaged (F4, and
  the artifact digests of F12);
- the release jobs use one pinned toolchain, and each SBOM is attested to its crate (F12);
- `fetch-spec` limits curl and extracts the conformance suite anew (F11);
- the threat model says what the tooling checks and what the agent write guard leaves
  open (F13, accepted).

## Basis

The project's own rules; SACM 2.3 and XMI 2.5.1 are silent. Sources are quoted in the
rows. Base: `slice/0112-ci-sast` (#155); `main` once the stack merges.

## Design

No library change and no new dependency. `release.yml` is rewritten to the golden file of
the design brief; each rule is checked by a static test over the workflow text, with a
control on synthetic text.

The release workflow's publishing paths cannot run before a release. The design brief
says how to rehearse them; the rehearsal is recorded here before the rows are verified.

## Log

- 2026-12-08 design: with slice 0112, by the same brief. F13 is accepted and documented
  (LIB-SEC-018), the designer's recommendation, reported to the maintainer.
- 2026-12-08 red confirmed by the lead: the five real-file tests of LIB-QA-033, LIB-QA-034
  and LIB-SEC-018 fail for the designed reasons and the controls pass. The six
  `lib_tool_025_*` tests do not compile until the designed API exists; the builder showed
  in a scratch copy that each fails on today's behaviour and passes on the design.
  Snapshot: `red-0113.tar`.
- 2026-12-08 decisions by the lead:
  - `fetch_suite` reports whether the archive was downloaded. Extracting again from a
    present archive is `AlreadyPresent`, so two LIB-SEC-006 tests change their expected
    outcome and one is replaced by `lib_tool_025_the_suite_is_extracted_again_when_the_archive_is_present`.
  - The curl tests of LIB-TOOL-002 and LIB-TOOL-012 call `curl_download_within` with the
    protocol they need (`file`, `http`); production code allows HTTPS only.
  - The publish script prints a `::error::` line when the index cannot be read, as the
    requirement says; the design's golden script only exited.
  - The LIB-QA-033 control mutates a golden workflow, since the real file does not conform
    before step 2; step 2 also checks the golden equals the real file.
- 2026-12-08 implementation: as designed, with one deviation accepted by the lead: a file
  (not a directory) at `xmlconf` stops the fetch with `remove <path>: …` instead of being
  removed. `lib_tool_025_a_suite_directory_that_cannot_be_removed_is_an_error` is new.
- 2026-12-08 changes to existing tests, all in `xtask/tests/`:
  - LIB-SEC-006: one test deleted (replaced by `lib_tool_025_the_suite_is_extracted_again_…`),
    two changed in their expected outcome only (`Fetched` to `AlreadyPresent`);
  - LIB-TOOL-002 and LIB-TOOL-012: six curl tests call `curl_download_within` with the
    protocol they need;
  - the publish-script case "the index cannot be read" expects a refusal with `::error::`;
  - both release controls assert that the real `release.yml` equals the golden.
- 2026-12-08 rehearsal, nothing published (Windows Git Bash, toolchain 1.100.0, a local
  clone at `v0.5.3`, the `run:` scripts taken from the real `release.yml`):
  - `check`, `files` step: the digests of `sacm` (`4e54d949…0d66fc2`) and `sacm-cli`
    (`ab09ddd2…0fbc3c49`) equal the crates.io index checksums; a second run gives the same
    three digests.
  - `github-release` comparing step: 8 `OK` lines with the right digests; exit 1 for each
    of a changed crate digest (either crate), a changed listing digest, changed notes, a
    changed SBOM and an empty listing digest.
  - `publish` step, with `cargo publish` replaced by a function that prints: both crates
    "already on crates.io, as this workflow packages it"; exit 1 with `::error::` for a
    changed digest and for an empty digest.
  - Not rehearsed: the two SBOM attestation steps, and publishing a version that is not on
    the index (the stub test covers that path). `jq` and `cargo-cyclonedx` were stood in.
  - Found: packaging needs a git checkout; from a copy without `.git` the digests differ.
    `docs/releasing.md` says a by-hand release needs a real checkout of the tag.
- 2026-12-08 `cargo xtask fetch-spec` runs end to end in about 2 s, and a fresh fetch into
  an empty directory in 4.5 s over HTTPS only. zizmor 1.33.1 reports no finding.
- 2026-12-08 verification (with slice 0112): PASS for all four rows
  (`docs/verification/0113-release-tooling.md`). The verifier repeated the rehearsal on
  Linux with rustc 1.100.1 and got the crates.io checksums.
- 2026-12-08 after the PASS, one non-blocking finding fixed: the release step moves the
  two SBOMs by name instead of by a glob (the lead, workflow and golden), and the
  LIB-QA-023 check requires it, with a new control (the builder). The pin comment of
  `dtolnay/rust-toolchain` is `# v1` (slice 0112's fix, merged in).
