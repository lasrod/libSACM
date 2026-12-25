---
slice: 0133
name: later-sacm-revisions
state: done
step: closed
rows: [LIB-COMPAT-004, LIB-SEC-032]
mode: pr
---

# Slice 0133 — Refuse every later SACM revision

Base: `slice/0132-roxmltree-0-21-3` (PR #194).

## Scope

GitHub issue #193: a formal SACM 2.4 file would be read tolerantly as SACM 2.3 if its
namespace has another date than the beta's. Every OMG namespace of a revision later than 2.3
is refused in both modes, and the docs say where `20260504` comes from. How SACM 2.4 is read
stays LIB-COMPAT-018. An attribute named `p:xmlns`, which was lost without a diagnostic, is
refused too (LIB-SEC-032, ADR 0005 amendment 3).

## Basis

Quality row: acceptance by the lead. ADR 0041 amendment 6; D-NS-PIN; spec defect D7.

## Design

One new template, `SACM-XMI-008/later-revision` (`ReadError::Unsupported`; arguments
`element`, `namespace`):

> the root element {element:?} is in the namespace {namespace:?} of a SACM revision later
> than 2.3, so it is not read as SACM 2.3

A second one, `SACM-SEC-002/xmlns-attribute` (`ReadError::Unsupported`, located; argument
`attribute`), found by the scan of `check_unrepaired`:

> the attribute {attribute:?} has the local name "xmlns", which the parser takes for a
> namespace declaration

`classify` decides the first after SACM 2.4's two namespaces and before the SACM-like rule. No other
public API changes. It is a breaking change by the CHANGELOG's rule.

## Log

- 2026-12-25 lead: acceptance and ADR 0041 amendment 6 written.
- 2026-12-25 lead: the maintainer accepted the refusal of `p:xmlns`; LIB-SEC-032 joins the slice.
- 2026-12-25 build step 1: tests written; red as reported. The tie rule of LIB-SEC-032 narrowed on
  the builder's finding: a missing space between attributes stays the parser's error.
- 2026-12-25 build step 2: implemented; 34 hand mutants killed; tests pass with both parser versions.
  A survivor from PR #194 (`error_offset`, deleted arm) gets a unit test here.
- 2026-12-25 verification: no behaviour finding; its wording for seven rows and four docs applied.
