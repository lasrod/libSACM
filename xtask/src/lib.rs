//! Repository automation for libSACM, run as `cargo xtask <command>`.
//!
//! Every command lives in this library, including the dispatcher [`run_from`]
//! that maps the command-line arguments to a command. The binary in
//! `src/main.rs` only decodes its arguments and `XTASK_ROOT`, calls
//! [`run_from`] with the repository root, where that root came from
//! ([`RootSource`]) and standard output, and turns the result into an exit
//! status. The acceptance tests in `xtask/tests/` therefore exercise the same
//! code through a public API.
//!
//! - [`run_from`] and [`run`]: the dispatcher and the usage text.
//! - [`matrix`]: the functionality-matrix gate (`cargo xtask matrix check`,
//!   `render`, `next`, `status`).
//! - [`fetch`]: hash-pinned download of the OMG SACM 2.3 and XMI 2.5.1
//!   reference artifacts and of the W3C XML Conformance Test Suite
//!   (`cargo xtask fetch-spec`), and of the SACM files written by other
//!   tools (`cargo xtask fetch-corpus`).
//! - [`metamodel`]: the SACM 2.3 metamodel read from the pinned ptc/22-03-13,
//!   with its recorded corrections, which the LIB-TOOL-004 tests compare with
//!   the crate and the metamodel inventory.
//! - [`schema`]: the SACM XML Schema generated from it, and the check of
//!   strict output against it with xmllint (`cargo xtask schema`,
//!   `schema validate`; LIB-TOOL-023, ADR 0043).
//! - [`catalog`]: the machine-readable diagnostics catalog,
//!   `crates/sacm/src/diagnostic/catalog.json` (`cargo xtask catalog`;
//!   LIB-DIAG-006).
//! - [`semver`]: the check of `sacm`'s public API against the last release
//!   with cargo-semver-checks (`cargo xtask semver`; LIB-QA-006).
//!
//! ```text
//! cargo xtask matrix check        Gate: validate the functionality matrix against the repo
//! cargo xtask matrix render       Regenerate docs/matrix/functionality-matrix.md
//! cargo xtask matrix next [-n N]  List the next ready rows for the slice loop
//! cargo xtask matrix status       Summary of row statuses per milestone
//! cargo xtask fetch-spec [--dest DIR]
//!                                 Download the pinned OMG SACM 2.3, XMI 2.5.1 and XML Schema
//!                                 Parts 1 and 2 references, then the W3C XML Conformance Test Suite
//! cargo xtask fetch-spec --only xmlconf
//!                                 Download and extract only the W3C suite
//! cargo xtask fetch-corpus        Download the pinned SACM files written by other tools
//!                                 into third_party/corpus
//! cargo xtask schema [--out DIR]            generate the SACM 2.3 XML Schema from ptc/22-03-13
//!                                           into DIR (default: target/schema); needs fetch-spec
//! cargo xtask schema validate [--out DIR]   run target/debug/sacm roundtrip on fixtures and
//!                                           corpus, then check goldens and fresh outputs with xmllint
//! cargo xtask catalog             Write crates/sacm/src/diagnostic/catalog.json from the
//!                                 crate's codes and templates
//! cargo xtask semver              Check sacm's public API against the last release
//!                                 (cargo-semver-checks, the serde feature only)
//! ```
//!
//! The binary works on the repository it is run in: the nearest directory,
//! from the current one up, that holds `docs/matrix/functionality-matrix.toml`
//! ([`find_repo_root`]). It does not matter where xtask was built, so a
//! worktree that shares its target directory with another checkout still
//! checks itself. Outside a repository the binary prints one line and runs no
//! command. Set the `XTASK_ROOT` environment variable to run it on another
//! tree, for example a temporary copy:
//!
//! ```text
//! XTASK_ROOT=/tmp/checkout cargo xtask matrix check
//! ```
//!
//! `matrix check` names the root it checked: the first line of its report
//! ends with ` (root: <root>)`, so a check of one tree cannot pass for a check
//! of another. The other commands report as usual. An `XTASK_ROOT` that is
//! set but empty is an error, and no command runs.
//!
//! This crate is repository tooling, not part of the published library: it is
//! `publish = false` and its API serves the binary and its tests only.

