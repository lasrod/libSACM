# Verification 0093 — A preserved fragment reads back with the bindings its written place declares

- Date: 2026-11-29
- Row verdict: LIB-COMPAT-022: PASS
- Row verdict: LIB-COMPAT-023: PASS
- Row verdict: LIB-SEC-004: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: b92f5f6 (rounds at 5a16cb4, 49f81be, 1934dac); CI run 46192196556
- Fuzz evidence (LIB-SEC-004): `fuzz (smoke)` job
  https://github.com/lasrod/libSACM/actions/runs/46192196556/job/141125344271 (xmi_read
  124,376 runs in 61 s, serde_records 114,624 runs in 31 s; no crash, timeout or out-of-memory)
- Slice brief: [docs/slices/0093-fragment-scopes.md](../slices/0093-fragment-scopes.md)

## Result

The fuzz smoke run of slice 0092 found a tolerant round-trip defect. A start tag the writer
writes around a preserved fragment can declare a binding that was not in scope where the
fragment was read. Two sources: a renamed `nsN` prefix, or a holder that a same-file proxy
moves a root into. The second read then differs from the first.

What changed:

- **Read side.** The read records those bindings on the fragment's outermost element, counts
  them against the size limit, and drops inner declarations that the written place repeats.
- **Edits.** `MoveElement` and `CopyElements` do the same for moved and copied fragments. A
  move lists the contained elements that change, as `compare::changes` does.
- **Regression inputs.** Both fuzz crashes are regression inputs. Every fixture with a default
  namespace added passes the XMI oracle.

Strict output is unchanged, no existing golden changed, and there is no public API change.

The verifier measured release builds against `main`:

| Shape | Size | This slice | `main` |
|---|---|---|---|
| Chain of roots joined by proxies | 2.51 MB | 0.72 s | 0.70 s |
| Text values below the chain | 5.09 MB | 0.58 s | 0.44 s |
| File with many ordinary bindings | 148 KB | 0.49 s | 0.35 s |

Nested packages below a chain are refused with SACM-SEC-003 in 0.6 s. A chain of 100 or more
roots with one fragment below it is now refused; LIB-COMPAT-024 refuses such files too.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Blocking (round 1) | LIB-COMPAT-022 | Every element whose bindings changed the scope copied it, uncounted; a chain of proxy-moved roots read in quadratic time (2.3 MB: 78 s). | Scopes kept as a parent-linked chain, resolved only where a fragment is completed; timed test. |
| Blocking (round 1) | LIB-COMPAT-022 | A text's metadata was not tested against its element's own bindings (mutant H3). | Test case added. |
| Blocking (round 2) | LIB-COMPAT-022 | Resolving a scope built every frame on the path, uncounted (nested packages: 28.6 s). | Each scope built on the way is counted; timed test. |
| Blocking (round 3) | LIB-COMPAT-022 | Value scopes were built but not counted (5 MB: 68 s); the frame asked for was counted twice, so a 148 KB file was refused; the refusal location was untested. | Scopes built only for metadata holding a fragment; frames on the way counted once; location tests. |
| Non-blocking | LIB-COMPAT-023 | The cost text omitted per-element scope copies. | The subtree is completed with the new parent's scope; the verifier's text. |
| Non-blocking | LIB-COMPAT-023 | Three equivalent `\|=` mutants (they only feed a `debug_assert`), and two stale `move_changes` exclusions. | Triage rows; exclusions re-pinned. |
| Non-blocking | LIB-COMPAT-022 | Filter-removal mutants that only cost time survive. | Triage if CI reports them missed. |

The maintainer approved the second and third fix rounds (ADR 0006).
