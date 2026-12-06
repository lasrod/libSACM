# Verification 0108: gaps to close before 1.0

- Date: 2026-12-07
- Row verdict: SACM23-XMI-033: PASS
- Row verdict: LIB-API-027: PASS
- Row verdict: LIB-SEC-011: PASS
- Row verdict: LIB-RT-006: PASS
- Row verdict: LIB-PERF-007: PASS
- Rounds: one round; wording fixes and a mutants re-pin applied after the PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: c72d32c
- Evidence: PR #149; CI run 47664752044; local gate at the head
- Slice brief: [docs/slices/0108-pre-1-0-gaps.md](../slices/0108-pre-1-0-gaps.md)

## Result

A document element in EMF's XMI namespace now gets a refusal template that names that
namespace. Three test gaps and one benchmark gap are closed.

- **SACM23-XMI-033.** A document element in `http://www.omg.org/XMI` other than `XMI` is refused
  in both modes as `InvalidRoot` with `SACM-XMI-001/emf-xmi-namespace-root`; XMI 2.5.1's keeps
  `SACM-XMI-001/xmi-namespace-root`. The XMI 2.5.1 §7.5.3 quotations and XMI.xsd's target
  namespace were checked. Catalog, `diagnostics.md` and CHANGELOG (Breaking, Added) match. The
  public API is unchanged except for the template id.
- **LIB-API-027.** The 11 public functions returning `impl Iterator` are exactly the pinned
  list (checked by grep and rustdoc). An `Rc` (neither `Send` nor `Sync`) or a `Cell` (not
  `Sync`) in a returned iterator fails to compile. A missing pin fails its test. An unlisted
  function fails the scan, multi-line `where` signatures included.
- **LIB-SEC-011.** 254 roots read and round-trip; 255 are refused at the depth. At 100,000 roots,
  unmutated reads take 5.3-5.6 s. A `check_depth` without its memo takes 253 s, and a
  `mark_cycles` that walks walked roots again also misses the 60 s deadline.
- **LIB-RT-006.** Copies from a second document as roots and into holders read back equal. The
  tolerant half catches both seeded completion defects; property 7 alone misses them.
- **LIB-PERF-007.** Bad sizes and sizes without `--bench` are refused with exit code 1, checked
  by hand and by tests; the smoke header says `best of 1 run`.
- **Tests.** Every test file is byte-identical to the red snapshot; the only changed pin is the
  designed template count in `template.rs`.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| non-blocking | SACM23-XMI-033 | The equivalent mutant pinned at `roots.rs:4932:49` moved to `4940:49`. | Re-pinned in `.cargo/mutants.toml` and the triage file. |
| non-blocking | SACM23-XMI-033 | The `xmi.rs` rustdoc said strict refuses any name in EMF's namespace as `Unsupported`; a document element is `InvalidRoot` in both modes. | Changed to the verifier's text. |
| non-blocking | LIB-PERF-007 | `docs/performance.md` and the bench's module doc misstated which arguments are refused. | Changed to the verifier's text. |
| non-blocking | LIB-RT-006 | Only the tolerant half catches the seeded defects: the strict target has no `xmi:XMI` wrapper with declarations. | Logged in `docs/follow-ups.md`. |
| non-blocking | (gate) | No check verifies that a pinned `exclude_re` line and column still name their mutant. | Logged in `docs/follow-ups.md`. |
