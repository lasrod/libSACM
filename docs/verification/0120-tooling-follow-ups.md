# Verification 0120: `cargo xtask` checks the tree it runs in; each SBOM is scanned

- Date: 2026-12-09
- Row verdict: LIB-TOOL-026: PASS
- Row verdict: LIB-QA-036: PASS
- Verifier: `sacm-verifier` (independent; read-only)
- Commit: f96c654 (and c2d72a8, the serde lock update)
- Evidence: CI run 48195811879 and CodeQL 48195811778, both green; PR-diff mutants 5 caught,
  0 missed; red snapshot `red-0120.tar`; PR #166
- Slice brief: [docs/slices/0120-tooling-follow-ups.md](../slices/0120-tooling-follow-ups.md)

## Result

- **LIB-TOOL-026.** `matrix check` from the root, `crates/sacm` and `xtask/src` names
  `C:\development\libSACM`; the main tree's binary run inside a copy checks and names the copy;
  from an empty directory `matrix check` and `help` print the one `xtask: no
  docs/matrix/functionality-matrix.toml in <dir> or a directory above it` line and exit 1.
  Ten hand mutations of the walk, the naming and the binary's root choice: nine caught; the
  `exists()`→`is_file()` one survived and is now caught by a test added in the fix round.
- **LIB-QA-036.** The step sits between the SBOM step and the `SHA256SUMS` step, pins
  osv-scanner v2.7.1 by SHA-256, and fails on any non-zero exit. Confirmed by the verifier:
  the digest is the `osv-scanner_linux_amd64` line of v2.7.1's published
  `osv-scanner_SHA256SUMS`; `scan source --lockfile <x>.cdx.json` is v2.7.1's documented SBOM
  form; exit codes 0, 1, 127, 128, 129 and 130 from its docs and source at that tag; the
  `[[IgnoredVulns]]` form `releasing.md` names is the documented one. Resting on the builder's
  single run (approved by the maintainer): both binaries matched the published sums and report
  2.7.1; the workspace's SBOMs from the step's own `cargo cyclonedx` gave "No issues found",
  exit 0; an SBOM listing `smallvec` 1.6.0 gave RUSTSEC-2021-0003, exit 1; empty components 128,
  missing file 127.
- **Tests.** Every file of the red snapshot is unchanged at head except a module comment in
  `cli.rs` and `RELEASE_GOLDEN`, which must track `release.yml`. The two deleted tests lost
  their subject (`xtask::repo_root`) or asserted the behaviour this slice reverses; both are
  replaced. LIB-TOOL-001 and LIB-TOOL-013 stay verified.
- **Gate.** fmt, clippy (workspace, xtask, sacm), `cargo test --workspace --all-features`,
  `cargo test -p xtask`, docs, `cargo deny check`, MSRV 1.85, hooks: all pass.

## Findings

| Blocking / non-blocking | Row | Finding | Resolution |
|---|---|---|---|
| Non-blocking | c2d72a8 | `fuzz/Cargo.lock` still held the yanked serde 1.0.229 | Updated to 1.0.230 in the fix round |
| Non-blocking | c2d72a8 | serde 1.0.230 was taken inside the seven-day wait without a record | Logged in the slice brief |
| Non-blocking | LIB-QA-036 | The step comment omitted exit codes 129 and 130 | Fixed with the verifier's text |
| Non-blocking | LIB-QA-036 | "(not yet verified)" in `owasp.md` | Removed with the status change |
| Non-blocking | LIB-QA-036 | No CHANGELOG entry | Added |
| Non-blocking | LIB-TOOL-013 | Acceptance said "build root" | Fixed with the verifier's text |
| Non-blocking | LIB-TOOL-001, -013 | Blank lines left by the removed citations | Removed |
| Non-blocking | LIB-TOOL-026 | The row's notes described the workaround as still needed | Fixed with the verifier's text |
| Non-blocking | LIB-TOOL-026 | The `exists()` promise was untested | Test added |
| Non-blocking | LIB-QA-036 | The exit-status check is a denylist (`\|\| echo`, `! scanner`, weakening flags pass it) | `docs/follow-ups.md` |
| Non-blocking | LIB-TOOL-013 | Test names still say "build root" | `docs/follow-ups.md` |
