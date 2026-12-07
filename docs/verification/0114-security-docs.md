# Verification 0114: security evidence pages

- Date: 2026-12-08
- Row verdict: LIB-SEC-019: PASS
- Row verdict: LIB-SEC-020: PASS
- Row verdict: LIB-SEC-021: PASS
- Row verdict: LIB-QA-035: PASS
- Rounds: two; LIB-SEC-019 and LIB-SEC-020 failed the first and passed after one fix round
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: d4ad082, then f9fbd88 (the fix round)
- Evidence: PR #157; CI runs 47931148885 and 47931148833; local gate at the head
- Slice brief: [docs/slices/0114-security-docs.md](../slices/0114-security-docs.md)

## Result

- **LIB-SEC-019.** The OWASP page's items equal the published sources: the ten CI/CD
  risks, the 36 SCVS level 1 controls, the ASVS chapters. The verifier checked every XML,
  limits and release line, all CI/CD lines, most SCVS lines and half the ASVS lines
  against the cited rows, the workflows and the live settings. 17 page mutations and 23
  checker mutations each fail a test.
- **LIB-SEC-020.** The 67 ids match `criteria.yml` level 0 in order, group and level.
  Each answer was compared with the criterion's text, the repository and its live state.
  14 page mutations each fail a test.
- **LIB-SEC-021.** An `xi:include` element is kept as written and its target is never
  read. The verifier made the reader resolve the include, drop it, and drop its
  attributes; each change fails the test. Six other positions of the element, in both
  modes, put nothing of the target in the document or the output.
- **LIB-QA-035.** Eight mutations of the lint check each fail its control. Cargo refuses
  a member that overrides the workspace lint, and rustc refuses `#![allow(unsafe_code)]`.
- **Tests.** The test files equal the red snapshot, plus one control added in the fix round.

## Not yet true

Four OpenSSF answers on static analysis and advisories hold only once `codeql.yml` and
`advisories.yml` are on `main` and CodeQL default setup is off (LIB-QA-028, LIB-QA-032).
The page's first "By hand" step says to wait for that before pasting.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-019 | The page said dates are typed and checked; a date is free text and never checked | Corrected, citing D-DATE |
| Blocking | LIB-SEC-019 | The page said each `.crate` has an attested SBOM; none has yet, and tags are signed only from 0.5.3 | Corrected: provenance from 0.5.3, attested SBOMs from the release after it |
| Blocking | LIB-SEC-020 | `version_tags` said every release tag is signed | Corrected: signed from v0.5.3 |
| Blocking | LIB-SEC-020 | Four answers are not true until the workflows are on `main`, and the page did not say so | A first "By hand" step says to wait, and names the four |
| Non-blocking | LIB-SEC-019, LIB-SEC-020 | Six wording items (strict read returns the document, the node limit, SBOMs from 0.5.3, the daily advisory scan, provenance from 0.5.3) | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-019 | A cited row at `tests-failing` had no control | Control added; the named mutant fails it |
| Non-blocking | LIB-SEC-021 | A reader that opened the target and discarded it would pass; that rests on LIB-QA-017 and LIB-QA-027 | `docs/follow-ups.md` |
| Non-blocking | LIB-QA-035 | The check does not look for `--cap-lints` or `rustflags` in `.cargo/config.toml` | `docs/follow-ups.md` |
| Non-blocking | LIB-SEC-019 | ASVS ids are checked by chapter only; the `copilot` environment is not in the review record | `docs/follow-ups.md` |
