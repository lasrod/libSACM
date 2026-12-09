---
slice: 0120
name: tooling-follow-ups
state: done
step: closed
rows: [LIB-TOOL-026, LIB-QA-036]
mode: pr
---

# Slice 0120 — `cargo xtask` checks the tree it runs in; each SBOM is scanned

Base: `main` at 0b167cd (the merge of #165).

## Scope

Two follow-ups from the M9 close audit (2026-12-08), both tooling, no library change:

- **LIB-TOOL-026.** `cargo xtask` finds the repository from the directory it runs in, not
  from where it was compiled. Today a worktree with a shared target directory makes
  `matrix check` in the main tree check the worktree.
- **LIB-QA-036.** `release.yml`'s `check` job scans both CycloneDX SBOMs for known
  vulnerabilities before anything is recorded or published (OWASP SCVS 2.8).

Only two rows: the other candidate, LIB-SEC-023, needs a measurement and an ADR 0041
amendment first, and is designed alongside this slice.

## Basis

Quality and tooling rows: acceptance by the lead.

## Log

- 2026-12-09 lead: LIB-TOOL-026 and LIB-QA-036 promoted from candidate and analyzed;
  LIB-SEC-023 planned, its measurement started with the designer.
- 2026-12-09 tests: red confirmed by the lead (root.rs and reporting.rs do not compile: no `find_repo_root`, `RootSource::Given`/`CurrentDirectory`; three LIB-QA-036 tests fail on the missing step, the exception check and the docs; four check-the-check tests green by design). Deleted with their subject: `run.rs::lib_tool_001_repo_root_is_the_workspace_root_above_the_xtask_crate` (replaced by `root.rs::lib_tool_026_find_repo_root_from_the_xtask_crate_is_the_workspace_root`) and `reporting.rs::lib_tool_013_binary_without_xtask_root_does_not_name_the_root` (replaced by `lib_tool_026_binary_names_this_repository_from_below_it`); `RootSource::Build` renamed `Given` in tests; tests' `repo_root` moved to test helpers. Accepted beyond the brief: `help` outside a repository fails too; the scan step has no `if:`. Snapshot `red-0120.tar`.
- 2026-12-09 lead: serde 1.0.229 was yanked; updated to 1.0.230 (published 2026-12-08) inside
  the seven-day wait, because `deny.toml` denies yanked crates. `fuzz/Cargo.lock` too (fix round).
- 2026-12-09 verification (f96c654): PASS
  ([record](../verification/0120-tooling-follow-ups.md)); CI 48195811879 green, PR-diff mutants
  5 caught. Fix round: the step comment's exit codes, the `exists()` test, the matrix wording,
  the OWASP marker and a CHANGELOG entry; two findings to `docs/follow-ups.md`.
