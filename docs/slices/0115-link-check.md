---
slice: 0115
name: link-check
state: done
step: closed
rows: [LIB-DOC-017]
mode: pr
---

# Slice 0115 — Every link in the repository resolves

## Scope

A test that checks the links of every Markdown file the repository tracks, and the links
to this repository in the crates' rustdoc, so a link to a missing file or heading fails
the gate. It found the six assurance-forge links of
`docs/sacm/reference/specification-defects.md`, fixed in this slice's first commit. It
does not fetch external URLs: that needs the network, and the result would change from
run to run.

## Basis

Quality row: acceptance by the lead. The maintainer, 2026-12-08: the links at the end of
the specification defects page pointed to the wrong place; check the whole repository.

## Log

- 2026-12-08 base: `slice/0114-security-docs` (PR #157, verified and green, not merged).
- 2026-12-08 lead: links fixed in ad3d40b; a one-off scan of every tracked Markdown file
  and about 200 external URLs found nothing else broken.
- 2026-12-08 tests: red confirmed by the lead (control fails on the stub; the real tree
  passes, its links fixed in ad3d40b); snapshot `red-0115.tar`.
- 2026-12-08 implementation: hand mutation left 9 survivors from 6 gaps in the control;
  the lead approved added control cases (additions only) to kill them.
- 2026-12-08 the maintainer: the root README's `cargo install sacm-cli` paragraph rides in
  this slice (57119f5).
- 2026-12-08 verify: round 1 PASS
  ([record](../verification/0115-link-check.md)); four wording items fixed with the
  verifier's text; surviving hand mutants and unchecked forms to `docs/follow-ups.md`.
