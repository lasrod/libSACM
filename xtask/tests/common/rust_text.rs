//! Rust source text without its comments, for the checks that read source
//! as text (LIB-TOOL-025, LIB-QA-026): `fetch.rs` and `repo_checks.rs`.
//!
//! Included with `#[path]` by the test files that use it.

/// `text` without its comments. A `//` comment is cut to the end of its line;
/// a `/* */` comment, nested ones and doc comments included, is cut to its
/// matching `*/`, keeping the line breaks inside it. A `//` or `/*` inside a
/// string literal (raw ones too) or a character literal starts no comment, a
/// `"` inside a comment opens no string, and literals are kept as written.
/// Lines keep their numbers.
pub(crate) fn without_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            let mut depth = 1usize;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if chars[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        } else if let Some(end) = raw_string_end(&chars, i) {
            i = end;
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c == '\'' && chars.get(i + 1) == Some(&'\\') {
            i += 3;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            i += 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            i += 3;
        } else {
            i += 1;
        }
        out.extend(&chars[start..i.min(chars.len())]);
    }
    out
}

/// If a raw string literal (`r"..."`, `r#"..."#`, `br"..."`) starts at `at`,
/// the index just after it.
pub(crate) fn raw_string_end(chars: &[char], at: usize) -> Option<usize> {
    let prefix_ok = match at.checked_sub(1).map(|i| chars[i]) {
        None => true,
        Some('b') => at < 2 || !is_identifier_char(chars[at - 2]),
        Some(c) => !is_identifier_char(c),
    };
    if chars[at] != 'r' || !prefix_ok {
        return None;
    }
    let hashes = chars[at + 1..].iter().take_while(|&&c| c == '#').count();
    let open = at + 1 + hashes;
    if chars.get(open) != Some(&'"') {
        return None;
    }
    let mut i = open + 1;
    while i < chars.len() {
        if chars[i] == '"'
            && chars[i + 1..]
                .iter()
                .take(hashes)
                .filter(|&&c| c == '#')
                .count()
                == hashes
        {
            return Some(i + 1 + hashes);
        }
        i += 1;
    }
    Some(chars.len())
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
