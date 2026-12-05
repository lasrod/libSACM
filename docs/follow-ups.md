# Follow-ups

Non-blocking findings from verification, docs review and Copilot (ADR 0006 amendment 3).
A docs slice clears them every few slices; add new ones at the end.

Cleared at M5's close (slice 0071): every earlier item was done, decided, or moved to a matrix row (LIB-EDIT-020); see `docs/verification/0071-m5-close.md`. Cleared in part at M6's close (slice 0080): see `docs/verification/0080-m6-close.md`.

At M7's close (slice 0095, 2026-11-29): four items were done (edit atomicity over href forms, the mutants job's spec fetch, the long `xmi` docs, `ScrubReferences` after random edits, in LIB-RT-004's properties 1 and 6), the deep-chain test deadline was fixed, and five became candidate rows (SACM23-XMI-033, LIB-COMPAT-025, LIB-API-027, LIB-API-028, LIB-DIAG-007); the version bump and the release-tag links are release steps.

| Source | Where | Finding |
|---|---|---|
| Slice 0073a | XMI writer | Kept fragments re-declare every in-scope prefix on each fragment. Lossless and byte-stable, but verbose on real MagicDraw files. |
| Slice 0073a | `xmi::write` "# Output size" | With `max_depth` raised far above the default by the caller, the documented bound `(2·D + 48)·B` allows a very large write (a 200,000-root proxy chain under depth 1,000,000 aborts on a 20 GB allocation). The docs could warn that the bound is quadratic for a raised depth. |
| Slice 0074b (SACM23-CP-001 to -004) | `crates/sacm/tests/data/sacm23/cp/`, `xtask/tests/compliance.rs` | The unit documents hold no proxy (a composition role in reference form), so the walk's link branch is never reached (walk mutation W2 survives). Proxies are covered by the SACM23-XMI-029 and -030 tests. A unit document could add one cross-file containment proxy. |
| Slice 0075a (LIB-COMPAT-002) | `crates/sacm/src/xmi/roots.rs` | Three hand mutants are equivalent, so the code they mutate cannot matter: `found.preserved_at.insert` for the document holder (about line 2520) and for a kept proxy (about line 3710), and the `is_expression` gate of `path_at` (about line 6105). Drop that code, or say in a comment why it cannot matter. |
| Slice 0075a (LIB-API-017) | `crates/sacm/tests/message_templates.rs` | The test `lib_api_017_template_rs_declares_the_100_refusal_templates` now asserts 102; rename it without the number (and its matrix citation). |
| Slice 0075b verification (LIB-COMPAT-017) | `ReadOptions::with_subclass` | It accepts a `name` that is not an NCName (`""`, `"a:b"`), which can match an equally odd type value; it writes back unchanged, so nothing is lost. |
| Slice 0083 verification (LIB-DIAG-006) | `diagnostic/catalog.json`, docs/sacm/diagnostics.md | The `row` argument of SACM-XMI-002/other-namespace, SACM-XMI-008/other-revision-root and SACM-XMI-015's two namespace templates is not used in their English; it labels the refusal's frame. A translator needs a note on it. |
| Slice 0085 verification (LIB-DOC-009) | `xtask/tests/docs_style.rs` | The four-line check can be passed with a wall of text in a block quote, an unindented lazy continuation that splits one rendered item, or a `<br>` that splits a paragraph; long table cells are exempt by design. The verifier reads for these. |
| Slice 0085 verification (release) | README.md, crates/sacm/README.md, crates/sacm-cli/README.md | `sacm = "0.4"` and `sacm 0.4.0` need the bump at the 0.5.0 release. |
| Slice 0086 (LIB-DOC-011) | private module docs (`xmi/input.rs` and others) | `cargo doc --document-private-items` reports unresolved links (`[23]`, `[32]`, XML production numbers) and redundant link targets; the gate builds public docs only. |
| Slice 0086 fix round (LIB-TOOL-004) | `xtask/tests/metamodel.rs`, `assert_inventory_wording` | It matches a sentence of the inventory's Provenance callout on one source line, so rewrapping the same words breaks it; compare with line breaks normalised. |
| Slice 0087 fix round (LIB-DOC-012) | `xtask/tests/docs_style.rs` | The docs of methods declared inside a `pub trait` (rustdoc shows them) are not checked; the reader counts trait impls, not trait definitions. |
| Slice 0087 verification (LIB-DOC-012) | `xtask/tests/docs_style.rs`, `impl_blocks` | No control backs "the innermost `impl` block decides" (swapping to the outermost survives); add an inherent `impl` nested in a trait impl's `fn` body whose private `fn` must not count. |
| Slice 0088 verification | `cargo xtask` help | It says fetch-spec downloads "the pinned OMG SACM 2.3 and XMI 2.5.1 references"; it also fetches XML Schema Parts 1 and 2 and the W3C XML conformance suite. |
| Slice 0089 verification (LIB-DOC-002) | `xtask/tests/docs_style.rs` | The fallible-function finder has no control for a `pub const fn` (mutant M10 survives); no such function exists today. |
| Slice 0091 verification (LIB-DOC-003) | crate root, crates/sacm/README.md | The guide, primer and examples are linked on GitHub `main`; the release PR should link the release tag so a reader of 0.5.0 sees its own guide. |
| Slice 0093 verification (LIB-SEC-004) | `fuzz/` targets | Their inputs are small, so they cannot find size-scaled slowdowns such as the proxy-chain scope cost; a LIB-SEC-007-style slowdown check for same-file proxy chains would close the gap. |
| Slice 0093 verification (LIB-COMPAT-023) | `crates/sacm/tests/properties.rs`, property 7 | It copies only within the same document; a copy from another document is covered only by `lib_compat_023_a_copy_into_a_holder_or_as_a_root_reads_back_equal`. |
| Slice 0097 verification (LIB-EDIT-027) | `model/shared.rs`, `Shards` | Each id lookup hashes the id twice, for its shard and in it, and each element sits behind its own pointer; `xmi::write` took 17.6 to 39.3 ms at 17,760 elements (loaded machine). Take the shard from one hash, and measure reads on AF-sized cases. Profiled in slice 0099: hashing is about 10% of `validate`; the rest is every walk of the document waiting on memory (validate walks it 22 times, a strict write 6), planned as M8 slices with `benches/large_cases`. |
| Slice 0099 verification (LIB-PERF-002) | `benches/large_cases/main.rs` | A negative size such as `-5` is taken as a flag and ignored, and sizes given without `--bench` are ignored; the smoke header says "best of 1 runs". |
| Slice 0097 verification (LIB-EDIT-027) | `edit` "# Undo and redo" | The rustdoc does not say that a deleted element leaves a 16-byte entry until the document is dropped (ADR 0037 amendment 1 does). |
| Slice 0097 verification (LIB-EDIT-027) | `Document`, reorder | A reorder copies the parent even when the order it is given changes nothing. |