pub mod catalog;
pub mod fetch;
pub mod matrix;
pub mod metamodel;
pub mod schema;
pub mod semver;

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The usage text written by `cargo xtask help` and appended to the
/// unrecognized-arguments error.
const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  matrix check            validate the functionality matrix against the repository
  matrix render           regenerate docs/matrix/functionality-matrix.md
  matrix next [-n N]      list the next N ready rows (default 10)
  matrix status           summarize row statuses per milestone
  fetch-spec [--dest DIR] download the pinned OMG SACM 2.3 and XMI 2.5.1 references
                          and XML Schema Parts 1 and 2 (default DIR:
                          third_party/sacm-2.3), then the W3C XML Conformance Test
                          Suite into third_party/xmlconf
  fetch-spec --only xmlconf
                          download and extract only the W3C XML Conformance Test Suite
  fetch-corpus            download the pinned SACM files written by other tools
                          into third_party/corpus
  schema [--out DIR]      generate the SACM 2.3 XML Schema from ptc/22-03-13
                          into DIR (default: target/schema); needs fetch-spec
  schema validate [--out DIR]
                          run target/debug/sacm roundtrip on fixtures and
                          corpus, then check goldens and fresh outputs with xmllint
  catalog   write crates/sacm/src/diagnostic/catalog.json from the crate's codes and templates
  semver                  check sacm's public API against the last release (cargo-semver-checks)

environment:
  XTASK_ROOT              repository to work on (default: the nearest directory, from
                          the current one up, that holds docs/matrix/functionality-matrix.toml);
                          `matrix check` names it, and an empty value is an error";

/// How many rows `matrix next` lists when no count is given.
const DEFAULT_NEXT_LIMIT: usize = 10;

/// Where the repository root came from.
///
/// [`run_from`] passes it on to the command. Only `matrix check` reports
/// differently by source: it names a root that came from
/// [`Environment`](RootSource::Environment) or
/// [`CurrentDirectory`](RootSource::CurrentDirectory), and not one the caller
/// passed. The decision depends on the source alone, never on the root's
/// value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootSource {
    /// A root the caller passed: not named.
    Given,
    /// The `XTASK_ROOT` environment variable.
    Environment,
    /// Found from the current directory by [`find_repo_root`].
    CurrentDirectory,
}

/// Run the `cargo xtask` command named by `args` on the repository at `root`,
/// writing its output to `out`.
///
/// This is [`run_from`] with [`RootSource::Given`], so no report names the
/// root.
///
/// ```
/// use std::path::Path;
///
/// let mut out = Vec::new();
/// xtask::run(&["help"], Path::new("."), &mut out)?;
/// assert!(String::from_utf8_lossy(&out).starts_with("usage: cargo xtask <command>"));
///
/// let error = xtask::run(&["frobnicate"], Path::new("."), &mut Vec::new()).unwrap_err();
/// assert!(error.starts_with("unrecognized arguments: frobnicate\n\nusage: cargo xtask"));
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// As [`run_from`].
pub fn run(args: &[&str], root: &Path, out: &mut dyn Write) -> Result<(), String> {
    run_from(args, root, RootSource::Given, out)
}

/// Run the `cargo xtask` command named by `args` on the repository at `root`,
/// which came from `source`, writing its output to `out`.
///
/// `args` are the command-line arguments without the program name, for
/// example `["matrix", "next", "-n", "3"]`. `help`, `--help`, `-h` and no
/// arguments write the usage text. Paths given to `fetch-spec --dest` and
/// `schema --out` are resolved against `root`. What a successful command
/// reports goes to `out`, which is flushed before returning; a failing
/// command writes nothing to standard error, and the problems `matrix check`
/// finds are in its error.
/// `fetch-spec` puts the W3C suite in `<root>/third_party/xmlconf` with or
/// without `--dest`; `fetch-spec --only xmlconf` fetches only the suite, and
/// `--only` takes no other value. `fetch-corpus` puts the corpus in
/// `<root>/third_party/corpus` and takes no option. `schema` and
/// `schema validate` write to `<root>/target/schema` without `--out`.
///
/// With [`RootSource::Environment`] or [`RootSource::CurrentDirectory`],
/// `matrix check` names the root: the first line of its report, which is the
/// OK line, the problem-count header or the one-line load error, ends with
/// ` (root: <root>)`. `<root>` is `root` as [`Path::display`] shows it, as
/// given (not canonicalised), with control characters escaped as in the
/// problem lines. Every other command, and `matrix check` with
/// [`RootSource::Given`], reports exactly what [`run`] reports.
///
/// `run_from` neither prefixes its messages with `xtask:` nor exits the
/// process; that is the binary's job.
///
/// ```
/// use std::path::Path;
/// use xtask::RootSource;
///
/// // No matrix under this root: the read error names the root it came from.
/// let root = Path::new("no-such-tree");
/// let error = xtask::run_from(&["matrix", "check"], root, RootSource::Environment, &mut Vec::new())
///     .unwrap_err();
/// assert!(error.starts_with("read no-such-tree"));
/// assert!(error.ends_with(" (root: no-such-tree)"));
/// ```
///
/// # Errors
///
/// Returns a message, without the `xtask:` prefix, when:
///
/// - the arguments name no command: `unrecognized arguments: <args>` followed
///   by a blank line and the usage text;
/// - the count given to `matrix next -n`/`--limit` is not a number:
///   `invalid row count: <count>`;
/// - the command fails (see [`matrix::cmd_check`], [`matrix::cmd_render`],
///   [`matrix::cmd_next`], [`matrix::cmd_status`], [`fetch::cmd_fetch`],
///   [`fetch::cmd_fetch_corpus`], [`schema::cmd_schema`],
///   [`schema::cmd_validate`], [`catalog::cmd_catalog`] and
///   [`semver::cmd_semver`]);
///   a matrix that cannot be read or parsed is one line, as [`matrix::load`]
///   describes;
/// - writing to or flushing `out` fails.
pub fn run_from(
    args: &[&str],
    root: &Path,
    source: RootSource,
    out: &mut dyn Write,
) -> Result<(), String> {
    let result = dispatch(args, root, source, out);
    // Keep the command's own error when both it and the flush fail.
    let flushed = out.flush().map_err(output_error);
    result.and(flushed)
}

