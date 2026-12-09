# Governance

libSACM has one maintainer, who decides. AI agents with fixed roles do the engineering.
No human reviews the code before it merges, and no second person can merge or release.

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

**AI agents** do the engineering, in the loop [docs/loop.md](docs/loop.md) describes. A
hook confines what each role may write, and no agent can change the hook or its scopes.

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
- **No human code review is required** (the maintainer, 2026-12-06). The verifier is an
  AI agent, not a human reviewer.
- **A release** needs a signed tag on `main` and the maintainer's approval of the
  `release` deployment. CI then publishes through crates.io's trusted publishing
  ([docs/releasing.md](docs/releasing.md)).

## Continuity

- **The bus factor is 1.** Today no one but the maintainer can merge outside the
  agents' authorization, approve a release or publish a crate.
- **If the maintainer is unavailable,** merges that need a decision, releases and
  security fixes stop. There is no one to take over.
- **A second person is wanted.** The project is looking for a second trusted person to
  hold repository and crates.io rights. There is no date for it.
- **What you can rely on meanwhile.** The licence is [MIT](LICENSE), and the code,
  tests, decisions and verification records are all public, so anyone can fork. Each
  release is a signed tag whose crates you can verify
  ([docs/threat-model.md](docs/threat-model.md)).
