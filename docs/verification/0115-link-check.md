# Verification 0115: every link in the repository resolves

- Date: 2026-12-08
- Row verdict: LIB-DOC-017: PASS
- Rounds: one
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 5c0fd07
- Evidence: PR #158; local gate at the head, then on a `git archive` copy of 5c0fd07
- Slice brief: [docs/slices/0115-link-check.md](../slices/0115-link-check.md)

## Result

- **LIB-DOC-017.** Every case the acceptance names, reported and not reported, is in the
  control. The check lists files with `git ls-files`, sorts them and uses ordered
  collections, so its output is deterministic; it reads no network.
- **Mutation.** 59 hand mutants of the check. 42 fail a test. Four exotic forms would let
  a broken link pass: only the first URL on a Rust line scanned, any tag starting with
  `a`, `data-id` taken as `id`, an empty URL scheme. Ten others would report a valid
  link, so the gate fails loudly. Three are equivalent in practice.
- **assurance-forge links.** Confirmed offline in a local clone: commit `0f51870` is on
  its `main`, and the five targets exist there under `docs/sacm/`, as the original
  relative links named them.
- **Tests.** The test files equal the red snapshot plus added control cases; nothing was
  removed or weakened. The LIB-DOC-016 tests are unchanged and pass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-DOC-017 | `docs/style.md` said to link this repository by relative path, which would break links in crate READMEs and rustdoc | Fixed with the verifier's text: those use `blob/main` URLs |
| Non-blocking | LIB-DOC-017 | The Checks entry of `docs/style.md` and the requirement claimed more than the test checks (bare URLs in Markdown text) | Fixed with the verifier's text |
| Non-blocking | LIB-DOC-017 | The README said the command-line tool installs itself | Fixed with the verifier's text |
| Non-blocking | LIB-DOC-017 | Surviving hand mutants, outside the acceptance's control list | `docs/follow-ups.md` |
| Non-blocking | LIB-DOC-017 | Bare URLs in Markdown text, tracked files deleted from the working tree and percent-encoded destinations are not checked | `docs/follow-ups.md` |
| Non-blocking | — | The brief's front matter said `step: tests` | Updated at close |
