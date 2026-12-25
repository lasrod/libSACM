# Verification 0132 — the same reads with roxmltree 0.21.2 and 0.21.3

- Date: 2026-12-25
- Row verdict: LIB-SEC-005: PASS
- Row verdict: LIB-SEC-008: PASS
- Verifier: `sacm-verifier` (independent; read-only), two rounds
- Commit: 4c0bfa9, then the wording of this close; evidence: CI of PR #194, whose MSRV job
  tests with both versions
- Slice brief: [docs/slices/0132-roxmltree-0-21-3.md](../slices/0132-roxmltree-0-21-3.md)

## Result

A harness compared this branch on both parser versions with 0.7.3 on 0.21.2: about 2.8 million
generated inputs in four encodings and both modes, and 3,518 files with their mutations. No
panic; with 0.21.2 no input 0.7.3 reads is refused; the versions differ only as ADR 0005 amendment 2
states. 28 hostile patterns at 4 and 8 MiB each read within 0.4 s in a release build. Hand
mutations of the new logic are killed. The verdict was conditional on the wording below, which
was applied verbatim.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-005, LIB-SEC-008 | An attribute `p:xmlns` is taken for a namespace declaration: lost by both versions, refused beside `xmlns` by 0.21.3 | Older than the slice; row LIB-SEC-032, and stated as a known difference |
| Blocking | LIB-SEC-005 | With 0.21.2, wrong columns after a wide `=`, and a lost prefix over 65,535 bytes | Fixed: spans are found in the source text |
| Blocking | LIB-SEC-005 | A `<?` with no name got a target reason | Fixed; control added |
| Blocking | LIB-SEC-005 | No test for a character reference with no `;` | Control added |
| Blocking | LIB-SEC-005, LIB-SEC-008 | The ADR, rows and CHANGELOG understated the differences between versions | Fixed with the verifier's text |
| Non-blocking | LIB-SEC-005 | ADR 0016 and the CHANGELOG overstated or predated the order rule | Fixed with the verifier's text |
