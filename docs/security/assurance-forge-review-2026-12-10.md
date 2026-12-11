# Assurance Forge review of the security case, 2026-12-10

The first review of libSACM's security assurance case in Assurance Forge, request R1. It
gave **82 findings** on 45 of the case's 52 nodes. Nine of them found a real gap in the
library, the CLI, CI or the docs, and each is fixed under a matrix row. The other 73 were
about the argument, and a revised case is proposed in answer. This page records what was
reviewed, the findings, and where each is fixed or answered.

A second review, request R2, ran on 2026-12-11 on the revised case. It gave 37 new findings
and cited 12 of the first 82 again. What it found, and how each finding was fixed, is under
[Review R2](#review-r2-2026-12-11).

The case is [`assurance.sacm`](assurance.sacm): a GSN argument held as a SACM 2.3 file, made
for the OpenSSF Best Practices silver criterion `assurance_case` (LIB-SEC-024). The saved
review is [`assurance.review.json`](assurance.review.json); finding ids (F1 to F82 for R1,
F83 to F119 for R2) and node identifiers (G1, S2, Sn14) on this page are the ones in those
two files.

## Method and limits

- **What.** The whole case as first written (request R1, scope: case): 52 nodes, namely 21
  goals, 4 strategies, 21 solutions, 5 contexts and 1 assumption. The saved review names the
  file by its SHA-256, `50e62143…f4b1`.
- **Who.** Four AI reviewer agents (Claude Code) under the maintainer's direction, working
  in Assurance Forge over its MCP link.
- **How.** For each node a reviewer read Assurance Forge's review packet and worked through
  its passes (structure, wording, sufficiency, reasoning). Each problem was filed as a
  finding with a proposed repair; a pass that found nothing was marked clean (45 marks on
  25 nodes). Reviewers read the repository to test what a node says: code, tests, workflows,
  the matrix, and `cargo tree` and `git diff` output.
- **Against what.** The Safety Case Core Guidelines (SCCG) 0.11.0, in Assurance Forge's
  application mode. Every finding cites the guidelines it rests on.
- **What is counted.** The 82 findings in the saved review. The reviewers' own summary
  counted 84; the saved file holds 82, and those are the record.
- **Reviewers and author are alike.** AI agents wrote the case and AI agents reviewed it.
  No independent human has reviewed the case or the code.
- **A review of the argument, not of the code.** The guidelines test whether the argument
  holds and whether its evidence shows what it is cited for. Code was read only to test a
  claim. The code reviews are the records of [2026-12-07](review-2026-12-07.md) and
  [2026-12-10](review-2026-12-10.md).
- **Triage.** The findings are the reviewers'. The lead agent sorted them into gaps and
  argument findings and wrote the answers; the maintainer accepted the revised case on
  2026-12-10.
- **Slips in the findings.** A reviewer could not correct a finding after filing it (see
  [Assurance Forge issues](#assurance-forge-issues)). Three slips the reviewers reported are
  still in the saved text:
  - F37, F42, F43 and F44 give the deny-list's file as `crates/sacm/clippy.toml`; it is
    `clippy.toml` at the repository root.
  - F78 calls the release-evidence solution "Sn15"; it is Sn11. The SACM id it gives
    (`artifact_reference_15`) is right.
  - F31 counts 27 crates in the CLI's dependency tree; the reviewer's correction was 23.
    The revised case gives its own count.

  None changes what its finding found.

## Findings by guideline

A finding can cite several guidelines, so the counts add up to 124. The description says
what the findings under each code were about; it is not the guideline's text.

| Guideline | Findings | What they said |
|---|---|---|
| AR.2 | 5 | A strategy does not state the rule that gives its sub-goals |
| AR.5 | 2 | The scope shifts between a node and what it supports, without saying so |
| AR.6 | 2 | A claim lacks context it needs: what it excludes, or what its key term means |
| CL.2 | 6 | One claim joins several properties that need different evidence |
| CL.4 | 6 | A term can be read in more than one way |
| CL.5 | 10 | A qualifier has no bound: "adequately", "every", "few", "common" |
| CL.6 | 1 | A claim chains two steps that need different support |
| EV.1 | 1 | Part of a claim has no evidence under it |
| EV.3 | 1 | A claim is about a document, not about a property of libSACM |
| EV.4 | 7 | A citation is imprecise: a whole file or directory, the wrong row, or a file the text names but the location omits |
| EV.5 | 2 | A solution states a result that the cited artifact does not record |
| EV.6 | 9 | A solution does not say what its evidence shows, why it bears on the claim, or what it leaves out |
| EV.7 | 3 | An evidence reference gives no revision or date |
| EV.8 | 21 | An evidence location is live content on a moving branch (`blob/main`) |
| EV.9 | 1 | A source is cited for something it does not say |
| LF.2 | 4 | The evidence shows a different property from the one claimed |
| LF.3 | 3 | "Nothing found" is treated as "cannot happen" |
| LF.5 | 11 | The claim is broader than the sample its evidence covers |
| RD.2 | 6 | A claim is worded as an absolute that its evidence cannot give |
| RD.3 | 8 | A limit the repository records is not shown where the claim is read |
| SU.1 | 10 | A plausible doubt is neither raised nor answered |
| SU.2 | 4 | A claim depends on a condition that no assumption states |
| SU.10 | 1 | One assumption bundles independent parties |

By node: 43 findings on goals, 29 on solutions, 7 on strategies, 2 on the assumption and
1 on a context. By pass, for the goals: 15 wording, 14 sufficiency, 10 reasoning and
4 structure. Seven nodes drew no finding: C2, C3, C4, C5, G4, G14 and G17.

## Findings that found a gap outside the case

Nine findings showed that the library, the CLI, CI or the docs did less than the case
claimed. Each was confirmed by reading the code and is fixed, not argued away.

| Finding | Node | Gap | Row |
|---|---|---|---|
| F41 | G7 | The `Display` of `ElementId`, `Href` and `ArgumentValue` writes the value unchanged, so a deserialized id holding a control or bidi character is shown raw; nothing said so | LIB-SEC-026 |
| F75 | G19 | `sacm roundtrip` prints a line per `compare::Difference`. Its `Display` did escape document text, but no test held that | LIB-SEC-026 |
| F43 | Sn14 | The no-I/O deny-list named the TCP and UDP types but not the Unix domain socket types. The library used none | LIB-SEC-025 |
| F48 | G13 | The published `test-support` feature makes public three functions that change a document outside `edit::apply`, and neither the docs nor the threat model said it is outside the security claim | LIB-DOC-020 |
| F76 | G20 | The advisory checks cover the repository's `Cargo.lock`, but the READMEs gave the install command for `sacm-cli` without `--locked`, so `cargo install` resolved the dependencies afresh | LIB-DOC-020 |
| F77 | G20 | A crate that depends on `sacm` resolves its own dependency versions; nothing told its author to check them | LIB-DOC-020 |
| F51 | G8 | The CLI printed operating-system error text as given, unescaped. The finding also showed three of G8's four properties worded wider than the code; those are answered in the case | LIB-CLI-011 |
| F64 | G16 | The fuzz smoke run was advisory: a pull request could merge while it found a crash | LIB-QA-040 |
| F80 | G21 | CodeQL modelled only remote sources. The library has none, and the CLI's arguments and files are local sources, so the analysis barely reached the parsing code | LIB-QA-041 |

The [2026-12-10 security review](review-2026-12-10.md) found two of these on its own: its
C4 is F75, and its C5 is F43.

### Dispositions

Slice 0125 (PR #173, merged 2026-12-10) holds every fix. The
[verification record](../verification/0125-af-review-fixes.md) holds the evidence.

| Finding | Disposition | Row | Slice |
|---|---|---|---|
| F41 | Documented, not changed: the rustdoc of the three `Display`s says the value is written unchanged and must be escaped before it is shown | LIB-SEC-026 | 0125, verified |
| F75 | Fix: a test builds every `Difference` variant from hostile text and checks its `Display` is escaped | LIB-SEC-026 | 0125, verified |
| F43 | Fix: the deny-list names the Unix socket types and the symlink functions | LIB-SEC-025 | 0125, verified |
| F48 | Documented: the feature's comment, the crate docs and the threat model say `test-support` skips `edit`'s checks, is for sacm's own tests, and is outside the security claim | LIB-DOC-020 | 0125, verified |
| F76 | Fix: every install command for `sacm-cli` in the docs passes `--locked`, and a test holds it | LIB-DOC-020 | 0125, verified |
| F77 | Documented: the threat model says a dependent crate resolves its own versions and should run cargo-deny or cargo-audit itself | LIB-DOC-020 | 0125, verified |
| F51 | Fix: `sacm` escapes operating-system error text as it escapes file names | LIB-CLI-011 | 0125, verified |
| F64 | Fix: `fuzz (smoke)` is a required check on `main` (ADR 0046 amendment 1) | LIB-QA-040 | 0125, verified |
| F80 | Fix: CodeQL runs with the `local` threat model as well as `remote` | LIB-QA-041 | 0125, verified |

## Findings about the argument

The other 73 findings say the argument claimed more than it showed, or did not show where
its evidence was. Each is counted once below, under its main point.

| Theme | Count | Findings | Examples |
|---|---|---|---|
| A claim is unbounded, absolute, or several claims in one | 14 | F3, F6, F15, F18, F21, F31, F37, F39, F49, F61, F63, F70, F73, F79 | "Adequately secure" in G1 had no bound (F3). G6 packed five properties (F15). "A crate on crates.io" read as every version, but 0.1.0 to 0.5.2 were published by hand (F61) |
| Context or scope is missing or wrong | 4 | F4, F7, F8, F19 | G1 did not say what is out of scope (F4). C1 spoke of JSON documents, which libSACM does not have (F7). G10's "strict unless asked" is false for `sacm roundtrip` and `convert` (F19) |
| A recorded limit is not shown at the claim | 5 | F5, F9, F40, F71, F74 | The only security review was of 0.5.3, and the case claimed 0.7 (F5). Values returned as text are the caller's to escape (F40, F74) |
| A strategy's rule or completeness is not argued | 7 | F1, F2, F12, F13, F14, F53, F54 | S2 argued over "each trust boundary the threat model names", and the threat model named none (F1). How code reaches `main` was not argued (F2). S3 took five of Saltzer and Schroeder's eight principles without a reason (F13). S4 named no weakness catalogue (F53) |
| An assumption is unstated or bundled | 4 | F10, F11, F59, F62 | A1 put four trusted parties under one "behave as documented" (F11). Memory safety rests on `memchr`'s unsafe code (F59). The release approval rests on a repository setting no evidence cited (F62) |
| The evidence does not cover the claim | 13 | F16, F17, F20, F22, F25, F26, F32, F38, F50, F52, F65, F72, F78 | "Cannot panic" rested on tests that found no panic (F17, F65). Nothing under G11 showed "few dependencies" (F32). Nothing showed the CLI opens only the paths it is given (F52) |
| A solution does not say what it shows, or cites it loosely | 15 | F28, F29, F30, F33, F34, F35, F42, F47, F55, F58, F60, F66, F68, F69, F81 | Sn5 said every not-well-formed case is refused; the test runs 1,017 and excludes 484 by name (F33). The wasm32 build shows portability, not the absence of I/O (F42). The release checks read the workflow's text, not a run (F68) |
| The evidence location is on a moving branch, and nothing more | 11 | F23, F24, F27, F36, F44, F45, F46, F56, F57, F67, F82 | Every solution pointed at `blob/main`, while the case claimed release 0.7; the threat model had already changed since the tag (F23) |

The last theme is wider than its row: 21 findings in all cite EV.8, one for each of the
case's 21 solutions. Ten of them also say something else and are counted there.

## How the revised case answers them

The revision proposed in answer to R1 is filed in Assurance Forge as five chained
proposals, P6 to P10, each built on the one before. The maintainer accepted them on
2026-12-10, and two more after them: P15, for points listed under "Not yet answered", and
P18, which shortened every node to the level of the argument and left the detail to the
work products the Solutions link. Alongside, the threat model gained a
[Trust boundaries](../threat-model.md#trust-boundaries) section that names six boundaries
(commit `c08dfef`), which answers F1, F2 and F8 at their source.

| Proposal | What it changes | Findings it answers |
|---|---|---|
| P6, the top level | G1 claims libSACM at commit `c08dfef` meets the security requirements in C2 for the use in C1, within a new out-of-scope context C6. C1 matches what libSACM reads. C4 lists every limit of the support, this review included. A1 is split into four assumptions, one per trusted party: the toolchain, the dependencies on the input path, the calling application, and GitHub, crates.io and Sigstore with the settings read. S1 gains a justification and two new goals, for the residual risk and for the response to a vulnerability found after a release | F3, F4, F5, F7, F10, F11, F12, F59, F62 |
| P7, the threat model and trust boundaries | G2 claims the threats are identified and says how they were found; Sn2 cites both security reviews. G3 gets a context that defines a trust boundary, and S2 argues over the six the threat model names, with new goals for references to other files, JSON records and code reaching `main`. G6, G7, G8 and G9 are bounded to what their evidence shows; G7 is split; the solutions name the rows they were missing and the fixes of slice 0125 | F1, F2, F6, F8, F9, F15, F16, F17, F21, F22, F25, F26, F34, F39, F40, F41, F47, F51, F52, F55, F61, F68, F69 |
| P8, the design principles | S3 names all eight principles; a justification says how the three without a goal are met. G10 matches ADR 0022 amendment 3 and states the CLI's tolerant default. G11 gives dependency counts instead of "few". G12 and Sn14 claim the library's own code only, cite the deny-list without the wasm32 build, and add the CLI. G13 names the public ways to change a document, with `test-support` off. Sn18 names its files | F13, F14, F18, F19, F20, F28, F31, F32, F35, F37, F38, F42, F43, F48, F58 |
| P9, the implementation weaknesses | S4 argues over the CWE Top 25 (2024); a justification names the classes that cannot apply. Integer overflow gets a goal; deserialization, references to other files and the CLI's files are joined from the trust-boundary argument. G15 and G19 rest on the dependency and caller assumptions. G16, G18 and G19 are reworded to their evidence. G20 names the lockfiles and `--locked`. G21 and Sn21 name the local threat model and the code-scanning ruleset | F49, F50, F53, F54, F63, F64, F65, F66, F70, F71, F72, F73, F74, F75, F76, F77, F78, F79, F80, F81 |
| P10, the evidence locations | Every solution's location is a GitHub link at commit `c08dfefbae1c558cf0018adfb02f065ac34c2e89`, so the cited evidence cannot change under the case | The 21 EV.8 findings; alone for F23, F24, F27, F36, F44, F45, F46, F56, F57, F67, F82, and with another proposal for F29, F30, F33, F34, F47, F55, F58, F60, F68, F69 |

P6 and P7 list their findings in their own text. For P8 and P9, which describe their
changes by node, the findings are matched here to the nodes they change. F26 is also
answered outside the case: the 2026-12-10 security review covers the changes from 0.5.3 to
0.7.0 that the first review had not seen.

### Not yet answered

Points where P6 to P10 did not do what the finding asked. Each now has its answer, from the
later proposals, from review R2 or from the fixes R2 led to. "No longer applies" is the R2
reviewer's mark, with its reason in the saved review.

| Findings | Open after P6 to P10 | What answered it |
|---|---|---|
| F33 | Sn5 still said every not-well-formed case is refused | Sn5 names only its work product. A test pins the 1,017 selected cases and the 484 excluded by name, and [evidence.md](evidence.md#xml-conformance) lists them. R2: no longer applies |
| F30, and the fuzzing part of F16 and F64 | Sn4 gave no run lengths, no input-size cap and no dated run | `fuzz/README.md` gives the run lengths and caps, and [evidence.md](evidence.md#fuzzing) adds the dated weekly run. R2: no longer applies |
| F63, F65 | G16 said input "cannot" make the library panic | G16 says panics are guarded against: lints deny the main panicking constructs and fuzzing searches for the rest. R2: F65 no longer applies; F63 cited again, and answered by that wording (P19) |
| F6, F15, F18, F37 | G3, G6, G10 and G12 each joined several properties | R2: F6, F15 and F18 no longer apply (G3 is bounded by C8 and S2, G6 was narrowed to reading, G10 to the library's defaults). F37 cited again: P19 splits G12 into G31, G8 and G32 |
| F14 | S3 did not quote each principle beside its reading | Each goal under S3 opens with its principle and gives the reading, as in "Fail-safe defaults: ...". R2: no longer applies |
| F22 | No trigger for a new review | Set: before each minor release and for each new public input path (`docs/threat-model.md`, `docs/releasing.md`). R2 found the rule missing at the commit the case then cited (F83); the case now cites `1f839f9`, which holds it |
| F32 | No Solution held G11's dependency counts | Sn35 links [evidence.md](evidence.md#dependency-trees), which holds the counts and the command that gives them. Still open: no check fails when a dependency is added |
| F61 | The by-hand publishing path was not mentioned | G9 is bounded to the releases 0.5.3 to 0.7.1, and publishing by hand is refused while *Trusted Publishing only* is on ([evidence.md](evidence.md#releases), A4). R2: no longer applies |
| F66 | Sn20 did not cite the CI job that enforces the lints | R2 cited it again. Sn20 is now "Panic lints and their CI check", and [evidence.md](evidence.md#panic-lints) names the `clippy` job, a required check |
| F78 | Sn13 gave the wrong row for the daily scan; Sn11 was not under G20 | Sn23 names the daily scan (LIB-QA-032) and Sn11 supports G20. R2: no longer applies |
| F28, F29, F44, F60, F67 | One link per Solution, where the finding asked for more | R2: F28, F44, F60 and F67 no longer apply, since each link reached the file that holds the evidence. F29 cited again: each Solution now links its section of [evidence.md](evidence.md), which lists every file and test |

## Settings read as evidence

Some findings rest on repository state that no file holds. This is what the review read or
relied on, and what the fixes changed.

| Setting | At R1 | After the fixes |
|---|---|---|
| Required checks on `main` | F2 relied on the threat model's statement: a pull request, 16 required checks, no approving review. F82 found the setting captured nowhere the case cites | 17 required checks, `fuzz (smoke)` added (LIB-QA-040, ADR 0046 amendment 1); read through the API on 2026-12-10 |
| Approving review | None required: one maintainer (F2, F5) | Unchanged, by decision |
| `release` environment | F62 found the required-reviewer rule cited by no evidence. F69 read the approvals of run 48301559662 through the API: the maintainer approved the `release` environment | Recorded with its date |
| Repository visibility | Public, read by F58 | Unchanged |
| CodeQL | `codeql.yml` set no threat model, so only remote sources were modelled (F50, F80, F81). F81 found no record of whether an alert blocks a merge | The `local` threat model is set (LIB-QA-041). A code-scanning ruleset on `main` blocks a merge on an alert of high severity or error level |
| Fuzzing | The smoke run and the weekly run were advisory; weekly run 47606473202 (2026-12-06) had passed (F30, F64) | The smoke run is required; the weekly run stays a report |

The dated readings are in the 2026-12-10 security review, under
[Settings checked](review-2026-12-10.md#settings-checked).

## What review R1 shows

- **It found real faults.** Nine of 82 findings led to a change outside the case: three in
  code or its tests (F41, F51, F75), three in CI and lint configuration (F43, F64, F80) and
  three in the docs (F48, F76, F77). An independent code review found two of the nine again.
- **It found them by testing claims.** Each gap came from asking whether a claim's evidence
  covers the claim: "everything libSACM displays" against four tested types (F41), "no
  network" against an enumerated list (F43), "fuzzed" against an advisory job (F64).
- **Most findings are about the argument.** 73 of 82 changed only the case. They made it
  narrower and more exact; they did not show the library less secure than its threat model
  says.

## Review R2, 2026-12-11

The second review, of the case as revised after R1. It gave **37 new findings**, F83 to
F119, and cited 12 of R1's findings again. All 49 are answered: by a change to the case, to
a work product or to the repository, or by a reason in this record. Three of the new
findings showed a statement of the case to be false as written (F93, F109, F119), and one
of those led to a change in CI (F119, LIB-QA-044).

### What was reviewed, and how

- **What.** The whole case (request R2, scope: case): 76 nodes, every pass. It was the case
  after proposal P18, short by design: a node states its claim in a line, and each Solution
  links one work product at commit `c08dfef`.
- **Who.** Five AI reviewer agents (Claude Code) in parallel, one per branch of the
  argument, under the maintainer's direction. Guidelines as for R1: SCCG 0.11.0.
- **R1's findings.** Each of the 82 was read again against the revised case. 70 were marked
  "no longer applies", each with a reason, for the maintainer to resolve in Assurance
  Forge. 12 still applied and were cited again: F12, F19, F29, F31, F37, F39, F41, F51, F52,
  F63, F66 and F69.
- **New findings.** 37, on 33 nodes: 18 on goals, 6 on Solutions, 5 on contexts, 3 on
  strategies, 3 on justifications and 2 on assumptions. The guidelines cited most were CL.5
  (6 findings), LF.5 (5), and EV.4, EV.6 and RD.3 (4 each).
- **Nothing found.** 61 passes on 35 nodes were marked as having found nothing.
- **Limits.** As for R1: AI agents wrote the case and AI agents reviewed it, and no
  independent human has reviewed the case or the code. The verdicts below are a planner
  agent's. In the saved review all 119 findings are still open: the
  maintainer resolves them in Assurance Forge. The case as now revised has not been reviewed
  again; that is the next request.

### The new findings

"Real" means the planner confirmed the finding in the repository. The disposition says what
changed: the **case** (proposal P19), a **work product** (a section of
[evidence.md](evidence.md), the evidence index), the **repository** (under a matrix row,
with a failing test first), or nothing, with the reason given in this **record**.

| Finding | Node | What it found | Verdict | Disposition |
|---|---|---|---|---|
| F83 | G2 | The rule for reviewing the threat model again was not in the files at `c08dfef`, the commit the case cited | Real at `c08dfef` | Case: G1 and every link cite `1f839f9`, where `docs/threat-model.md` and `docs/releasing.md` hold the rule |
| F84 | C7 | C7 said the threats were "derived from" OWASP guidance; the threat model is older than the OWASP mapping and did not say how its threats were found | Real | Repository: the threat model states its method (LIB-SEC-031). Case: C7 reworded to match |
| F85 | G3 | Nothing under G3 showed that the trust boundaries are identified | Real | Case: new context C10 on S2 names the threat model's "Trust boundaries" section |
| F86 | S2 | S2 argued over six boundaries and had seven goals; G7 matched no boundary | Real | Case: G7 removed; its bounded claim is G19 |
| F87 | G9 | "Every release from 0.5.3 on" had no upper end, and 0.7.1 was already out | Real | Case: G9 claims the releases 0.5.3 to 0.7.1 |
| F88 | G9 | The evidence covered one release of three | Real | Work product: [Releases](evidence.md#releases) gives the run, approval, signed tag and published bytes of each of the four releases |
| F89 | C1 | The intended use named SACM files only, while G25 argues JSON input | Real | Case: C1 adds JSON edit records |
| F90 | G24 | "Kept as text" was tested for XInclude only, not for `href` or `schemaLocation` | Real | Work product: [References](evidence.md#references) lists the tests for all three. Case: Sn25 is "Reference handling tests" |
| F91 | C2 | The "security requirements" were not defined, nor was the standing of the five OWASP gaps | Real | Case: C2 defines them as the defences and controls the threat model lists; the gaps are accepted risk (G22) |
| F92 | G25 | Nothing cited showed that JSON cannot create a document | Real | Work product: [Serde records](evidence.md#serde-records) names the compile-fail checks on `Document` and `Preview`. Case: Sn8 renamed |
| F93 | J2 | "The library shares no mutable state" was false: a process-wide revision counter exists | Real | Repository: the threat model lists the shared state (LIB-SEC-031). Work product: [Shared state](evidence.md#shared-state). Case: J2 says "no document state", with new context C12 |
| F94 | C4 | The code after `3125817` was verified but not security-reviewed, and C4 did not say so | Real | Case: C4 says so. Record: no review was due, since 0.7.1 is a patch release and no input path was added |
| F95 | A2 | A2 did not say which dependencies it trusts, what "sound" means or why the trust is reasonable | Real | Repository: the threat model names the dependencies on the input path (LIB-SEC-031). Case: A2 reworded |
| F96 | A3 | A3 joined two duties of the calling application | Real | Case: A3 keeps escaping; new A5 holds the dependency duty, on G1 and G20 |
| F97 | G26 | G26 was undated though the rule dates from 2026-12-09, and a merged commit is not itself checked | Real | Case: G26 opens "Since 2026-12-09". Work product: [Repository settings](evidence.md#repository-settings). The unchecked merge commit is an accepted risk |
| F98 | G6 | Sn6 shows the cost of validation and edits, which G6 did not claim | Real | Case: G6 is split into G29 (bounded reading) and G28; Sn6 supports G18 only |
| F99 | S1 | The threat model requires that no document is changed silently on load or save; no goal argued it | Real | Case: new G28 and Sn36, and context C11 for coverage. Repository: the threat model cites the rows behind the rule (LIB-SEC-031). Work product: [Preservation](evidence.md#preservation), [Coverage](evidence.md#coverage) |
| F100 | J1 | J1's "the code as it is" did not match the goals it justified | Real | Case: J1 reworded |
| F101 | G22 | "The residual risk is known" claims more than can be shown | Real | Case: G22 claims that the accepted risks are stated, each with its reason |
| F102 | G22 | The accepted risks were spread over four files, and the evidence held one of them | Real | Repository: one `## Residual risk` section in the threat model (LIB-SEC-031). Case: Sn22 links [Residual risk](evidence.md#residual-risk) |
| F103 | Sn22 | Sn22 promised open follow-ups its file did not hold, among them the release gate that matches checks by name | Real | As F102: the release gate is a line of both lists |
| F104 | Sn35 | Sn35 linked `Cargo.lock`, 72 packages, which cannot show a small dependency tree | Real | Work product: [Dependency trees](evidence.md#dependency-trees) |
| F105 | Sn6 | Sn6's one file held the validation tests, not the edit cost tests | Real | Work product: [Validation and edit cost](evidence.md#validation-and-edit-cost) |
| F106 | Sn24 | Sn24 linked a directory of 170 files | Real | Work product: [Read budget and time](evidence.md#read-budget-and-time). Case: Sn24 renamed |
| F107 | G23 | "Handled" had no bound | Real | Case: G23 says "handled as the security policy sets out" |
| F108 | G23 | Nothing showed the private report path is open, that older versions get no fixes, or that the policy has been followed | Real | Work product: [Vulnerability response](evidence.md#vulnerability-response) holds the setting, read 2026-12-11, and the one advisory handled. The latest-minor rule is a stated risk |
| F109 | G12 | "CI tokens are read-only" was false: jobs in three workflows have write scopes | Real | Case: new G32 says read-only by default. Work product: [Workflow permissions](evidence.md#workflow-permissions) lists each write scope and why. No test checks that list |
| F110 | S4 | Nothing recorded how the goals follow from the CWE Top 25, and four goals are not on that list | Real | Work product: [CWE Top 25](evidence.md#cwe-top-25), one line per entry. Case: S4 reworded |
| F111 | C5 | C5 named the OWASP mapping, not the catalogue S4 argues over, and had no link | Real | Case: C5 names the CWE Top 25 section of the evidence index |
| F112 | J3 | J3 dropped entries without naming them; CWE-22, CWE-200 and CWE-269 were not placed | Real | Case: J3 reworded. Work product: the CWE Top 25 table places each |
| F113 | G14 | "Security does not rest on secrecy" is false for signing keys and tokens | Real | Case: G14 says security rests on keys and credentials, not on a secret design |
| F114 | G17 | G17's one Solution linked `limits.rs`, which has no DOCTYPE or entity test | Real | Work product: [Input refusal and read limits](evidence.md#input-refusal-and-read-limits) names the LIB-SEC-001 tests in `xmi_read.rs` |
| F115 | G19 | The test of operating-system error text is in `os_errors.rs`, which no node reached | Real | Work product: [CLI hardening](evidence.md#cli-hardening). Case: Sn9 renamed |
| F116 | Sn23 | Sn23 linked the policy, not the workflow that runs the daily scan | Real | Work product: Vulnerability response names `advisories.yml` |
| F117 | G27 | Release builds wrap on overflow, and fuzz inputs stay far below the read limits; neither was stated | Real | Repository: stated as residual risk in the threat model (LIB-SEC-031). Work product: [Overflow checks](evidence.md#overflow-checks). Record: `[profile.release]` is not changed, since it does not reach an application that depends on `sacm` |
| F118 | G27 | Sn3 tests the read limits, not overflow | Real | Case: Sn3 no longer supports G27 |
| F119 | Sn28 | The linked workflow set no overflow checks, and its weekly property-test job ran in release mode, where an overflow wraps | Real | Repository: overflow checks in that job and in every fuzz run, with a test (LIB-QA-044). Case: Sn28 renamed |

F90 has no entry in the planner's list; it was fixed with the others.

### The R1 findings cited again

| Finding | Node | What still applied | Verdict | Disposition |
|---|---|---|---|---|
| F12 | S1 | Nothing said why S1's goals together are enough for G1 | Partly real: G22 and G23 had been added | Case: J1 reworded, new context C11. Work product: Coverage maps each threat-model requirement to its goal |
| F19 | G10 | The CLI's tolerant defaults were unstated | Partly real: G10 already named the library | Case: G10 adds that the CLI writes only output a strict reload confirms. Work product: [Load and save modes](evidence.md#load-and-save-modes) |
| F29 | Sn3 | Sn3 linked `limits.rs` only; the tests of two of its three rows are in `xmi_read.rs` | Real | Work product: Input refusal and read limits. Record: the link is pinned to the case's commit, not to tag v0.7.0, because G1 argues the commit |
| F31 | G11 | "Few dependencies" had no number, and "from crates.io only" is a different property | Real | Case: G11 reworded; Sn13 no longer supports it. Work product: Dependency trees gives the counts |
| F37 | G12 | G12 joined the library's access and the CI tokens | Real | Case: G12 is supported by G31 (library), G8 (CLI) and G32 (CI) |
| F39 | G7 | G7 joined two properties, and "what the library displays" had no bound | Real | Case: G7 removed; G19 names the types that are escaped |
| F41 | G7 | G7 claimed more than the four tested types | Partly real: the displays that write a value unchanged were documented and tested after R1 (LIB-SEC-026) | Case: as F39. Work product: [Display escaping](evidence.md#display-escaping) lists the escaped types and those left to the caller |
| F51 | G8 | G8 was wider than the code: a temporary file, links, and outputs written in place | Real | Case: G8 reworded. Work product: [CLI file handling](evidence.md#cli-file-handling). The in-place writes and a leftover temporary file are accepted risks |
| F52 | G8 | Nothing showed that `sacm` opens only the paths it is given | Real | Case: Sn26 is "Review of the CLI's file handling". Work product: CLI file handling, a dated reading of `main.rs`; no test can show it |
| F63 | G16 | "Cannot panic" was absolute | Real | Case: G16 says panics are guarded against |
| F66 | Sn20 | The lints' limits and the CI job that enforces them were not cited | Real | Work product: [Panic lints](evidence.md#panic-lints). Case: Sn20 renamed |
| F69 | Sn11 | The record Sn11 cited did not hold the approval, the trusted publishing or the comparison of the published files | Partly real: the facts were true but unrecorded | Work product: Releases records them, read 2026-12-11 |

### How the findings were worked

The reviewers did not only read the nodes. For each Solution they opened the linked file at
the pinned commit and asked whether it shows what the goal above it claims. Where it did
not, they filed a finding with the file, the line and a repair.

A planner agent then confirmed each open finding in the repository and sorted it into one
of four kinds:

| Kind | What changes | Example |
|---|---|---|
| Case | A node's text, or the argument's structure | F87: G9 names its last release |
| Work product | A section of the evidence index | F105: the section lists the edit cost tests |
| Repository | A file outside `docs/security/`, under a matrix row, with a failing test first | F119: overflow checks in CI |
| Record | Nothing; this page gives the reason | F29: why the link names a commit, not a tag |

Many findings needed two kinds, as the tables above show. The fixes landed in this order,
all on 2026-12-11:

| Commit | What |
|---|---|
| `e7dff80` | The rows LIB-SEC-031, LIB-QA-044 and LIB-DOC-026, their failing tests, and the evidence index |
| `744931a` | The fixes: the threat model, and overflow checks in CI |
| `1f839f9` | The evidence index brought up to date. The case cites this commit |
| `af2cc16` | The case, revised once by proposal P19 (111 changes), which the maintainer accepted |

The revised case has 84 nodes: 30 goals, 30 Solutions, 12 contexts, 5 assumptions,
4 strategies and 3 justifications. It stays at the level of the argument; the detail is in
the work products.

Three examples follow.

#### A false claim, found in its own evidence (F119, LIB-QA-044)

- **Claim.** G27 said an integer overflow on input fails tests and fuzzing.
- **Check.** The reviewer opened Sn28's link, `.github/workflows/fuzz.yml`. The file set no
  overflow checks. Its weekly `properties` job ran `cargo test --release`, and a release
  build wraps on overflow without a word. So the claim was false for that build.
- **Fix.** `744931a` sets `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: "true"` in that job and
  adds `--debug-assertions` to every `cargo fuzz run`, in CI and in `fuzz/README.md`.
- **Test.** `lib_qa_044_every_test_and_fuzz_build_checks_overflow` reports any test or fuzz
  build without the checks; `lib_qa_044_the_check_reports_each_build_without_overflow_checks`
  shows it would.
- **What stays.** Release builds still wrap (F117). The maintainer accepted that; it is in
  the threat model's "Residual risk".

#### What the threat model did not say (F84, F93, F95, F99, F102, LIB-SEC-031)

Five findings traced a weakness of the case to the threat model, the work product under it.

| Finding | The reviewer found | The threat model now |
|---|---|---|
| F84 | It did not say how its threats were found | States its method: a first analysis, then the security reviews, checked against OWASP guidance |
| F93 | J2 said the library shares no mutable state; `crates/sacm/src/model/revision.rs` has a process-wide `static NEXT: AtomicU64` | Lists the shared state and what it holds |
| F95 | A2 trusted dependencies it did not name | Names them: `roxmltree` with `memchr`, `serde`, and `clap` in the CLI |
| F99 | It requires that no document is changed silently on load or save; no goal argued that | Cites the rows behind the rule; the case gained G28 |
| F102 | The accepted risks were spread over four files | Has one `## Residual risk` section, which also takes in F103, F108 and F117 |

The threat model changed in `744931a`, held by the test
`lib_sec_031_the_threat_model_says_how_threats_were_found_and_what_risk_remains`. The case
gained G28 and context C12 in `af2cc16`.

#### One link, the wrong file (ten findings, LIB-SEC-024)

- **Pattern.** Ten findings had one shape: a Solution's single link reached the wrong file,
  or too little of the evidence. They are F29, F90, F92, F103, F104, F105, F106, F114, F115
  and F116. Sn3 linked `limits.rs`, while the DOCTYPE and entity tests G17 rests on are in
  `xmi_read.rs` (F29, F114). Sn24 linked a directory of 170 files (F106).
- **Cause.** Once the nodes were short, nothing named the exact tests.
- **Fix.** [evidence.md](evidence.md), the evidence index: one section per Solution, with
  its tests, rows and dated facts. Each of the 30 Solutions links its own section at
  `1f839f9` (`e7dff80`, `1f839f9`, `af2cc16`).
- **Test.** `lib_sec_024_each_solution_links_one_evidence_section` fails if a Solution links
  anything else.
- **Limit.** Assurance Forge lets only a Solution carry a link. The contexts C5, C10, C11
  and C12 name their section in their text.

#### Not done

The planner proposed two more checks, and the lead left them out as out of proportion:

- a test that lists the library's process-wide state (F93);
- a test that lists the jobs with a write scope (F109).

Both lists are dated readings in the evidence index, and the index says no test checks
them.

### Residual risks accepted

On 2026-12-11 the maintainer accepted five risks the findings brought out. Each is in the
threat model's [Residual risk](../threat-model.md#residual-risk) section with its reason.

| Risk | Findings |
|---|---|
| A merged commit is not itself checked before it lands on `main` | F97 |
| `sacm` writes in place when the output is not a regular file | F51 |
| A killed `sacm` can leave a `.sacm-*.tmp` file | F51 |
| The revision counter is shared by the whole process | F93 |
| Release builds wrap on integer overflow | F117 |

### Settings read on 2026-12-11

| Setting | Reading | Used by |
|---|---|---|
| Private vulnerability reporting | On (GitHub API) | F108, G23 |
| Open CodeQL alerts on `main` | 243: 195 path injection, 41 unsafe deserialization, 5 log injection, 2 command-line injection. None is in the non-test code of `sacm` or `sacm-cli`. Tracked by LIB-QA-043 | G21 |
| Branch protection of `main` | 17 required checks; a branch need not be up to date to merge | F97, G26 |
| Releases 0.5.3 to 0.7.1 | For each: the run, one approval of the `release` environment, a verified tag on `main`, trusted publishing, and crates.io checksums equal to the release assets | F69, F88, G9 |
| Daily advisory scan | The runs of 2026-12-09 and 2026-12-10 succeeded | F116, G20, G23 |

The readings are in the evidence index, under
[Repository settings](evidence.md#repository-settings),
[Static analysis](evidence.md#static-analysis), [Releases](evidence.md#releases) and
[Vulnerability response](evidence.md#vulnerability-response).

### What R2 shows

- **A second review still finds faults.** After 82 findings and a revised case, R2 found
  statements that were false as written (F93, F109, F119) and a requirement no goal argued
  (F99).
- **It finds them in the evidence.** Each came from opening the linked file and reading it
  against the claim: a workflow (F109, F119), a source file (F93), the threat model (F99).
- **Assurance Forge did not catch everything.** The maintainer, not the tool, saw that the
  case had grown too detailed after R1: agents had written the work products into the
  nodes. That led to P18 and to issue #1033 below.
- **A short case needs an index.** Short nodes moved the detail out of the case, and R2
  showed that one link per Solution then pointed too loosely. The evidence index is the
  answer.

## Assurance Forge issues

Both reviews also tested Assurance Forge on a real case. Seven issues were filed on
`lasrod/assurance-forge`. The four from R1 are closed; the three filed after it were open on
2026-12-11.

| Issue | Title | From |
|---|---|---|
| [#996](https://github.com/lasrod/assurance-forge/issues/996) | Arrows to same solution makes the diagram unreadable | R1: the maintainer, reading the case's diagram |
| [#997](https://github.com/lasrod/assurance-forge/issues/997) | MCP review: a reviewer cannot correct or withdraw a finding it filed in the review under way | R1: the slips listed under "Method and limits" |
| [#998](https://github.com/lasrod/assurance-forge/issues/998) | SCCG pre-check: flag evidence locations on a moving branch (blob/main) instead of a tag or commit | R1: the 21 near-identical EV.8 findings, which a check could raise before review |
| [#999](https://github.com/lasrod/assurance-forge/issues/999) | propose: building a subtree in one proposal needs a preview per level to learn the new ids | R1: building the case and its revision through proposals |
| [#1033](https://github.com/lasrod/assurance-forge/issues/1033) | Agents write the work products into the case: add authoring guidance and a check against over-detail | After R1: the maintainer found the revised case too detailed |
| [#1040](https://github.com/lasrod/assurance-forge/issues/1040) | Review packets of context nodes omit their prior findings (no CHANGE_HISTORY) | R2: reviewing the contexts |
| [#1045](https://github.com/lasrod/assurance-forge/issues/1045) | Agents over MCP need the user to save after every accept: save on accept, or a per-session agent save | R2: the maintainer saved the case and the review by hand after each accepted proposal |

Also seen in R2, with no issue filed:

- A finding filed by one reviewer removed the nothing-found mark another reviewer, working
  in parallel, had set on the same pass.
- Only a Solution can carry a link, so a context names its work product in its text.
