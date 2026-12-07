# OpenSSF Best Practices: answers for the passing badge

The answer and the evidence for each of the 67 "passing" criteria of the
[OpenSSF Best Practices badge](https://www.bestpractices.dev/en/criteria/0), ready to paste
into the form. On 2026-12-08: 55 Met, 12 N/A, 0 Unmet. libSACM has no badge yet.

## Unmet

None. Two answers are the maintainer's own to give, because they are about a person, not
the repository: `know_secure_design` and `know_common_errors`.

## By hand

1. **Wait for the workflows.** Paste once `codeql.yml` and `advisories.yml` are on `main`,
   CodeQL default setup is off and the `Analyze` checks pass.
   - Until then four answers are not yet true: `static_analysis`,
     `static_analysis_common_vulnerabilities`, `static_analysis_often` and
     `vulnerabilities_fixed_60_days`
     (LIB-QA-028 (not yet verified), LIB-QA-032 (not yet verified)).
2. **Start the entry.** Sign in at <https://www.bestpractices.dev> with GitHub and add the
   project `https://github.com/lasrod/libSACM`.
3. **Paste.** For each criterion below, choose the answer and paste the justification.
4. **Confirm the two personal answers.** Read the "details" of `know_secure_design` and
   `know_common_errors` on the form; answer Met only if they describe you.
5. **Describe the repository.** Its "About" text on GitHub is empty: add one line that
   says what libSACM is.
6. **Show the badge.** Add the badge the site gives to `README.md`, beside the Scorecard
   badge, and note the project's number here.
7. **Update the Scorecard table.** When Scorecard next runs, bring the `CII-Best-Practices`
   line of the threat model's "OpenSSF Scorecard" section up to date (LIB-SEC-010).
8. **Keep it true.** Re-read the answers before each release. Four depend on the date:
   `report_responses`, `enhancement_responses`, `vulnerability_report_response` and
   `vulnerabilities_fixed_60_days`.

## Basics

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `description_good` | MUST | Met | The README opens with what libSACM is and what it does: https://github.com/lasrod/libSACM/blob/main/README.md |
| `interact` | MUST | Met | The README says how to obtain it ("Use it": crates.io) and, under "Links", where to report bugs, ask for features and contribute: https://github.com/lasrod/libSACM/blob/main/README.md |
| `contribution` | MUST | Met | CONTRIBUTING.md, "How to contribute": issues for bugs and requests, pull requests against main for changes: https://github.com/lasrod/libSACM/blob/main/CONTRIBUTING.md |
| `contribution_requirements` | SHOULD | Met | CONTRIBUTING.md, "The gate" and "Conventions": the checks a change must pass, tests first, documented public items, commit format: https://github.com/lasrod/libSACM/blob/main/CONTRIBUTING.md |
| `floss_license` | MUST | Met | MIT: https://github.com/lasrod/libSACM/blob/main/LICENSE |
| `floss_license_osi` | SUGGESTED | Met | The MIT License is approved by the OSI: https://github.com/lasrod/libSACM/blob/main/LICENSE |
| `license_location` | MUST | Met | LICENSE at the root of the repository: https://github.com/lasrod/libSACM/blob/main/LICENSE |
| `documentation_basics` | MUST | Met | The README, a user guide and a primer on SACM: https://github.com/lasrod/libSACM/blob/main/crates/sacm/GUIDE.md |
| `documentation_interface` | MUST | Met | The API reference is generated from the source and published at https://docs.rs/sacm; the command-line tool is documented in https://github.com/lasrod/libSACM/blob/main/crates/sacm-cli/README.md |
| `sites_https` | MUST | Met | GitHub, crates.io and docs.rs serve HTTPS only: https://github.com/lasrod/libSACM |
| `discussion` | MUST | Met | GitHub issues and pull requests: https://github.com/lasrod/libSACM/issues |
| `english` | SHOULD | Met | The documentation is in English, and issues are handled in English: https://github.com/lasrod/libSACM/blob/main/README.md |
| `maintained` | MUST | Met | Under active development: eight releases since 2026-11-17, the latest on 2026-12-06: https://github.com/lasrod/libSACM/releases |

## Change Control

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `repo_public` | MUST | Met | A public Git repository: https://github.com/lasrod/libSACM |
| `repo_track` | MUST | Met | Git records each change, its author and its date: https://github.com/lasrod/libSACM/commits/main |
| `repo_interim` | MUST | Met | Every change is merged to main as it is made, between releases: https://github.com/lasrod/libSACM/commits/main |
| `repo_distributed` | SUGGESTED | Met | Git: https://github.com/lasrod/libSACM |
| `version_unique` | MUST | Met | Each release has its own version number, on crates.io and as a tag: https://github.com/lasrod/libSACM/releases |
| `version_semver` | SUGGESTED | Met | Semantic Versioning, as the changelog states: https://github.com/lasrod/libSACM/blob/main/CHANGELOG.md |
| `version_tags` | SUGGESTED | Met | Each release is an annotated git tag vX.Y.Z, signed from v0.5.3: https://github.com/lasrod/libSACM/tags |
| `release_notes` | MUST | Met | CHANGELOG.md has a hand-written section for each release, in the Keep a Changelog format, and each GitHub release carries its section: https://github.com/lasrod/libSACM/blob/main/CHANGELOG.md |
| `release_notes_vulns` | MUST | N/A | No release has fixed a publicly known vulnerability with a CVE or similar. Security fixes are listed in the changelog all the same. |

## Reporting

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `report_process` | MUST | Met | GitHub issues, with a form for bug reports: https://github.com/lasrod/libSACM/issues |
| `report_tracker` | SHOULD | Met | GitHub issues: https://github.com/lasrod/libSACM/issues |
| `report_responses` | MUST | Met | Every issue filed so far has been answered: https://github.com/lasrod/libSACM/issues?q=is%3Aissue |
| `enhancement_responses` | SHOULD | Met | Every enhancement request filed so far has been answered and closed: https://github.com/lasrod/libSACM/issues?q=is%3Aissue+label%3Aenhancement |
| `report_archive` | MUST | Met | GitHub issues, open and closed, are public and searchable: https://github.com/lasrod/libSACM/issues?q=is%3Aissue |
| `vulnerability_report_process` | MUST | Met | SECURITY.md: https://github.com/lasrod/libSACM/blob/main/SECURITY.md |
| `vulnerability_report_private` | MUST | Met | SECURITY.md asks for GitHub's private vulnerability reporting, which is enabled: https://github.com/lasrod/libSACM/blob/main/SECURITY.md |
| `vulnerability_report_response` | MUST | N/A | No vulnerability report has been received. SECURITY.md promises an acknowledgement within a week. |

## Quality

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `build` | MUST | Met | `cargo build --workspace`; see "Build and test" in https://github.com/lasrod/libSACM/blob/main/README.md |
| `build_common_tools` | SUGGESTED | Met | Cargo, the standard Rust build tool: https://github.com/lasrod/libSACM/blob/main/Cargo.toml |
| `build_floss_tools` | SHOULD | Met | The Rust toolchain and Cargo are FLOSS: https://github.com/lasrod/libSACM/blob/main/rust-toolchain.toml |
| `test` | MUST | Met | The tests are in the repository under the MIT License and run with `cargo test --workspace --all-features`; see "Build and test" in https://github.com/lasrod/libSACM/blob/main/README.md |
| `test_invocation` | SHOULD | Met | `cargo test`, the standard for Rust: https://github.com/lasrod/libSACM/blob/main/CONTRIBUTING.md |
| `test_most` | SUGGESTED | Met | CI fails below 98% line coverage of the library, and mutation testing checks that the tests catch faults: https://github.com/lasrod/libSACM/blob/main/.github/workflows/ci.yml |
| `test_continuous_integration` | SUGGESTED | Met | GitHub Actions runs the tests on Linux, Windows and macOS for every pull request and every push to main: https://github.com/lasrod/libSACM/blob/main/.github/workflows/ci.yml |
| `test_policy` | MUST | Met | Tests come first and are named after the requirement they prove; a tool checks that every requirement has tests: https://github.com/lasrod/libSACM/blob/main/CONTRIBUTING.md |
| `tests_are_added` | MUST | Met | Each slice of work has a verification record that names its requirements and their tests: https://github.com/lasrod/libSACM/tree/main/docs/verification |
| `tests_documented_added` | SUGGESTED | Met | CONTRIBUTING.md, "Conventions", and the pull request checklist: https://github.com/lasrod/libSACM/blob/main/.github/pull_request_template.md |
| `warnings` | MUST | Met | Clippy with its pedantic lints, rustc lints, and `unsafe_code = "forbid"`: https://github.com/lasrod/libSACM/blob/main/Cargo.toml |
| `warnings_fixed` | MUST | Met | CI runs clippy and rustdoc with warnings as errors, and main requires both checks: https://github.com/lasrod/libSACM/blob/main/.github/workflows/ci.yml |
| `warnings_strict` | SUGGESTED | Met | Pedantic lints for the whole workspace; in the library, clippy also denies panicking constructs and platform calls: https://github.com/lasrod/libSACM/blob/main/clippy.toml |

## Security

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `know_secure_design` | MUST | Met | The maintainer designs libSACM against a written threat model: all input is hostile, the library does no I/O and has no unsafe code, and the workflows hold the least privilege: https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md |
| `know_common_errors` | MUST | Met | The common errors of an XML parser and its build chain, and what counters each, are mapped item by item to OWASP guidance: https://github.com/lasrod/libSACM/blob/main/docs/security/owasp.md |
| `crypto_published` | MUST | N/A | libSACM uses no cryptography. |
| `crypto_call` | SHOULD | N/A | libSACM uses no cryptography. |
| `crypto_floss` | MUST | N/A | libSACM uses no cryptography. |
| `crypto_keylength` | MUST | N/A | libSACM uses no cryptography. |
| `crypto_working` | MUST | N/A | libSACM uses no cryptography. |
| `crypto_weaknesses` | SHOULD | N/A | libSACM uses no cryptography. |
| `crypto_pfs` | SHOULD | N/A | libSACM uses no cryptography. |
| `crypto_password_storage` | MUST | N/A | libSACM stores no passwords and has no users. |
| `crypto_random` | MUST | N/A | libSACM generates no keys and no nonces. |
| `delivery_mitm` | MUST | Met | Releases are delivered by crates.io and GitHub over HTTPS, and from 0.5.3 each crate has signed build provenance; see "Verifying a release" in https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md |
| `delivery_unsigned` | MUST | Met | No hash is fetched over HTTP. Cargo checks each crate against the checksum crates.io serves over HTTPS, and the release provenance is signed: https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md |
| `vulnerabilities_fixed_60_days` | MUST | Met | No vulnerability in libSACM is publicly known, and its dependencies are checked against the RustSec advisories on every pull request and daily: https://github.com/lasrod/libSACM/blob/main/.github/workflows/advisories.yml |
| `vulnerabilities_critical_fixed` | SHOULD | Met | None has been reported. The policy is an acknowledgement within a week and a fix timeline once confirmed: https://github.com/lasrod/libSACM/blob/main/SECURITY.md |
| `no_leaked_credentials` | MUST | Met | The repository holds no credential: releases are published by crates.io trusted publishing with a short-lived token, and GitHub secret scanning with push protection is on: https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md |

## Analysis

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `static_analysis` | MUST | Met | Clippy and CodeQL (Rust, Python and the workflows) run on every pull request and on main, so on every commit a release is cut from: https://github.com/lasrod/libSACM/blob/main/.github/workflows/codeql.yml |
| `static_analysis_common_vulnerabilities` | SUGGESTED | Met | CodeQL runs its extended security queries, and zizmor audits the workflows: https://github.com/lasrod/libSACM/blob/main/.github/workflows/codeql.yml |
| `static_analysis_fixed` | MUST | Met | No CodeQL alert is open. The open code scanning alerts are OpenSSF Scorecard's posture checks, each explained under "OpenSSF Scorecard" in https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md |
| `static_analysis_often` | SUGGESTED | Met | On every pull request, on every push to main, and weekly: https://github.com/lasrod/libSACM/blob/main/.github/workflows/codeql.yml |
| `dynamic_analysis` | SUGGESTED | Met | Two cargo-fuzz (libFuzzer) targets run on every pull request and for 20 minutes each week, beside property tests: https://github.com/lasrod/libSACM/blob/main/fuzz/README.md |
| `dynamic_analysis_unsafe` | SUGGESTED | N/A | libSACM is written in Rust, and `unsafe` code is forbidden in the whole workspace. |
| `dynamic_analysis_enable_assertions` | SUGGESTED | Met | The tests run in Cargo's development profile, with debug assertions and overflow checks on: https://github.com/lasrod/libSACM/blob/main/.github/workflows/ci.yml |
| `dynamic_analysis_fixed` | MUST | Met | An input that crashes a fuzz target becomes a regression test before the fix is merged; none is open: https://github.com/lasrod/libSACM/blob/main/fuzz/README.md |

## Sources

- **Criteria.** The ids, levels and order are those of the badge application's
  `criteria/criteria.yml`, level 0, read on 2026-12-08 from
  <https://github.com/coreinfrastructure/best-practices-badge>.
- **Evidence.** The rows behind these answers are in the
  [functionality matrix](../matrix/functionality-matrix.md) and in [owasp.md](owasp.md).
