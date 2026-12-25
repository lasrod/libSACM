# Verification 0133 — later SACM revisions and attributes named `p:xmlns`

- Date: 2026-12-25
- Row verdict: LIB-COMPAT-004: PASS
- Row verdict: LIB-SEC-032: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: 5ba2839, then the wording of this close; evidence: CI 51838041235 (PR-diff mutants:
  40 caught, 7 unviable, 0 missed); workspace tests 4040 passed on 5ba2839
- Slice brief: [docs/slices/0133-later-sacm-revisions.md](../slices/0133-later-sacm-revisions.md)

## Result

About 65 namespaces and 45 placements of `p:xmlns` were read in both modes with roxmltree 0.21.2
and 0.21.3. Every namespace form ADR 0041 D16 names is refused and every other keeps its
outcome; the attribute is refused everywhere and never dropped. The tests are identical to the
red snapshot. 22 of 23 hand mutations are killed and one is equivalent. The verdict on
LIB-SEC-032 was conditional on the first wording below, which was applied verbatim.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-SEC-032 | The compliance statement did not name the refusal among its limits | Fixed with the verifier's text |
| Blocking | LIB-COMPAT-001 | Its closed list of tolerant refusals lacked the two new ones | Fixed with the verifier's text |
| Non-blocking | LIB-API-009, LIB-API-011, LIB-API-017, SACM23-XMI-001, LIB-SEC-005, LIB-SEC-032, LIB-COMPAT-004 | The same lists elsewhere, in D-STRICT, the README and a comment | Fixed with the verifier's text |
| Non-blocking | LIB-COMPAT-004 | `…/SACM/2.4/`, `…/2.4.1` and the `https` form stay SACM-like | Decided by ADR 0041 D16; reconsider with LIB-COMPAT-018 |
