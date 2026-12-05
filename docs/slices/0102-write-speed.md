---
slice: 0102
name: write-speed
state: done
step: closed
rows: [LIB-PERF-004]
mode: pr
---

# Slice 0102 — Writing reads each element's record once

## Scope

`xmi::write` at 35,520 elements takes about 51 ms in 0.5.2, about twice 0.5.0's, and its
schema check does work per element that changes nothing. This slice removes that work from the
writer and from validation. It leaves out the delete cost and `hold`'s id hashing (later M8
slices).

## Basis

Quality row: acceptance by the lead. Base: `main` at 9a42487 (0.5.2).

Evidence: profile of 300 strict writes of 17,760 elements on main, in WSL (samply):

- the schema check is 34% of a write: `unwritten_references` 24% (each element's 20 reference
  ends looked up, and a `HashSet` made per end), `invalid_id` 8% (`is_ncname` 5%);
- `escape_into` 12%, character by character;
- `ends_as_elements` and `owner_on` about 10%, again over all 20 ends;
- every `SacmElement` accessor reaches the record through `Document::nodes[handle]`, the
  chunk-and-`Arc` hop 0.5.1 added (LIB-EDIT-027).

## Design

No public API change; output byte-identical. Fixed by the lead for the builder:

1. **View holds the record.** `SacmElement` keeps `&'a Node`, resolved once in
   `Document::view`, beside `document` and `node` (the handle). `SacmElement::node()` returns
   it. Nothing else changes; every accessor already goes through `node()`.
2. **Ends held, not all ends.** A crate-private `SacmElement::holds_references(self) -> bool`
   and `holds_hrefs(self) -> bool` (the node's lists are non-empty). The reference-end loops
   return early, or skip the end loop, when the element holds none:
   `ends_as_elements`, the reference part of `push_flags_and_references` (the flag and
   declaration part is unchanged), `references::dangling_references`,
   `references::unwritten_references`, `references::wrongly_typed_references`,
   `relationships` (line 136's loop), and any other per-element loop over
   `ReferenceEnd::ALL` the builder finds whose body does nothing for an empty end.
3. **No set until needed.** In those rules the `reported` set is `Option<HashSet<_>>` (or an
   equivalent), made when the first id to report is found, so its behaviour is unchanged.
4. **Escape by runs.** `escape_into` scans the bytes for the seven escaped ASCII bytes and
   pushes each run between them with `push_str`. ASCII bytes never occur inside a multi-byte
   UTF-8 sequence, so slicing at them is sound. Same for `escape_text_into` if it escapes
   character by character.
5. **ASCII NCName fast path.** `is_ncname` checks an all-ASCII value byte by byte (letter or
   `_` first; letter, digit, `_`, `-`, `.` after) and falls back to the char check otherwise.

Tests (`tests/write_speed.rs`): property tests through the public API, per the row's
acceptance, against the test's own reference escape and NCName check.

## Log

- 2026-12-05 design: row filed `analyzed`; design and acceptance by the lead.
- 2026-12-05 tests: builder step 1, `tests/write_speed.rs` (escape 512 cases, id check 1,024
  cases, fixed seeds). They pin today's behaviour, so they pass before the change, as
  designed; each fails when its own reference is broken (`>` dropped; `-` as a start
  character). Snapshot `red-0102.tar` in the session scratchpad.
- 2026-12-06 implementation: builder step 2. The view holds `&Node` in place of the handle
  (nothing else read it; keeping both would be dead code). Early returns also in
  `repeats::repeated_references`; `escape_text_into` shares the run escape with
  `escape_into`; one shared `first_time` helper makes the lazy set. 15 hand mutants, all
  caught. Gate green (builder and lead). Row `implemented`.
- 2026-12-06 figures: lead's five alternating rounds against 0.5.2 (write -36% / -31%, validate -51% / -39%, memory identical), recorded in `docs/performance.md` by the builder.
- 2026-12-06 verification: FAIL on one test gap (a repeated unwritten id on a strict write was untested). Fix round: new test `lib_perf_004_a_strict_write_reports_a_repeated_unwritten_id_once` (kills the verifier's mutant), two equivalent mutants triaged, seven exclusions re-pinned, requirement, CHANGELOG and comment wording as prescribed.
- 2026-12-06 verification: PASS on 9983315 ([record](../verification/0102-write-speed.md)). Row `verified`.
