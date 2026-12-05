---
slice: 0099
name: read-memory
state: in-progress
step: verification
rows: [LIB-PERF-001, LIB-PERF-002]
mode: pr
---

# Slice 0099 — Opening a file takes memory in proportion to the document

## Scope

The first of the M8 performance slices (the maintainer, 2026-12-05: normal use first). It
stops `xmi::read` from copying its large per-element records (`Pending` in
`xmi/roots.rs`) by value, and adds a std-only benchmark at Assurance Forge's sizes that the
later slices measure against. It leaves out the other costs the profile found: the strict
write a read runs to check its written form (`limits::check_written`, about 21% of a read
after this slice), the id hashing in `hold`, validation's 22 walks and the writer's 6. Each
gets its own slice.

## Basis

Quality and tooling rows: acceptance by the lead. Base: `main` at f137fdd (0.5.1).

Evidence (lead, 2026-12-05; scripts and profiles in the session scratchpad):

- samply on Linux (WSL), 17,760 elements: about 60% of a read was `memmove` and
  allocation of `Pending` records: built in `root_start`, pushed into `Roots::read` as each
  element finishes (children first), stable-sorted by `order` in `resolve` (which allocates
  a scratch buffer of half the records), then wrapped into `Option<Pending>` and taken in
  `hold`.
- A prototype that boxed the records (`Roots::read: Vec<Box<Pending>>`, the `open` stack of
  `read_root` holding the box) cut read time by 23% on Windows (567 to 436 M cycles), 32% in
  samples on Linux, and memory as below. All figures for one strict read:

| Elements | 0.5.1 peak | 0.5.1 total | Boxed peak | Boxed total |
|--:|--:|--:|--:|--:|
| 1,110 | 5.6x | 12.7x | 2.6x | 4.9x |
| 4,440 | 5.8x | 13.2x | 2.7x | 5.1x |
| 17,760 | 4.9x | 12.2x | 2.6x | 5.1x |
| 35,520 | 4.8x | 12.1x | 2.6x | 5.1x |

(multiples of the bytes the returned document holds)

## Design

No public API change. `cap` gains its `stats` feature (dev-only, same crate; added by the
lead).

## Log

- 2026-12-05 design: rows filed `analyzed`; lead wrote the acceptance from the profile and the prototype.
- 2026-12-05 tests: builder step 1; red confirmed by the lead (peak 5.48x at 1,110 elements; the smoke test's module is missing); snapshot `red-0099.tar` in the session scratchpad. Approved change: test 1 builds each size just before its read (cap cannot reset its peak), and the row's acceptance says so. Lead rulings for step 2: `cases.rs` items are `pub(crate)`; the wide package is a separate document; the bench may use `Instant` (allowed outside the library).
- 2026-12-05 implementation: builder step 2; gate green (3,635 tests). Hand mutations: unboxing in `hold` is caught (peak 4.16x); holding the `open` stack's records by value survived the 7x total bound (6.47x), so the lead had the builder tighten test 1's total bound to 6x (a strengthening; the row says so); the mutation now fails. Benchmark figures in `docs/performance.md` are provisional (busy machine) until the lead re-measures.
- 2026-12-05 verification round 1: LIB-PERF-002 PASS; LIB-PERF-001 FAIL on one sentence (the bounds claimed for every document; a package of Claims alone allocates 6.3x). Code, test and no-behaviour-change evidence pass (1,900 differential reads byte-identical). Fix round by the lead with the verifier's exact text: the row's requirement, two `docs/performance.md` sentences, the CHANGELOG, the row LIB-PERF-002 wording, and the `complete_element` mutant re-pinned to 4915:49; two bench nits logged in `docs/follow-ups.md`.
