---
slice: 0127
name: preserved-reads
state: done
step: close
rows: [LIB-API-031, LIB-API-032, LIB-API-033, LIB-COMPAT-027, LIB-EDIT-029, LIB-RT-007, LIB-DOC-025]
mode: pr
---

# Slice 0127 — reading preserved content by value

## Scope

Read-only access to the values a tolerant read keeps as preserved content (issue #170):
an element's preserved attributes, and preserved elements of an undeclared class with
their holder. Nothing changes in what a write does with preserved content. Discarding
preserved content (#162) is apart.

## Basis

Issue #170 (the maintainer, 2026-12-09), for Assurance Forge's read-only view of GSN
Metamodel files (lasrod/assurance-forge#971). Base: `main` (1412f42).

## Design

ADR 0044 amendment 3 (accepted, the maintainer, 2026-12-10). Additive, released in 0.7.1:
`SacmElement::preserved_attributes` and `preserved_children`, `Document::preserved_elements` and
`preserved_element`, with the views `PreservedAttribute`, `PreservedElement`, `PreservedChild`
and `ClassName` in `sacm::model`. Brief: `target/slice-0127-design.md`.

## Log

- 2026-12-10 lead: slice 0126 is paused until Assurance Forge runs again (the maintainer,
  2026-12-10), so this slice starts from `main`. Designer running.
- 2026-12-10 design: `sacm-designer` brief saved as `target/slice-0127-design.md`. Milestone M12
  and seven rows analyzed; LIB-API-034 (the document's own attributes and text) deferred. The
  SACM-XMI-003 Warning count stays out of scope (ADR 0044 D4: one per construct).
- 2026-12-10 lead: the maintainer approved ADR 0044 amendment 3 and release 0.7.1.
- 2026-12-10 tests: 31 tests red, confirmed by the lead: every compile error is a name of the
  new API; snapshot `red-0127.tar`. Accepted: the shared helper `tests/common/preserved_views.rs`;
  deleting a holder in LIB-EDIT-029 adds `PackageDeletePolicy::DeleteRecursively` (it holds a kept
  element, so it is not empty); LIB-RT-007's strict start writes tolerantly and reads back
  strictly, since a strict write refuses kept content by design; `PreservedElement::attributes()`
  gives no namespace declaration, as `preserved_attributes()` gives none. Verified tests changed
  as the design says: LIB-API-027 (16 pinned functions), LIB-API-005 (four new types).
- 2026-12-10 lead: the maintainer asked for release 0.7.1 today (Assurance Forge waits on #170).
- 2026-12-10 implementation: the step-1 tests pass; the builder's full gate passes. No step-1 test
  changed. Accepted: `PreservedElement::id()` trims as the id space does (SACM23-XMI-025), so
  every id it gives is in use; `messages-0.1.0.txt` gains the new fixture's 8 lines, none
  changed. The public methods sit at the end of `model/document.rs`, so no pinned mutant moved.
  Hand mutation: 29 mutants, 25 caught, 4 equivalent (an `xml`/`xmlns` or empty prefix is never
  bound; the lookup's element-id and `preserved` checks are implied by unique ids).
- 2026-12-10 verification round 1: FAIL on LIB-API-032 and LIB-API-033 (the lookup's region
  logic and an EMF-namespace Extension inside kept content untested; the cost of
  `preserved_children` and `preserved_elements` not as documented); the other five rows pass.
  Fix round: controls C1 and C2, `top` takes the fragment's content without a scan, two wording
  fixes, one assertion for LIB-API-031. Approved change to a step-1 test: LIB-DOC-025's
  threat-model sentence becomes the verifier's wording.
- 2026-12-10 lead: CodeQL alert 250 (path injection in the LIB-RT-007 corpus sweep, test code)
  dismissed as used in tests, with the maintainer's approval. The 100 alerts of the same kind on
  main, raised since LIB-QA-041 turned on local sources, are triaged after 0.7.1.
- 2026-12-10 verification round 2: PASS on all seven rows (record
  `docs/verification/0127-preserved-reads.md`). M12 is 7/7 verified, with LIB-API-034 deferred.
- 2026-12-10 lead: upstream `dtolnay/rust-toolchain` moved its `v1` tag to d915a31 (the 1.100.1
  patch release), so zizmor's `ref-version-mismatch` failed the required check on every pull
  request. All 17 pins and the 2 golden lines of `supply_chain.rs` now name d915a31 (builder);
  the release workflow's golden test passes.
