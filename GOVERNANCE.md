# Governance

libSACM currently has one maintainer, who decides, and is looking for a collaborator
([Continuity](#continuity)). AI agents with fixed roles do the engineering. No human code
review is required before a merge. That is a deliberate choice, and [Roles](#roles) lists
what the project relies on instead.

## Decisions

- **The standard first.** Compliance with SACM 2.3 and XMI 2.5.1 outranks everything
  else. Where the standard decides, libSACM follows it.
- **Where the standard is silent,** the simplest design a library user needs.
- **The maintainer decides** policy, each decision record and each open question of
  interpretation. Issues and pull requests from anyone are welcome.
- **Decisions are written down.** Design decisions are [ADRs](docs/adr/), and an ADR is
  "proposed" until the maintainer accepts it. Settled readings of the standard are in
  [docs/sacm/decisions.md](docs/sacm/decisions.md).
- **Breaking changes** are allowed before 1.0 when they improve the library. Each is
  listed under **Breaking** in the [CHANGELOG](CHANGELOG.md).

## Roles

**The maintainer** is Jesper Brännström ([lasrod](https://github.com/lasrod)), who:

- **Decides** policy, and accepts ADRs and the answers to questions of interpretation.
- **Owns** the GitHub repository and the crates.io crates `sacm` and `sacm-cli`.
- **Releases.** Gives the go for each release tag and approves its `release` deployment.
- **Receives** private vulnerability reports ([SECURITY.md](SECURITY.md)).

**Contributors** are anyone who opens an issue or a pull request. A pull request is
merged when the gate passes and the maintainer accepts it
([CONTRIBUTING.md](CONTRIBUTING.md)).

**AI agents** do the engineering, in the loop [docs/loop.md](docs/loop.md) describes.

- **The hook** confines the file edits of the designer, builder, verifier and steward to
  their scopes. It does not cover shell commands, which their instructions forbid for
  writing outside their scope.
- **Changing the hook** or its scopes needs the maintainer's review of the diff
  ([ADR 0006](docs/adr/0006-agent-roles-and-slice-loop.md), amendment 1). No other agent
  can change them; the hook does not confine the lead.

| Role | Does | May not |
|---|---|---|
| Lead (the main session) | Chooses the slice, briefs the other agents, confirms that the new tests fail, sets matrix statuses, merges the slice's pull request | Merge without a recorded verifier PASS and green CI; force-push; decide policy, accept an ADR, or publish |
| Designer | Researches the standard and designs the API | Write any file |
| Builder | Writes the failing tests, then the code and docs, in two separately briefed steps | Edit the matrix, verification records or ADRs; weaken a test from its first step |
| Verifier | Decides PASS or FAIL independently, and reviews the docs; its recorded PASS is the only way a row becomes `verified` | Write any file |
| Matrix steward | Audits the matrix when a milestone closes | Write any file |

- **The lead merges by standing authorization.** The maintainer gave it on 2026-11-13
  ([ADR 0006](docs/adr/0006-agent-roles-and-slice-loop.md), amendment 3). It covers a
  slice's pull request only.
- **A release** needs a signed tag on `main` and the maintainer's approval of the
  `release` deployment. CI then publishes through crates.io's trusted publishing
  ([docs/releasing.md](docs/releasing.md)).
- **No human code review is required** (the maintainer, 2026-12-06). The verifier is an
  AI agent, not a human reviewer. This is a deliberate choice, and the maintainer stands
  by it: quality and security rest on the measures below.

What the project relies on instead of human review:

- **Tests first.** A slice's tests are written and seen to fail before its code, and each
  is named after its row in the [functionality matrix](docs/matrix/functionality-matrix.md).
- **An independent verifier.** A row becomes `verified` only on the verifier agent's
  recorded PASS ([docs/verification/](docs/verification/)).
- **17 required CI checks.** A pull request merges only when each has passed
  ([docs/threat-model.md](docs/threat-model.md#openssf-scorecard)):
  - `rustfmt`, `clippy`, `MSRV`, `rustdoc`, `semver checks`;
  - `test (ubuntu-latest)`, `test (windows-latest)`, `test (macos-latest)`;
  - `functionality matrix`, `agent hook tests`, `SACM XML Schema`, `cargo-deny`;
  - `Analyze (actions)`, `Analyze (python)`, `Analyze (rust)` (CodeQL) and `zizmor`;
  - `fuzz (smoke)`, the fuzz run of each pull request that changes code.
- **Mutation testing.** Before a release, a full run must be clean: every survivor
  killed or triaged ([docs/releasing.md](docs/releasing.md)).
- **Property tests, fuzzing and coverage.** Property tests run with the tests. CI fuzzes
  each pull request that changes code: `fuzz (smoke)` is a required check. The weekly
  `fuzz.yml` run and the coverage job, which fails below 98% of `sacm`'s lines, are not
  required checks.
- **Releases you can verify.** Signed tags, build provenance and SBOMs from 0.5.3, and
  attested SBOMs from 0.6.0 ([docs/threat-model.md](docs/threat-model.md)).

## Continuity

- **The bus factor is 1.** Today no one but the maintainer can merge, approve a release
  or publish a crate. The lead agent merges only in sessions the maintainer runs, under
  the maintainer's account.
- **If the maintainer is unavailable,** releases and security fixes stop, and so does
  the loop once the maintainer's session ends. There is no one to take over.
- **A collaborator is wanted.** The maintainer is looking for a collaborator: a second
  trusted person to hold repository and crates.io rights. There is no date for it.
- **What you can rely on meanwhile.** The licence is [MIT](LICENSE), and the code,
  tests, decisions and verification records are all public, so anyone can fork. Each
  release from 0.5.3 is a signed tag whose crates you can verify
  ([docs/threat-model.md](docs/threat-model.md)).
