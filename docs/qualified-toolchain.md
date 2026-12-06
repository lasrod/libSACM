# Using libSACM in a qualified toolchain

For teams that build safety tooling, such as an assurance-case editor, on the `sacm` crate:
what libSACM gives a tool qualification or tool confidence argument, and what it leaves to you.

## libSACM is not qualified

- **Not certified, not qualified.** libSACM is not certified or qualified under any safety
  standard: not DO-178C or DO-330, ISO 26262, IEC 61508 or EN 50716. No assessor has
  reviewed it, and there is no qualification kit.
- **A tool is rated in its use.** Each scheme below rates a tool by how a project uses it.
  What you rate is the tool that embeds libSACM, in your project.
- **Built largely by AI agents.** Claude Code agents write and verify most of the code; the
  maintainer sets direction and merges. `main` requires the CI checks; the process in
  [loop.md](loop.md) adds a PASS from an independent verifier agent, not a second human review.

## What tool qualification means

| Standard | Field | What it rates | Levels or classes |
|---|---|---|---|
| DO-178C with DO-330 | Airborne software | A tool's use and its potential impact on the software life cycle | TQL-1 to TQL-5 |
| ISO 26262-8:2018, clause 11 | Road vehicles | Each use case of a tool, by tool impact (TI) and tool error detection (TD) | TCL1 to TCL3 |
| IEC 61508-3:2010, 7.4.4 | Functional safety | Off-line support tools | T1, T2, T3 (IEC 61508-4:2010, 3.2.11) |
| EN 50716:2023 | Railway software; it supersedes EN 50128:2011 | Software tools | T1, T2, T3 |

RTCA, ISO and IEC sell their texts, so DO-178C, DO-330, ISO 26262 and IEC 61508 are cited
here, not quoted. Their clause numbers come from public summaries, not from the texts: read
the clauses themselves before you rely on them.

### DO-178C and DO-330

> "Section 12.2 of ED-12C/DO-178C, and ED-215/DO-330 provide an acceptable method for tool
> qualification. ED-215/DO-330 contains its own complete set of objectives, activities, and
> life cycle data for tool qualification." (FAA AC 20-115D, paragraph 10, p. 10)

> "ED-12C/DO-178C establishes five levels of tool qualification based on the tool use and its
> potential impact in the software life cycle processes (see section 12.2.2 and Table 12-1 of
> ED-12C/DO-178C)." (AC 20-115D, paragraph 10.c.(1), p. 11)

### ISO 26262-8:2018, clause 11

- **Cited, not quoted.** Clause 11, on confidence in the use of software tools, rates each
  use case of a tool by its TI and TD, giving a TCL.

### IEC 61508-3:2010, 7.4.4

- **Cited, not quoted.** 7.4.4 sets requirements for support tools by their class, T1, T2 or
  T3, as IEC 61508-4:2010, 3.2.11 defines them.

### EN 50716:2023

> "This document supersedes EN 50128:2011 and EN 50657:2017 and all of their amendments and
> corrigenda (if any)." (European foreword, p. 6)

| Class | Definition (3.1.37 to 3.1.39, p. 16) |
|---|---|
| T1 | "tool which is not used to generate outputs which can directly or indirectly contribute to the executable code (including data) of the software" |
| T2 | "tool which is used to support the test or verification of the design or executable code (including data), where errors in the tool can fail to reveal defects but cannot directly create errors in the executable software (including data)" |
| T3 | "tool which is used to generate outputs which can directly or indirectly contribute to the executable code (including data) of the system" |

> "The objective is to provide evidence that potential failures of tools do not adversely
> affect the integrated toolset output in a safety related manner that is undetected by
> technical and/or organizational measures outside the tool." (6.7.1, p. 34)

> "All tools in classes T2 used for SIL 1 to SIL 4 and T3 shall have a specification or
> manual which clearly defines the behaviour of the tool and any instructions or constraints
> on its use." (6.7.4.3, p. 35)

## Where a tool that uses libSACM may sit

You decide this with your assessor, for each use of your tool. libSACM cannot decide it,
and this page does not. These questions bear on it:

- **What can libSACM get wrong?** It can refuse a file it should read, miss or misreport a
  diagnostic, or write a file that differs from the one it read. Any of these can leave an
  assurance case wrong.
- **Will people review what the tool shows or writes?** If a review would catch such an
  error, it is detected outside the tool. ISO 26262's TD and EN 50716 6.7.1 turn on that.
- **Does the tool stand in for a check?** If a project relies on the tool's validation
  instead of a review, the tool verifies. Compare EN 50716's T2 (3.1.38) and DO-178C's tool
  criteria (§12.2.2).
- **Does its output reach the product?** An assurance case is not executable code. Compare
  EN 50716's T1 (3.1.37) and T3 (3.1.39), for output that does reach it.
- **What reads the file next?** If another tool reads it with no person between, a silent
  change matters more: check the round trip (below).

## The evidence libSACM provides

