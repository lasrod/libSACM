# Verification 0114: security evidence pages

- Date: 2026-12-08
- Row verdict: LIB-SEC-021: PASS
- Row verdict: LIB-QA-035: PASS
- Rounds: one for these two rows
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: d4ad082
- Evidence: PR #157; CI runs 47931148885 and 47931148833; local gate at the head
- Slice brief: [docs/slices/0114-security-docs.md](../slices/0114-security-docs.md)

## Result

- **LIB-SEC-021.** An `xi:include` element is kept as written and its target is never
  read. The verifier made the reader resolve the include, drop it, and drop its
  attributes; each change fails the test. Six other positions of the element, in both
  modes, put nothing of the target in the document or the output.
- **LIB-QA-035.** Eight mutations of the lint check each fail its control. Cargo refuses
  a member that overrides the workspace lint, and rustc refuses `#![allow(unsafe_code)]`.
- **Tests.** The test files equal the red snapshot.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-SEC-021 | A reader that opened the target and discarded it would pass; that rests on LIB-QA-017 and LIB-QA-027 | `docs/follow-ups.md` |
| Non-blocking | LIB-QA-035 | The check does not look for `--cap-lints` or `rustflags` in `.cargo/config.toml` | `docs/follow-ups.md` |
