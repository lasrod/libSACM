---
slice: 0129
name: copies-avoid-reserved
state: done
step: close
rows: [LIB-EDIT-031]
mode: pr
---

# Slice 0129 — copies that avoid reserved ids

## Scope

Issue #183: Assurance Forge reserves the ids of counter goals a review names. Using a
pattern copies it with `CopyElements`, and a pattern element whose id is reserved keeps it,
so the review reads the pattern's node as its counter goal (AF #1136). An opt-in switch
on the copy treats reserved ids as taken. The default is unchanged, so cut and paste still
keeps a reserved id (ADR 0019 amendment 6). One row: nothing else related is ready.

Base: `main` (no open slice PR).

## Basis

Library row, SACM is silent (XMI 2.5.1 §7.6.1 requires only uniqueness within a file).
ADR 0019 amendment 7, accepted by the maintainer on 2026-12-12 as proposed:

- `CopyElements::avoiding_reserved()`: reserved ids of the target count as taken for the
  copied elements' ids and their parts' ids (names and other parts are dropped when
  reserved, as when not free).
- Default unchanged.
- Preserved content and XMI metadata ids keep today's rule (must be free) and ignore
  reservations: they cannot be renamed, so counting a reservation would only refuse.

## Design

In `impl CopyElements` (copy.rs), after `root`; ADR 0019 amendment 7 (accepted):

```rust
#[must_use]
pub fn avoiding_reserved(self) -> Self;
```

A private field `avoid_reserved: bool` (shown by `Debug`, compared by `==`). The only code
change: `keeps` gains `&& !(self.avoid_reserved && document.is_id_reserved(id))`. No new
check, error or code: a preserved or metadata reference to an id the copy now changes or
drops is refused with `DuplicateId` (SACM-CMD-004) by the existing ADR 0042 D5/D6 check.
Nine tests in `crates/sacm/tests/copies_avoid_reserved.rs`. Additive (0.7.x).

## Log

- 2026-12-12: brief written; M14 and LIB-EDIT-031 added (planned).
- 2026-12-12: design applied: row analyzed, ADR 0019 amendment 7 and CHANGELOG written; builder step 1.
- 2026-12-12: red confirmed (13 x E0599 missing `avoiding_reserved`); snapshot red-0129.tar; row tests-failing; builder step 2.
- 2026-12-12: implemented (keeps closure + avoiding_reserved, docs); row implemented; local gate green; PR opened, verifier next.
- 2026-12-12: verifier PASS on 3c82522 (first run cut off by a login error; re-run). Wording fixes (copy.rs summary, CHANGELOG "changes or drops") and two assertions added to the part-id test; follow-up logged; row verified; closed.
