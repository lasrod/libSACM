# Verification 0134 — fixes from the security review for 0.8.0

- Date: 2026-12-26
- Row verdict: LIB-SEC-033: PASS
- Row verdict: LIB-SEC-034: PASS
- Row verdict: LIB-SEC-035: PASS
- Row verdict: LIB-SEC-036: PASS
- Row verdict: LIB-SEC-037: PASS
- Row verdict: LIB-SEC-038: PASS
- Row verdict: LIB-SEC-039: PASS
- Row verdict: LIB-SEC-040: PASS
- Row verdict: LIB-QA-046: PASS
- Row verdict: LIB-QA-047: PASS
- Row verdict: LIB-QA-048: PASS
- Row verdict: LIB-QA-049: PASS
- Row verdict: LIB-CLI-013: PASS
- Verifier: `sacm-verifier` (independent; read-only), two sessions: library, and tooling with the CLI
- Commit: the first commit of the slice's pull request, which holds the verified local commits
  c65305e (library) and 4876b94 (tooling and CLI) and the wording of this close; evidence:
  workspace tests 4,078 passed on c65305e. No CI or mutation report existed, because the branch
  was kept local until the fixes were verified
- Slice brief: [docs/slices/0134-security-review-080.md](../slices/0134-security-review-080.md)

## Result

**Library.** Old and new reads agree on 200,272 documents, and on 720,642 more with every form of
an Event's date, except for the `nsN` change the CHANGELOG states. About 45 other hostile shapes
stayed within the documented limits. 39 of 40 hand mutations are killed; the survivor, a revision
renewed for every new id, is harmless.

**Tooling and CLI.** The release gate, run on seven real commits, decided each correctly. 320
arguments with control characters are quoted without a forged line. Every hand mutation is killed.

LIB-SEC-034 passed on the condition of the last blocking wording below, which was applied verbatim.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-033 | Read time was not linear: an Event's `occurece` children took quadratic time | Fixed under a new row, LIB-SEC-040 |
| Blocking | LIB-SEC-033 | Its slowest shape takes four times as long as plain Claims, not twice | Fixed, and measured again |
| Blocking | LIB-SEC-034, LIB-DOC-022 | The documented worst case for memory was too low, twice | Fixed with the verifier's text |
| Blocking | LIB-CLI-013 | `-` and a control character was quoted as `'-\'` | Fixed, with tests |
| Blocking | LIB-QA-046 | The docs gave the wrong reason for skipping `fuzz (smoke)` | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-003, 023, 036, 037, LIB-QA-034, 047, 049, LIB-CLI-013 | Wording, and a gap for this repository's own package names | Fixed |
