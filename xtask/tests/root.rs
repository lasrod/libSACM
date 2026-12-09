//! Acceptance tests for where `cargo xtask` finds the repository
//! (LIB-TOOL-026, slice 0120).
//!
//! Without `XTASK_ROOT`, the root is the nearest ancestor of the current
//! directory, itself included, that holds
//! `docs/matrix/functionality-matrix.toml` ([`xtask::find_repo_root`]), not the
//! path xtask was compiled at. With no such ancestor, the binary prints one
//! line on stderr and runs no command. `XTASK_ROOT` still overrides it.
//!
//! `find_repo_root` is driven on temporary trees; the binary is run with its
//! current directory set. The directory the binary reports can be another
//! spelling of the one it was started in (on macOS, `/var` is `/private/var`),
//! so the binary tests compare directories after canonicalising both; the
//! library tests compare paths exactly as given.
//!
//! How the root found is named in `matrix check`'s report is tested in
//! `reporting.rs`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{TempTree, consistent_tree, repo_root};
use xtask::find_repo_root;
use xtask::matrix::MATRIX_PATH;

/// The environment variable that points the `xtask` binary at another root.
const ROOT_ENV: &str = "XTASK_ROOT";

/// The error of [`find_repo_root`] from `start`, which holds no control
/// character.
fn not_found(start: &Path) -> String {
    format!(
        "no docs/matrix/functionality-matrix.toml in {} or a directory above it",
        start.display()
    )
}

