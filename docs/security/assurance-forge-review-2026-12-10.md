# Assurance Forge review of the security case, 2026-12-10

The first review of libSACM's security assurance case in Assurance Forge, request R1. It
gave **82 findings** on 45 of the case's 52 nodes. Nine of them found a real gap in the
library, the CLI, CI or the docs, and each is fixed under a matrix row. The other 73 were
about the argument, and a revised case is proposed in answer. This page records what was
reviewed, the findings, and where each is fixed or answered.

The case is [`assurance.sacm`](assurance.sacm): a GSN argument held as a SACM 2.3 file, made
for the OpenSSF Best Practices silver criterion `assurance_case` (LIB-SEC-024). The saved
review is [`assurance.review.json`](assurance.review.json); finding ids (F1 to F82) and node
identifiers (G1, S2, Sn14) on this page are the ones in those two files.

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
  argument findings and wrote the answers; the maintainer has not yet accepted the revised
  case.
- **Slips in the findings.** A reviewer could not correct a finding after filing it (see
  "Assurance Forge issues"). Three slips the reviewers reported are still in the saved text:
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
proposals, P6 to P10, each built on the one before. They are open: the maintainer has not
yet accepted them. Alongside, the threat model gained a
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

Points where the revised text does not do what the finding asked, and no source gives a
reason. They are for the lead to settle: change the case, or say why it stays.

- **F33.** Sn5 still says every not-well-formed case is refused. Only its location changed.
- **F30, and the fuzzing part of F16 and F64.** Sn4's text is unchanged: it gives no run
  lengths, no input-size cap (64 KiB) and no dated run. That the smoke run was advisory is
  fixed (LIB-QA-040).
- **F63, F65.** G16 still says input "cannot" make the library panic, on lints and fuzzing.
- **F6, F15, F18, F37.** G3, G6, G10 and G12 are bounded but each still joins several
  properties; the findings proposed splitting them. Only G7 is split.
- **F14.** S3's new context says the principles are read for a library and its tool. It
  does not quote each principle beside the reading adopted, as the finding asked.
- **F22.** How the threats were found is stated. No trigger for a new review is set.
- **F32.** G11 states its counts from `cargo tree`, but no solution holds them, and no
  check fails when a dependency is added.
- **F61.** G9 is bounded to versions from 0.5.3. The by-hand publishing path in
  `docs/releasing.md` is not mentioned.
- **F66.** Sn20 names the eight lints and the one exception. It does not cite the CI
  clippy job that enforces them.
- **F78.** Sn13 still gives LIB-QA-003 for the daily run; the daily scan is LIB-QA-032,
  which G20 and its new solution do name. Sn11, the 0.7.0 release run, is not connected
  under G20.
- **F28, F29, F44, F60, F67.** Each asked for a second location or for line anchors. P10
  gives one link per solution, to its main file; other files are named in the solution's
  text. Sn19's text is unchanged.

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

## Assurance Forge issues

The review also tested Assurance Forge on a real case. Four issues were filed on
`lasrod/assurance-forge`; all are closed.

| Issue | Title | From |
|---|---|---|
| [#996](https://github.com/lasrod/assurance-forge/issues/996) | Arrows to same solution makes the diagram unreadable | The maintainer, reading the case's diagram |
| [#997](https://github.com/lasrod/assurance-forge/issues/997) | MCP review: a reviewer cannot correct or withdraw a finding it filed in the review under way | The slips listed under "Method and limits" |
| [#998](https://github.com/lasrod/assurance-forge/issues/998) | SCCG pre-check: flag evidence locations on a moving branch (blob/main) instead of a tag or commit | The 21 near-identical EV.8 findings, which a check could raise before review |
| [#999](https://github.com/lasrod/assurance-forge/issues/999) | propose: building a subtree in one proposal needs a preview per level to learn the new ids | Building the case and its revision through proposals |

## What the review shows

- **It found real faults.** Nine of 82 findings led to a change outside the case: three in
  code or its tests (F41, F51, F75), three in CI and lint configuration (F43, F64, F80) and
  three in the docs (F48, F76, F77). An independent code review found two of the nine again.
- **It found them by testing claims.** Each gap came from asking whether a claim's evidence
  covers the claim: "everything libSACM displays" against four tested types (F41), "no
  network" against an enumerated list (F43), "fuzzed" against an advisory job (F64).
- **Most findings are about the argument.** 73 of 82 changed only the case. They made it
  narrower and more exact; they did not show the library less secure than its threat model
  says.