| Evidence | What it shows | Where |
|---|---|---|
| Functionality matrix | Every requirement as a row, traced to its SACM 2.3 or XMI 2.5.1 clause or to a decision; CI gates it with `cargo xtask matrix check` | [matrix](matrix/functionality-matrix.md), [its rules](matrix/README.md) |
| Tests named per row | A verified row cites its tests, each named after the row; a test named after a row that does not cite it fails the gate | [its rules](matrix/README.md) |
| Verification records | One record per slice from an independent verifier agent, with a PASS line per row | [verification records](verification/README.md) |
| Mutation testing | cargo-mutants on each pull request's diff and in full weekly; every surviving mutant is triaged (LIB-QA-007) | [mutants-triage.md](quality/mutants-triage.md) |
| Fuzzing | Two cargo-fuzz targets on each pull request and weekly; crashes become regression tests (LIB-SEC-004) | [fuzz/README.md](../fuzz/README.md) |
| Property tests | Random documents and edit sequences: save and load lose nothing, output is deterministic, a failed edit changes nothing (LIB-RT-004) | [properties.rs](../crates/sacm/tests/properties.rs) |
| Coverage | Line coverage of the library in CI; it fails below 98% (LIB-QA-004) | [ci.yml](../.github/workflows/ci.yml) |
| No silent loss | Conforming content is kept or refused, never dropped (D-PRESERVE) | [decisions.md](sacm/decisions.md) |
| Strict and tolerant | Strict reads and writes SACM 2.3 only, and its output is valid against the SACM XML Schema within the limits of the conformance statement; tolerant opens other tools' files and reports what it kept (D-STRICT) | [decisions.md](sacm/decisions.md), [conformance statement](sacm/compliance-points.md) |
| Deterministic output | The same document always writes the same bytes (SACM23-XMI-007) | [matrix](matrix/functionality-matrix.md) |
| Stable diagnostics | Each finding has a stable code and template | [diagnostics.md](sacm/diagnostics.md) |
| No `unsafe`, no I/O | `unsafe_code = "forbid"` for the workspace; the library touches no file, network or clock (LIB-QA-017) | [Cargo.toml](../Cargo.toml), [threat model](threat-model.md) |
| MSRV | Rust 1.85, declared once and tested in CI (LIB-QA-002) | [Cargo.toml](../Cargo.toml) |
| Semver checks | cargo-semver-checks on each pull request against the newest release; breaks are listed (LIB-QA-006) | [CHANGELOG.md](../CHANGELOG.md) |
| Threat model | What libSACM trusts, its defences against hostile input, its supply chain | [threat-model.md](threat-model.md) |
| Signed releases | From the release after 0.5.2: a signed tag, trusted publishing, an SBOM per crate and signed build provenance (LIB-QA-021 to LIB-QA-023) | [releasing.md](releasing.md), [verifying a release](threat-model.md#verifying-a-release) |
| Known limits | What the conformance claim does not cover, settled interpretations, defects found in the standard | [limits](sacm/compliance-points.md#limits-of-the-claim), [decisions.md](sacm/decisions.md), [specification defects](sacm/reference/specification-defects.md) |

## What you still do yourself

- **Pin a version.** Depend on an exact version (`sacm = "=X.Y.Z"`) and keep the `Cargo.lock`
  you validated with. Before 1.0 a minor release may break the API ([CHANGELOG.md](../CHANGELOG.md)).
- **Validate your use cases.** Test the operations your tool uses, on your files and in your
  environment. The tests here prove the matrix rows, not your use.
- **Check the round trip of your files.** Read each file you depend on, write it and read it
  back (`sacm roundtrip`, or `==` on the documents). A strict write refuses content a
  tolerant read kept.
- **Review the diagnostics.** Decide which codes your tool shows, blocks on or hides
  ([diagnostics.md](sacm/diagnostics.md)).
- **Watch advisories.** Follow [SECURITY.md](../SECURITY.md) and the repository's advisories.
  Before 1.0, only the latest minor version gets security fixes.
- **Write your tool's manual.** A tool specification or manual is yours to write (EN 50716
  6.7.4.3); libSACM's guide and rustdoc describe only the library.
- **Re-assess each upgrade.** Read the changelog, re-run your validation, and keep your
  evidence with the version.

## No warranty, no legal advice

- **As is.** The [MIT licence](../LICENSE) provides libSACM "AS IS", WITHOUT WARRANTY OF ANY KIND.
- **No promise of fitness.** Nothing here says libSACM is fit for a particular tool,
  project or standard.
- **No legal or certification advice.** This page summarises public sources. The standards'
  own text, your assessor and your authority decide.

## Sources

- FAA, AC 20-115D, *Airborne Software Development Assurance Using EUROCAE ED-12( ) and RTCA
  DO-178( )*, 2017-07-21: <https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_20-115D.pdf>.
- EN 50716:2023, *Railway Applications – Requirements for software development*, as NEK
  publishes it: <https://www.nek.no/wp-content/uploads/2025/03/nek-en-50716_2023_en_001.pdf>.
- ISO 26262-8:2018 and IEC 61508-3:2010 and -4:2010, from ISO and IEC; DO-178C and DO-330,
  from RTCA (ED-12C and ED-215 from EUROCAE).
