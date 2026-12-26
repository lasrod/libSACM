# Threat model

libSACM reads assurance cases that other people wrote. It treats every input as hostile, has
no `unsafe` code and does no I/O of its own. From the release after 0.5.2, it is released
from signed tags by a CI workflow that the maintainer approves for each release. This page
lists what it trusts, how it defends itself, and what it leaves to you.

The model is reviewed again before each minor release and whenever a new public input path is
added ([releasing.md](releasing.md), Steps); the reviews are kept in
[docs/security/](security/). The [26 December review](security/review-2026-12-26.md)
covers the changes through `b779821`. Check later changes against the release candidate.

Its threats were found by a first analysis of what the library reads and does, then tested
by the security reviews in [docs/security/](security/), which checked them against the
OWASP guidance in [docs/security/owasp.md](security/owasp.md).

## What libSACM trusts

| Trusted | Because |
|---|---|
| The Rust toolchain and standard library | Everything is built with them |
| Its dependencies, at the versions in `Cargo.lock` | Few, and policed by cargo-deny (LIB-QA-003) |
| Its dependencies on the input path: `roxmltree`, with `memchr`, which it uses; `serde`, with the `serde` feature; `clap`, in the CLI | Trusted, not linted; their advisories are scanned on each pull request and daily (LIB-QA-003, LIB-QA-032) |
| The application that calls it | It chooses the input, the options and what to do with the result |
| GitHub, crates.io and Sigstore | They host the code, the releases and their provenance |

## What it does not trust

- **Input.** Every byte given to `xmi::read`, in both modes, and every JSON value given to
  the `serde` implementations.
- **Content.** Names, ids, references, preserved content and XMI metadata in a document.
- **Files the CLI is given.** `sacm` reads and writes only the paths on its command line,
  and a temporary file beside an output it replaces.

## Trust boundaries

Six places where something crosses into libSACM or into a release, and what holds each:

- **Input bytes.** Untrusted: every byte a caller gives `xmi::read`. The DOCTYPE refusal,
  malformed-input checks and read limits hold it (LIB-SEC-001 to LIB-SEC-003, LIB-SEC-007,
  LIB-SEC-011, LIB-SEC-022, LIB-SEC-023, LIB-SEC-027, LIB-SEC-033 to LIB-SEC-035, LIB-SEC-040).
  Validating and editing it stay bounded (LIB-SEC-012, LIB-SEC-028, LIB-SEC-029).
- **References to other files.** Untrusted: an `href`, a `schemaLocation` or an XInclude
  element in a document names another file. The name is kept as text and never fetched; the
  library opens nothing (ADR 0040, LIB-SEC-021, LIB-QA-027).
- **JSON records.** Untrusted: the operations and diagnostics an application deserializes
  with the `serde` feature. Only a closed set of record types is read, a `Document` is not
  one, and an operation's ids are checked when it is applied (LIB-API-006). `Display` of a
  record escapes control and format characters (LIB-SEC-014).
- **The CLI's files.** Untrusted: the files `sacm`'s arguments name, and the arguments
  themselves. `sacm` stops reading at the size limit, replaces an output by a rename, without
  setuid, setgid or the sticky bit, and escapes what it prints (LIB-CLI-007 to LIB-CLI-013).
- **Code reaching main.** Untrusted until checked: a change reaches `main` only through a
  pull request that passes 17 required checks, administrators included, among them CodeQL,
  zizmor and the fuzz smoke run (LIB-QA-040). A docs-only push skips the code jobs only when
  CI can tell it is one (LIB-QA-018). No approving review is required: one maintainer.
- **The release chain.** Trusted: the maintainer, who signs the `v*` tag and approves the
  `release` environment; a ruleset guards the tags. The workflow refuses a tag that is unsigned,
  off `main` or without green checks, and scans and attests what it packaged (LIB-QA-022,
  LIB-QA-033, LIB-QA-034, LIB-QA-036, LIB-QA-042). crates.io takes trusted publishing only.

## Defences against hostile input

