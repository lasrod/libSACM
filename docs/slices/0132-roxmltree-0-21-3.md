---
slice: 0132
name: roxmltree-0-21-3
state: done
step: closed
rows: [LIB-SEC-005, LIB-SEC-008]
mode: pr
---

# Slice 0132 — Read alike with roxmltree 0.21.2 and 0.21.3

Base: `main` at 24b6430. Replaces the Dependabot PRs #190 and #191.

## Scope

roxmltree 0.21.3 refuses a valid XML declaration with a tab or line break after `<?xml`
(roxmltree issue 182), and finds some malformed constructs before our own checks do.
`sacm` 0.7.3 accepts it, so a fresh install is affected. After this slice `xmi::read` gives
the same result with both versions, with the exceptions in ADR 0005 amendment 2, and both lock files hold 0.21.3. The requirement in
`Cargo.toml` stays `0.21.2`. No public API changes.

Left out: SACM namespaces of later revisions (issue #193), which is slice 0133: it is a
breaking change, and this fix is not.

## Basis

Quality rows: acceptance by the lead. XML 1.0 §2.8 [23]-[24] (`VersionInfo ::= S 'version'
…`), §2.6 [17], §4.1 Legal Character, §3.1 Unique Att Spec.

## Design

Private to `xmi/input.rs`:

- **The declaration.** When the character after the declaration's `<?xml` is a tab, CR or
  LF, the parser gets a copy of the text with a space there. Offsets are unchanged.
  Locations are computed on the original text, so its lines still count.
- **The order.** As ADR 0005 amendment 2 states it. Limit and capacity breaches are reported
  as before.

This changes one documented order: a parser error no longer hides an earlier construct of
ours. The maintainer accepted that on 2026-12-25.

## Log

- 2026-12-25 lead: acceptance written; the CI step with 0.21.2 is the lead's.
- 2026-12-25 build step 1: red confirmed (17 of 51 in `xml_wellformedness`, 5 in three other
  files). Two tests renamed for the new order. The builder found that ties need a rule; the
  lead took its proposal (ADR 0005 amendment 2).
- 2026-12-25 lead: `lib_sec_005_a_doctype_comes_before_an_earlier_parser_error_in_the_prolog`
  (step 1) is dropped: the rule was narrowed, so a parser error before a DOCTYPE stays
  reported, as in 0.7.3.
- 2026-12-25 build step 2: implemented; tests pass with both versions; hand mutants killed. The builder
  also made the checks linear on text the parser refuses, where they now run too.
- 2026-12-25 lead: `main` merged (Rust 1.101 lints, #192); one triage row re-quoted.
- 2026-12-25 verification round 1: FAIL. The lead's routing: B2 (long names and wide `=` with
  0.21.2), B3 (a `<?` with no name), B4 (a missing control) and the wording to the builder and
  the lead. B1 (an attribute `p:xmlns` is taken for a declaration, by both versions and in
  0.7.3) becomes row LIB-SEC-032 for slice 0133, because its fix is a breaking refusal; the
  row and ADR 0005 amendment 2 state it as a known difference until then.
- 2026-12-25 fix round: B2, B3, B4 and the wording done; one mutant pin moved (`roots.rs` 4953).
- 2026-12-25 verification round 2: code and tests pass; the verifier accepted the routing of B1
  and allowed `verified` once its texts are applied. Applied verbatim.
