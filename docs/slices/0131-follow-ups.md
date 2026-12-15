---
slice: 0131
name: follow-ups
state: done
step: closed
rows: []
mode: pr
---

# Slice 0131 — Clear the follow-ups

Base: `main` at 2b17a5b (the merge of slice 0130, #188).

## Scope

The 18 open items of `docs/follow-ups.md`: each is done here, becomes a candidate row, or
is closed with its reason. As in slice 0123, no new row is needed for the items done: each
fixes or strengthens a check, a test or a doc of a row already verified, and its test is
named after that row. Quality, tooling and test items: acceptance by the lead, one
verification round. Two builders work in parallel on disjoint files: **A** on `xtask/`
and `.github/workflows/release.yml`, **B** on `crates/` and `docs/releasing.md`.

## Dispositions

| # | Source | Item | Disposition |
|---|---|---|---|
| 1 | 0123 (LIB-QA-007) | The pin check compares operator and function, not which occurrence | A: compare the occurrence too; a control where a pin drifts onto another same-operator site in the same function |
| 2 | 0123 (LIB-QA-007) | Wildcard triage rows quote old positions | Lead: re-quote from `cargo mutants --list` after B (B moves `document.rs` lines) |
| 3 | 0123 (LIB-TOOL-025) | `without_comments` in `xtask/tests/fetch.rs` cuts at `//` inside strings | A: skip string literals, as `without_line_comments` does; control |
| 4 | 0124 (LIB-QA-038) | `sbom_scan_dating_problems` has a control for one branch only | A: one reverted-line control per branch |
| 5 | 0.7.0 (LIB-QA-006) | A registry error is blamed on an unlisted breaking change | A: with item 17, say that the baseline is not on crates.io |
| 6 | 0123 (LIB-QA-026) | `without_line_comments` does not skip block comments | A: skip `/* */`; control |
| 7 | 0125 (LIB-QA-042) | The release gate matches required checks by name only | A: count only check runs of the GitHub Actions app (id 15368); golden and control |
| 8 | M12 (LIB-RT-007) | The preserved-views property never checks its tally | B: assert each operation is accepted at least once per start; lead adds it to the row's acceptance |
| 9 | M12 (LIB-RT-007) | Invariant 2's identity check skips `class()` and children | B: compare `kept(&found) == kept(&element)` |
| 10 | M12 (LIB-EDIT-029) | The "under other bindings" move goes only into edit-built packages | B: a move into a read package that rebinds the type's prefix |
| 11 | 0127 | `use` statements in the middle of `document.rs` | B: move them to the top |
| 12 | 0.7.1 (LIB-QA-005) | CHANGELOG-pinning tests look only under `[Unreleased]` | B: one shared helper finding an entry in `[Unreleased]` or the newest dated section, used by every such test; `docs/releasing.md` step 2 says to run the tests after dating |
| 13 | 0.7.1 (agent roles) | The write-scope hook cannot serve agents in a worktree | B: `docs/releasing.md` says release-branch fixes go through `main` (the hook stays as it is) |
| 14 | 0.7.1 (LIB-QA-005) | Does a full mutation run started before the last change count? | B: `docs/releasing.md` step 3: yes, when every later change passed its PR-diff mutation run, and the release's record lists each (the maintainer, 2026-12-15) |
| 15 | 0128 | `IdGenerator`'s `reserved` overlaps with the caller's reserved ids | B: rename to `taken` (private) |
| 16 | 0129 | A copy's `Mutation` does not report dropped part ids | Closed: candidate row LIB-API-036, taken up when Assurance Forge needs it |
| 17 | 0.7.3 (LIB-QA-006) | The semver baseline can be a tag not yet published | A: when the highest tag equals the workspace version and points at HEAD (the release commit), compare against the tag before it; tests first |
| 18 | 0130 (LIB-QA-043) | The CodeQL record check lacks three controls | A: controls for a duplicated table row, the README header, alert number 0 |

## Log

- 2026-12-15 lead: dispositions above; the maintainer decided item 14; candidate row
  LIB-API-036 for item 16.
- 2026-12-15 build A: step-1 red confirmed by the lead (items 1, 3, 5, 6, 7, 17); items 4 and
  18 controls each kill their hand mutants. Item 17 narrowed by the lead on the builder's
  finding: the release tag is dropped only when it equals the workspace version and points at
  HEAD (the brief's rule would have compared every later PR with the release before).
  Item 1: each pinned `exclude_re` entry carries `# <site>`, the source it pins.
- 2026-12-15 build B: items 8-15 done, each new assertion shown to fail on a mutant. Item 10
  added a fixture (`preserved-reads-rebound.xmi`) and its 10 lines in the messages golden.
  Item 12: an entry an earlier release shipped is pinned to that release (`Shipped`).
- 2026-12-15 lead: item 2 and the pins: 5 `document.rs` pins re-pinned, 9 site comments,
  20 equivalent triage rows re-quoted from `cargo mutants --list --no-config` (killed rows
  are history and keep their positions); the closed release-gate risk removed from the
  threat model and `evidence.md`; follow-ups cleared.
- 2026-12-15 verification: `sacm-verifier` PASS for the slice and all 18 items at 9931403, no
  blocking findings (its gate: 4745 tests passed; mutants list identical to the lead's; the
  gate's new filter re-run by hand on v0.7.0 and v0.7.3; 14 hand mutations). Its five wording
  findings were applied with its text: four triage positions and labels, the re-pin notes,
  `docs/releasing.md` step 5, LIB-QA-006's acceptance. The rows keep their verification
  records; no row changed status.

