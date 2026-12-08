---
slice: 0117
name: diagnostics-memory
state: done
step: closed
rows: [LIB-SEC-022]
mode: pr
---

# Slice 0117 — What a read's diagnostics take

Base: `main` at fb80c3b (after PR #160, the M9 close).

## Scope

Finding F16 of the 2026-12-07 security review: a read's budget counts a diagnostic's text
but not its fixed size, in either mode, so the diagnostics of content that is not SACM 2.3
can take far more memory than the input (4 MB of preserved elements peaked at 1,326 MiB).
Measure first; then either state a bound and accept, or count a fixed cost per diagnostic
in the read budget. The second refuses inputs read today, in both modes: a breaking change,
taken before 0.6.0 if needed. Also: the OpenSSF page's two maintainer steps are done.

## Basis

Quality row: acceptance by the lead. The security review of 2026-12-07 (F16), OWASP ASVS
5.0 V15.2.2, ADR 0041 amendment 1 (what the read budget counts).

## Log

- 2026-12-08 lead: LIB-SEC-022 from candidate; measurement first (builder, harness in
  `target/scratch/`, not traced), then the decision.
- 2026-12-08 measured (harness `target/scratch/f16-measure`): a kept diagnostic takes
  600-700 B and is charged 7-18 B. Worst peak 2.65 GiB from 17.8 MB (Terms with 254
  unknown attributes; the text budget binds, not the node limit); worst ratio 420x
  (2.5 MB of `<x/>a`). Baseline 32 MiB strict Claims: 671 MiB. Strict equals tolerant.
  Corpus: at most 508 diagnostics per file. Side finding: preserved content's structures
  are uncounted too (32 MiB of attribute-laden `<x>` keeps a 550 MiB document).
- 2026-12-08 lead decision: each kept diagnostic is charged 160 bytes (its size) besides
  its text; at the defaults about 200k diagnostics fit (~140 MiB), and no corpus file
  comes near. Breaking, for 0.6.0. The preserved structures become candidate LIB-SEC-023.
  The maintainer may veto.
- 2026-12-08 design (designer; saved by the lead in `target/slice-0117-design.md`): one sum
  `160 + text` in `Budget::keep_diagnostic`, a private constant (not `size_of`: the same on
  every target), the existing `SACM-SEC-003/kept-text` refusal; no public API change. ADR 0041
  amendment 4 (D12, D13) filed proposed. Lead rulings: OWASP V15.2.2 becomes Met; the
  validation charge (LIB-SEC-012) stays. LIB-SEC-022 analyzed; LIB-SEC-023 candidate;
  LIB-SEC-003's acceptance moves by 160 per diagnostic.
- 2026-12-08 tests: red confirmed by the lead (three new tests, five changed LIB-SEC-003
  tests and the budget unit test fail on the missing charge; the `size_of` tripwire and the
  memory test pass by design: 171 and 248 MiB peaks); snapshot `red-0117.tar`. Approved
  change to a step-1 test: `lib_sec_003_write_stays_within_the_documented_bound` passes the
  TaggedValues input's real kept bytes, 35,580 (200 Warnings x (160 + text)), not 0; the
  design missed it. Builder step 2 running.
- 2026-12-08 the maintainer approved ADR 0041 amendment 4 (accepted).
- 2026-12-08 implementation: the charge, rustdoc and doctest, docs; builder's gate green.
  Hand mutation: 0, 159, 161, `saturating_sub`/`mul` killed; charging 160 and the text
  separately (either order) and `wrapping_add` survive, equivalent (the read stops at the
  refusal; the overflow is unreachable). Peak table re-measured (2026-12-08): flat 33.4 MB
  Claims 836 MiB (1,154 on 2026-11-29, before M8's read work), 175 and 254 MiB for the two
  budget-filled shapes, 1,081 MiB for 32 MiB of attribute-laden preserved `<x>`
  (LIB-SEC-023). Lead rulings: OWASP V15.2.2 Met names LIB-SEC-023 in its text (the page's
  gaps check admits no gap row for a Met item); two bullets rewrapped to four lines.
- 2026-12-08 verify round 1 (2677230): LIB-SEC-003 PASS; LIB-SEC-022 FAIL. No test charged an
  Info diagnostic with no text and no affected id (five mutants survived the suite), and the
  `Code::LIMIT_EXCEEDED` rustdoc and the SACM-SEC-003 catalog entry described the old
  charge. Fix round: the verifier's control test and texts (builder); acceptance and test
  cited (lead); the untested "never decreases" to follow-ups.
- 2026-12-08 verify round 2 (2a178c6): PASS for both rows
  ([record](../verification/0117-diagnostics-memory.md)); LIB-SEC-022 verified.
