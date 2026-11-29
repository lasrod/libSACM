# Verification 0096 — release mutation run

- Date: 2026-11-29
- Row verdict: LIB-QA-007: PASS
- Row verdict: LIB-COMPAT-004: PASS
- Row verdict: SACM23-XMI-020: PASS
- Row verdict: SACM23-XMI-025: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: f50a708, plus the verifier's wording
- Slice brief: [docs/slices/0096-release-mutants.md](../slices/0096-release-mutants.md)

## Result

The full mutation run 46216703112 on `main` (99a1e90) missed four mutants and timed out
none. The verifier checked each against the code. Each is equivalent or cost-only, as its
triage row says:

- `limits.rs` `+`→`*` in `walk`: the next construct starts at the same byte.
- `holds_fragment` → `true`, and `>`→`>=` in `Node::complete_scope` and `complete_element`:
  only metadata with a fragment is completed or counted, so only an unused scope is added.

Every `exclude_re` matches a current mutant. The two `|=` entries match every `|=` of their
function, and their reasons hold for each.

Shard 8 tested nothing: its baseline overran a 5 s deadline in
`lib_compat_004_type_checks_are_linear`. That test's input is longer and its deadline is
30 s. The verifier's hand mutation of the type cache fails it, and the correct read takes
about 3.5 s with eight copies running. The padded-ids and missing-ids linear tests also have
30 s deadlines; a hand mutation of `Locator::locate` fails the padded-ids test. Every
deadline stays below the mutants profile's 120 s termination.

The gate passed: fmt, clippy, the workspace tests (3618), xtask, docs, the matrix, deny.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | LIB-QA-007 | A triage row named the old position `4859:25`. | Fixed with the verifier's text (`4859:29`). |
| Non-blocking | LIB-COMPAT-004 | The comments gave one machine's times as general. | Fixed with the verifier's text (45 to 70 s; 15 to 20 times). |
| Open | LIB-QA-007 | The shard 8 rerun had not finished. | Its result is checked before the release. |
