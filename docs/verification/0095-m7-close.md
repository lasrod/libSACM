# Verification 0095 — M7 close

- Date: 2026-11-29
- Row verdict: LIB-SEC-002: PASS
- Verifier: `sacm-verifier` (independent; read-only); audit by `matrix-steward`
- Commit: ff24bfe, plus the verifier's wording
- Slice brief: [docs/slices/0095-m7-close.md](../slices/0095-m7-close.md)

## Result

The matrix-steward audited every M7 row against its code, tests and verification record, and
found no code defect. It found 17 wording, citation and dependency findings:

- Some rows promised round trips without the conditions that `xmi::read`, `xmi::write` and
  ADRs 0033, 0036, 0041 and 0042 now state: limits that admit the output, strict-writability,
  and the binding completion of a move or copy.
- Some earlier rows contradicted later amendments.

The lead applied them. The verifier checked each changed row against the rustdoc and ADRs,
and probed three of them:

- a renamed XMI 2.4.1 root attribute round-trips;
- an EMF-namespace Difference with a repeated id is refused;
- a move and a copy complete and drop declarations.

It found the wording true, apart from ten refinements, which were applied with its text.

The other changes:

- **LIB-SEC-002.** The deep-chain test's deadline is 60 s, which still catches a hang and
  quadratic work, below the mutants profile's 120 s termination. The stack bound is unchanged.
- **Follow-ups.** Five follow-ups became candidate rows, none promised for 0.5.0. Four were
  closed as done.
- **CHANGELOG.** The new read refusals and template changes are listed under Breaking.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-COMPAT-003, -022, LIB-EDIT-017, LIB-COMPAT-024, SACM23-XMI-033, LIB-COMPAT-025, LIB-API-027 | Wording precision: which prefix is renamed, the declarations a move drops, the limits clause, a missing dependency, the reasons for candidacy. | Fixed with the verifier's text. |
| Non-blocking | CHANGELOG, docs/releasing.md, docs/follow-ups.md | The LIB-API-013 template change belongs under Breaking; the preamble and the release check broke the four-line rule; the ScrubReferences note. | Fixed with the verifier's text. |