| Threat | Defence | Row |
|---|---|---|
| External entities, entity expansion | Any DOCTYPE is refused before anything in it is resolved or expanded | LIB-SEC-001 |
| Malformed, truncated or non-UTF-8 input | Refused with SACM-XML-001; no panic, no recursion | LIB-SEC-002 |
| Memory and time exhaustion by a read | Limits: 32 MiB of input, depth 256, 1,000,000 nodes, 256 namespace bindings, 256 attributes per element, 512 bytes per namespace URI; the XML parser reserves memory in proportion to the input; what a read keeps besides the parsed tree and the SACM elements, which the size and node limits alone bound, counts against the size limit, before it is copied: each preserved element and attribute, 240 and 96 bytes and their namespace text; the namespace text of a subclass type and of the bindings a preserved element gains where it is written; and each diagnostic, 160 bytes and its arguments and affected ids, so at most 139,810 preserved elements, 349,525 preserved attributes or 209,715 diagnostics at the defaults | LIB-SEC-003, LIB-SEC-007, LIB-SEC-011, LIB-SEC-022, LIB-SEC-023, LIB-SEC-033, LIB-SEC-034, LIB-SEC-035, LIB-SEC-038, LIB-SEC-040 |
| Memory exhaustion by validation | `validate` stops at an output limit, 64 MiB by default, and says so with SACM-SEC-004; a strict write lists its schema errors under the same limit | LIB-SEC-012 |
| Time exhaustion by an edit | Setting a reference end and deleting elements take time that grows with the document and with what they change, not with their product | LIB-SEC-013 |
| Text that forges terminal or log lines | `Display` of a diagnostic or refusal escapes control and format characters | LIB-SEC-014 |
| A file larger than the size limit, or endless, given to the CLI | `sacm` stops reading one byte past the limit | LIB-CLI-007 |
| An output lost by a failed or in-place write | `sacm` writes beside the output and renames over it | LIB-CLI-008 |
| Privileges carried to a replaced output | The new file keeps the old permission bits without setuid, setgid and the sticky bit; its owner, group and access-control list are those a new file gets in its directory | LIB-CLI-012 |
| Operating-system error text that forges terminal lines | `sacm` escapes control and format characters in it, in its human and JSON output | LIB-CLI-011 |
| File names that forge terminal lines | `sacm` escapes control and format characters in the names and arguments it prints | LIB-CLI-009, LIB-CLI-013 |
| Memory exhaustion by a delete | A delete and its preview hold a holder's id once | LIB-SEC-017 |
| A panic on input | Clippy denies `unwrap`, `expect`, `panic!` and indexing in the library; each exception names its invariant | LIB-QA-026 |
| Inputs no test foresaw | Fuzzing on each pull request and weekly; crashes become regression tests | LIB-SEC-004 |
| Well-formedness the parser misses | Checked by `sacm` itself; the earlier error is reported | LIB-SEC-005, LIB-SEC-008 |
| Drift from XML 1.0 | The W3C XML Conformance Test Suite runs in CI | LIB-SEC-006 |
| A document changed silently on load or save | Conforming content is kept or refused, never dropped | D-PRESERVE, LIB-COMPAT-003, LIB-RT-002, SACM23-XMI-008 |

- **No I/O.** The library touches no file, network, process, thread, clock or environment:
  clippy denies those APIs in `sacm`'s own code (LIB-QA-017, LIB-QA-027, LIB-SEC-025).
  Its dependencies are trusted, not linted. It uses the platform only for the standard hash
  maps' random seed. Links to other documents are kept as written, never followed (ADR 0040).
- **No `unsafe`.** `unsafe_code = "forbid"` holds for the whole workspace (LIB-QA-035).
  Dependencies may use it.
- **Shared state.** The library keeps one process-wide mutable value, the revision counter
  (`crates/sacm/src/model/revision.rs`): a `static` `AtomicU64` that each new document and
  each change advances (LIB-EDIT-007). It carries no document data. The diagnostic templates
  are immutable; a thread-local walk counter exists only with the `test-support` feature.

## Supply chain

