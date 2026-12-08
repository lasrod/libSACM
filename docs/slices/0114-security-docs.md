---
slice: 0114
name: security-docs
state: done
step: closed
rows: [LIB-SEC-019, LIB-SEC-020, LIB-SEC-021, LIB-QA-035]
mode: pr
---

# Slice 0114 — Security evidence pages

## Scope

The last slice of M9: two evidence pages and two cheap gaps they found.
- `docs/security/owasp.md`: every item of the four OWASP references the maintainer chose,
  with a disposition and its evidence (LIB-SEC-019). 113 items: 80 met, 25 not
  applicable, 8 gaps.
- `docs/security/openssf-best-practices.md`: the answer and justification for each of the
  67 passing criteria, for the maintainer to paste at bestpractices.dev (LIB-SEC-020).
- A test that an XInclude element is kept and never resolved (LIB-SEC-021).
- A test that the workspace forbids `unsafe` and every crate inherits it (LIB-QA-035).

## Basis

The maintainer's decisions of 2026-12-07 (OWASP scope, "prepare the answers", evidence
under `docs/security/`). The OWASP and OpenSSF texts were fetched on 2026-12-08, not
recalled. Base: `slice/0113-release-tooling` (#156); `main` once the stack merges.

## Design

No library change. The pages are checked by tests in the style of LIB-SEC-016: every item
has a disposition, the counts match, every cited row exists and is `verified` unless the
page says otherwise, every repository link names a path that exists.

## Log

- 2026-12-08 design: the pages in full, four rows. No OpenSSF criterion is unmet. Two
  small doc edits make `interact` and `contribution` solid (README, CONTRIBUTING).
- 2026-12-08 open questions put to the maintainer: a time frame for updating a dependency
  with an advisory (the designer recommends 14 days), and whether to accept having no
  per-value length limit. Until answered, the page lists both as gaps.
- 2026-12-08 the maintainer's answers to the batched questions:
  - the gate line `cargo clippy -p sacm -- -D warnings` goes into `CLAUDE.md`, the builder
    and verifier agent files and the rust-library-craft skill (the LIB-QA-030 follow-up);
  - an advisory is handled within 14 days, in `SECURITY.md`: V15.2.1 becomes Met; V15.1.1
    stays a gap until other updates have a time frame, so the page has 114 items, 81 met
    and 8 gaps (the verifier's finding);
  - no per-value length limit, accepted in the threat model, "Out of scope": the gap
    stays listed, with an accepted plan.
- 2026-12-08 the maintainer set 30 days for other dependency updates (merged or declined
  from Dependabot's weekly proposal), in `SECURITY.md`: V15.1.1 is Met; 82 met, 7 gaps.
