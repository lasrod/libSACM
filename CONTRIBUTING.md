# Contributing to libSACM

libSACM reads and writes other people's safety and security arguments, so correctness
comes first, then clarity.

## How to contribute

- **Bugs and requests:** open an [issue](https://github.com/lasrod/libSACM/issues).
- **Changes:** send a pull request against `main`. It is merged when the gate below
  passes and the maintainer accepts it.
- **Vulnerabilities:** report them privately, as [SECURITY.md](SECURITY.md) says.
- **Who decides:** [GOVERNANCE.md](GOVERNANCE.md) has the roles and how decisions are made.

## Before you start

- **Discuss larger changes first.** For anything beyond a small fix, open an issue.
- **Read the design:** [docs/architecture.md](docs/architecture.md), the
  [ADRs](docs/adr/) and the [SACM decisions](docs/sacm/decisions.md). Settled
  interpretations of the standard are not reopened in pull requests.
- **Every behaviour change traces to a row** of the
  [functionality matrix](docs/matrix/README.md).

## Setup

```sh
rustup show                     # installs the toolchain from rust-toolchain.toml
cargo xtask fetch-spec          # downloads the OMG SACM 2.3, XMI 2.5.1 and XML Schema references and the
                                # W3C XML Conformance Test Suite (hash-pinned, never committed)
cargo test --workspace
```

## The gate

CI runs this on every pull request, and `main` requires it:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy -p sacm -- -D warnings
cargo +1.85 check -p sacm --all-features --all-targets
cargo test --workspace --all-features
cargo test -p xtask
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
cargo xtask matrix check
cargo deny check
python -m unittest discover -s .claude/hooks -p "test_*.py"
```

CodeQL (`codeql.yml`) and `zizmor` (a job of `ci.yml`) also run on every pull request, and
`main` requires both. zizmor fails on any finding in the workflows or `dependabot.yml`: fix
it, or ignore it inline with `# zizmor: ignore[<audit>] <reason>`. To run it locally:

```sh
cargo install zizmor --locked --version 1.33.1
zizmor --gh-token "$(gh auth token)" .
```

Without a token zizmor skips its online audits, which CI runs.

## Semver checks

`semver checks`, a required check, runs `cargo xtask semver`: it compares `sacm`'s public
API, with the `serde` feature only, against the newest release tag, using
[cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks). Before 1.0, a
break of the Rust API needs an entry that starts with `- **API:** ` under `### Breaking` in
CHANGELOG.md's `[Unreleased]` section; from 1.0, it needs the major version bump. To run it locally:

```sh
cargo install cargo-semver-checks --locked --version 0.51.0
cargo xtask semver
```

## Property tests, fuzzing and coverage

- **Property tests** (`crates/sacm/tests/properties.rs`) run in every `cargo test` with
  fixed seeds and case counts. `PROPTEST_CASES` and `PROPTEST_RNG_SEED` widen a run. A
  failure proptest finds becomes a named regression test.
- **Fuzzing:** two cargo-fuzz targets live in [`fuzz/`](fuzz/README.md), outside the
  workspace. CI fuzzes each pull request that changes code briefly (`fuzz (smoke)`, a
  required check) and each target for 20 minutes weekly (`fuzz.yml`). A crashing input
  becomes a file under `crates/sacm/tests/data/fuzz/`, which `cargo test` replays on
  stable.
- **Coverage:** the `coverage` job measures the line coverage of `sacm`'s tests with
  [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), in the job summary and the
  `coverage-sacm` artifact. Locally:

  ```sh
  cargo install cargo-llvm-cov --locked --version 0.9.2
  cargo llvm-cov --package sacm --all-features --html
  ```

The weekly `fuzz.yml` run and coverage are not required checks.

## Mutation testing

CI runs [cargo-mutants](https://mutants.rs) on each pull request's diff, in parallel and
without blocking the merge: a mutant that no test catches becomes follow-up work. A weekly
full run covers the whole workspace as a report. Before a release, the full run must be
clean, every survivor killed or triaged (ADR 0006 amendment 6).

To run it locally, install both tools:

```sh
cargo install cargo-mutants --locked --version 27.1.0
cargo install cargo-nextest --locked --version 0.9.151
```

Then run the whole workspace, or only your change:

```sh
cargo mutants --workspace
git diff origin/main...HEAD > mutants.diff
cargo mutants --workspace --in-diff mutants.diff
```

- **nextest:** tests run under nextest, and its `mutants` profile stops at the first
  failure ([ADR 0009](docs/adr/0009-nextest-for-mutation-testing.md)).
- **Doctests:** they do not run under mutation, so kill a mutant with a unit or
  integration test.
- **Property tests** run 16 cases each under mutation (`PROPTEST_CASES=16` in CI); set
  it locally too, or a run takes much longer.
- **The authoritative run is Linux.** Some sacm-cli tests are Linux-only.
- **Results** go to the git-ignored `mutants.out/`.
- **Exclusions:** every exclusion in `.cargo/mutants.toml` needs a row in
  [docs/quality/mutants-triage.md](docs/quality/mutants-triage.md).

## Conventions

- **Tests come first,** and each is named after the matrix row it proves:
  `sacm23_arg_007_asserted_relationship_requires_one_target`.
- **Public API** follows the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
  and `.claude/skills/rust-library-craft/SKILL.md`.
- **Every public item is documented,** and the examples are doctests.
- **Code:** no `unsafe`, no panic on input, deterministic output.
- **Terms:** SACM terms only; no GSN vocabulary for SACM concepts.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org/), with
  row IDs: `feat(arg): asserted relationships [SACM23-ARG-007]`.
- **Third-party GitHub Actions** are pinned by commit SHA with a `# <ref>` comment. To
  bump one, read its `action.yml` at the new SHA first.
- **CHANGELOG:** user-visible changes go under `[Unreleased]`. Releases follow
  [docs/releasing.md](docs/releasing.md).

## Minimum supported Rust version

1.85 ([ADR 0007](docs/adr/0007-msrv-and-edition.md)). Raising it is a minor-version
change.

## AI-assisted development

Claude Code agents develop most of this repository, through the
[engineering loop](docs/loop.md). Human and agent contributions follow the same rules and
pass the same gate. A contributor's pull request is merged when the gate passes and the
maintainer accepts it. A slice's pull request is merged when the AI verifier passes it and
CI is green ([GOVERNANCE.md](GOVERNANCE.md)).

## License

Contributions are licensed under the [MIT License](LICENSE).
