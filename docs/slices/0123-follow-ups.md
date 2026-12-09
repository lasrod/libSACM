---
slice: 0123
name: follow-ups
state: done
step: closed
rows: []
mode: pr
---

# Slice 0123 — Clear the follow-ups

Base: `main` at 0618b02 (the merge of the 0.7.0 release PR #169). Merged only after the
`v0.7.0` tag is pushed, so the tag stays on the release merge.

## Scope

The 23 open items of `docs/follow-ups.md` (M9's close, ADR 0006 amendment 3): each is done
here, becomes a candidate row, or is closed with its reason. No new matrix row is needed for
the items done: each strengthens a test or check of a row already verified, and its test is
named after that row. Quality and tooling items: acceptance by the lead, one verification round.

## Dispositions

| # | Source | Item | Disposition |
|---|---|---|---|
| 1 | 0105 (LIB-DOC-016) | Wrapped-phrase control for the white-space normalisation | Do: control case |
| 2 | 0106 (LIB-COMPAT-026) | `remove_unqualified` vs `is_metadata_idref_name` could drift | Do: one predicate, or a test that pins them equal |
| 3 | 0108 (LIB-RT-006) | Property 9's strict half has no `xmi:XMI` wrapper with declarations | Do: a strict target under `xmi:XMI` with declarations |
| 4 | 0108 | No check that a pinned `exclude_re` line and column still name their mutant | Do: a repo check |
| 5 | 0110 (LIB-QA-026) | `without_line_comments` cuts at `//` inside string literals | Do: skip string literals; control case |
| 6 | 0110 (LIB-QA-026) | 53 index sites under one file-level `expect` | Close: one invariant, documented at the `expect`; a checked accessor is a refactor without a user gain |
| 7 | 0111 (LIB-CLI-008) | Read-only tests fail when run as root | Close: CI does not run as root; the tests' docs say so (add one line) |
| 8 | 0111 (LIB-CLI-008) | A failed rename has no automated test | Close: no portable way to make a rename fail after a write succeeds; checked by hand (record stays) |
| 9 | 0111 (LIB-CLI-008) | Permissions-before-content order has no control | Do: read the mode inside the writer closure |
| 10 | 0112 (LIB-SEC-004) | Weekly `fuzz.yml` commands pinned by needles | Do: pin whole lines |
| 11 | 0113 (LIB-TOOL-025) | Fetch commands' wiring to `curl_download` has no control; `--proto =https` on a redirect untested | Do: the wiring control; the redirect half closes (needs a network) |
| 12 | 0112 (LIB-QA-030) | `continue-on-error: true` on a clippy step not reported | Do |
| 13 | 0116 (LIB-SEC-010) | Dated-line check: impossible days, a line after the table, `On ` not at line start | Do: controls |
| 14 | 0117 (LIB-SEC-022) | No test that the budget never decreases | Do: a part that emits a diagnostic and is then preserved keeps its charge |
| 15 | 0114 (LIB-QA-035) | `--cap-lints` / `rustflags` in `.cargo/config.toml` not checked | Do |
| 16 | 0114 (LIB-SEC-019) | ASVS ids in "Rest of" lines checked by chapter only; URL check covers `/blob/main/`, `/tree/main/` only | Do |
| 17 | 0114 | The `copilot` environment is not in the review record's "Settings checked" | Do (lead): add it, as found |
| 18 | 0115 (LIB-DOC-017) | Link-check controls for 14 surviving hand mutants | Do: the control cases listed |
| 19 | 0115 (LIB-DOC-017) | Bare URLs, deleted tracked files, percent-encoded destinations not checked | Close: bare URLs are a limit the row's requirement states; a tracked file deleted from the working tree exists only in a dirty local tree, never in CI's checkout; a percent-encoded destination is reported, so the gate fails loudly |
| 20 | 0118 (LIB-QA-007) | Three wildcard triage rows quote stale positions | Do: update the rows |
| 21 | 0119 (LIB-QA-037) | The test reads the whole OWASP page | Do: check the `CICD-SEC-9` row |
| 22 | 0120 (LIB-QA-036) | The scan step's exit check is a denylist | Do: require each scanner line exactly |
| 23 | 0120 (LIB-TOOL-013) | Test names say "build root" | Do: rename; the lead updates citations |

## Log

- 2026-12-09 lead: dispositions above; builder briefed for the "Do" items.
- 2026-12-09 build: every "Do" item done; each control shown to kill the hand mutant or
  defect its item names (scratch copy). Item 2: one shared predicate,
  `names_reference_tokens`, with a unit test red on the old code. Item 4's new check found 9
  stale exclusion pins (slices 0121 and 0122 moved the code); the lead re-pinned
  `.cargo/mutants.toml` and the triage cells from `cargo mutants --list`. Item 9 is cfg(unix)
  and compile-checked only; Linux CI is its first run. Item 11: the wiring control only.
  Item 23: four LIB-TOOL-013 tests renamed, citations updated. New tests cited on LIB-SEC-022,
  LIB-TOOL-025, LIB-QA-036, LIB-QA-007 and LIB-QA-035. Item 17 done by the lead.
- 2026-12-09 verify (78bcf95): PASS; no row status changes. Five wording findings fixed with
  the verifier's text (triage history for the re-pinned rows and the `delete.rs` row, the
  `scan_script_problems` doc, row 19's reason, the follow-ups note); its four logged
  observations are new follow-ups. Also recorded: `main` requires a pull request and
  Dependabot malware alerts are on (the maintainer, 2026-12-09); the Scorecard Code-Review and
  Branch-Protection alerts are dismissed as "won't fix".
- 2026-12-09 lead: the release gate's full run 48269711556 on `main` (6be486c, the 0.7.0
  code) missed 10 mutants, all known equivalents: the 9 pins re-pinned here (`roots.rs`
  `complete_element` is at 4960 on `main` and 4956 after this slice's edit) and the
  `remove_elements` wildcard, which slice 0122 moved into `Document::remove_and_free`;
  re-pinned under its new name. Shard 25 hit its 180-minute limit after its last mutant;
  all 32 shards tested every mutant.
- 2026-12-09 lead: two stale lines fixed, found by the OpenSSF silver assessment: the
  README's Status (M9 is done, M10 is in progress) and `crates/sacm/README.md`'s "Planned
  for 1.0" line (property tests, fuzzing and semver checks exist).