| Link | Control | Row |
|---|---|---|
| Dependencies | `roxmltree`; `serde` behind a feature; `clap` in the CLI. cargo-deny allows permissive licences and crates.io only, and denies advisories and yanked crates; a daily job checks both lockfiles, the workspace's and `fuzz/`'s; Dependabot proposes updates weekly, seven days after a release at the earliest | LIB-QA-003, LIB-QA-032 |
| New dependencies | A test holds the reviewed list of every package name in both lockfiles. It fails on a name that is not on the list and on a source other than crates.io, so a new package is a reviewed change | LIB-QA-049 |
| Your dependencies | `Cargo.lock` is not published with the library: a crate that depends on `sacm` resolves its own versions, so run cargo-deny or cargo-audit on it. Install the CLI with `cargo install sacm-cli --locked` to build it with the versions CI checked | LIB-DOC-020 |
| CI | Every action pinned to a commit SHA; a read-only token by default, not kept after checkout; no workflow expression expanded in a script; Dependabot keeps the pins fresh | LIB-QA-020, LIB-QA-031 |
| Static analysis | CodeQL (Rust, Python and the workflows, with the extended security queries, and with command-line arguments and files read as taint sources) and zizmor on the workflows, on every pull request; both are required to merge. CodeQL does not scan the test folders, `crates/*/tests` and `xtask/tests`: they are not shipped, and they run in CI with a read-only token. | LIB-QA-028, LIB-QA-029, LIB-QA-041, LIB-QA-045 |
| Release tags | Signed from the release after 0.5.2; the release workflow refuses an unsigned tag, or one not on `main`. From the release after 0.7.0 it also refuses a tag on a commit where one of `main`'s required checks has not passed. From the release after 0.7.4 only the checks of a push to `main` count, not those of a pull request, and only two may be skipped: `MSRV`, which a docs-only change skips, and `fuzz (smoke)`, which runs only on pull requests, so not on the released commit | LIB-QA-022, LIB-QA-042, LIB-QA-046 |
| Publishing | crates.io trusted publishing from `release.yml`, with one pinned toolchain, which the runner's `rustup` installs and no third-party action does, after the maintainer approves; no token stored in the repository. *Trusted Publishing only* has been on for both crates since 0.5.3 was published, so crates.io refuses an API token for them unless the maintainer turns it off to publish by hand (`docs/releasing.md`, "Without the workflow") | LIB-QA-021, LIB-QA-025, LIB-QA-034, LIB-QA-048 |
| Release contents | A CycloneDX SBOM of each crate and signed build provenance of each `.crate`, from 0.5.3; from 0.6.0, a signed attestation binding each SBOM to its `.crate`, and only what the workflow packaged is published, attested and released | LIB-QA-023, LIB-QA-033, LIB-QA-034 |
| Release scan | From 0.7.0, before anything is recorded or published, the release workflow scans each SBOM with osv-scanner, pinned by version and SHA-256, and stops on any known vulnerability. It may ignore only an advisory `deny.toml` ignores, with a reason | LIB-QA-036 |
| Posture | OpenSSF Scorecard, weekly and on each push to `main` | LIB-QA-024 |

## Verifying a release

From the first release after 0.5.2, each GitHub release carries the `.crate` files, their
SBOMs and a provenance bundle. To check that a crate on crates.io came from this
repository's release workflow and, from 0.6.0, that its SBOM is attested to it:

```sh
curl -sSfLO https://static.crates.io/crates/sacm/sacm-X.Y.Z.crate
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM --predicate-type https://cyclonedx.org/bom
```

The steps are in [releasing.md](releasing.md), step 7.

## Out of scope

- **Truth.** Validation checks SACM's structure and rules, not whether claims hold.
- **Document integrity.** libSACM neither signs nor verifies SACM files; sign or hash them
  outside it.
- **Writing.** `xmi::write` has no limit: its output grows with the document you built. A
  strict write's refusal lists schema errors within the validation limit. `sacm roundtrip`
  and `convert` exit 2 when their own output is over the read limits (LIB-CLI-010).
- **Your application.** Storage, access control, and how untrusted text is shown.
- **Caller reservations.** Reserve external ids again after reading XMI. Explicit ids can
  still use a reservation. Use `CopyElements::avoiding_reserved` to avoid keeping one
  during a copy. A new reservation invalidates older previews even if the caller's
  iterator later panics (LIB-SEC-037).
- **Values returned as text.** Ids, names, `message()`, argument values, and the names,
  attribute values and text of preserved content are returned as written; escape them
  before showing them.
- **Long values.** No single name, text or attribute value has a length limit of its own:
  in a read, the input size limit (32 MiB by default) bounds it (the maintainer,
  2026-12-08). Cap the length of the values you show or store.
- **Chosen ids and clones.** A document's id index is split by a fixed hash. Ids chosen to
  share one part make the first edit after a clone copy the whole index, as a plain copy
  would (LIB-SEC-015).
- **Hash seeds on `wasm32-unknown-unknown`.** The standard library has no random seed there,
  so chosen ids can slow id lookups; limit the input size (LIB-SEC-015).
- **The `test-support` feature.** It lets a caller change a document without `edit`'s
  checks. It is for `sacm`'s own tests only, and is outside the security claim: do not
  enable it in an application.
- **Repository tooling.** xtask, the fuzz crate and the agent hooks are not shipped. What
  xtask fetches is hash-pinned, over HTTPS, within a size and a time limit (LIB-TOOL-002,
  LIB-TOOL-025). The agent write guard confines the Write and Edit calls of the four
  project agents: not Bash, and not agent types it does not list (LIB-TOOL-003; accepted).
- **Timing and other side channels.**

## Residual risk

