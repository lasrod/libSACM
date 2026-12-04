---
slice: 0098
name: release-mutants
state: done
step: close
rows: [LIB-QA-007, LIB-COMPAT-003]
mode: pr
---

# Slice 0098 — 0.5.1 release mutation run

Base: `main` (2a947e1, after PR #134).

## Scope

The 0.5.1 release gate: every survivor of the full mutation run 47343029917 (on slice 0097's
head caba44c, whose code is `main`'s) killed or triaged. One test for a gap slice 0097 opened;
no library behaviour changes.

## Basis

Quality rows: acceptance by the lead. docs/releasing.md step 3; ADR 0006 amendment 6.

## Log

- 2026-12-05 lead: six of the survivors are the line-pinned equivalents that slice 0097 moved
  and its fix round re-pinned (`move_changes` x2, `Text::lacks_scope` x2,
  `Text::complete_scope_with`, `Node::lacks_scope`); the run used the old pins. Two are new:
  `document.rs:238:33 delete ! in IdUse::is_unused` (a test gap: an id only the document's
  own preserved content holds would be forgotten when its last reference goes) and
  `document.rs:1405:45 replace && with || in Document::remove_elements` (equivalent).
- 2026-12-05 lead: a seventh shard missed `shared.rs:297:9 Shards<V>::values -> empty()`,
  which only feeds the debug-only `check_handles` (equivalent). Both equivalents triaged
  and excluded by the lead; the `is_unused` gap goes to the builder.
- 2026-12-05 lead: shard 26, the last, missed the seventh re-pinned equivalent
  (`Text::holds_fragment`) and `document.rs:1577:9 replace Document::check_handles with ()`,
  the debug-only check itself (equivalent; triaged and excluded). The run is fully accounted.
- 2026-12-05 verification: PASS at 53e4d0a (LIB-QA-007, LIB-COMPAT-003); 25c3f0a alone failed
  the config check on an escape, fixed in 53e4d0a. Wording fixed with the verifier's text.
