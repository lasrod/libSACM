//! Tests of the `xtask` binary itself (LIB-TOOL-001).
//!
//! The library tests in `matrix.rs` prove that the gate finds violations; these
//! prove that the binary turns a failure into a non-zero exit status and a
//! message on stderr, so that `cargo xtask matrix check` in CI fails when the
//! gate does.
//!
//! Only commands whose outcome does not depend on the live repository are run
//! here: the binary finds the repository from its current directory, which
//! for these tests is this repository, so running `matrix check` would test
//! the matrix's current state, not the binary. Where it finds the root is
//! tested in `root.rs`.

use std::ffi::OsStr;
use std::process::{Command, Output};

/// Run the real `xtask` binary with `args`.
fn xtask(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .output()
        .expect("LIB-TOOL-001: the xtask binary can be started")
}

/// `xtask <args>` fails: non-zero exit, nothing on stdout, and stderr starting
/// with `xtask: ` followed by `message`.
fn assert_fails_with(args: &[&str], message: &str) {
    let output = xtask(args);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "LIB-TOOL-001: `xtask {}` must exit non-zero, got {:?}; stderr: {stderr}",
        args.join(" "),
        output.status
    );
    assert!(
        stderr.starts_with(&format!("xtask: {message}")),
        "LIB-TOOL-001: `xtask {}` must report `xtask: {message}` on stderr, got {stderr:?}",
        args.join(" ")
    );
    assert!(
        stdout.is_empty(),
        "LIB-TOOL-001: `xtask {}` must print nothing on stdout when it fails, got {stdout:?}",
        args.join(" ")
    );
}

#[test]
fn lib_tool_001_binary_exits_non_zero_on_unrecognized_arguments() {
    assert_fails_with(
        &["frobnicate", "--now"],
        "unrecognized arguments: frobnicate --now",
    );
}

#[test]
fn lib_tool_001_binary_exits_non_zero_on_an_invalid_row_count() {
    assert_fails_with(
        &["matrix", "next", "-n", "notanumber"],
        "invalid row count: notanumber",
    );
}

#[test]
fn lib_tool_001_binary_help_exits_zero_and_prints_usage_on_stdout() {
    let output = xtask(&["help"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "LIB-TOOL-001: `xtask help` must exit zero, got {:?}",
        output.status
    );
    assert!(
        stdout.starts_with("usage: cargo xtask <command>"),
        "LIB-TOOL-001: `xtask help` must print the usage on stdout, got {stdout:?}"
    );
    assert!(
        output.stderr.is_empty(),
        "LIB-TOOL-001: `xtask help` must print nothing on stderr, got {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Run the binary with one argument that is not valid Unicode: it must refuse
/// it with a message, not panic and not convert it lossily.
fn assert_refuses_non_unicode(arg: &OsStr) {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg(arg)
        .output()
        .expect("LIB-TOOL-001: the xtask binary can be started");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "LIB-TOOL-001: a non-Unicode argument must exit non-zero, got {:?}; stderr: {stderr}",
        output.status
    );
    assert!(
        !stderr.contains("panicked"),
        "LIB-TOOL-001: a non-Unicode argument must not panic the binary, got {stderr:?}"
    );
    assert!(
        stderr.starts_with("xtask: ") && stderr.contains("argument is not valid Unicode"),
        "LIB-TOOL-001: a non-Unicode argument is refused with \
         `xtask: argument is not valid Unicode: ...`, got {stderr:?}"
    );
    assert!(
        stdout.is_empty(),
        "LIB-TOOL-001: a refused argument prints nothing on stdout, got {stdout:?}"
    );
}

#[cfg(unix)]
#[test]
fn lib_tool_001_binary_refuses_a_non_unicode_argument() {
    use std::os::unix::ffi::OsStrExt;
    assert_refuses_non_unicode(OsStr::from_bytes(b"\xff"));
}

#[cfg(windows)]
#[test]
fn lib_tool_001_binary_refuses_a_non_unicode_argument() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    // An unpaired surrogate: valid UTF-16 code unit, not valid Unicode.
    assert_refuses_non_unicode(&OsString::from_wide(&[0xD800]));
}
