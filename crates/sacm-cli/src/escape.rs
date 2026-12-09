//! How the tool writes text it did not make: file names, arguments and
//! operating-system errors, by LIB-SEC-014's rule, so that none of them can
//! forge terminal or log lines (LIB-CLI-009, LIB-CLI-011).
//!
//! Standard library only: `tests/os_errors.rs` includes this file.

use std::io;

/// Whether output escapes `c`: LIB-SEC-014's rule. `char::escape_debug`
/// escapes it, and it is none of the three characters messages quote with,
/// so a Windows path is written as it is.
pub(crate) fn is_escaped(c: char) -> bool {
    !matches!(c, '"' | '\'' | '\\') && c.escape_debug().len() > 1
}

/// `text` with each character [`is_escaped`] names written as
/// `char::escape_debug` writes it, so that a file name cannot forge terminal
/// lines (LIB-CLI-009).
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_escaped(c) {
            out.extend(c.escape_debug());
        } else {
            out.push(c);
        }
    }
    out
}

/// `text` with each line written through [`escaped`] and its line feeds
/// kept.
pub(crate) fn escaped_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match line.strip_suffix('\n') {
            Some(line) => {
                out.push_str(&escaped(line));
                out.push('\n');
            }
            None => out.push_str(&escaped(line)),
        }
    }
    out
}

/// The text of the operating-system error `error`, [`escaped`]
/// (LIB-CLI-011). The tool writes every such error through this, on stderr
/// and in a JSON `message`: the text is the system's, or a custom error's,
/// and neither is the tool's to trust.
pub(crate) fn os_error(error: &io::Error) -> String {
    escaped(&error.to_string())
}
