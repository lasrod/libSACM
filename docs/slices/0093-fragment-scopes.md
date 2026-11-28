---
slice: 0093
name: fragment-scopes
state: done
step: close
rows: [LIB-COMPAT-022, LIB-COMPAT-023, LIB-SEC-004]
mode: pr
---

# Slice 0093 — A preserved fragment reads back with the bindings its written place declares

Base: `main` (after PR #126 merged).

## Scope

The tolerant round-trip defect the fuzz smoke run of slice 0092 found (LIB-COMPAT-022): a
preserved fragment's outermost element records the bindings in scope where it was read, but
the writer may declare more around it (a renamed prefix on its holder, or a holder a same-file
proxy moves a root into), so the second read differs. Then LIB-SEC-004 is re-verified on a
clean `fuzz (smoke)` run. Edits that move fragments are left out (proposed LIB-COMPAT-023).

## Basis

D-RT; ADR 0033 (top fragment bindings); ADR 0035; SACM23-XMI-030; XMI 2.5.1 §7.3.3 (p. 7).

## Design

No public API change. The read completes each fragment's outermost start with, for each prefix
it does not bind, the binding the innermost written start tag around it declares for kept
content (`declared_bindings`, `Fragment::complete_scope`, crate-private), counted against the
size limit. ADR 0033 amendment 3.

## Log

- 2026-11-28 design: the designer's brief; row LIB-COMPAT-022 `analyzed`.
- 2026-11-28 tests (builder step 1): `fragment_scopes.rs` tests 1 to 6 and four regression
  inputs (the two fuzz crashes 1aa1ae6a and cc2fde73, the minimal input, the proxy input).
  Red confirmed by the lead: tests 1, 2, 3, 5 and 6 fail on the defect, and so does
  `lib_sec_004_every_regression_input_passes_the_oracles`. Test 4 passes today: it guards
  against the fix replacing a fragment's own binding. Test 6's nested half holds today.
  Changes from the design: in test 2 (c) the unknown element beside the roots is
  `<xmi:Thing/>`, because the reader refuses a non-SACM root even in tolerant mode; test 5
  finds 89 fixture variants (77 fail), not 82. LIB-COMPAT-022 is `tests-failing`.
- 2026-11-28 lead: the maintainer decided that an edited tolerant document must also read back
  equal: new row LIB-COMPAT-023 (MoveElement, CopyElements), added to this slice.

- 2026-11-28 design (LIB-COMPAT-023): the designer's brief; row `analyzed`. Its findings: F1
  (a declaration inside a fragment that its written scope repeats is dropped by a later read;
  read side, so it joins LIB-COMPAT-022's fix with a new test written before the code); F2 (a
  copy keeps the binding only a dropped `xmi:uuid` used) and F3 (a strict move under a metadata
  binding), both folded into LIB-COMPAT-023. Lead decision: the cost of a move or copy under
  many bindings is documented, with no refusal (no application needs one). ADR 0033
  amendments 3 and 4, ADR 0036 amendment 1, ADR 0042 amendment 4 written by the lead.
- 2026-11-28 implementation (LIB-COMPAT-022, builder step 2): the fix, with F1's test written
  and shown red first; `implemented`. Two hand mutants survive (a name's or value's metadata
  scope without its own bindings), which the builder argues are unreachable because metadata
  attributes are never renamed. Two integration tests added afterwards (innermost renamed
  binding; text and value metadata), each shown red on HEAD.
- 2026-11-28 tests (LIB-COMPAT-023, builder step 1): tests 1 to 6 in `fragment_scopes.rs` and
  property 7 in `properties.rs`. Red confirmed by the lead: tests 1, 2, 5, 6 and property 7
  fail; tests 3 and 4 pass today as guards (nothing removed; a fragment's own binding kept).
  Goldens the design gave in outline were written out by the builder and checked by the lead.
  `tests-failing`.
- 2026-11-28 implementation (LIB-COMPAT-023, builder step 2): shared scope helpers in
  model/preserved.rs, `Document::complete_scopes`, the move and copy commits, F2; the edit docs
  state the cost. Two hand mutants survive as equivalent (completion is idempotent; a return
  value that only feeds a `debug_assert`). Two unit tests added for mutants the step-1 tests
  missed. `implemented`.
- 2026-11-28 verification: FAIL. Blocking (LIB-COMPAT-022): the read copies a scope for every
  element whose kept bindings change it, uncounted, so a chain of roots joined by same-file
  proxies reads in quadratic time (2.3 MB: 78 s against 0.6 s on main); and no test covers a
  text's metadata completed with its element's own bindings (mutant H3). LIB-COMPAT-023 and
  LIB-SEC-004 wait on it. Fix round: scopes built only where a fragment is completed, with a
  timed test of the chain input and the H3 case (builder); the subtree of a move or copy
  completed with the new parent's scope, and the cost text (builder); acceptance 1 reworded,
  a linear-time acceptance item, ADR 0033 wording, mutants exclusions re-pinned, two
  follow-ups (lead).
- 2026-11-29 fix round (builder): scopes are a parent-linked chain resolved only where a
  fragment is completed (a 2 MB chain input reads in about 1.5 s in a debug build, against
  54 s at 5a16cb4; the new test's deadline is 20 s); the H3 case; a move or copy completes its
  subtree with the new parent's scope; the cost text. The chain input's tolerant write is
  refused on reading back (more than 256 bindings in scope once the proxy-moved roots are
  nested): an older defect, filed as LIB-COMPAT-024 for the next slice. Lead: the
  `move_changes` exclusions re-pinned at 1981:41 and 1988:71.
- 2026-11-29 re-verification: LIB-SEC-004 PASS on its acceptance (fuzz smoke of 49f81be, run
  46159890213 job 141024678472). LIB-COMPAT-022 still FAIL: resolving a fragment's scope builds
  every intermediate frame on its path, uncounted, so nested packages each declaring a binding
  below a chain of roots read 37 times slower than on main (2.07 MB: 28.6 s against 0.78 s).
  LIB-COMPAT-023 waits on it. Stopped for the maintainer (ADR 0006).
- 2026-11-29 maintainer: a second fix round for the remaining read cost (LIB-COMPAT-022). For
  LIB-COMPAT-024 (next slice): a read refuses a file whose written form breaks the depth,
  binding or attribute limits, in both modes; size and node limits stay each file's own.
- 2026-11-29 second fix round (builder): every scope a resolution builds is counted against the
  size limit at its element's start tag, so resolution work is bounded by what the budget
  counts. The nested-package input refuses (SACM-SEC-003, kept namespaces) in about 1.5 s in a
  debug build, against 31 s at 49f81be; a timed test with a 20 s deadline.
- 2026-11-29 re-verification of the second fix round (1934dac): LIB-SEC-004 PASS (fuzz smoke
  run 46179974826, job 141087128673). LIB-COMPAT-022 FAIL, three blocking: (1) a text's value
  scopes are built but not counted (5.09 MB, 67.8 s against 0.5 s on main); (2) the scope of
  the frame asked for is counted twice, so a 148 KB file main opens is refused; (3) the
  refusal location of a resolution charge is untested (four hand mutants survive). Chains of
  roots with a fragment below them are refused from this slice on (LIB-COMPAT-024 refuses them
  too). Stopped for the maintainer.
- 2026-11-29 third fix round (builder), approved by the maintainer: a text's, role's, value's
  or name's scope is built only when its metadata holds a fragment; the frame asked for is no
  longer counted (only the frames on the way); the refusal location is tested. Three timed or
  located tests added. Lead: two triage rows for equivalent `|=` mutants (they only feed a
  `debug_assert`), and the acceptance wording.
- 2026-11-29 re-verification of the third fix round (b92f5f6): LIB-COMPAT-022, LIB-COMPAT-023
  and LIB-SEC-004 PASS ([record](../verification/0093-fragment-scopes.md)).