fn dispatch(
    args: &[&str],
    root: &Path,
    source: RootSource,
    out: &mut dyn Write,
) -> Result<(), String> {
    match args {
        ["matrix", "check"] => matrix::cmd_check_from(root, source, out),
        ["matrix", "render"] => matrix::cmd_render(root, out),
        ["matrix", "next"] => matrix::cmd_next(root, DEFAULT_NEXT_LIMIT, out),
        ["matrix", "next", "-n" | "--limit", n] => match n.parse() {
            Ok(n) => matrix::cmd_next(root, n, out),
            Err(_) => Err(format!("invalid row count: {n}")),
        },
        ["matrix", "status"] => matrix::cmd_status(root, out),
        ["fetch-spec"] => fetch::cmd_fetch(
            &root.join(fetch::DEFAULT_DEST),
            &root.join(fetch::XMLCONF_DEST),
            out,
        ),
        ["fetch-spec", "--dest", dest] => {
            fetch::cmd_fetch(&root.join(dest), &root.join(fetch::XMLCONF_DEST), out)
        }
        ["fetch-spec", "--only", "xmlconf"] => {
            fetch::cmd_fetch_suite(&root.join(fetch::XMLCONF_DEST), out)
        }
        ["fetch-corpus"] => fetch::cmd_fetch_corpus(&root.join(fetch::CORPUS_DEST), out),
        ["schema"] => schema::cmd_schema(root, &root.join(schema::DEFAULT_OUT), out),
        ["schema", "--out", dir] => schema::cmd_schema(root, &root.join(dir), out),
        ["schema", "validate"] => schema::cmd_validate(root, &root.join(schema::DEFAULT_OUT), out),
        ["schema", "validate", "--out", dir] => schema::cmd_validate(root, &root.join(dir), out),
        ["catalog"] => catalog::cmd_catalog(root, out),
        ["semver"] => semver::cmd_semver(root, out),
        ["help" | "--help" | "-h"] | [] => writeln!(out, "{USAGE}").map_err(output_error),
        _ => Err(format!(
            "unrecognized arguments: {}\n\n{USAGE}",
            args.join(" ")
        )),
    }
}

/// The error message for a failed write to a command's output.
// Takes the error by value so that it can be passed to `map_err` directly.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn output_error(error: io::Error) -> String {
    format!("write output: {error}")
}

/// Find the repository that `start` is in: the nearest of `start` and its
/// ancestors that holds [`matrix::MATRIX_PATH`].
///
/// The binary calls it with the current directory when `XTASK_ROOT` is not
/// set, so `cargo xtask` works on the tree it is run in, wherever it was
/// built. The root is returned as an ancestor of `start` as given, not
/// canonicalised. Anything at the matrix path counts, so a matrix that cannot
/// be read is reported by the command rather than skipped for a tree further
/// up.
///
/// `start` should be absolute, as the current directory is: the search
/// climbs only the components `start` has.
///
/// ```
/// use xtask::matrix::MATRIX_PATH;
///
/// let here = std::env::current_dir().map_err(|e| e.to_string())?;
/// let root = xtask::find_repo_root(&here)?;
/// assert!(here.starts_with(&root));
/// assert!(root.join(MATRIX_PATH).exists());
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// When neither `start` nor any ancestor holds the matrix, returns the one
/// line `no docs/matrix/functionality-matrix.toml in <start> or a directory
/// above it`, `<start>` shown by [`Path::display`] with control characters
/// escaped.
pub fn find_repo_root(start: &Path) -> Result<PathBuf, String> {
    start
        .ancestors()
        .find(|dir| dir.join(matrix::MATRIX_PATH).exists())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "no {} in {} or a directory above it",
                matrix::MATRIX_PATH,
                matrix::escape_controls(&start.display().to_string())
            )
        })
}
