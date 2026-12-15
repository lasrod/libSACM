# CodeQL alerts on main, 2026-12-15

All 243 CodeQL alerts open on `main` on 2026-12-15 were dismissed that day, with the
maintainer's approval. None is reachable by untrusted input.

- **Where they came from.** LIB-QA-041 made command-line arguments, environment variables
  and the files a program reads taint sources (`threat-models: local`). CodeQL then
  reported every place where the tests and the repository's tooling open a file, parse one
  or run a command.
- **Why none is a weakness.** Each flagged path, command or text comes from the developer,
  from CI or from the repository's own files. In CI this code runs with a read-only token,
  and a pull request runs its own code, so no input crosses a trust boundary.
- **What was done.** Each alert is in one group below. Each was dismissed in GitHub with the
  group's reason and a comment that names LIB-QA-043 and this record.
- **What comes back.** CodeQL no longer scans the test folders (LIB-QA-045), so alerts like
  those of G1 to G3 are not raised again. New alerts elsewhere of level error, or of
  security severity high or higher, block a merge (ruleset "main code scanning").

No alert is in code a build of `sacm` or `sacm-cli` compiles.

| Group | Query | Where | Count | GitHub reason |
|---|---|---|---|---|
| G1 | `rust/path-injection` | `crates/*/tests`, `xtask/tests` | 169 | used in tests |
| G2 | `rust/unsafe-deserialization` | `crates/*/tests`, `xtask/tests` | 40 | used in tests |
| G3 | `rust/log-injection` | `crates/sacm-cli/tests`, `xtask/tests` | 5 | used in tests |
| G4 | `rust/path-injection` | `crates/sacm/src/validation/metadata.rs`, `#[cfg(test)]` module | 2 | used in tests |
| G5 | `rust/path-injection` | `xtask/src` | 22 | false positive |
| G6 | `rust/command-line-injection` | `xtask/src` (`CARGO`; the archive name `fetch-spec` passes to `tar`) | 2 | false positive |
| G7 | `rust/unsafe-deserialization` | `xtask/src/matrix.rs` (the matrix TOML) | 1 | false positive |
| G8 | `py/path-injection` | `.claude/hooks/agent_write_guard.py` | 2 | false positive |
| Total | | | 243 | |

## G1: path injection in the tests

**Why no untrusted input reaches it:** The tests open the repository's own fixtures and golden files, and temporary folders they make themselves. Tests are not shipped; in CI they run with a read-only token.

**Alerts (169):** 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92, 94, 95, 96, 97, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 125, 126, 127, 128, 129, 130, 131, 133, 134, 135, 136, 137, 138, 139, 140, 141, 143, 145, 146, 149, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 183, 185, 186, 188, 189, 190, 191, 192, 194, 195, 196, 198, 199, 200, 201, 202, 204, 205, 206, 208, 209, 210, 211, 212, 213, 215, 216, 217, 218, 219, 220, 221, 222, 224, 225, 226, 227, 228, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238, 239, 240, 241, 242, 243, 244

## G2: unsafe deserialization in the tests

**Why no untrusted input reaches it:** The tests parse the repository's own golden JSON and fixtures, and text they wrote themselves. Tests are not shipped; in CI they run with a read-only token.

**Alerts (40):** 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48

## G3: log injection in the tests

**Why no untrusted input reaches it:** The tests print paths and text of the repository's own files and of their temporary folders, to the test output only. Nothing reads that output as a log.

**Alerts (5):** 245, 246, 247, 248, 249

## G4: path injection in the test module of `metadata.rs`

**Why no untrusted input reaches it:** Both are in the file's `#[cfg(test)]` module, where `idref_fixtures` walks `tests/data` under `env!("CARGO_MANIFEST_DIR")`, a path fixed when the tests are compiled. A build of the library does not compile that module.

**Alerts (2):** 187, 223

## G5: path injection in xtask

**Why no untrusted input reaches it:** xtask is the repository's own tooling, run by a developer or by CI. Its paths come from the `XTASK_ROOT` and `GITHUB_STEP_SUMMARY` environment variables, from its command-line arguments and from the repository's files: the matrix TOML, and the spec downloads `fetch-spec` writes and extracts. Whoever sets these already runs code in the repository. xtask is not shipped.

**Alerts (22):** 52, 53, 90, 93, 98, 99, 122, 123, 124, 132, 142, 144, 147, 148, 150, 151, 184, 193, 197, 203, 207, 214

## G6: command-line injection in xtask

**Why no untrusted input reaches it:** One command is the program the `CARGO` environment variable names, which Cargo sets when it runs xtask. The other is `tar`, given an archive name xtask itself built. Neither takes text from outside the developer's or CI's own session.

**Alerts (2):** 50, 51

## G7: unsafe deserialization in xtask

**Why no untrusted input reaches it:** The text parsed is the repository's own matrix TOML, which reaches `main` only through a pull request that passes the required checks.

**Alerts (1):** 49

## G8: path injection in the agent write guard

**Why no untrusted input reaches it:** The guard resolves paths given by the local Claude Code session it guards: `CLAUDE_PROJECT_DIR` and the file path of the tool call it is asked about. It only decides whether that write is allowed; it is repository tooling and is not shipped.

**Alerts (2):** 7, 8
