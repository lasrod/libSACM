---
slice: 0134
name: security-review-080
state: done
step: closed
rows: [LIB-SEC-033, LIB-SEC-034, LIB-SEC-035, LIB-SEC-036, LIB-SEC-037, LIB-SEC-038, LIB-SEC-039, LIB-SEC-040, LIB-QA-046, LIB-QA-047, LIB-QA-048, LIB-QA-049, LIB-CLI-013]
mode: pr
---

# Slice 0134 — Fixes from the security review for 0.8.0

Base: `main` (`ec82420`).

## Scope

Every finding of the security review of 2026-12-26 that needs a change: the cost of reading
long namespace URIs and prefixes, dropping deep views, the release gate, the API check, the
toolchain step, new dependencies and forged usage lines. Two builders work at once, on
disjoint files: the library (LIB-SEC), and the tooling and CLI (LIB-QA, LIB-CLI).

The branch stays local until the fixes are verified, because pushing it shows the problem.

## Basis

Security and quality rows: SACM 2.3 sets no resource limits. ADR 0041 amendment 7 and
ADR 0005 amendment 4.

## Design

`Limits::with_max_namespace_uri_bytes`, `Limits::max_namespace_uri_bytes` (default 512) and
`Limit::NamespaceUriBytes`, with the template `SACM-SEC-003/namespace-uri-bytes`.

## Log

- 2026-12-26 design: the maintainer approved the limit, roxmltree 0.21.3 and the fixes, and
  chose 512 bytes after 4,096 was measured to leave about 30 s for a 32 MiB file.
- 2026-12-26 tests: the lead confirmed the red. These pass already and guard: the time at the
  default URI limit, the parser's memory (the lockfile holds 0.21.3), LIB-SEC-039, LIB-QA-049's
  two lockfile tests and LIB-QA-047's rule from 1.0.
- 2026-12-26 tests: step 1 changed existing tests: the URI limit raised in six; pinned template
  counts; LIB-QA-006, 021 and 034 follow the new marker, permission and install step.
- 2026-12-26 tests: the push-run query, run on the real API, finds three runs for `a698955` and
  none for `5948a6b`.
- 2026-12-26 implementation: tooling and CLI done; the release gate, run by the lead on the real API, passes
  `a698955` and `ec82420` and refuses `5948a6b`.
- 2026-12-26 implementation: library done. The lead changed four pinned template counts the design
  missed (223 to 224 in `catalog_json.rs` and twice in `xtask/tests/catalog.rs`; read templates 100
  to 101 there) and re-pinned eight mutant exclusions that moved.
- 2026-12-26 gate: 4,073 tests pass, and so do clippy, rustdoc, the 1.85 check, cargo-deny and the hook tests.
- 2026-12-26 verification, tooling: PASS for LIB-QA-047, 048 and 049; FAIL for LIB-QA-046 (why the
  fuzz check is skipped) and LIB-CLI-013 (`-` and a control character quoted wrongly). One fix round.
- 2026-12-26 verification, tooling, round 2 (4876b94): PASS for all five rows; two wordings taken.
- 2026-12-26 verification, library (5de3946): PASS for LIB-SEC-035 to 039; FAIL for LIB-SEC-033 and
  034, whose docs claimed linear time and a worst-case memory that two inputs exceed. One is a new
  finding, R7: quadratic time in an Event's `occurece` children, older than this slice. It gets
  row LIB-SEC-040. One fix round.
- 2026-12-26 fix round, library: LIB-SEC-040 done, its timing test red first. The lead accepted a new
  expected text in `doc_statements.rs` (LIB-DOC-022): the old one called id lists the worst input.
- 2026-12-26 verification, library, round 2 (c65305e): the code passes. LIB-SEC-034 and LIB-DOC-022
  passed on the condition of a higher worst-case memory figure, applied with the verifier's text.
