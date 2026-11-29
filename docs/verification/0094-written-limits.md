# Verification 0094 — A read accepts only what its write reads back under the same element limits

- Date: 2026-11-29
- Row verdict: LIB-COMPAT-024: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: a4ab5ee (first round 0747c3f); CI run 46210416426
- Slice brief: [docs/slices/0094-written-limits.md](../slices/0094-written-limits.md)

## Result

A file could be within the caller's depth, namespace-binding and attribute limits while the
library's own written copy broke them. Six sources do this:

- a chain of roots joined by same-file proxies;
- a C++ name shape;
- a moved root's `xmi:type`;
- a generated `xmi:id`;
- an element-form reference;
- a renamed EMF namespace.

The read now writes its document tolerantly, without indentation, into the pre-parse scan's
own checks. It refuses at the first breach, in both modes, with the existing SACM-SEC-003
templates, at the input start tag of the element written.

The verifier read every fixture at its least depth, binding and attribute limits, wrote it in
both modes and read it back in both modes. It probed eight more sources of a larger written
form. Every written form read back under the same limits.

It also confirmed:

- **Linear cost.** Release builds of `main` against this slice:

  | Input | `main` | This slice |
  |---|---|---|
  | Flat package, 33.5 MB | 2.98 s | 2.91 s |
  | Chain of proxy-moved roots | 0.28 s | 0.35 s |

- **Peak memory:** unchanged.
- **Size and node limits:** each file's own, as the maintainer decided.

The only test changes are the ones approved in the slice log.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking | LIB-COMPAT-024 | `xmi::write`'s round-trip docs promised the read's limits after edits too; an edit can nest or name an element past them. | The verifier's text: only with no edits. |
| Blocking | LIB-COMPAT-023 (triage) | Two mutants triaged as cost-only (`&&` with `\|\|` in `Text::lacks_scope` and `Node::lacks_scope`) make a move report a descendant as changed. | Exclusions removed; a control test kills both. |
| Non-blocking | LIB-COMPAT-024 | Two `Deref for Out` mutants missed in CI; `deref` is never called. | Triaged as equivalent. |
| Non-blocking | LIB-COMPAT-024 | Wording in ADR 0041 D11, the CHANGELOG, the output-size bullet and a peak-memory time; strict read-backs in tests 1 and 3. | Fixed with the verifier's text; the tests check `==` and the same bytes in both modes. |
| Non-blocking | LIB-COMPAT-024 | The document-element location of a refusal looks unreachable. | A comment says why; the unit test pins the fallback. |
