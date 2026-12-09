//! LIB-CLI-011: operating-system error text is printed by LIB-SEC-014's rule.
//!
//! The binary cannot be driven into an operating-system error whose text
//! holds a control or format character: the standard library writes the
//! system's fixed message, and no path. So this test includes the CLI's
//! escaping module, `src/escape.rs`, which uses the standard library only,
//! and checks `escape::os_error`. The tool writes every operating-system
//! error through it: a file it cannot read (the human line on stderr and the
//! JSON refusal's `message`), an output it cannot write, and a failure to
//! write its report.
//!
//! A failure message shows text through `escape_debug`, so that the test log
//! holds no raw control or format character.

use std::io;

#[allow(
    dead_code,
    reason = "the test uses the operating-system error text of the CLI's escaping module only"
)]
#[path = "../src/escape.rs"]
mod escape;

/// LIB-SEC-014's rule, written out here so that the test does not use the
/// code it checks: each character `char::escape_debug` escapes is written in
/// that form, except the double quote, the single quote and the backslash.
fn by_the_rule(text: &str) -> String {
    text.chars()
        .map(|c| {
            if matches!(c, '"' | '\'' | '\\') {
                c.to_string()
            } else {
                c.escape_debug().to_string()
            }
        })
        .collect()
}

/// Whether `text` holds a character LIB-SEC-014's rule escapes, raw.
fn holds_raw(text: &str) -> bool {
    text.chars()
        .any(|c| !matches!(c, '"' | '\'' | '\\') && c.escape_debug().len() > 1)
}

#[test]
fn lib_cli_011_operating_system_error_text_is_escaped() {
    let row = "LIB-CLI-011";
    assert_eq!(
        escape::os_error(&io::Error::other("a\u{202e}b\u{7}")),
        r"a\u{202e}b\u{7}",
        "{row}: U+202E and U+0007 in an operating-system error are written escaped"
    );

    // Format, C0 and C1 controls, line and paragraph breaks, a no-break
    // space and a byte order mark; the quotes, the backslash and a letter
    // outside ASCII stay as they are.
    let raw = "access denied\u{202e}txt.exe\u{7}\u{9b}31m\u{1b}[2J\t\r\n\u{2028}\u{a0}\u{feff} \
               \"q\" 'q' C:\\dir\\\u{e9}";
    for (what, error) in [
        ("an error of another kind", io::Error::other(raw)),
        (
            "an error with its own kind",
            io::Error::new(io::ErrorKind::PermissionDenied, raw),
        ),
    ] {
        let text = escape::os_error(&error);
        assert!(
            !holds_raw(&text),
            "{row}: {what}: the text holds a raw control or format character: {}",
            text.escape_debug()
        );
        assert_eq!(
            text,
            by_the_rule(&error.to_string()),
            "{row}: {what}: the text is not the error's text written by LIB-SEC-014's rule: {}",
            text.escape_debug()
        );
    }

    // Text with nothing to escape, such as the system's own message, is
    // written as it is.
    for error in [
        io::Error::from(io::ErrorKind::NotFound),
        io::Error::from_raw_os_error(2),
        io::Error::other(r#"C:\dir\it's "a".xmi"#),
    ] {
        assert_eq!(
            escape::os_error(&error),
            error.to_string(),
            "{row}: an error with nothing to escape changed: {}",
            error.to_string().escape_debug()
        );
    }
}