The risks libSACM accepts, each with its reason. The maintainer accepted those without a
source of their own on 2026-12-11; the others keep theirs.

| Risk | Reason |
|---|---|
| A pull request need not be up to date with `main` to merge, so the merged commit itself is not checked | A release is checked: from the release after 0.7.0, the workflow refuses a tag on a commit where one of `main`'s required checks has not passed in a push to `main` (LIB-QA-042, LIB-QA-046) |
| `sacm` writes in place, not beside the target, when the output is a device or a FIFO, a link to a file that does not exist, or a path it cannot examine, such as `NUL` on Windows; an interrupted write there can leave the output partly written | A rename would replace the device, FIFO or link with a regular file; a regular file is always replaced by a rename, whole or not at all (LIB-CLI-008) |
| A killed `sacm` can leave its new file, `.sacm-<process id>-<n>.tmp`, beside the output | A killed process cannot remove it; the old output is untouched, since the rename comes last (LIB-CLI-008) |
| The process-wide revision counter (see Shared state): its values show how many documents and changes the process has made | It carries no document data, and it lets a stale preview be refused (LIB-EDIT-007) |
| Release builds of the library, and `cargo install --locked sacm-cli`, wrap on integer overflow | Tests and fuzzing check overflow (LIB-QA-044); `[profile.release]` does not reach applications that depend on sacm, so it is not changed |
| Before 1.0, only the latest minor version gets security fixes | The support policy in [SECURITY.md](../SECURITY.md); a fix ships in the latest minor, and private vulnerability reporting is on (read 2026-12-11) |
| What libSACM leaves to you: the truth of claims, document integrity, your application, and escaping the text it returns | Each is in [Out of scope](#out-of-scope) |
| No length limit on a single value | The input size limit bounds it (the maintainer, 2026-12-08; [Out of scope](#out-of-scope)) |
| `xmi::write` has no limit | Its output grows with the document you built ([Out of scope](#out-of-scope), LIB-CLI-010) |
| Chosen ids slow a clone's first edit, and id lookups on `wasm32-unknown-unknown` | [Out of scope](#out-of-scope) (LIB-SEC-015) |
| The `test-support` feature skips `edit`'s checks | It is for `sacm`'s own tests only ([Out of scope](#out-of-scope)) |
| The agent write guard does not cover Bash | Repository tooling is not shipped (LIB-TOOL-003; [Out of scope](#out-of-scope)) |
| Timing and other side channels | [Out of scope](#out-of-scope) |
| No second human reviews a merge or approves a release, and there is one contributor | One maintainer (the maintainer, 2026-12-06; [OpenSSF Scorecard](#openssf-scorecard), Code-Review, Contributors and Branch-Protection) |
| No record of the GitHub Apps and OAuth apps that can reach the repository | Planned for the next review record ([owasp.md, Gaps](security/owasp.md#gaps), CICD-SEC-8) |
| Logs and alerting stay inside GitHub | One repository, and its logs are public ([owasp.md, Gaps](security/owasp.md#gaps), CICD-SEC-10) |
| Cargo runs the build scripts and procedural macros of dependencies when it builds | Few dependencies, a seven-day wait, and no token where code is built ([owasp.md, Gaps](security/owasp.md#gaps), SCVS 4.18) |

## OpenSSF Scorecard

[Latest results](https://scorecard.dev/viewer/?uri=github.com/lasrod/libSACM).
On 2026-12-08 the run on `main` at `0b83a63` scored 7.7 of 10; the first published run, on
2026-12-06, scored 6.7. The checks below 10 in the 2026-12-08 run, and why:

| Check | Score | Why |
|---|---|---|
| Code-Review | 0 | Accepted: merges follow CI and an independent verifier agent ([GOVERNANCE.md](../GOVERNANCE.md)); a second human review is not required (the maintainer, 2026-12-06) |
| Contributors | 0 | Accepted: one maintainer, and no contributing organisation |
| Branch-Protection | 3 | `main` requires a pull request (since 2026-12-09) and 17 CI checks (16 until 2026-12-10), among them CodeQL and zizmor, and a ruleset requires CodeQL results; force pushes and deletion are forbidden, but no approving review is required (as Code-Review). The Code-Review and Branch-Protection alerts are dismissed in code scanning as "won't fix", with this reason |
| Maintained | 0 | The repository was created on 2026-11-06; Scorecard scores activity only from 90 days |
| CII-Best-Practices | 5 | The OpenSSF Best Practices passing badge, since 2026-12-08 ([project 17722](https://www.bestpractices.dev/projects/17722)); Scorecard scores the silver and gold levels higher |