/// `text` with each control character escaped as `char::escape_default` does
/// (`\n`, `\u{1b}`).
fn escape_controls(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() {
                c.escape_default().collect()
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// Precondition: no ancestor of `dir`, itself included, holds the matrix, so
/// a test that expects no root is not defeated by where the system keeps its
/// temporary directories.
fn assert_no_matrix_above(row: &str, dir: &Path) {
    for spelling in [dir.to_path_buf(), canonical(row, dir)] {
        let holder = spelling
            .ancestors()
            .find(|ancestor| ancestor.join(MATRIX_PATH).exists());
        assert!(
            holder.is_none(),
            "{row}: precondition: no directory above {} holds {MATRIX_PATH}, but {} does",
            dir.display(),
            holder
                .map(Path::display)
                .map(|d| d.to_string())
                .unwrap_or_default()
        );
    }
}

/// `path` with every symbolic link and `.`/`..` resolved.
fn canonical(row: &str, path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|e| panic!("{row}: canonicalize {}: {e}", path.display()))
}

/// Create the directory `rel` under `tree` and return its path.
fn subdir(tree: &TempTree, rel: &str) -> PathBuf {
    let path = tree.root().join(rel);
    fs::create_dir_all(&path)
        .unwrap_or_else(|e| panic!("LIB-TOOL-026: create {}: {e}", path.display()));
    path
}

/// A tree that holds only an (empty) matrix file at its root.
fn matrix_tree(name: &str) -> TempTree {
    let tree = TempTree::new(name);
    tree.write(MATRIX_PATH, "");
    tree
}

/// Run the `xtask` binary with `args` in the directory `cwd`, without
/// `XTASK_ROOT`, or with it set to `root`: whether it succeeded, its stdout
/// and its stderr.
fn binary(args: &[&str], cwd: &Path, root: Option<&Path>) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command.args(args).current_dir(cwd);
    match root {
        Some(root) => command.env(ROOT_ENV, root),
        None => command.env_remove(ROOT_ENV),
    };
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("LIB-TOOL-026: the xtask binary can be started: {e}"));
    let text = |bytes: Vec<u8>| {
        String::from_utf8(bytes).unwrap_or_else(|e| {
            panic!(
                "LIB-TOOL-026: `xtask {}` printed non-UTF-8: {e}",
                args.join(" ")
            )
        })
    };
    (
        output.status.success(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// The root that `line` names: the text between the last ` (root: ` and the
/// final `)`.
fn named_root(line: &str) -> PathBuf {
    let named = line
        .rsplit_once(" (root: ")
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("LIB-TOOL-026: the line names a root, got {line:?}"));
    PathBuf::from(named)
}

// ---------------------------------------------------------------------------
// `find_repo_root`
// ---------------------------------------------------------------------------

#[test]
fn lib_tool_026_find_repo_root_from_the_root_itself() {
    let tree = matrix_tree("root-itself");
    assert_eq!(
        find_repo_root(tree.root()),
        Ok(tree.root().to_path_buf()),
        "LIB-TOOL-026: a directory that holds the matrix is its own root"
    );
}

#[test]
fn lib_tool_026_find_repo_root_from_two_levels_below() {
    let tree = matrix_tree("root-below");
    let start = subdir(&tree, "a/b");
    assert_eq!(
        find_repo_root(&start),
        Ok(tree.root().to_path_buf()),
        "LIB-TOOL-026: from two levels below, the root is the ancestor that holds the matrix, \
         as given (not canonicalised)"
    );
}

#[test]
fn lib_tool_026_the_nearest_matrix_wins() {
    let tree = matrix_tree("root-nested");
    tree.write(&format!("sub/inner/{MATRIX_PATH}"), "");
    let outer = tree.root().to_path_buf();
    let inner = outer.join("sub").join("inner");
    for (start, expected, what) in [
        (
            subdir(&tree, "sub/inner/x/y"),
            &inner,
            "below the nested tree",
        ),
        (inner.clone(), &inner, "at the nested tree's root"),
        (subdir(&tree, "sub/x"), &outer, "beside the nested tree"),
    ] {
        assert_eq!(
            find_repo_root(&start).as_ref(),
            Ok(expected),
            "LIB-TOOL-026: {what}, the nearest ancestor holding a matrix is the root"
        );
    }
}

#[test]
fn lib_tool_026_a_directory_at_the_matrix_path_still_marks_the_root() {
    // A matrix that cannot be read is reported by the command, not skipped
    // for the tree further up.
    let tree = matrix_tree("root-matrix-dir");
    let inner = tree.root().join("inner");
    let at_matrix = inner.join(MATRIX_PATH);
    fs::create_dir_all(&at_matrix)
        .unwrap_or_else(|e| panic!("LIB-TOOL-026: create {}: {e}", at_matrix.display()));
    assert!(
        at_matrix.is_dir() && tree.root().join(MATRIX_PATH).is_file(),
        "LIB-TOOL-026: precondition: the inner tree has a directory at the matrix path, the \
         outer tree a matrix file"
    );
    let start = subdir(&tree, "inner/a/b");
    assert_eq!(
        find_repo_root(&start),
        Ok(inner),
        "LIB-TOOL-026: anything at the matrix path marks the root, a directory included"
    );
}

#[test]
fn lib_tool_026_find_repo_root_reports_a_tree_without_a_matrix() {
    let tree = TempTree::new("root-none");
    let start = subdir(&tree, "a");
    assert_no_matrix_above("LIB-TOOL-026", &start);
    assert_eq!(
        find_repo_root(&start),
        Err(not_found(&start)),
        "LIB-TOOL-026: with no ancestor holding the matrix, the error names the directory the \
         search started from"
    );
}

#[test]
fn lib_tool_026_the_error_escapes_control_characters_in_the_start() {
    // The start need not exist: Windows forbids control characters in file
    // names, and no matrix is found below a directory that does not exist.
    let tree = TempTree::new("root-ctrl");
    assert_no_matrix_above("LIB-TOOL-026", tree.root());
    let start = tree.root().join("a\n  LIB-TOOL-001: forged\u{1b}[2K");
    let expected = format!(
        "no docs/matrix/functionality-matrix.toml in {} or a directory above it",
        escape_controls(&start.display().to_string())
    );
    assert!(
        expected.contains("a\\n  LIB-TOOL-001: forged\\u{1b}[2K"),
        "LIB-TOOL-026: precondition: the expected message is escaped, got {expected:?}"
    );
    let error = find_repo_root(&start);
    assert_eq!(
        error,
        Err(expected),
        "LIB-TOOL-026: control characters in the start are escaped, so the error is one line"
    );
}

#[test]
fn lib_tool_026_find_repo_root_from_the_xtask_crate_is_the_workspace_root() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let parent = crate_dir
        .parent()
        .expect("LIB-TOOL-026: the xtask crate directory has a parent");
    assert_eq!(
        find_repo_root(crate_dir),
        Ok(parent.to_path_buf()),
        "LIB-TOOL-026: from the xtask crate, the root is the workspace root above it"
    );
    assert!(
        parent.join("xtask").join("Cargo.toml").is_file(),
        "LIB-TOOL-026: the root found holds xtask/Cargo.toml"
    );
    let manifest = fs::read_to_string(parent.join("Cargo.toml"))
        .unwrap_or_else(|e| panic!("LIB-TOOL-026: read the root Cargo.toml: {e}"));
    assert!(
        manifest.lines().any(|l| l.trim() == "[workspace]"),
        "LIB-TOOL-026: the Cargo.toml at the root found is the workspace manifest"
    );
}

