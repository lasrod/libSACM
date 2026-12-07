# Verification 0111: the CLI findings

- Date: 2026-12-08
- Row verdict: LIB-CLI-007: PASS
- Row verdict: LIB-CLI-008: PASS
- Row verdict: LIB-CLI-009: PASS
- Row verdict: LIB-CLI-010: PASS
- Row verdict: LIB-SEC-017: PASS
- Rounds: two; LIB-CLI-008 failed the first and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 308c7e4
- Evidence: PR #154; CI runs 47891279067 and 47897483890; local gate at the head
- Slice brief: [docs/slices/0111-cli-hardening.md](../slices/0111-cli-hardening.md)
- Security review: [docs/security/review-2026-12-07.md](../security/review-2026-12-07.md)

## Result

The command-line findings of the security review of 2026-12-07 (F3, F5, F7 for file
names, F15) and one library finding (F17) are fixed, each under a row.

- **LIB-CLI-007.** `sacm` stops reading one byte past the size limit. An endless file is
  refused within the deadline on Linux and macOS.
- **LIB-CLI-008.** The verifier found no path, on Windows or Unix, by which an existing
  regular file is truncated or half-written: every failure it tried left the file intact
  and removed the temporary file. That includes an output held open by another process.
- **LIB-CLI-009.** File names and usage errors print escaped; JSON decodes to the same
  string.
- **LIB-CLI-010.** An output over the read limits exits 2 with one line on stderr.
- **LIB-SEC-017.** A preview holds 0.3 MB where it held 131 MB; a refused delete allocates
  1.2 MB where it allocated 132 MB.
- **Unix-only tests** ran and passed in CI on Linux and macOS, in both rounds.
- **Mutations.** 47 by hand by the verifier across both rounds. Each fails a test, except
  two that cannot be observed (`sync_all`, triaged; the order of permissions and content,
  a follow-up) and one in test-support code.
- **Tests.** The step-1 tests differ from the red snapshot only by additions.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-CLI-008 | Nothing pinned the temporary file's name, directory, `create_new` or the retry; six mutants survived, one of which would overwrite a user's file | Four unit tests added; each named mutant fails one |
| Blocking | LIB-CLI-008 | On Unix the read-only check read mode bits, so a file this user cannot write, in a directory they can, would be replaced by the rename | A write probe refuses it before anything is written; `a_read_only_target_is_refused_before_anything_is_written` added |
| Non-blocking | LIB-CLI-008 | New content sat in a default-mode temporary file before the kept permissions were applied | Permissions are set before the content; the order has no control (follow-up) |
| Non-blocking | LIB-CLI-008, LIB-CLI-009 | Five wording items (permission bits not owner, the directory must allow creating a file, the README bullets, the CHANGELOG, the row) | Fixed with the verifier's text |
| Non-blocking | LIB-CLI-008, LIB-CLI-009 | Root on Unix, a failed rename without an automated test, alternate data streams, combining marks | `docs/follow-ups.md` |
