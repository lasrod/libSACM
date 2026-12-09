---
slice: 0126
name: security-records
state: in-progress
step: tests
rows: [LIB-SEC-024, LIB-DOC-021, LIB-DOC-024]
mode: pr
---

# Slice 0126 — the security case, and the records of the two 2026-12-10 reviews

## Scope

This slice records the two reviews of 2026-12-10, and revises the case so it answers
them. It delivers:

- **LIB-DOC-024:** the record of the security review of the changes from 0.5.3 to 0.7.0.
- **LIB-DOC-021:** the record of the first Assurance Forge review (R1) of the security
  assurance case.
- **LIB-SEC-024:** the revised case, which answers R1:
  - it names the trust boundaries in the threat model;
  - its evidence points at a pinned commit;
  - a second Assurance Forge review checks it.

The fixes those reviews found in code, CI and docs are in slice 0125.

## Basis

The maintainer, 2026-12-10: "Document that our first run of Assurance forge found these
findings", "Run the secruity review". Quality and docs rows: acceptance by the lead. Base:
`slice/0125-af-review-fixes` (PR #173).

## Log

- 2026-12-10 lead: LIB-SEC-024's acceptance was set; the row moved from planned to
  analyzed. The case's evidence is pinned to a commit of this slice's branch, which stays
  in main's history because slices merge with merge commits.
- 2026-12-10 tests: four tests red, confirmed by the lead; snapshot `red-0126.tar`.
  `lib_sec_024_the_security_case_reads_strict_and_validates` passes already: the case file
  Assurance Forge wrote reads strict and validates with 0 errors, and `sacm roundtrip`
  gives "round trip ok". It stays as a regression guard.
