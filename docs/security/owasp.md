# OWASP mapping

What OWASP guidance asks of an XML parser library and its build chain, and what libSACM does
about each item. On 2026-12-09: 114 items, 84 met, 25 not applicable, 5 gaps.

| Reference | Items | Met | Not applicable | Gap |
|---|---|---|---|---|
| XML Security Cheat Sheet | 18 | 15 | 2 | 1 |
| XML External Entity Prevention Cheat Sheet | 5 | 3 | 2 | 0 |
| Top 10 CI/CD Security Risks | 10 | 7 | 0 | 3 |
| SCVS 1.0, level 1 | 36 | 31 | 4 | 1 |
| ASVS 5.0 | 45 | 28 | 17 | 0 |
| Total | 114 | 84 | 25 | 5 |

## How to read this page

- **Item.** One line of a table: a section, a risk, a control or a requirement, named as
  its source names it.
- **Met.** A control exists. The rows named hold its tests; each row's record is in
  [verification/](../verification/).
- **Not applicable.** The reason is given.
- **Gap.** Something is missing. [Gaps](#gaps) says what, how much it matters, and the plan.
- **Rows.** A row is `verified` in the [functionality matrix](../matrix/functionality-matrix.md)
  unless marked "(not yet verified)". "By review" means no test: it was read, on the date given.

## XML Security Cheat Sheet

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| Dealing with malformed XML documents: accept only well-formed documents | Met | Input that is not well-formed XML 1.0 is refused with SACM-XML-001 in both modes, by the parser and by checks after it. The W3C suite's not-well-formed cases run in CI | LIB-SEC-002, LIB-SEC-005, LIB-SEC-006, LIB-SEC-008 |
| Dealing with malformed XML documents: no recovery mode | Met | There is none. A tolerant read keeps content that is not SACM 2.3; it refuses malformed XML as a strict read does | LIB-SEC-002 |
| Dealing with malformed XML documents: malformed input that costs more than well-formed | Met | The size, depth, binding, attribute and namespace URI limits are checked before the parse and the node limit by the parser, and fuzzing fails any input that takes over 10 seconds | LIB-SEC-003, LIB-SEC-004 |
| Dealing with malformed XML documents: canonicalization and CDATA | Not applicable | libSACM signs and filters no serialized XML, and compares documents as models, not as bytes | LIB-RT-001 |
| Dealing with malformed XML documents: coercive parsing | Met | Nesting deeper than 256 is refused before the parse, and no input causes unbounded recursion | LIB-SEC-002, LIB-SEC-003 |
| Violation of XML Specification Rules | Met | Both entry points are fuzzed on each pull request and weekly; a crash becomes a regression test. Clippy denies panicking constructs in the library | LIB-SEC-004, LIB-QA-026 |
| Dealing with invalid XML documents: a strict, versioned, local schema | Met | The reader holds the SACM 2.3 metamodel: what is not SACM 2.3 where it stands is an Error in a strict read. No schema is loaded at run time, and `xsi:schemaLocation` is kept as text. CI checks every strict output against a schema generated from the OMG model | LIB-COMPAT-003, SACM23-XMI-019, LIB-TOOL-023 |
| Dealing with invalid XML documents: reject, do not repair | Met | A strict read repairs nothing. Content that is not SACM 2.3 is kept as written and reported: an Error in a strict read, which still returns the document, so the caller rejects on it. A strict write refuses it, and a refused read returns no document | LIB-COMPAT-003, SACM23-XMI-008 |
| Dealing with invalid XML documents: restrict every value; type by meaning | Met | Enumerations, booleans and references are typed by the metamodel and checked. Names, text and dates are free text in SACM 2.3: a date is held as written and never checked (D-DATE) | LIB-TOOL-004, SACM23-VAL-006 |
| Dealing with invalid XML documents: keep documents small and shallow | Met | Limits: 32 MiB of input, depth 256, 1,000,000 nodes, 256 namespace bindings, 256 attributes per element, 512 bytes per namespace URI | LIB-SEC-003, LIB-SEC-007, LIB-SEC-033 |
| Jumbo Payloads: Traditional Jumbo Payloads | Met | The same limits bound depth and width, and a read at the defaults is linear in the input's size and in a proxy chain: the attribute and namespace URI limits bound what one attribute costs | LIB-SEC-003, LIB-SEC-007, LIB-SEC-011, LIB-SEC-033, LIB-SEC-035, LIB-SEC-040 |
| Jumbo Payloads: "Small" Jumbo Payloads | Met | Any DOCTYPE is refused before anything in it is resolved, so no entity pulls in a file | LIB-SEC-001 |
| Jumbo Payloads: Limiting Jumbo Payloads | Met | The size is checked first, on the bytes; depth, bindings, attributes and namespace URIs by a scan before the parse; nodes by the parser | LIB-SEC-003, LIB-SEC-007, LIB-SEC-033 |
| Limiting Jumbo Payloads: text and attribute-value lengths | Gap | No limit of its own, except on a namespace URI (LIB-SEC-033): one value may be as long as the size limit allows. It is held once, so memory stays bounded by the input | LIB-SEC-003 |
| Schema Poisoning: Local Schema Poisoning, Embedded Schema | Met | A DOCTYPE with an internal subset is refused | LIB-SEC-001 |
| Schema Poisoning: Local Schema Poisoning, Incorrect Permissions | Not applicable | No schema file is read at run time: the library does no I/O | LIB-QA-017, LIB-QA-027 |
| Schema Poisoning: Remote Schema Poisoning | Met | The library has no network access, refuses an external DTD and follows no schema location. The schemas CI validates against are fetched over HTTPS and SHA-256-pinned | LIB-SEC-001, LIB-QA-027, LIB-TOOL-021, LIB-TOOL-025 |
| XML Entity Expansion | Met | Any DOCTYPE is refused, so no entity is declared or expanded; a billion-laughs document is a test | LIB-SEC-001 |

## XML External Entity Prevention Cheat Sheet

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| General Guidance: disable DTDs; reject DOCTYPE declarations | Met | `xmi::read` refuses any DOCTYPE with SACM-SEC-001, in every mode | LIB-SEC-001 |
| General Guidance: keep XInclude disabled | Met | There is no XInclude processor. An `xi:include` element is kept as written and reported with SACM-XMI-003, or refused as a root; its target is never read | LIB-SEC-021, LIB-COMPAT-003 |
| General Guidance: restrict external access during schema validation and style sheet processing | Not applicable | libSACM runs no schema validator and no style sheet processor, and does no I/O | LIB-QA-027 |
| General Guidance: an unsupported security setting is a configuration failure | Met | The DOCTYPE refusal is not a setting: no option, mode or feature turns it off | LIB-SEC-001 |
| C/C++, ColdFusion, Java, .NET, iOS, PHP, Python, Semgrep Rules | Not applicable | Parser settings for other languages. libSACM is Rust and parses with `roxmltree`, which reads no file and opens no connection | LIB-QA-027 |

## Top 10 CI/CD Security Risks

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| CICD-SEC-1: Insufficient Flow Control Mechanisms | Gap | `main` requires the CI checks, for administrators too. A release needs a signed tag on `main` and an approval in the `release` environment. Missing: a second person | LIB-QA-021, LIB-QA-022 |
| CICD-SEC-2: Inadequate Identity and Access Management | Met | One account can write; there is no deploy key and no stored secret. crates.io accepts only the OIDC token of `release.yml` in the `release` environment | LIB-QA-021, LIB-QA-025. By review: settings read on 2026-12-08 |
| CICD-SEC-3: Dependency Chain Abuse | Met | Crates come from crates.io only, at the versions and checksums in `Cargo.lock`. cargo-deny denies advisories, yanked crates and other sources. Dependabot waits seven days. Actions are pinned by commit | LIB-QA-003, LIB-QA-020, LIB-QA-032 |
| CICD-SEC-4: Poisoned Pipeline Execution (PPE) | Met | No workflow runs on `pull_request_target` or `workflow_run`. A pull request gets a read-only token and no secret. No script expands a workflow expression. zizmor checks every change to the workflows | LIB-QA-020, LIB-QA-029, LIB-QA-031. By review: [review-2026-12-07.md](review-2026-12-07.md), "Workflows" |
| CICD-SEC-5: Insufficient PBAC (Pipeline-Based Access Controls) | Met | Tokens are read-only by default and not kept after checkout. Only the publishing job can ask for a crates.io token, and it compiles nothing | LIB-QA-020, LIB-QA-021, LIB-QA-031, LIB-QA-033 |
| CICD-SEC-6: Insufficient Credential Hygiene | Met | The repository stores no credential. Publishing uses a 30-minute token from trusted publishing, and crates.io refuses API tokens for both crates. Secret scanning and push protection are on | LIB-QA-021, LIB-QA-025. By review: [review-2026-12-07.md](review-2026-12-07.md), "Settings checked" |
| CICD-SEC-7: Insecure System Configuration | Met | Every job runs on a GitHub-hosted runner. The settings that guard releases are recorded in the review record, and OpenSSF Scorecard checks the repository weekly | LIB-QA-024. By review: [review-2026-12-07.md](review-2026-12-07.md), "Settings checked" |
| CICD-SEC-8: Ungoverned Usage of 3rd Party Services | Gap | Third-party actions are pinned by commit and read before a bump. Missing: a record of the GitHub Apps and OAuth apps that can reach the repository | LIB-QA-020 |
| CICD-SEC-9: Improper Artifact Integrity Validation | Met | Release tags are signed from 0.5.3. Later release jobs check the files against the SHA-256 the first job recorded. Each `.crate` has signed provenance from 0.5.3, and an attested SBOM from 0.6.0. What xtask fetches is hash-pinned | LIB-QA-022, LIB-QA-023, LIB-QA-033, LIB-QA-034, LIB-TOOL-002 |
| CICD-SEC-10: Insufficient Logging and Visibility | Gap | GitHub keeps the workflow logs, the code scanning alerts and the audit log. A failed scheduled job notifies the maintainer. Missing: any copy or alerting outside GitHub | LIB-QA-024 |

## SCVS 1.0, level 1

Every level 1 control of the six families. Higher levels are not assessed; the SBOM
attestation (controls 2.4 and 2.5, level 2) is made from 0.6.0 (LIB-QA-034).

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| 1.1 All direct and transitive components and their versions are known at completion of a build | Met | `Cargo.lock` names every crate and version; each release from 0.5.3 carries an SBOM of each crate | LIB-QA-023 |
| 1.2 Package managers are used to manage all third-party binary components | Met | Cargo manages every dependency; nothing is vendored | LIB-QA-003 |
| 1.3 An accurate inventory of all third-party components is available in a machine-readable format | Met | `Cargo.lock`, and a CycloneDX 1.5 JSON SBOM with each release from 0.5.3 | LIB-QA-023 |
| 1.4 Software bill of materials are generated for publicly or commercially available applications | Met | The release workflow writes one for `sacm` and one for `sacm-cli` | LIB-QA-023 |
| 1.7 Components are uniquely identified in a consistent, machine-readable format | Met | Each component has a `pkg:cargo/` package URL | LIB-QA-023. By review: `sacm-0.5.3.cdx.json`, read on 2026-12-08 |
| 2.1 A structured, machine readable software bill of materials (SBOM) format is present | Met | CycloneDX 1.5 JSON | LIB-QA-023 |
| 2.3 Each SBOM has a unique identifier | Met | A `serialNumber` that is a UUID | By review: `sacm-0.5.3.cdx.json`, read on 2026-12-08 |
| 2.7 SBOM is timestamped | Met | `metadata.timestamp` | By review: `sacm-0.5.3.cdx.json`, read on 2026-12-08 |
| 2.8 SBOM is analyzed for risk | Met | From 0.7.0, the release workflow scans each SBOM with osv-scanner, pinned by version and SHA-256, before anything is recorded or published, and stops on any known vulnerability. cargo-deny also analyses `Cargo.lock`, which the SBOM is made from, on each pull request and daily | LIB-QA-036, LIB-QA-038, LIB-QA-003 |
| 2.9 SBOM contains a complete and accurate inventory of all components the SBOM describes | Met | cargo-cyclonedx writes it from Cargo's own resolution, with all features and all targets, without dev-dependencies | LIB-QA-023 |
| 2.12 Component identifiers are derived from their native ecosystems (if applicable) | Met | crates.io names and versions, as package URLs | By review: `sacm-0.5.3.cdx.json`, read on 2026-12-08 |
| 2.14 Components defined in SBOM have accurate license information | Met | Each component has the licence expression of its manifest; cargo-deny checks the same licences against the allow-list | LIB-QA-003. By review: `sacm-0.5.3.cdx.json`, read on 2026-12-08 |
| 3.1 Application uses a repeatable build | Met | A locked build with one pinned toolchain. The publishing job must package each crate to the bytes the checking job packaged | LIB-QA-033, LIB-QA-034 |
| 3.2 Documentation exists on how the application is built and instructions for repeating the build | Met | [releasing.md](../releasing.md) and CONTRIBUTING.md | LIB-QA-005 |
| 3.3 Application uses a continuous integration build pipeline | Met | CI on every pull request; releases are built and published by `release.yml` | LIB-QA-001, LIB-QA-025 |
| 3.7 Application build pipeline may only perform builds of source code maintained in version control systems | Met | The release workflow builds the commit of a signed tag on `main` and nothing else | LIB-QA-022 |
| 3.17 All build-time manipulations to source or binaries are known and well defined | Met | No crate has a build script. `cargo package` normalises the manifest and adds its own files; the release steps list the packaged files | LIB-QA-005. By review: [review-2026-12-07.md](review-2026-12-07.md), "Build surface" |
| 3.18 Checksums of all first-party and third-party components are documented for every build | Met | `Cargo.lock` and the SBOM hold a SHA-256 for each dependency; the workflow records the SHA-256 of each `.crate` and signs it into the provenance | LIB-QA-023, LIB-QA-033 |
| 4.1 Binary components are retrieved from a package repository | Met | crates.io only | LIB-QA-003 |
| 4.2 Package repository contents are congruent to an authoritative point of origin for open source components | Met | crates.io is the registry crates are published to; no mirror, git source or other registry is allowed | LIB-QA-003 |
| 4.11 Package repository provides auditability when components are updated | Met | A crates.io version cannot be replaced, and an update reaches the repository as a pull request that changes `Cargo.lock` | By review: the Cargo Book, "Publishing on crates.io", read on 2026-12-08 |
| 4.13 Package manager verifies the integrity of packages when they are retrieved from remote repository | Met | Cargo checks each download against the SHA-256 in `Cargo.lock`; the release builds are `--locked` | LIB-QA-021, LIB-QA-033 |
| 4.14 Package manager verifies the integrity of packages when they are retrieved from file system | Not applicable | The release workflow restores no cache, so every component comes from crates.io. CI test jobs restore a build cache and ship nothing | LIB-QA-021 |
| 4.15 Package repository enforces use of TLS for all interactions | Met | The only allowed registry is the crates.io index, over HTTPS | LIB-QA-003 |
| 4.16 Package manager validates TLS certificate chain to repository and fails securely when validation fails | Met | Cargo's default, and no configuration in the repository changes it | By review: `.cargo/config.toml`, read on 2026-12-08 |
| 4.18 Package manager does not execute component code | Gap | Cargo runs the build scripts and procedural macros of dependencies when it builds. Contained: the job that holds the publishing token compiles nothing | LIB-QA-033 |
| 4.19 Package manager documents package installation in machine-readable form | Met | `Cargo.lock` | LIB-QA-003 |
| 5.1 Component can be analyzed with linters and/or static analysis tools | Met | Clippy with the pedantic lints, and CodeQL, on every pull request | LIB-QA-001, LIB-QA-028 |
| 5.4 An automated process of identifying all publicly disclosed vulnerabilities in third-party and open source components is used | Met | cargo-deny against the RustSec advisories: the workspace's lockfile on each pull request, both lockfiles daily | LIB-QA-003, LIB-QA-032 |
| 5.6 An automated process of identifying non-specified component versions is used | Met | `Cargo.lock` pins every version, and cargo-deny denies wildcard requirements | LIB-QA-003 |
| 5.7 An automated process of identifying out-of-date components is used | Met | Dependabot proposes updates weekly for both lockfiles and the actions | LIB-QA-020, LIB-QA-032 |
| 5.11 An automated process of identifying component quantity is used | Met | The SBOM lists every component of each release | LIB-QA-023 |
| 5.12 An automated process of identifying component license is used | Met | cargo-deny allows permissive licences only, dev-dependencies included | LIB-QA-003 |
| 6.3 Provenance of modified components is known and documented | Not applicable | No third-party component is modified, patched or vendored | LIB-QA-003 |
| 6.6 Modified components are analyzed with the same level of precision as unmodified components | Not applicable | As 6.3 | LIB-QA-003 |
| 6.7 Risk unique to modified components can be analyzed and associated specifically to modified variant | Not applicable | As 6.3 | LIB-QA-003 |

## ASVS 5.0

libSACM is a library with no network, no authentication and no storage, so five of the 17
chapters apply. Levels 1 and 2 are mapped; a level 3 requirement is listed only where met.

- **V1 Encoding and Sanitization** applies: libSACM parses XML and JSON, and writes XML and text.
- **V2 Validation and Business Logic** applies in part: input validation and atomic edits.
- **V5 File Handling** applies to the `sacm` tool only: it reads and writes files.
- **V15 Secure Coding and Architecture** applies: dependencies, resource use, packaging.
- **V16 Security Logging and Error Handling** applies in part: errors, and text callers log.

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| V1.1.1 | Met | The parser decodes character references once; no value is decoded again, and a string reads back exactly | SACM23-XMI-011, LIB-SEC-005 |
| V1.1.2 | Met | Escaping is the last step: `xmi::write` escapes as it writes, and `Display` as it formats | SACM23-XMI-011, LIB-SEC-014 |
| V1.2.1 | Met | Written XML escapes markup characters, TAB, LF and CR; text XML 1.0 cannot carry is refused at the edit and at the write | SACM23-XMI-004, SACM23-XMI-011, LIB-EDIT-025 |
| V1.2.3 | Met | `sacm --format json` writes control and format characters as `\uXXXX`. The library's records are serialized by the caller's serde format | LIB-CLI-009, LIB-API-006 |
| V1.3.3 | Met | Text bound for a terminal or a log: `Display` of a diagnostic or refusal, and the names `sacm` prints, escape control and format characters | LIB-SEC-014, LIB-CLI-009 |
| V1.3.6 | Met | libSACM calls no service. A link to another document is kept as written and never followed | SACM23-XMI-029, LIB-QA-027 |
| V1.3.10 | Met | A message template is one of the library's own: JSON naming another is refused, and arguments are never read as a template | LIB-API-018 |
| V1.4.1, V1.4.3 | Met | `unsafe_code = "forbid"` holds for every crate of the workspace | LIB-QA-035 |
| V1.4.2 | Met | No `as` cast is applied to a number that comes from input | By review: [review-2026-12-07.md](review-2026-12-07.md), "Arithmetic" |
| V1.5.1 | Met | Any DOCTYPE is refused, so no external entity is resolved | LIB-SEC-001 |
| V1.5.2 | Met | serde reads a closed set of record types; an unknown code or kind is an error, a `Document` cannot be deserialized, and the records are fuzzed | LIB-API-006, LIB-SEC-004 |
| Rest of V1: V1.2.2, V1.2.4 to V1.2.9, V1.3.1, V1.3.2, V1.3.4, V1.3.5, V1.3.7 to V1.3.9, V1.3.11 | Not applicable | libSACM builds no URL, query, OS command, regular expression, HTML, SVG, template or mail, and evaluates no code | LIB-QA-027 |
| V2.1.1, V2.1.2 | Met | The diagnostics catalog lists every rule with its code, severity and clause | LIB-DIAG-002, LIB-DIAG-006 |
| V2.2.1, V2.2.3 | Met | Input is read against the SACM 2.3 metamodel, and `validate` applies the standard's rules, across elements too | LIB-TOOL-004, SACM23-CP-001 |
| V2.3.3 | Met | Every edit is atomic: a refused operation or batch leaves the document equal to what it was | LIB-EDIT-002, LIB-EDIT-014, LIB-RT-004 |
| Rest of V2: V2.1.3, V2.2.2, V2.3.1, V2.3.2, V2.3.4, V2.4.1 | Not applicable | There are no users, clients, flows or limited quantities. Limiting how often it is called is the application's | - |
| V3 Web Frontend Security | Not applicable | No browser front end | - |
| V4 API and Web Service | Not applicable | No HTTP, GraphQL or WebSocket interface | LIB-QA-027 |
| V5.1.1 | Met | The threat model and the `sacm-cli` README state what is read and the size limit | LIB-SEC-009, LIB-CLI-007 |
| V5.2.1 | Met | `sacm` stops reading one byte past the 32 MiB limit, and the library refuses input over it | LIB-CLI-007, LIB-SEC-003 |
| V5.2.2 | Met | The content decides: a file is read only if it is well-formed XML with a SACM root. The file name's extension is not used | LIB-SEC-002, SACM23-XMI-001 |
| V5.3.2 | Met | `sacm` opens only the paths on its command line and a temporary file beside an output. The library opens no file | LIB-CLI-008, LIB-QA-027 |
| Rest of V5: V5.2.3, V5.3.1, V5.4.1 to V5.4.3 | Not applicable | No upload, archive, public folder or download | LIB-QA-027 |
| V6 Authentication | Not applicable | No users and no credentials | - |
| V7 Session Management | Not applicable | No sessions | - |
| V8 Authorization | Not applicable | No access decisions: access control is the application's | LIB-SEC-009 |
| V9 Self-contained Tokens | Not applicable | No tokens | - |
| V10 OAuth and OIDC | Not applicable | Neither a client nor a server | - |
| V11 Cryptography | Not applicable | The crates use no cryptography. Releases are signed by Sigstore through GitHub, outside the crates | LIB-QA-023 |
| V12 Secure Communication | Not applicable | No network access | LIB-QA-027 |
| V13 Configuration | Not applicable | No configuration, backend or secret, and nothing is deployed. The workflows' credentials are under CICD-SEC-6 | - |
| V14 Data Protection | Not applicable | libSACM stores, caches and sends nothing. Who may see a document is the application's | LIB-SEC-009 |
| V15.1.1 | Met | SECURITY.md gives a dependency with an advisory 14 days, an update or an ignore with the reason, and any other update 30 days from Dependabot's weekly proposal, merged or declined with the reason | LIB-QA-003, LIB-QA-032. By review: SECURITY.md, "Dependency updates", read on 2026-12-08 |
| V15.2.1 | Met | cargo-deny fails every pull request, and a daily job, while a dependency has an advisory; SECURITY.md gives 14 days to update it or ignore it with the reason | LIB-QA-003, LIB-QA-032. By review: SECURITY.md, "Dependency updates", read on 2026-12-08 |
| V15.1.2 | Met | An SBOM of each crate with every release; crates.io is the only source | LIB-QA-023, LIB-QA-003 |
| V15.1.3 | Met | The threat model lists what costs time or memory, each limit, and what has none | LIB-SEC-009, LIB-SEC-015 |
| V15.2.2 | Met | A read is limited in size, depth, nodes, bindings and attributes, and its preserved elements and attributes, their namespace text and its diagnostics count against the size limit (rendered messages and preserved text are not counted on their own); `xmi::read` records the peaks at the defaults. Validation output is limited; setting a kept reference end takes time linear in its ids and the element's kept references, and a delete releases each id in one pass over its referrers, and holds each holder's id once | LIB-SEC-003, LIB-SEC-022, LIB-SEC-023, LIB-SEC-012, LIB-SEC-013, LIB-SEC-017 |
| V15.2.3 | Met | The published crates hold no tests and no test data; `test-support` is a feature, off by default | LIB-QA-005 |
| V15.2.4 (level 3) | Met | Unknown registries and git sources are denied, so no dependency can come from elsewhere | LIB-QA-003 |
| Rest of V15: V15.3.1 to V15.3.7 | Not applicable | No data objects served to users, no outbound call, no request parameters, no JavaScript; Rust is statically typed | LIB-QA-027 |
| V16.4.1 | Met | The library writes no log. Text an application may log, `Display` of a diagnostic or refusal, escapes control and format characters | LIB-SEC-014, LIB-CLI-009 |
| V16.5.1 | Met | A failure is a typed value with a stable code. No input makes the library panic, so none prints a stack trace | LIB-SEC-002, LIB-QA-026 |
| V16.5.3 | Met | Failures close: a refused read returns no document, a refused edit changes nothing, and a strict write refuses what it cannot write conformantly | LIB-SEC-002, LIB-EDIT-002, SACM23-XMI-008 |
| Rest of V16: V16.1.1, V16.2.1 to V16.2.5, V16.3.1 to V16.3.4, V16.4.2, V16.4.3, V16.5.2 | Not applicable | The library writes no log and uses no external resource. Logging security events is the application's | LIB-QA-027 |
| V17 WebRTC | Not applicable | No WebRTC | - |

## Gaps

| Item | Severity | What is missing | Plan |
|---|---|---|---|
| Limiting Jumbo Payloads: text and attribute-value lengths | Low | A limit on one value's length | Accepted: the size limit bounds each value (the maintainer, 2026-12-08); see the threat model, "Out of scope" |
| CICD-SEC-1: Insufficient Flow Control Mechanisms | Medium | A second person to review a merge or approve a release | Accepted: one maintainer (2026-12-06); see the threat model, "OpenSSF Scorecard" |
| CICD-SEC-8: Ungoverned Usage of 3rd Party Services | Low | A record of the GitHub Apps and OAuth apps with access | Later: add them to "Settings checked" in the next review record |
| CICD-SEC-10: Insufficient Logging and Visibility | Low | A copy of logs, or alerting, outside GitHub | Accepted: one repository, and its logs are public |
| 4.18 Package manager does not execute component code | Low | Nothing libSACM can add: Cargo builds this way | Accepted: few dependencies, a seven-day wait, and no token where code is built |

## Sources

Read on 2026-12-08. Section names, risk ids, control texts and requirement ids are the
sources' own; the words after a colon are this page's summary of the advice.

- OWASP Cheat Sheet Series:
  [XML Security](https://cheatsheetseries.owasp.org/cheatsheets/XML_Security_Cheat_Sheet.html).
- OWASP Cheat Sheet Series:
  [XML External Entity Prevention](https://cheatsheetseries.owasp.org/cheatsheets/XML_External_Entity_Prevention_Cheat_Sheet.html).
- [OWASP Top 10 CI/CD Security Risks](https://owasp.org/www-project-top-10-ci-cd-security-risks/).
- [OWASP SCVS](https://owasp.org/www-project-software-component-verification-standard/) 1.0.
- [OWASP ASVS](https://github.com/OWASP/ASVS/tree/v5.0.0) 5.0.0.
