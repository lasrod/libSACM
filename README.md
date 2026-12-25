# libSACM

A Rust library that implements **OMG SACM 2.3**, the [Structured Assurance Case
Metamodel](https://www.omg.org/spec/SACM/2.3): it reads, validates, edits and writes
assurance cases as standard XMI.

[![CI](https://github.com/lasrod/libSACM/actions/workflows/ci.yml/badge.svg)](https://github.com/lasrod/libSACM/actions/workflows/ci.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/lasrod/libSACM/badge)](https://scorecard.dev/viewer/?uri=github.com/lasrod/libSACM)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17722/badge)](https://www.bestpractices.dev/projects/17722)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-orange.svg)

## What SACM is

An *assurance case* is a structured argument, backed by evidence, that a system is
acceptably safe or secure, as standards such as ISO 26262 and UL 4600 require. SACM is
the OMG standard format for assurance cases, so that tools can exchange them.

## What libSACM does

- **All four package kinds.** `AssuranceCasePackage`, `ArgumentPackage`, `ArtifactPackage`
  and `TerminologyPackage`, with their elements, interfaces and bindings.
- **Reads and writes XMI.** Strict SACM 2.3 by default. A tolerant read opens files from
  other tools: the dialect EMF writes, and older SACM revisions.
- **Loses no SACM content.** Content that is not SACM 2.3 where it stands is kept as
  written and reported, and a strict write refuses it. Comments and processing
  instructions are not kept.
- **Validates.** The standard's rules, reported with stable diagnostic codes.
- **Edits atomically.** Create, change, move, copy and delete; a refused edit changes nothing.
- **Compares.** Every difference in SACM content between two documents.
- **Stays neutral and safe.** No notation- or tool-specific concepts, no `unsafe` code,
  and malformed input is diagnosed, never a panic.

It claims the standard's four model compliance points: Assurance Case, Argumentation,
Artifact and Terminology. The [conformance statement](docs/sacm/compliance-points.md) says
what that covers and how it is checked.

## Status

| | |
|---|---|
| Released | 0.7.4, on 2026-12-26: reads work with roxmltree 0.21.3 as well as 0.21.2, and an input with two XML errors usually reports the earlier one. 0.7.3, on 2026-12-13, added a copy that can avoid reserved ids, so a pattern copied into a case never takes an id the caller reserved. 0.7.2, on 2026-12-12, added reserved ids, which a caller hands the document so a create or a copy never generates them, so an id recorded outside the document, and reserved again after each undo or reopen, is not handed out again. 0.7.1, on 2026-12-10, added read-only access to what a read keeps as preserved content and the fixes of the 2026-12-10 security review. The API is pre-1.0 and not stable yet. |
| Done | Milestones M0 to M10 and M12 to M14: the foundation through the compliance claims, the 1.0 candidate's API, guide, primer, examples, property tests, fuzzing, coverage and semver checks, large cases, then security hardening ([evidence](docs/security/)), importing files typed with a foreign metamodel into SACM 2.3 and showing them read-only, and reserved ids, which a copy can also avoid. |
| Next | 1.0, once consumers have tried the API. In progress: M11, the OpenSSF Best Practices silver badge. The [roadmap](docs/roadmap.md) covers the next year. |

The [functionality matrix](docs/matrix/functionality-matrix.md) shows what is verified,
requirement by requirement; nothing else is claimed.

## Use it

```toml
[dependencies]
sacm = "0.7"
```

The [crate documentation](https://docs.rs/sacm) has the entry points, a complete example
and the rules. The [`sacm` README](crates/sacm/README.md) has the same example.

The `sacm-cli` package installs the command-line tool, the `sacm` binary; its commands
are in the [`sacm-cli` README](crates/sacm-cli/README.md):

```console
$ cargo install sacm-cli --locked
```

## Workspace

| Crate | What it is |
|---|---|
| [`sacm`](crates/sacm) | The library. |
| [`sacm-cli`](crates/sacm-cli) | The `sacm` command-line tool: `version`, `validate`, `roundtrip` and `convert`. |
| `xtask` | Repository tooling (`cargo xtask ...`); not published. |

## Build and test

Minimum supported Rust version: **1.85** (`rust-version` in `Cargo.toml`).

```sh
cargo build --workspace
cargo test --workspace --all-features
cargo xtask matrix check     # the matrix gate
cargo xtask fetch-spec       # download the OMG SACM 2.3, XMI 2.5.1 and XML Schema references (not redistributed)
```

## How it is built

Work is done in small slices, each tied to rows of the functionality matrix.

1. **Tests first.** They define what the slice must do.
2. **Code second.** It makes them pass.
3. **Independent verification.** A row counts as verified only when a separate verifier
   passes it. Mutation testing checks that the tests catch real faults.

Agents with fixed roles do most of the work; the maintainer sets direction. See
[docs/loop.md](docs/loop.md), and [GOVERNANCE.md](GOVERNANCE.md) for who decides what.

## Links

- [docs/README.md](docs/README.md): a map of the documentation.
- [Using libSACM in a qualified toolchain](docs/qualified-toolchain.md): for safety tooling; libSACM is not qualified, and this says what evidence it offers.
- [Architecture](docs/architecture.md) and [decision records](docs/adr/).
- [Documentation style](docs/style.md).
- [Issues](https://github.com/lasrod/libSACM/issues): report a bug or ask for a feature.
- [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
- libSACM follows the design of the C++ SACM library in
  [assurance-forge](https://github.com/lasrod/assurance-forge), by the same author.

## License

[MIT](LICENSE). SACM is an Object Management Group specification; this project is not
affiliated with or endorsed by OMG.
