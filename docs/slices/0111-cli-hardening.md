---
slice: 0111
name: cli-hardening
state: done
step: closed
rows: [LIB-CLI-007, LIB-CLI-008, LIB-CLI-009, LIB-CLI-010, LIB-SEC-017]
mode: pr
---

# Slice 0111 — The CLI findings

## Scope

The command-line findings of the 2026-12-07 security review, and one library finding:
- `sacm` stops reading one byte past the size limit (F3);
- `-o` replaces its output by a rename, so a failed or in-place write keeps the file (F5);
- file names and usage errors print with control and format characters escaped (F7);
- an output over the read limits is "not checked" (exit 2), not "round trip failed" (F15);
- a delete holds a holder's id once (F17: 1.2 MB of input made a preview hold 2.1 GB).

Left for later M9 slices: CI and release (F4, F9 to F13), the OWASP page, the OpenSSF
badge answers, and F16 (measure first).

## Basis

SACM 2.3 and XMI 2.5.1 are silent on all of it; the rules are the project's own.
ADR 0023 amendment 3, ADR 0011 amendment 6, LIB-SEC-003, LIB-SEC-014.
Base: `slice/0110-hostile-input` (#153), verified; `main` once it merges.

## Design

No public library change. In the CLI: `read_input`, `replace_file`, `escaped`, and
`check_reload` telling a limit refusal from a failed reload. In the library: the dangling
references of one holder share its id through an `Arc`.

Check order: arguments, bounded read, `xmi::read`, strict save, strict reload (a limit
refusal exits 2), compare, replace the output, the `ok` line.

## Log

- 2026-12-08 design: all five findings confirmed. F15 and F17 were run and are wider than
  the review said: flat files hit the node limit too, and a refused delete and `apply`
  allocate as the preview does. The review record keeps its findings table (it is
  history); the measurements are under "Also found while fixing".
- 2026-12-08 the maintainer accepted the designer's three recommendations: exit 2 for an
  output over the read limits rather than a raised limit; in-place convert is allowed; the
  F17 fix is in this slice.
- 2026-12-08 slice 0110 merged (#153); `main` is merged into this branch.
- 2026-12-08 red confirmed by the lead on Windows: 7 of the 11 CLI tests that run here
  fail for the designed reason, and `lib_sec_017_*` fails at 131 MB held against a 4 MiB
  bound. Snapshot: `red-0111.tar`.
  - The four `lib_cli_008_*` tests that run here pass before the change: they pin what
    must stay true. The row's red is the `replace_file` unit test, written in step 2.
  - Three tests are unix-only and first run in CI.
  - `lib_cli_007_an_endless_file_is_refused` runs the child under a 4 GB `ulimit -v`, so
    an unfixed binary cannot exhaust a CI runner. Accepted.
  - No hard-link test: a rename leaves a second hard link on the old content, which the
    design lists as not handled.
- 2026-12-08 implementation: as designed, with these deviations, accepted by the lead:
  - a read-only output is refused with the tool's own `permission denied` error;
  - `delete_by_walk` shares the id from a holder's first dangling reference, so the walk
    does not clone every id;
  - the `check_reload` unit test uses an input without namespaces, where the node-limit
    wording arises.
- 2026-12-08 two edge cases found by the builder and decided by the lead to behave as
  before the slice: `-o NUL` on Windows (its metadata cannot be read) and an output that is
  a dangling link are written in place. `lib_cli_008_the_null_device_as_output_is_written_through`
  is new (red, then green); the unix link test gained a dangling-link case.
- 2026-12-08 changes to existing tests: `strings_are_escaped_per_rfc_8259` (DEL is now
  `\u007f`, more characters asserted), `LONG_HELP` in `tests/convert.rs`, and the unit-test
  helper `reload_as` for the new `check_reload` signature.
- 2026-12-08 measured after the fix (LIB-SEC-017): a preview holds 0.3 MB (131 MB before);
  a refused delete allocates 1.2 MB (132 MB); an applied delete 4.5 MB (136 MB).
- 2026-12-08 mutants: 21 by hand. Killed on Windows: 17. Three in `replace_file` and the
  dangling-link branch are visible on Unix only; CI's Linux job runs their tests. Cloning
  the id per reference in `delete_by_walk` survives: that path is test-support only and no
  test measures its memory.
- 2026-12-08 the unix-only tests (five cases) are compile-checked locally and first run in CI.
- 2026-12-08 verification, round 1: LIB-CLI-008 FAIL, the other four rows PASS. The
  unix-only tests ran and passed in CI on Linux and macOS. Fix round:
  - a write probe replaces the read-only check: on Unix the mode bits do not say whether
    this user may write, and a rename would have replaced another owner's file;
  - four unit tests pin the temporary file's place, name, `create_new`, the retry and its
    bound; a fifth pins that a refused target is refused before anything is written (the
    probe's killer on Windows, where the system refuses the rename anyway);
  - permissions are set before the content is written;
  - the verifier's wording in the README, the `replace_file` docs, the CHANGELOG and the
    row. The README bullet is split into sub-bullets for the four-line rule.
- 2026-12-08 verification, round 2: PASS for LIB-CLI-008 and the slice
  (`docs/verification/0111-cli-hardening.md`). All five rows are `verified`.