// ---------------------------------------------------------------------------
// The binary
// ---------------------------------------------------------------------------

#[test]
fn lib_tool_026_binary_outside_a_repository_prints_one_line_and_runs_nothing() {
    let tree = TempTree::new("root-binary-outside");
    assert_no_matrix_above("LIB-TOOL-026", tree.root());
    for args in [&["matrix", "check"][..], &["matrix", "render"], &["help"]] {
        let (ok, stdout, stderr) = binary(args, tree.root(), None);
        let dir = stderr
            .strip_prefix("xtask: no docs/matrix/functionality-matrix.toml in ")
            .and_then(|rest| rest.strip_suffix(" or a directory above it\n"))
            .unwrap_or_else(|| {
                panic!(
                    "LIB-TOOL-026: outside a repository, `xtask {}` prints exactly one line \
                     `xtask: no docs/matrix/functionality-matrix.toml in <dir> or a directory \
                     above it` on stderr, got {stderr:?}",
                    args.join(" ")
                )
            });
        assert!(
            !ok && stdout.is_empty() && !dir.contains('\n'),
            "LIB-TOOL-026: outside a repository, `xtask {}` fails and prints nothing on stdout, \
             got ok={ok}, stdout={stdout:?}, stderr={stderr:?}",
            args.join(" ")
        );
        assert_eq!(
            canonical("LIB-TOOL-026", Path::new(dir)),
            canonical("LIB-TOOL-026", tree.root()),
            "LIB-TOOL-026: the line names the directory the binary started from"
        );
        let left: Vec<_> = fs::read_dir(tree.root())
            .unwrap_or_else(|e| panic!("LIB-TOOL-026: read {}: {e}", tree.root().display()))
            .collect();
        assert!(
            left.is_empty(),
            "LIB-TOOL-026: `xtask {}` ran no command: the directory is still empty, got {left:?}",
            args.join(" ")
        );
    }
}

#[test]
fn lib_tool_026_binary_names_this_repository_from_below_it() {
    let root = repo_root();
    let cwd = root.join("xtask").join("src");
    let (ok, stdout, stderr) = binary(&["matrix", "check"], &cwd, None);
    let report = if ok { &stdout } else { &stderr };
    let first = report.split('\n').next().unwrap_or_default();
    assert_eq!(
        canonical("LIB-TOOL-026", &named_root(first)),
        canonical("LIB-TOOL-026", &root),
        "LIB-TOOL-026: from xtask/src, `matrix check` checks this repository and names it on the \
         first line of its report, got stdout={stdout:?}, stderr={stderr:?}"
    );
}

#[test]
fn lib_tool_026_xtask_root_still_overrides_the_current_directory() {
    // Green before and after: the override must not change.
    let given = consistent_tree("root-override-given");
    let expected = (
        true,
        format!(
            "functionality matrix OK: 1 rows (root: {})\n",
            given.root().display()
        ),
        String::new(),
    );
    let outside = TempTree::new("root-override-outside");
    assert_no_matrix_above("LIB-TOOL-026", outside.root());
    let other = consistent_tree("root-override-other");
    other.write(
        "crates/demo/tests/planted.rs",
        "#[test]\nfn lib_tool_001_uncited() {}\n",
    );
    for (cwd, what) in [
        (outside.root(), "a directory with no matrix above it"),
        (other.root(), "another tree whose check fails"),
    ] {
        assert_eq!(
            binary(&["matrix", "check"], cwd, Some(given.root())),
            expected,
            "LIB-TOOL-026: with `XTASK_ROOT` set, the binary run in {what} checks the root given, \
             named as given"
        );
    }
}

#[test]
fn lib_tool_026_no_source_takes_the_root_from_cargo_manifest_dir() {
    let src = repo_root().join("xtask").join("src");
    let mut pending = vec![src];
    let mut offenders = Vec::new();
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("LIB-TOOL-026: read {}: {e}", dir.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|e| panic!("LIB-TOOL-026: read {}: {e}", dir.display()))
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("LIB-TOOL-026: read {}: {e}", path.display()));
                if text.contains("\"CARGO_MANIFEST_DIR\"") {
                    offenders.push(path.display().to_string());
                }
            }
        }
    }
    offenders.sort();
    assert!(
        offenders.is_empty(),
        "LIB-TOOL-026: no file in xtask/src reads `CARGO_MANIFEST_DIR`; found in {offenders:?}"
    );
}
