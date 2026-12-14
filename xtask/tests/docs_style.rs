//! Checks of the documentation style guide (LIB-DOC-009) and of the matrix
//! link in the entry documents (LIB-DOC-006).
//!
//! - **Short prose.** No prose paragraph and no list item in the entry
//!   documents (the crate root, the three READMEs, docs/architecture.md and
//!   docs/style.md) runs over four display lines of 100 characters. A list
//!   item counts its marker line and its continuation lines, not its nested
//!   items. Tables, code, headings, block quotes, link reference definitions,
//!   HTML and badges are exempt.
//! - **No diagram in rustdoc.** No Mermaid fence and no `aquamarine` in the
//!   library sources: rustdoc does not render them.
//! - **The skill links the guide.** The `rust-library-craft` skill links
//!   docs/style.md, which exists.
//! - **The matrix link.** The crate root and the three READMEs link the
//!   functionality matrix for current status.
//! - **Item docs.** The `///` docs of public items keep the four-line rule
//!   and a summary of at most two lines: `model`, `compare`, `diagnostic`
//!   and `validation` (LIB-DOC-012), `edit` (LIB-DOC-014), `xmi`
//!   (LIB-DOC-015).
//! - **Examples.** Every public type and fallible public function written
//!   out in the library has a runnable example, and clippy pedantic
//!   enforces `# Errors` and `# Panics` (LIB-DOC-002).
//! - **The guide and the primer.** `crates/sacm/GUIDE.md` (LIB-DOC-003) and
//!   `PRIMER.md` (LIB-DOC-005) keep the four-line rule, run as doctests,
//!   ship with the crate and are linked from the crate root; the guide or
//!   the crate README names each example (LIB-DOC-004).
//! - **The threat model.** `docs/threat-model.md` keeps the four-line rule
//!   (LIB-SEC-009).
//! - **The qualified-toolchain page.** `docs/qualified-toolchain.md` has its
//!   sections in order, says libSACM is not qualified, names the schemes,
//!   links each evidence file with no broken relative link, keeps the
//!   four-line rule, and README.md and docs/README.md link it (LIB-DOC-016).
//! - **The security evidence pages.** `docs/security/owasp.md` (LIB-SEC-019)
//!   and `docs/security/openssf-best-practices.md` (LIB-SEC-020) keep the
//!   four-line rule, and every relative link in them resolves.
//! - **Every link resolves.** The links of every tracked Markdown file name a
//!   tracked file, directory or heading, and the `blob/main` and `tree/main`
//!   URLs of this repository in Markdown and in `crates/*/src/` name a
//!   tracked file or directory (LIB-DOC-017).
//! - **Governance and roadmap.** `GOVERNANCE.md` has its sections in order
//!   and README.md and CONTRIBUTING.md link it (LIB-DOC-018);
//!   `docs/roadmap.md` opens with its review date and a horizon a year or
//!   more later, has its sections in order, and README.md links it
//!   (LIB-DOC-019). Both keep the four-line rule.
//! - **What the docs say (slice 0125).** The fuzz smoke run is a required
//!   check (LIB-QA-040); `cargo install sacm-cli` passes `--locked`, and
//!   `test-support` is outside the security claim (LIB-DOC-020); the no-I/O
//!   deny-list covers `sacm`'s own code (LIB-SEC-025); a replaced output
//!   takes a new file's owner, group and access-control list (LIB-CLI-012).
//! - **The security records (slice 0126).** The threat model names its trust
//!   boundaries in a section of its own, and every evidence location of the
//!   security case names a commit or a release tag (LIB-SEC-024); the record
//!   of the 0.7.0 security review (LIB-DOC-024) and of the first Assurance
//!   Forge review (LIB-DOC-021) are complete and cite only matrix rows. Each
//!   Solution of the case links one section of `docs/security/evidence.md`
//!   at a commit (LIB-SEC-024); the record's R2 section is complete and
//!   `docs/security/README.md` says how the case is kept (LIB-DOC-026).
//!
//! The paragraph classifier is a function over a document's lines; its rules
//! are pinned by synthetic snippets. Nothing on disk is changed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::Block::{ListItem, Paragraph};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
}

/// The text of `rel`, or `None` if it does not exist.
fn read_optional(rel: &str) -> Option<String> {
    match fs::read_to_string(repository_root().join(rel)) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => panic!("read {rel}: {e}"),
    }
}

fn read(rel: &str) -> String {
    read_optional(rel).unwrap_or_else(|| panic!("read {rel}: not found"))
}

/// The crate root, whose `//!` block is the crate's front page.
const CRATE_ROOT: &str = "crates/sacm/src/lib.rs";

/// The style guide.
const STYLE_GUIDE: &str = "docs/style.md";

/// The skill that summarises the style guide.
const SKILL: &str = ".claude/skills/rust-library-craft/SKILL.md";

/// The Markdown entry documents the paragraph rule applies to, besides the
/// crate root.
const ENTRY_MARKDOWN: [&str; 5] = [
    "README.md",
    "crates/sacm/README.md",
    "crates/sacm-cli/README.md",
    "docs/architecture.md",
    STYLE_GUIDE,
];

/// The READMEs that must link the functionality matrix.
const READMES: [&str; 3] = [
    "README.md",
    "crates/sacm/README.md",
    "crates/sacm-cli/README.md",
];

/// The longest prose paragraph or list item allowed, in display lines.
const MAX_LINES: usize = 4;

/// The characters of one display line.
const DISPLAY_WIDTH: usize = 100;

/// The source directories whose `//!` blocks are module docs (LIB-DOC-011).
const MODULE_SOURCES: [&str; 2] = ["crates/sacm/src", "crates/sacm-cli/src"];

/// The docs/sacm references the paragraph rule applies to whole (LIB-DOC-013).
const SACM_REFERENCES: [&str; 3] = [
    "docs/sacm/diagnostics.md",
    "docs/sacm/compliance-points.md",
    "docs/sacm/decisions.md",
];

/// The generated metamodel inventory; only its introduction is checked.
const INVENTORY: &str = "docs/sacm/metamodel-inventory.md";

/// The functionality matrix, from the repository root.
const MATRIX: &str = "docs/matrix/functionality-matrix.md";

/// The repository on GitHub; a link to a file is `<this>/blob/<ref>/<path>`.
const GITHUB: &str = "https://github.com/lasrod/libSACM/blob/";

// ---------------------------------------------------------------------------
// Reading the documents
// ---------------------------------------------------------------------------

/// The `//!` lines of a Rust source, each with its 1-based line number and
/// its text without the `//!` prefix and the one space after it.
fn inner_doc_lines(source: &str) -> Vec<(usize, String)> {
    source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let rest = line.trim_start().strip_prefix("//!")?;
            let text = rest.strip_prefix(' ').unwrap_or(rest);
            Some((i + 1, text.to_owned()))
        })
        .collect()
}

/// The lines of a Markdown document, each with its 1-based line number.
fn markdown_lines(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.to_owned()))
        .collect()
}

/// The text of numbered lines, joined as one Markdown document.
fn joined(lines: &[(usize, String)]) -> String {
    lines
        .iter()
        .map(|(_, line)| line.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// The paragraph and list-item classifier
// ---------------------------------------------------------------------------

/// What a line of a document is, for the paragraph and list-item rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    /// Empty or only whitespace.
    Blank,
    /// A line of a prose paragraph.
    Prose,
    /// A text line of the list item with this number, counted in document
    /// order: its marker line or one of its continuation lines, not a line of
    /// a nested item.
    Item(usize),
    /// Exempt, in a list item or not: code, a heading, a table row, a block
    /// quote, a link reference definition, HTML or a badge.
    Other,
}

/// A block of text the rule measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// A prose paragraph.
    Paragraph,
    /// A list item, without its nested items.
    ListItem,
}

/// A block over the limit: the line number of its first line, its length in
/// display lines and its kind.
type Long = (usize, usize, Block);

/// The display lines of a line: its characters (Unicode scalar values) after
/// its indentation, per [`DISPLAY_WIDTH`], rounded up, and at least one.
fn display_lines(line: &str) -> usize {
    line.trim_start()
        .chars()
        .count()
        .div_ceil(DISPLAY_WIDTH)
        .max(1)
}

/// The indentation of `line` in columns, a tab counting four.
fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// The fence `trimmed` opens or closes, as its character and length: a run of
/// three or more backticks or tildes.
fn fence(trimmed: &str) -> Option<(char, usize)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let length = trimmed.chars().take_while(|c| *c == first).count();
    (length >= 3).then_some((first, length))
}

/// Whether `trimmed` closes the fence `open`: the same character, at least as
/// long, and nothing after it.
fn closes(trimmed: &str, open: (char, usize)) -> bool {
    fence(trimmed).is_some_and(|(c, n)| {
        c == open.0 && n >= open.1 && trimmed.trim_start_matches(c).trim().is_empty()
    })
}

/// Whether `trimmed` starts a list item: `- `, `* `, `+ `, or digits followed
/// by `. ` or `) `.
fn is_list_item(trimmed: &str) -> bool {
    if ["- ", "* ", "+ "].iter().any(|m| trimmed.starts_with(m)) {
        return true;
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && {
        let rest = &trimmed[digits..];
        rest.starts_with(". ") || rest.starts_with(") ")
    }
}

/// Whether `trimmed` is an ATX heading: one to six `#`, then a space or the end.
fn is_heading(trimmed: &str) -> bool {
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && trimmed[hashes..].chars().next().is_none_or(|c| c == ' ')
}

/// Whether `trimmed` is a link reference definition: `[label]: destination`.
fn is_link_reference_definition(trimmed: &str) -> bool {
    trimmed.starts_with('[')
        && trimmed
            .find("]:")
            .is_some_and(|end| end > 1 && !trimmed[1..end].contains(']'))
}

/// Whether `trimmed` is a line of HTML: a tag or a comment, not an autolink.
fn is_html(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix('<') else {
        return false;
    };
    match rest.chars().next() {
        Some('/' | '!' | '?') => true,
        Some(c) if c.is_ascii_alphabetic() => {
            let name = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .count();
            !rest[name..].starts_with(':')
        }
        _ => false,
    }
}

/// Whether `trimmed` is a badge line: an image, or a linked image.
fn is_badge(trimmed: &str) -> bool {
    trimmed.starts_with("![") || trimmed.starts_with("[![")
}

/// The kind of each of `lines`, in order.
fn classify(lines: &[String]) -> Vec<LineKind> {
    let mut kinds = Vec::with_capacity(lines.len());
    let mut open_fence: Option<(char, usize)> = None;
    let mut in_html_comment = false;
    // The open list items, outermost first: each its marker's indentation
    // and its number. The indentations strictly increase.
    let mut open_items: Vec<(usize, usize)> = Vec::new();
    let mut item_count = 0;
    for line in lines {
        let trimmed = line.trim();
        if let Some(open) = open_fence {
            if closes(trimmed, open) {
                open_fence = None;
            }
            kinds.push(LineKind::Other);
            continue;
        }
        if in_html_comment {
            if trimmed.contains("-->") {
                in_html_comment = false;
            }
            kinds.push(LineKind::Other);
            continue;
        }
        if trimmed.is_empty() {
            kinds.push(LineKind::Blank);
            continue;
        }
        let column = indent(line);
        let item = if is_list_item(trimmed) {
            // A new item closes the open items at its indentation or deeper.
            open_items.retain(|(marker, _)| *marker < column);
            open_items.push((column, item_count));
            item_count += 1;
            Some(item_count - 1)
        } else if open_items.first().is_some_and(|(outer, _)| column > *outer) {
            // A continuation line belongs to the innermost open item it is
            // indented under, and closes the items nested deeper.
            open_items.retain(|(marker, _)| *marker < column);
            open_items.last().map(|(_, number)| *number)
        } else {
            open_items.clear();
            None
        };
        if let Some(opened) = fence(trimmed) {
            open_fence = Some(opened);
        }
        if trimmed.starts_with("<!--") && !trimmed.contains("-->") {
            in_html_comment = true;
        }
        let exempt = open_fence.is_some()
            || is_heading(trimmed)
            || trimmed.starts_with('|')
            || trimmed.starts_with('>')
            || is_link_reference_definition(trimmed)
            || is_html(trimmed)
            || is_badge(trimmed);
        kinds.push(match (exempt, item) {
            (true, _) => LineKind::Other,
            (false, Some(number)) => LineKind::Item(number),
            (false, None) => LineKind::Prose,
        });
    }
    kinds
}

/// The prose paragraphs and list items of `lines` longer than `max` display
/// lines, in document order.
fn long_blocks(lines: &[(usize, String)], max: usize) -> Vec<Long> {
    let texts: Vec<String> = lines.iter().map(|(_, text)| text.clone()).collect();
    let kinds = classify(&texts);
    let mut long = Vec::new();
    // The paragraph in progress: its first line number and its display lines.
    let mut paragraph: Option<(usize, usize)> = None;
    // Each list item's first line number and display lines, by its number.
    let mut items: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for ((number, text), kind) in lines.iter().zip(&kinds) {
        if *kind == LineKind::Prose {
            let weight = display_lines(text);
            paragraph =
                Some(paragraph.map_or((*number, weight), |(first, total)| (first, total + weight)));
            continue;
        }
        if let Some((first, total)) = paragraph.take() {
            if total > max {
                long.push((first, total, Paragraph));
            }
        }
        if let LineKind::Item(item) = kind {
            items.entry(*item).or_insert((*number, 0)).1 += display_lines(text);
        }
    }
    if let Some((first, total)) = paragraph {
        if total > max {
            long.push((first, total, Paragraph));
        }
    }
    long.extend(
        items
            .into_values()
            .filter(|(_, total)| *total > max)
            .map(|(first, total)| (first, total, ListItem)),
    );
    long.sort_by_key(|(first, _, _)| *first);
    long
}

/// The long blocks of a snippet, numbered from line 1.
fn long_in(snippet: &str) -> Vec<Long> {
    long_blocks(&markdown_lines(snippet), MAX_LINES)
}

/// The long blocks of the document `rel`, of numbered `lines`, as
/// `rel:line (N lines[, list item])` problems.
fn long_block_problems(rel: &str, lines: &[(usize, String)]) -> Vec<String> {
    long_blocks(lines, MAX_LINES)
        .into_iter()
        .map(|(line, length, block)| match block {
            Paragraph => format!("{rel}:{line} ({length} lines)"),
            ListItem => format!("{rel}:{line} ({length} lines, list item)"),
        })
        .collect()
}

/// The path of `path` from the repository root, with `/` separators.
fn repository_relative(path: &Path) -> String {
    path.strip_prefix(repository_root())
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

// ---------------------------------------------------------------------------
// LIB-DOC-009: no prose paragraph or list item over four lines
// ---------------------------------------------------------------------------

#[test]
fn lib_doc_009_no_paragraph_or_list_item_in_the_entry_docs_runs_over_four_lines() {
    let mut problems = Vec::new();
    let mut documents = vec![(CRATE_ROOT, inner_doc_lines(&read(CRATE_ROOT)))];
    for rel in ENTRY_MARKDOWN {
        match read_optional(rel) {
            Some(text) => documents.push((rel, markdown_lines(&text))),
            None => problems.push(format!("{rel}: missing")),
        }
    }
    assert!(
        documents[0].1.len() > 10,
        "LIB-DOC-009: {CRATE_ROOT} must hold the crate's `//!` documentation"
    );
    for (rel, lines) in &documents {
        for (line, length, block) in long_blocks(lines, MAX_LINES) {
            problems.push(match block {
                Paragraph => format!("{rel}:{line} ({length} lines)"),
                ListItem => format!("{rel}:{line} ({length} lines, list item)"),
            });
        }
    }
    assert!(
        problems.is_empty(),
        "LIB-DOC-009: no prose paragraph or list item in the entry documents may run over \
         {MAX_LINES} display lines of {DISPLAY_WIDTH} characters (docs/style.md). Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_009_the_rule_skips_tables_code_and_markup() {
    let snippet = "\
# A heading

- A list item that runs
  over a continuation line.
  1. A nested item
     with its continuation,
     and a third line.

  A second paragraph of the item,
  indented under it.
* A star item
+ A plus item
1. A numbered item
2) Another

| A | table |
|---|---|
| with | rows |
| and | more |
| and | more |

```rust
let prose_like = 1;
like a paragraph
inside a fence
of six lines
over the limit
```

~~~~text
```
a shorter fence inside a longer one
does not close it
and these lines
are still code
```
~~~~

> A quote
> of five
> lines
> is not
> prose.

[a]: https://example.org/a
[b]: https://example.org/b
[c]: https://example.org/c
[d]: https://example.org/d
[e]: https://example.org/e

<p>
<b>HTML</b>
</p>
<!-- a comment
that runs
over five
lines and
is hidden -->
<br>

[![CI](https://example.org/ci.svg)](https://example.org/ci)
[![Licence](https://example.org/l.svg)](https://example.org/l)
![MSRV](https://example.org/m.svg)
[![Docs](https://example.org/d.svg)](https://example.org/d)
[![Crate](https://example.org/c.svg)](https://example.org/c)
";
    assert_eq!(
        long_in(snippet),
        [],
        "LIB-DOC-009: list items within the limit, tables, code fences, block quotes, \
         link reference definitions, HTML and badges are not reported"
    );
    let shorter_close = "````\n```\na\nb\nc\nd\ne\n````\n";
    assert_eq!(
        long_in(shorter_close),
        [],
        "LIB-DOC-009: a backtick fence shorter than the opening fence does not close it"
    );
    let info_close = "```\n```rust\na\nb\nc\nd\ne\n```\n";
    assert_eq!(
        long_in(info_close),
        [],
        "LIB-DOC-009: a fence line with an info string does not close the open fence"
    );
}

#[test]
fn lib_doc_009_the_paragraph_rule_reports_a_prose_paragraph_of_five_lines() {
    let five = "Intro.\n\nOne,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(five),
        [(3, 5, Paragraph)],
        "LIB-DOC-009: a prose paragraph of five lines is reported at its first line"
    );
    let four = "One,\ntwo,\nthree,\nfour.\n";
    assert_eq!(
        long_in(four),
        [],
        "LIB-DOC-009: a prose paragraph of four lines is within the limit"
    );
    let split = "One,\ntwo,\nthree.\n\nFour,\nfive,\nsix.\n";
    assert_eq!(
        long_in(split),
        [],
        "LIB-DOC-009: a blank line ends a paragraph"
    );
    let by_heading = "One,\ntwo,\nthree.\n## Heading\nFour,\nfive,\nsix.\n";
    assert_eq!(
        long_in(by_heading),
        [],
        "LIB-DOC-009: a heading ends a paragraph"
    );
    let at_end = "One,\ntwo,\nthree,\nfour,\nfive,\nsix.";
    assert_eq!(
        long_in(at_end),
        [(1, 6, Paragraph)],
        "LIB-DOC-009: a paragraph at the end of the document, without a final newline, is reported"
    );
    let with_link = "One [link](https://example.org),\n**two**,\n`three`,\n*four*,\nfive.\n";
    assert_eq!(
        long_in(with_link),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: inline links, emphasis and code spans are prose"
    );
}

#[test]
fn lib_doc_009_the_paragraph_rule_counts_prose_after_a_list_or_a_fence() {
    let after_list = "- An item\n  continued.\n\nOne,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(after_list),
        [(4, 5, Paragraph)],
        "LIB-DOC-009: an unindented paragraph after a list is prose"
    );
    let after_fence = "```\ncode\n```\nOne,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(after_fence),
        [(4, 5, Paragraph)],
        "LIB-DOC-009: the lines after a closed fence are prose again"
    );
    let two_backticks = "``x`` starts,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(two_backticks),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: two backticks open a code span, not a fence, so the lines are prose"
    );
    let after_comment = "<!-- a\ncomment -->\nOne,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(after_comment),
        [(3, 5, Paragraph)],
        "LIB-DOC-009: the lines after a closed HTML comment are prose again"
    );
    let lazy = "- An item\nOne,\ntwo,\nthree,\nfour,\nfive.\n";
    assert_eq!(
        long_in(lazy),
        [(2, 5, Paragraph)],
        "LIB-DOC-009: unindented lines after a list item are not indented under it, so they are prose"
    );
    let autolink = "<https://example.org>\none,\ntwo,\nthree,\nfour.\n";
    assert_eq!(
        long_in(autolink),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: an autolink is prose, not HTML"
    );
    let hashtag = "#hashtag\none,\ntwo,\nthree,\nfour.\n";
    assert_eq!(
        long_in(hashtag),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: `#` without a space is not a heading"
    );
}

#[test]
fn lib_doc_009_the_rule_measures_list_items_and_display_lines() {
    let x = |n: usize| "x".repeat(n);

    // A list item counts its marker line and its continuation lines.
    let five = "- one,\n  two,\n  three,\n  four,\n  five.\n";
    assert_eq!(
        long_in(five),
        [(1, 5, ListItem)],
        "LIB-DOC-009: a list item of five lines is reported at its marker line"
    );
    let nested = "- one,\n  two,\n  - n1,\n    n2,\n    n3.\n  three,\n  four.\n";
    assert_eq!(
        long_in(nested),
        [],
        "LIB-DOC-009: a four-line item with a three-line nested item is within the limit; \
         the nested item's lines are its own"
    );
    let deep = "- top.\n  - one,\n    two,\n    three,\n    four,\n    five.\n";
    assert_eq!(
        long_in(deep),
        [(2, 5, ListItem)],
        "LIB-DOC-009: a nested item of five lines is reported at its own marker line"
    );
    let siblings = "1. one,\n   two,\n   three.\n2. four,\n   five.\n";
    assert_eq!(
        long_in(siblings),
        [],
        "LIB-DOC-009: each sibling item counts only its own lines"
    );
    let paragraphs = "- one,\n  two.\n\n  three,\n  four,\n  five.\n";
    assert_eq!(
        long_in(paragraphs),
        [(1, 5, ListItem)],
        "LIB-DOC-009: an item's paragraphs, across a blank line, count together"
    );
    let with_code = "- one,\n  ```\n  a\n  b\n  c\n  d\n  ```\n  two.\n";
    assert_eq!(
        long_in(with_code),
        [],
        "LIB-DOC-009: a code fence in an item is exempt from its count"
    );

    // Each prose or list-item line counts as ceil(characters / 100) lines.
    assert_eq!(
        long_in(&x(450)),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: a one-line paragraph of 450 characters counts as five lines"
    );
    assert_eq!(
        long_in(&x(400)),
        [],
        "LIB-DOC-009: a one-line paragraph of 400 characters counts as four lines"
    );
    assert_eq!(
        long_in(&x(401)),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: a one-line paragraph of 401 characters counts as five lines"
    );
    assert_eq!(
        long_in(&"é".repeat(400)),
        [],
        "LIB-DOC-009: characters are counted as Unicode scalar values, not bytes"
    );
    assert_eq!(
        long_in(&format!("{}{}", " ".repeat(8), x(400))),
        [],
        "LIB-DOC-009: indentation is not counted"
    );
    assert_eq!(
        long_in(&format!("one,\n{}\nfour.\n", x(250))),
        [(1, 5, Paragraph)],
        "LIB-DOC-009: a paragraph sums the display lines of its lines"
    );
    assert_eq!(
        long_in(&format!("- {}\n  {}\n", x(298), x(100))),
        [],
        "LIB-DOC-009: an item of 300 and 100 characters counts as four lines"
    );
    assert_eq!(
        long_in(&format!("- {}\n  {}\n", x(298), x(101))),
        [(1, 5, ListItem)],
        "LIB-DOC-009: an item sums the display lines of its lines"
    );

    // Exempt lines are not measured, however long.
    for exempt in [
        format!("| {} |", x(600)),
        format!("# {}", x(600)),
        format!("[a]: https://example.org/{}", x(600)),
        format!("<p>{}</p>", x(600)),
        format!("```\n{}\n```", x(600)),
    ] {
        assert_eq!(
            long_in(&exempt),
            [],
            "LIB-DOC-009: a long table row, heading, link reference definition, HTML or code \
             line is exempt"
        );
    }
}

#[test]
fn lib_doc_009_the_crate_root_block_is_read_without_its_prefix() {
    let source = "\
//! Line one,
//! line two.
//!
//! ```
//! # use hidden;
//! let code = 1;
//! ```
//!
//!   - An indented item
//!     continued.
//! One,
//! two,
//! three,
//! four,
//! five.

// A plain comment is not documentation.
pub mod a;
";
    let lines = inner_doc_lines(source);
    assert_eq!(
        lines.first(),
        Some(&(1, "Line one,".to_owned())),
        "LIB-DOC-009: a `//!` line is read without its prefix and the space after it"
    );
    assert_eq!(
        lines.get(2),
        Some(&(3, String::new())),
        "LIB-DOC-009: a bare `//!` is a blank line"
    );
    assert_eq!(
        lines.get(8),
        Some(&(9, "  - An indented item".to_owned())),
        "LIB-DOC-009: the indentation after the prefix's space is kept"
    );
    assert_eq!(
        lines.len(),
        15,
        "LIB-DOC-009: only the `//!` lines are documentation"
    );
    assert_eq!(
        long_blocks(&lines, MAX_LINES),
        [(11, 5, Paragraph)],
        "LIB-DOC-009: a long paragraph of the crate root is reported at its source line; \
         the doctest is code"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-011: no prose paragraph or list item over four lines in module docs
// ---------------------------------------------------------------------------

#[test]
fn lib_doc_011_no_paragraph_or_list_item_in_the_module_docs_runs_over_four_lines() {
    // Control: a module's `//!` block is read as the crate root's is, and
    // a long paragraph and a long list item in it are reported at their
    // source lines.
    let module = "\
//! The module.
//!
//! One,
//! two,
//! three,
//! four,
//! five.
//!
//! - one,
//!   two,
//!   three,
//!   four,
//!   five.

/// An item's docs are not the module's.
pub fn f() {}
";
    assert_eq!(
        long_block_problems("m.rs", &inner_doc_lines(module)),
        ["m.rs:3 (5 lines)", "m.rs:9 (5 lines, list item)"],
        "LIB-DOC-011: a module's long paragraph and long list item are reported as \
         `file:line (N lines[, list item])`"
    );

    let mut files = Vec::new();
    for dir in MODULE_SOURCES {
        let before = files.len();
        rust_files(&repository_root().join(dir), &mut files);
        assert!(
            files.len() > before,
            "LIB-DOC-011: the sources under {dir} must be found"
        );
    }
    let mut problems = Vec::new();
    let mut documented = 0;
    for path in &files {
        let rel = repository_relative(path);
        if rel == CRATE_ROOT {
            // LIB-DOC-009 checks the crate root.
            continue;
        }
        let text =
            fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let lines = inner_doc_lines(&text);
        if !lines.is_empty() {
            documented += 1;
        }
        problems.extend(long_block_problems(&rel, &lines));
    }
    assert!(
        documented > 10,
        "LIB-DOC-011: the module docs must be found in the `//!` blocks under \
         {MODULE_SOURCES:?}; found {documented} files with one"
    );
    assert!(
        problems.is_empty(),
        "LIB-DOC-011: no prose paragraph or list item in a module's `//!` docs may run over \
         {MAX_LINES} display lines of {DISPLAY_WIDTH} characters (docs/style.md). Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-013: no prose paragraph or list item over four lines in docs/sacm
// ---------------------------------------------------------------------------

/// The introduction of a Markdown document: its numbered lines before its
/// first line that starts with `## `, or `None` if it has no such line.
fn introduction(text: &str) -> Option<Vec<(usize, String)>> {
    let lines = markdown_lines(text);
    let end = lines.iter().position(|(_, line)| line.starts_with("## "))?;
    Some(lines[..end].to_vec())
}

#[test]
fn lib_doc_013_no_paragraph_or_list_item_in_the_sacm_references_runs_over_four_lines() {
    // Controls: the introduction ends at the first `## ` heading, not at a
    // deeper one, and its lines keep their numbers.
    let generated = "# Title\n\nIntro.\n### Deeper\nStill intro.\n## Section\nOne,\ntwo,\nthree,\nfour,\nfive.\n## Next\n";
    let intro = introduction(generated);
    assert_eq!(
        intro.as_ref().map(Vec::len),
        Some(5),
        "LIB-DOC-013: the introduction is the text before the first line starting with `## `"
    );
    assert_eq!(
        intro
            .as_deref()
            .map(|lines| long_block_problems("i.md", lines)),
        Some(Vec::new()),
        "LIB-DOC-013: a long paragraph after the introduction is not the introduction's"
    );
    let long_intro = "# Title\n\nOne,\ntwo,\nthree,\nfour,\nfive.\n## Section\n";
    assert_eq!(
        introduction(long_intro)
            .as_deref()
            .map(|lines| long_block_problems("i.md", lines)),
        Some(vec!["i.md:3 (5 lines)".to_owned()]),
        "LIB-DOC-013: a long paragraph in the introduction is reported at its line"
    );
    assert_eq!(
        introduction("# Title\n\nNo section.\n"),
        None,
        "LIB-DOC-013: a document without a `## ` heading has no introduction to check"
    );

    let mut problems = Vec::new();
    for rel in SACM_REFERENCES {
        match read_optional(rel) {
            Some(text) => problems.extend(long_block_problems(rel, &markdown_lines(&text))),
            None => problems.push(format!("{rel}: missing")),
        }
    }
    match read_optional(INVENTORY).map(|text| introduction(&text)) {
        Some(Some(lines)) => problems.extend(long_block_problems(INVENTORY, &lines)),
        Some(None) => problems.push(format!(
            "{INVENTORY}: no `## ` heading ends its introduction"
        )),
        None => problems.push(format!("{INVENTORY}: missing")),
    }
    assert!(
        problems.is_empty(),
        "LIB-DOC-013: no prose paragraph or list item in {SACM_REFERENCES:?}, or in the \
         introduction of {INVENTORY}, may run over {MAX_LINES} display lines of \
         {DISPLAY_WIDTH} characters (docs/style.md). Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-012: item docs of model, compare, diagnostic and validation
// ---------------------------------------------------------------------------

/// The modules of `crates/sacm/src` whose `///` docs LIB-DOC-012 checks:
/// each `<module>.rs` and every `.rs` file under `<module>/`.
const ITEM_DOC_MODULES: [&str; 4] = ["model", "compare", "diagnostic", "validation"];

/// The longest item summary allowed, in display lines.
const MAX_SUMMARY_LINES: usize = 2;

/// One item's `///` docs, as [`doc_blocks`] reads them.
struct DocBlock {
    /// The doc lines, each with its 1-based number and its text.
    lines: Vec<(usize, String)>,
    /// The first line after the block that is not blank, a comment or an
    /// attribute, trimmed: the documented item's. Empty at the end of the file.
    item: String,
    /// Whether the block is inside a `#[cfg(test)]` module.
    in_test: bool,
    /// Whether the innermost `impl` block around the block is a trait impl,
    /// `impl … for … {`.
    in_trait_impl: bool,
}

/// The text of a `///` line, at any indentation, without the `///` and the
/// one space after it; `None` for any other line, `////` included.
fn doc_text(line: &str) -> Option<String> {
    let rest = line
        .trim_start()
        .strip_prefix("///")
        .filter(|rest| !rest.starts_with('/'))?;
    Some(rest.strip_prefix(' ').unwrap_or(rest).to_owned())
}

/// Whether `line` starts an outer attribute, `#[…]`.
fn is_attribute(line: &str) -> bool {
    line.trim_start().starts_with("#[")
}

/// The index of the line after the attribute that starts at `lines[start]`:
/// the attribute ends on the line where its brackets balance.
fn attribute_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0_i64;
    for (i, line) in lines.iter().enumerate().skip(start) {
        for c in line.chars() {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
        }
        if depth <= 0 {
            return i + 1;
        }
    }
    lines.len()
}

/// The `#[cfg(test)]` modules of `lines`, as index ranges: from the
/// `#[cfg(test)]` line to the `}` at the indentation of the `mod … {` line
/// after it (the sources are rustfmt-formatted).
fn test_modules(lines: &[&str]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != "#[cfg(test)]" {
            continue;
        }
        let mut header = i + 1;
        while header < lines.len() && is_attribute(lines[header]) {
            header = attribute_end(lines, header);
        }
        let Some(text) = lines.get(header) else {
            continue;
        };
        let trimmed = text.trim();
        if !(trimmed.ends_with('{') && trimmed.split_whitespace().any(|word| word == "mod")) {
            continue;
        }
        let close = format!("{}}}", &text[..text.len() - text.trim_start().len()]);
        let end = lines[header + 1..]
            .iter()
            .position(|line| *line == close)
            .map_or(lines.len(), |k| header + 1 + k);
        ranges.push((i, end));
    }
    ranges
}

/// The `impl` blocks of `lines`, as index ranges, each with whether it is a
/// trait impl: from the header line, `impl…` at indentation N, to the first
/// line after it that is exactly N spaces and `}` (the sources are
/// rustfmt-formatted). A header with ` for ` in it is a trait impl's; an
/// `impl … {}` on one line holds nothing.
fn impl_blocks(lines: &[&str]) -> Vec<(usize, usize, bool)> {
    let mut ranges = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !(trimmed.starts_with("impl ") || trimmed.starts_with("impl<"))
            || trimmed.ends_with("{}")
            || trimmed.ends_with(';')
        {
            continue;
        }
        let close = format!("{}}}", &line[..line.len() - line.trim_start().len()]);
        let end = lines[i + 1..]
            .iter()
            .position(|line| *line == close)
            .map_or(lines.len(), |k| i + 1 + k);
        ranges.push((i, end, trimmed.contains(" for ")));
    }
    ranges
}

/// The `///` blocks of a Rust source. A block is a run of `///` lines, at any
/// indentation, and the attribute lines between them (`#[doc(alias = …)]`):
/// it ends at the first line that is neither. A bare `///` is a blank line;
/// `////` is a plain comment; `//!` and `#[doc = …]` are not read.
fn doc_blocks(source: &str) -> Vec<DocBlock> {
    let lines: Vec<&str> = source.lines().collect();
    let tests = test_modules(&lines);
    let impls = impl_blocks(&lines);
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if doc_text(lines[i]).is_none() {
            i += 1;
            continue;
        }
        let start = i;
        let mut block = Vec::new();
        while i < lines.len() {
            if let Some(text) = doc_text(lines[i]) {
                block.push((i + 1, text));
                i += 1;
            } else if is_attribute(lines[i]) {
                i = attribute_end(&lines, i);
            } else {
                break;
            }
        }
        let mut next = i;
        while next < lines.len() {
            let trimmed = lines[next].trim();
            if is_attribute(trimmed) {
                next = attribute_end(&lines, next);
            } else if trimmed.is_empty() || trimmed.starts_with("//") {
                next += 1;
            } else {
                break;
            }
        }
        blocks.push(DocBlock {
            lines: block,
            item: lines.get(next).map_or("", |line| line.trim()).to_owned(),
            in_test: within(&tests, start),
            in_trait_impl: in_trait_impl(&impls, start),
        });
    }
    blocks
}

/// Whether the line at `index` is strictly inside one of `ranges`, the index
/// ranges [`test_modules`] or [`macro_bodies`] gives.
fn within(ranges: &[(usize, usize)], index: usize) -> bool {
    ranges.iter().any(|(from, to)| index > *from && index < *to)
}

/// Whether the innermost of the `impl` blocks `impls` around the line at
/// `index` is a trait impl.
fn in_trait_impl(impls: &[(usize, usize, bool)], index: usize) -> bool {
    impls
        .iter()
        .filter(|(from, to, _)| index > *from && index < *to)
        .max_by_key(|(from, _, _)| *from)
        .is_some_and(|(_, _, is_trait)| *is_trait)
}

/// The lines of every `///` block of a Rust source, public or not.
fn outer_doc_blocks(source: &str) -> Vec<Vec<(usize, String)>> {
    doc_blocks(source)
        .into_iter()
        .map(|block| block.lines)
        .collect()
}

/// Whether the item line `item` is clearly not public: restricted
/// (`pub(crate)`, `pub(super)`, `pub(in …)`) or an item keyword without
/// `pub`. Enum variants, fields and `impl` blocks count; the parent's
/// visibility is not resolved. The items of trait impls are left to
/// [`counts`].
fn is_non_public_item(item: &str) -> bool {
    const RESTRICTED: [&str; 3] = ["pub(crate)", "pub(super)", "pub(in"];
    const PRIVATE: [&str; 11] = [
        "fn ",
        "const fn ",
        "unsafe fn ",
        "struct ",
        "enum ",
        "trait ",
        "type ",
        "const ",
        "static ",
        "mod ",
        "macro_rules!",
    ];
    RESTRICTED
        .iter()
        .chain(PRIVATE.iter())
        .any(|prefix| item.starts_with(prefix))
}

/// Whether LIB-DOC-012 checks `block`: outside `#[cfg(test)]` modules, the
/// docs of a `fn`, `type` or `const` of a trait impl, which rustdoc shows,
/// and of any item [`is_non_public_item`] does not rule out.
fn counts(block: &DocBlock) -> bool {
    const TRAIT_IMPL_ITEMS: [&str; 3] = ["fn ", "type ", "const "];
    if block.in_test {
        return false;
    }
    if block.in_trait_impl
        && TRAIT_IMPL_ITEMS
            .iter()
            .any(|prefix| block.item.starts_with(prefix))
    {
        return true;
    }
    !is_non_public_item(&block.item)
}

/// The lines of the `///` blocks of a Rust source that LIB-DOC-012 checks:
/// those of public items and of the items of trait impls, outside
/// `#[cfg(test)]` modules, per [`counts`].
fn public_doc_blocks(source: &str) -> Vec<Vec<(usize, String)>> {
    doc_blocks(source)
        .into_iter()
        .filter(counts)
        .map(|block| block.lines)
        .collect()
}

/// Controls of [`public_doc_blocks`]: which items' docs count.
fn check_public_item_controls() {
    let source = "\
/// Crate-private.
pub(crate) fn a() {}
/// Private.
fn b() {}
/// Public.
pub fn c() {}
/// A public enum.
pub enum E {
    /// A variant.
    V,
    /// A variant with fields.
    W { x: u8 },
}
/// Restricted to the parent, behind an attribute and a comment.
#[cfg_attr(
    feature = \"serde\",
    derive(Debug)
)]
// A plain comment.
pub(super) struct S;
#[cfg(test)]
mod tests {
    /// A test helper, public within its module.
    pub fn h() {}
}
/// After the test module.
pub fn d() {}
impl fmt::Display for E {
    /// Writes it.
    fn fmt(..) {}
}
impl S {
    /// A private method of an inherent impl.
    fn p() {}
    /// A public method of an inherent impl.
    pub fn q() {}
}
/// Private, behind a blank line and an attribute.

#[inline]
fn r() {}
impl fmt::Debug for S {
    fn fmt(..) {
        impl T {
            /// A private `fn` of an inherent impl inside a trait impl's `fn`.
            fn n() {}
        }
    }
}
";
    let counted: Vec<usize> = public_doc_blocks(source)
        .iter()
        .filter_map(|block| block.first().map(|(line, _)| *line))
        .collect();
    for (line, what, counts) in [
        (1, "a `pub(crate) fn`", false),
        (3, "a private `fn`", false),
        (5, "a `pub fn`", true),
        (7, "a `pub enum`", true),
        (9, "a unit enum variant", true),
        (11, "a struct enum variant", true),
        (
            14,
            "a `pub(super)` item behind an attribute and a comment",
            false,
        ),
        (23, "a block inside `#[cfg(test)] mod tests { … }`", false),
        (26, "a `pub fn` after the test module", true),
        (29, "a `fn` of a trait impl, `impl … for … {`", true),
        (33, "a private `fn` of an inherent impl", false),
        (35, "a `pub fn` of an inherent impl", true),
        (
            38,
            "a private `fn` behind a blank line and an attribute",
            false,
        ),
        (
            45,
            "a private `fn` of an inherent impl nested in a trait impl's `fn` (the innermost \
             `impl` decides)",
            false,
        ),
    ] {
        assert_eq!(
            counted.contains(&line),
            counts,
            "LIB-DOC-012: the docs of {what} (line {line}) must {}be checked; checked: {counted:?}",
            if counts { "" } else { "not " }
        );
    }
}

/// Controls of [`doc_blocks`]: an attribute between `///` lines does not end
/// the block, so the item has one block and one summary.
fn check_doc_attribute_controls() {
    let source = "\
/// The summary.
#[doc(alias = \"x\")]
///
/// One,
/// two,
/// three.
#[must_use]
pub fn f() {}
";
    let blocks = public_doc_blocks(source);
    assert_eq!(
        blocks.iter().map(Vec::len).collect::<Vec<_>>(),
        [5],
        "LIB-DOC-012: a `#[doc(alias = \"x\")]` between two `///` lines gives one block of \
         five doc lines; found {blocks:?}"
    );
    assert_eq!(
        blocks
            .iter()
            .filter_map(|block| summary(block))
            .collect::<Vec<_>>(),
        [(1, 1)],
        "LIB-DOC-012: the joined block has one summary, its first paragraph"
    );
    assert_eq!(
        long_summary_problems("m.rs", source),
        Vec::<String>::new(),
        "LIB-DOC-012: the paragraph after the attribute is not a second summary"
    );
}

/// The summary of an item's doc block: its first paragraph, if the block
/// opens with prose, as the paragraph's first line number and its display
/// lines. A block that opens with a heading, a list, a table or code has none.
fn summary(block: &[(usize, String)]) -> Option<(usize, usize)> {
    let texts: Vec<String> = block.iter().map(|(_, text)| text.clone()).collect();
    let kinds = classify(&texts);
    let start = kinds.iter().position(|kind| *kind != LineKind::Blank)?;
    if kinds[start] != LineKind::Prose {
        return None;
    }
    let total = block[start..]
        .iter()
        .zip(&kinds[start..])
        .take_while(|(_, kind)| **kind == LineKind::Prose)
        .map(|((_, text), _)| display_lines(text))
        .sum();
    Some((block[start].0, total))
}

/// The long paragraphs and list items of the public `///` blocks of
/// `source`, the file `rel`, as `rel:line (N lines[, list item])` problems.
fn long_item_doc_problems(rel: &str, source: &str) -> Vec<String> {
    public_doc_blocks(source)
        .iter()
        .flat_map(|block| long_block_problems(rel, block))
        .collect()
}

/// The summaries over [`MAX_SUMMARY_LINES`] of the public `///` blocks of
/// `source`, the file `rel`, as `rel:line (N lines, summary)` problems.
fn long_summary_problems(rel: &str, source: &str) -> Vec<String> {
    public_doc_blocks(source)
        .iter()
        .filter_map(|block| summary(block))
        .filter(|(_, length)| *length > MAX_SUMMARY_LINES)
        .map(|(line, length)| format!("{rel}:{line} ({length} lines, summary)"))
        .collect()
}

/// The files of the `modules` of `crates/sacm/src` that the row `row`
/// checks, each `<module>.rs` and every `.rs` file under `<module>/`, each
/// with its path from the repository root and its text, in a stable order.
fn item_doc_sources(row: &str, modules: &[&str]) -> Vec<(String, String)> {
    let src = repository_root().join("crates/sacm/src");
    let mut files = Vec::new();
    for module in modules {
        let file = src.join(format!("{module}.rs"));
        assert!(
            file.is_file(),
            "{row}: {} must exist",
            repository_relative(&file)
        );
        files.push(file);
        let dir = src.join(module);
        if dir.is_dir() {
            rust_files(&dir, &mut files);
        }
    }
    files
        .iter()
        .map(|path| {
            let text =
                fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (repository_relative(path), text)
        })
        .collect()
}

#[test]
fn lib_doc_012_the_item_doc_reader_splits_blocks_and_finds_summaries() {
    // Two items separated by code are two blocks.
    let two_items = "\
/// The first item.
pub fn a() {}
/// The second item.
///
/// Its details.
pub fn b() {}
//! Not an item's docs.
//// Not docs either.
";
    let blocks = outer_doc_blocks(two_items);
    assert_eq!(
        blocks,
        [
            vec![(1, "The first item.".to_owned())],
            vec![
                (3, "The second item.".to_owned()),
                (4, String::new()),
                (5, "Its details.".to_owned()),
            ],
        ],
        "LIB-DOC-012: two items separated by code are two blocks, read without the `/// ` \
         prefix, a bare `///` blank; `//!` and `////` lines are not item docs"
    );
    let split =
        "/// One,\n/// two,\n/// three.\npub struct S;\n/// Four,\n/// five.\npub struct T;\n";
    assert_eq!(
        long_item_doc_problems("m.rs", split),
        Vec::<String>::new(),
        "LIB-DOC-012: the lines of two blocks are not counted together"
    );

    // An indented `///` (an impl method) is read, at its source line.
    let method = "\
impl S {
    /// One,
    /// two,
    /// three,
    /// four,
    /// five.
    pub fn f(&self) {}
}
";
    assert_eq!(
        long_item_doc_problems("m.rs", method),
        ["m.rs:2 (5 lines)"],
        "LIB-DOC-012: an indented `///` block is read, and a long paragraph in it is reported \
         at its source line"
    );
    assert_eq!(
        outer_doc_blocks("    ///   - nested\n")
            .first()
            .and_then(|b| b.first()),
        Some(&(1, "  - nested".to_owned())),
        "LIB-DOC-012: the indentation after the prefix's space is kept"
    );

    // A list item over four lines is reported as a list item.
    let item = "/// The item.\n///\n/// - one,\n///   two,\n///   three,\n///   four,\n///   five.\npub fn f() {}\n";
    assert_eq!(
        long_item_doc_problems("m.rs", item),
        ["m.rs:3 (5 lines, list item)"],
        "LIB-DOC-012: a long list item is reported as `file:line (N lines, list item)`"
    );

    // A 2-line summary followed by a long list item reports only the list item.
    let summary_then_item = "\
/// One,
/// two.
///
/// - one,
///   two,
///   three,
///   four,
///   five.
pub fn f() {}
";
    assert_eq!(
        long_summary_problems("m.rs", summary_then_item),
        Vec::<String>::new(),
        "LIB-DOC-012: a summary of two display lines is within the limit"
    );
    assert_eq!(
        long_item_doc_problems("m.rs", summary_then_item),
        ["m.rs:4 (5 lines, list item)"],
        "LIB-DOC-012: after a two-line summary only the long list item is reported"
    );
    let summary_then_list = "/// One,\n/// two.\n/// - three,\n/// - four.\npub fn f() {}\n";
    assert_eq!(
        long_summary_problems("m.rs", summary_then_list),
        Vec::<String>::new(),
        "LIB-DOC-012: a list right after the summary is not part of it"
    );
}

/// The four-line rule over the public `///` docs of `modules`, for the row
/// `row`: more than 100 public blocks are found, and no prose paragraph or
/// list item in them runs over [`MAX_LINES`].
fn assert_no_long_item_docs(row: &str, modules: &[&str]) {
    let sources = item_doc_sources(row, modules);
    let blocks: usize = sources
        .iter()
        .map(|(_, text)| public_doc_blocks(text).len())
        .sum();
    assert!(
        blocks > 100,
        "{row}: the public item docs must be found in the `///` blocks of the \
         {modules:?} modules; found {blocks} blocks"
    );
    let problems: Vec<String> = sources
        .iter()
        .flat_map(|(rel, text)| long_item_doc_problems(rel, text))
        .collect();
    assert!(
        problems.is_empty(),
        "{row}: no prose paragraph or list item in the `///` docs of the \
         {modules:?} modules may run over {MAX_LINES} display lines of \
         {DISPLAY_WIDTH} characters (docs/style.md); found {}: {problems:#?}",
        problems.len()
    );
}

/// The two-line summary rule over the public `///` docs of `modules`, for
/// the row `row`: more than 100 summaries are found, and none runs over
/// [`MAX_SUMMARY_LINES`].
fn assert_no_long_summaries(row: &str, modules: &[&str]) {
    let sources = item_doc_sources(row, modules);
    let summaries: usize = sources
        .iter()
        .map(|(_, text)| {
            public_doc_blocks(text)
                .iter()
                .filter(|block| summary(block).is_some())
                .count()
        })
        .sum();
    assert!(
        summaries > 100,
        "{row}: the item summaries must be found in the `///` blocks of the \
         {modules:?} modules; found {summaries}"
    );
    let problems: Vec<String> = sources
        .iter()
        .flat_map(|(rel, text)| long_summary_problems(rel, text))
        .collect();
    assert!(
        problems.is_empty(),
        "{row}: no item summary (the first paragraph of an item's `///` docs) in the \
         {modules:?} modules may run over {MAX_SUMMARY_LINES} display lines of \
         {DISPLAY_WIDTH} characters (docs/style.md); found {}: {problems:#?}",
        problems.len()
    );
}

#[test]
fn lib_doc_012_no_paragraph_or_list_item_in_the_item_docs_runs_over_four_lines() {
    // Controls: only the docs of public items, outside test modules, count.
    check_public_item_controls();

    assert_no_long_item_docs("LIB-DOC-012", &ITEM_DOC_MODULES);
}

#[test]
fn lib_doc_012_no_item_summary_runs_over_two_lines() {
    // Controls: a 3-line summary fails, counted in display lines from its
    // first line.
    let three = "/// One,\n/// two,\n/// three.\n///\n/// Details.\npub fn f() {}\n";
    assert_eq!(
        long_summary_problems("m.rs", three),
        ["m.rs:1 (3 lines, summary)"],
        "LIB-DOC-012: a summary of three display lines is reported as `file:line (N lines, summary)`"
    );
    let wide = format!("/// {}\npub fn f() {{}}\n", "x".repeat(201));
    assert_eq!(
        long_summary_problems("m.rs", &wide),
        ["m.rs:1 (3 lines, summary)"],
        "LIB-DOC-012: a summary line of 201 characters counts as three display lines"
    );
    let indented = "    ///\n    /// One,\n    /// two,\n    /// three.\n    pub fn f() {}\n";
    assert_eq!(
        long_summary_problems("m.rs", indented),
        ["m.rs:2 (3 lines, summary)"],
        "LIB-DOC-012: the summary is the first paragraph after leading blank lines, reported \
         at its first line"
    );

    // Controls: a block that opens with a heading, a list or code has no
    // summary.
    for (opening, block) in [
        (
            "a heading",
            "/// # Examples\n///\n/// One,\n/// two,\n/// three.\npub fn f() {}\n",
        ),
        (
            "a list",
            "/// - One,\n///   two,\n///   three.\npub fn f() {}\n",
        ),
        (
            "code",
            "/// ```rust,ignore\n/// let x = 1;\n/// ```\n/// One,\n/// two,\n/// three.\npub fn f() {}\n",
        ),
    ] {
        assert_eq!(
            outer_doc_blocks(block).first().and_then(|b| summary(b)),
            None,
            "LIB-DOC-012: a block that opens with {opening} has no summary"
        );
        assert_eq!(
            long_summary_problems("m.rs", block),
            Vec::<String>::new(),
            "LIB-DOC-012: a block that opens with {opening} is not a summary failure"
        );
    }

    // Controls: an attribute between `///` lines does not split a block.
    check_doc_attribute_controls();

    assert_no_long_summaries("LIB-DOC-012", &ITEM_DOC_MODULES);
}

// ---------------------------------------------------------------------------
// LIB-DOC-014 and LIB-DOC-015: item docs of edit and xmi
// ---------------------------------------------------------------------------

/// The module whose `///` docs LIB-DOC-014 checks, as LIB-DOC-012 checks its
/// modules: `edit.rs` and every `.rs` file under `edit/`.
const EDIT_MODULES: [&str; 1] = ["edit"];

/// The module whose `///` docs LIB-DOC-015 checks, as LIB-DOC-012 checks its
/// modules: `xmi.rs` and every `.rs` file under `xmi/`.
const XMI_MODULES: [&str; 1] = ["xmi"];

/// Whether `sources`, as [`item_doc_sources`] gives them, hold the file
/// `crates/sacm/src/<module>.rs` and a file under `crates/sacm/src/<module>/`.
fn covers_module_and_directory(sources: &[(String, String)], module: &str) -> bool {
    let file = format!("crates/sacm/src/{module}.rs");
    let dir = format!("crates/sacm/src/{module}/");
    sources.iter().any(|(rel, _)| *rel == file)
        && sources.iter().any(|(rel, _)| rel.starts_with(&dir))
}

#[test]
fn lib_doc_014_no_paragraph_or_list_item_in_the_edit_item_docs_runs_over_four_lines() {
    // Control: the module list reaches edit.rs and the files under edit/.
    assert!(
        covers_module_and_directory(&item_doc_sources("LIB-DOC-014", &EDIT_MODULES), "edit"),
        "LIB-DOC-014: crates/sacm/src/edit.rs and the files under crates/sacm/src/edit/ must \
         be checked"
    );
    assert_no_long_item_docs("LIB-DOC-014", &EDIT_MODULES);
}

#[test]
fn lib_doc_014_no_edit_item_summary_runs_over_two_lines() {
    assert_no_long_summaries("LIB-DOC-014", &EDIT_MODULES);
}

#[test]
fn lib_doc_015_no_paragraph_or_list_item_in_the_xmi_item_docs_runs_over_four_lines() {
    // Control: the module list reaches xmi.rs and the files under xmi/.
    assert!(
        covers_module_and_directory(&item_doc_sources("LIB-DOC-015", &XMI_MODULES), "xmi"),
        "LIB-DOC-015: crates/sacm/src/xmi.rs and the files under crates/sacm/src/xmi/ must \
         be checked"
    );
    assert_no_long_item_docs("LIB-DOC-015", &XMI_MODULES);
}

#[test]
fn lib_doc_015_no_xmi_item_summary_runs_over_two_lines() {
    assert_no_long_summaries("LIB-DOC-015", &XMI_MODULES);
}

// ---------------------------------------------------------------------------
// LIB-DOC-002: a runnable example on every public type and fallible function
// ---------------------------------------------------------------------------

/// One item of a Rust source, as [`source_items`] reads it.
struct SourceItem {
    /// The 1-based number of the item's first line.
    line: usize,
    /// The item's lines from its first up to its `{` or `;` (outside
    /// parentheses and brackets), joined by spaces.
    signature: String,
    /// The item's `///` docs, each line with its number and its text.
    docs: Vec<(usize, String)>,
    /// Whether one of the item's own attributes gates it on the
    /// `test-support` feature: `#[cfg(feature = "test-support")]`, or the
    /// `#[cfg_attr(docsrs, doc(cfg(feature = "test-support")))]` that marks
    /// an item public only under it.
    test_support: bool,
    /// Whether the public filter of LIB-DOC-012, [`counts`], counts the
    /// item, and it is outside every `macro_rules!` body.
    public: bool,
    /// The header of the innermost `impl` block around the item, trimmed and
    /// without its `{`; empty outside one.
    owner: String,
}

/// The `macro_rules!` bodies of `lines`, as index ranges: from the
/// `macro_rules! … {` line to the `}` at its indentation (the sources are
/// rustfmt-formatted).
fn macro_bodies(lines: &[&str]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !(trimmed.starts_with("macro_rules!") && trimmed.ends_with('{')) {
            continue;
        }
        let close = format!("{}}}", &line[..line.len() - line.trim_start().len()]);
        let end = lines[i + 1..]
            .iter()
            .position(|line| *line == close)
            .map_or(lines.len(), |k| i + 1 + k);
        ranges.push((i, end));
    }
    ranges
}

/// The signature of the item that starts at `lines[start]`: its text up to
/// its first `{` or `;` outside parentheses and brackets, its lines joined by
/// spaces.
fn signature(lines: &[&str], start: usize) -> String {
    let mut text = String::new();
    let mut depth = 0_i64;
    for line in &lines[start..] {
        for c in line.trim().chars() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '{' | ';' if depth <= 0 => return text.trim().to_owned(),
                _ => {}
            }
            text.push(c);
        }
        text.push(' ');
    }
    text.trim().to_owned()
}

/// The items of a Rust source, each with the `///` docs and the attributes
/// before it. An item's header is the run of `///` lines, attributes, blank
/// lines and comments before its first line; the item is the first line after
/// it that is none of these.
fn source_items(source: &str) -> Vec<SourceItem> {
    let lines: Vec<&str> = source.lines().collect();
    let tests = test_modules(&lines);
    let impls = impl_blocks(&lines);
    let macros = macro_bodies(&lines);
    let mut items = Vec::new();
    let mut docs = Vec::new();
    let mut test_support = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if let Some(text) = doc_text(line) {
            docs.push((i + 1, text));
            i += 1;
            continue;
        }
        if is_attribute(line) {
            let end = attribute_end(&lines, i);
            test_support |= lines[i..end]
                .join(" ")
                .contains("cfg(feature = \"test-support\")");
            i = end;
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            i += 1;
            continue;
        }
        let block = DocBlock {
            lines: std::mem::take(&mut docs),
            item: trimmed.to_owned(),
            in_test: within(&tests, i),
            in_trait_impl: in_trait_impl(&impls, i),
        };
        let owner = impls
            .iter()
            .filter(|(from, to, _)| i > *from && i < *to)
            .max_by_key(|(from, _, _)| *from)
            .map_or(String::new(), |(from, _, _)| {
                lines[*from].trim().trim_end_matches('{').trim().to_owned()
            });
        items.push(SourceItem {
            line: i + 1,
            signature: signature(&lines, i),
            public: counts(&block) && !within(&macros, i),
            docs: block.lines,
            test_support: std::mem::take(&mut test_support),
            owner,
        });
        i += 1;
    }
    items
}

/// Whether the info string of a fence, the text after its backticks or
/// tildes, makes it a doctest rustdoc runs: empty, or only the tokens
/// `rust`, `should_panic`, `test_harness`, `standalone_crate` and
/// `edition…`. `ignore`, `no_run`, `compile_fail`, another language and any
/// unknown token make it not runnable.
fn is_runnable_info(info: &str) -> bool {
    info.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|token| !token.is_empty())
        .all(|token| {
            matches!(
                token,
                "rust" | "should_panic" | "test_harness" | "standalone_crate"
            ) || token.starts_with("edition")
        })
}

/// Whether the docs `docs` hold an `# Examples` heading followed, in its
/// section (up to the next level-1 heading), by a runnable code fence. A
/// heading inside a code fence is code.
fn has_runnable_example(docs: &[(usize, String)]) -> bool {
    let mut open: Option<(char, usize)> = None;
    let mut in_examples = false;
    for (_, text) in docs {
        let trimmed = text.trim();
        if let Some(fence_open) = open {
            if closes(trimmed, fence_open) {
                open = None;
            }
            continue;
        }
        if let Some(opened) = fence(trimmed) {
            open = Some(opened);
            if in_examples && is_runnable_info(trimmed.trim_start_matches(opened.0)) {
                return true;
            }
            continue;
        }
        if is_heading(trimmed) && trimmed.chars().take_while(|c| *c == '#').count() == 1 {
            in_examples = trimmed == "# Examples";
        }
    }
    false
}

/// Whether the item line `item` declares a public type: `pub struct`,
/// `pub enum` or `pub trait`.
fn is_public_type(item: &str) -> bool {
    ["pub struct ", "pub enum ", "pub trait "]
        .iter()
        .any(|prefix| item.starts_with(prefix))
}

/// Whether the item line `item` declares a `pub fn` (`pub const fn` too).
fn is_public_fn(item: &str) -> bool {
    ["pub fn ", "pub const fn "]
        .iter()
        .any(|prefix| item.starts_with(prefix))
}

/// The return type of the function signature `signature`: the text after
/// its `->` outside parentheses and angle brackets, up to a `where`; `None`
/// without one.
fn return_type(signature: &str) -> Option<&str> {
    let bytes = signature.as_bytes();
    let mut parens = 0_i64;
    let mut angles = 0_i64;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'-' if bytes.get(i + 1) == Some(&b'>') => {
                if parens == 0 && angles == 0 {
                    let rest = &signature[i + 2..];
                    let end = rest.find(" where ").unwrap_or(rest.len());
                    return Some(rest[..end].trim());
                }
                i += 2;
                continue;
            }
            b'(' | b'[' => parens += 1,
            b')' | b']' => parens -= 1,
            b'<' => angles += 1,
            b'>' => angles -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Whether the function signature `signature` returns `Result<…>`, by any
/// path (`io::Result<…>` too); not an `Option<Result<…>>` or an iterator of
/// results.
fn returns_result(signature: &str) -> bool {
    return_type(signature).is_some_and(|ret| {
        ret.find('<')
            .is_some_and(|open| ret[..open].trim().rsplit("::").next() == Some("Result"))
    })
}

/// A short name of `item` for a problem: its signature up to its first `(`,
/// `<` or `{`, with its `impl` block's header if it has one.
fn item_label(item: &SourceItem) -> String {
    let head = item
        .signature
        .split(['(', '<', '{'])
        .next()
        .unwrap_or_default()
        .trim();
    if item.owner.is_empty() {
        head.to_owned()
    } else {
        format!("{head} (in `{}`)", item.owner)
    }
}

/// The public types of `source`, the file `rel`, without a runnable
/// example, as `rel:line label` problems. Test-support items are exempt:
/// they are outside the stable API (ADR 0045 D7).
fn type_example_problems(rel: &str, source: &str) -> Vec<String> {
    source_items(source)
        .iter()
        .filter(|item| item.public && !item.test_support && is_public_type(&item.signature))
        .filter(|item| !has_runnable_example(&item.docs))
        .map(|item| format!("{rel}:{} {}", item.line, item_label(item)))
        .collect()
}

/// The fallible public functions of `source`, the file `rel`, as
/// [`source_items`] reads them: each `pub fn` the public filter counts,
/// outside test-support (ADR 0045 D7), whose signature returns `Result<…>`.
fn fallible_functions(source: &str) -> Vec<SourceItem> {
    source_items(source)
        .into_iter()
        .filter(|item| {
            item.public
                && !item.test_support
                && is_public_fn(&item.signature)
                && returns_result(&item.signature)
        })
        .collect()
}

/// The fallible public functions of `source`, the file `rel`, without a
/// runnable example, as `rel:line label` problems.
fn fallible_example_problems(rel: &str, source: &str) -> Vec<String> {
    fallible_functions(source)
        .iter()
        .filter(|item| !has_runnable_example(&item.docs))
        .map(|item| format!("{rel}:{} {}", item.line, item_label(item)))
        .collect()
}

/// Every `.rs` file of `crates/sacm/src`, with its path from the repository
/// root and its text, in a stable order.
fn library_sources() -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_files(&repository_root().join("crates/sacm/src"), &mut files);
    files
        .iter()
        .map(|path| {
            let text =
                fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (repository_relative(path), text)
        })
        .collect()
}

#[test]
fn lib_doc_002_the_type_example_rule_needs_a_runnable_examples_section() {
    let runnable = "\
/// A type.
///
/// # Examples
///
/// ```
/// let x = 1;
/// ```
pub struct A;
";
    assert_eq!(
        type_example_problems("m.rs", runnable),
        Vec::<String>::new(),
        "LIB-DOC-002: a type with an `# Examples` section and a plain fence has a runnable example"
    );
    for (what, source) in [
        ("without docs", "pub struct A;\n"),
        (
            "without an `# Examples` section",
            "/// A type.\npub struct A;\n",
        ),
        (
            "with a `rust,ignore` example",
            "/// A type.\n///\n/// # Examples\n///\n/// ```rust,ignore\n/// let x = 1;\n/// ```\npub struct A;\n",
        ),
        (
            "with a `no_run` example",
            "/// A type.\n///\n/// # Examples\n///\n/// ```no_run\n/// let x = 1;\n/// ```\npub struct A;\n",
        ),
        (
            "with a `text` fence as its example",
            "/// A type.\n///\n/// # Examples\n///\n/// ```text\n/// x\n/// ```\npub struct A;\n",
        ),
        (
            "with its only fence under another heading",
            "/// A type.\n///\n/// # Examples\n///\n/// See below.\n///\n/// # Notes\n///\n/// ```\n/// let x = 1;\n/// ```\npub struct A;\n",
        ),
        (
            "with `# Examples` only inside a code fence",
            "/// A type.\n///\n/// ```\n/// # Examples\n/// ```\n///\n/// ```\n/// let x = 1;\n/// ```\npub struct A;\n",
        ),
    ] {
        assert_eq!(
            type_example_problems("m.rs", source),
            [format!("m.rs:{} pub struct A", source.lines().count())],
            "LIB-DOC-002: a type {what} has no runnable example and must be reported"
        );
    }
    for (what, item) in [
        ("a `pub enum`", "pub enum E {"),
        ("a `pub trait`", "pub trait T {"),
    ] {
        assert_eq!(
            type_example_problems("m.rs", &format!("/// A type.\n{item}\n}}\n")).len(),
            1,
            "LIB-DOC-002: {what} without an example must be reported"
        );
    }
    let deeper = "/// A type.\n///\n/// # Examples\n///\n/// ## Reading\n///\n/// ```should_panic\n/// panic!();\n/// ```\npub struct A;\n";
    assert_eq!(
        type_example_problems("m.rs", deeper),
        Vec::<String>::new(),
        "LIB-DOC-002: a `should_panic` fence under a deeper heading of `# Examples` runs"
    );
}

#[test]
fn lib_doc_002_the_type_example_rule_skips_test_support_private_test_and_macro_items() {
    let source = "\
/// Behind the feature.
#[cfg(feature = \"test-support\")]
pub struct Gated;
// Public only under the feature, marked for docs.rs.
/// Why a seam refused.
#[derive(Debug)]
#[cfg_attr(docsrs, doc(cfg(feature = \"test-support\")))]
pub enum SeamError {}
/// Crate-private.
pub(crate) struct Private;
#[cfg(test)]
mod tests {
    pub struct Helper;
}
macro_rules! operation {
    ($name:ident) => {
        pub struct $name;
    };
}
/// Not exempt: the feature is negated.
#[cfg(not(feature = \"test-support\"))]
pub struct Ungated;
";
    assert_eq!(
        type_example_problems("m.rs", source),
        ["m.rs:22 pub struct Ungated"],
        "LIB-DOC-002: test-support types (ADR 0045 D7), crate-private types, types in \
         `#[cfg(test)]` modules and `macro_rules!` bodies are not checked; a type gated on \
         `not(feature = \"test-support\")` is"
    );
}

#[test]
fn lib_doc_002_the_fallible_function_rule_finds_result_returning_functions() {
    let source = "\
/// Fails.
pub fn f() -> Result<(), E> {}
/// Fails, over several lines.
pub fn apply(
    document: &mut Document,
    operation: impl Into<Operation>,
) -> Result<Mutation, EditError> {
}
/// By another path.
pub fn g(x: [u8; 4]) -> io::Result<()>;
/// With a closure bound and a where clause.
pub fn h<F: Fn(u8) -> bool>(f: F) -> Result<u8, E>
where
    F: Copy,
{
}
impl<'d> Batch<'d> {
    /// A method.
    pub fn apply(&mut self, operation: impl Into<Operation>) -> Result<Mutation, BatchError> {
    }
}
/// A const function.
pub const fn k() -> Result<u8, E> {}
";
    let found: Vec<usize> = fallible_functions(source)
        .iter()
        .map(|item| item.line)
        .collect();
    assert_eq!(
        found,
        [2, 4, 10, 12, 19, 23],
        "LIB-DOC-002: `pub fn f() -> Result<(), E>`, a multi-line signature returning `Result`, \
         `io::Result`, a signature with a `Fn() -> bool` bound and a where clause, a method \
         and a `pub const fn` are fallible"
    );
    assert_eq!(
        fallible_example_problems("m.rs", source),
        [
            "m.rs:2 pub fn f",
            "m.rs:4 pub fn apply",
            "m.rs:10 pub fn g",
            "m.rs:12 pub fn h",
            "m.rs:19 pub fn apply (in `impl<'d> Batch<'d>`)",
            "m.rs:23 pub const fn k",
        ],
        "LIB-DOC-002: a fallible function without an example is reported at its first line"
    );

    let not_fallible = "\
/// Returns no result.
pub fn a() -> Option<Result<(), E>> {}
/// Returns an iterator of results.
pub fn b() -> impl Iterator<Item = Result<u8, E>> {}
/// Takes a result.
pub fn c(r: Result<u8, E>) -> u8 {}
/// Writes it.
pub fn d() -> fmt::Result {}
/// Crate-private.
pub(crate) fn e() -> Result<(), E> {}
/// Behind the feature.
#[cfg(feature = \"test-support\")]
pub fn s() -> Result<(), E> {}
impl FromStr for X {
    fn from_str(s: &str) -> Result<Self, E> {}
}
";
    assert_eq!(
        fallible_example_problems("m.rs", not_fallible),
        Vec::<String>::new(),
        "LIB-DOC-002: an `Option<Result>`, an iterator of results, a `Result` parameter, \
         `fmt::Result` (no `<`), a crate-private function, a test-support function and a trait \
         impl's `fn` are not checked"
    );

    let with_example = "\
/// Fails.
///
/// # Errors
///
/// Always.
///
/// # Examples
///
/// ```
/// # fn main() {}
/// ```
pub fn f() -> Result<(), E> {}
";
    assert_eq!(
        fallible_example_problems("m.rs", with_example),
        Vec::<String>::new(),
        "LIB-DOC-002: a fallible function with a runnable example is not reported"
    );
}

/// Asserts that more than `min` `what` are found under crates/sacm/src, and
/// that `problems` is empty.
fn assert_examples(what: &str, found: usize, min: usize, problems: &[String]) {
    assert!(
        found > min,
        "LIB-DOC-002: the {what} must be found under crates/sacm/src; found {found}"
    );
    assert!(
        problems.is_empty(),
        "LIB-DOC-002: every {what} must have an `# Examples` section with a runnable code \
         fence (not `ignore` or `no_run`); {} of {found} have none: {problems:#?}",
        problems.len()
    );
}

/// The public structs, enums and traits written out in crates/sacm/src, as
/// [`source_items`] reads them, must each have a runnable example.
///
/// The types the operation macros (`macro_rules!` bodies in `edit/`)
/// generate are not written out, so a source scan cannot see them: the
/// verifier checks those in the rendered docs. Test-support types are exempt
/// (ADR 0045 D7).
#[test]
fn lib_doc_002_every_public_type_has_a_runnable_example() {
    let sources = library_sources();
    let found: usize = sources
        .iter()
        .map(|(_, text)| {
            source_items(text)
                .iter()
                .filter(|item| item.public && !item.test_support && is_public_type(&item.signature))
                .count()
        })
        .sum();
    let problems: Vec<String> = sources
        .iter()
        .flat_map(|(rel, text)| type_example_problems(rel, text))
        .collect();
    assert_examples("public type", found, 50, &problems);
}

/// Every `pub fn` in crates/sacm/src that returns `Result<…>`, as
/// [`fallible_functions`] finds them, must have a runnable example.
/// Test-support functions are exempt (ADR 0045 D7).
#[test]
fn lib_doc_002_every_fallible_public_function_has_a_runnable_example() {
    let sources = library_sources();
    let found: usize = sources
        .iter()
        .map(|(_, text)| fallible_functions(text).len())
        .sum();
    let problems: Vec<String> = sources
        .iter()
        .flat_map(|(rel, text)| fallible_example_problems(rel, text))
        .collect();
    assert_examples("fallible public function", found, 5, &problems);
}

/// The clippy lints that require the `# Errors` and `# Panics` sections,
/// and the group that holds them.
const SECTION_LINTS: [&str; 3] = ["missing_errors_doc", "missing_panics_doc", "pedantic"];

/// Whether the level `value` of a lint in a Cargo.toml, a string or a
/// `{ level = … }` table, is `warn`, `deny` or `forbid`.
fn is_enforced(value: Option<&toml::Value>) -> bool {
    let level = match value {
        Some(toml::Value::String(level)) => Some(level.as_str()),
        Some(toml::Value::Table(table)) => table.get("level").and_then(toml::Value::as_str),
        _ => None,
    };
    matches!(level, Some("warn" | "deny" | "forbid"))
}

/// The problems of the `# Errors` and `# Panics` enforcement: the workspace
/// manifest `workspace` must set clippy `pedantic` to warn or deny; no crate
/// manifest of `manifests` may allow it or the two section lints, and each
/// must inherit the workspace lints; no attribute of `sources` may `allow`
/// or `expect` them.
fn section_lint_problems(
    workspace: &str,
    manifests: &[(String, String)],
    sources: &[(String, String)],
) -> Vec<String> {
    let mut problems = Vec::new();
    match workspace.parse::<toml::Table>() {
        Ok(table) => {
            let clippy = table
                .get("workspace")
                .and_then(|w| w.get("lints"))
                .and_then(|l| l.get("clippy"));
            if !is_enforced(clippy.and_then(|c| c.get("pedantic"))) {
                problems.push(
                    "Cargo.toml: [workspace.lints.clippy] must set `pedantic` to warn or deny"
                        .to_owned(),
                );
            }
            for lint in &SECTION_LINTS[..2] {
                if let Some(value) = clippy.and_then(|c| c.get(*lint)) {
                    if !is_enforced(Some(value)) {
                        problems.push(format!("Cargo.toml: [workspace.lints.clippy] sets {lint}"));
                    }
                }
            }
        }
        Err(e) => problems.push(format!("Cargo.toml: {e}")),
    }
    for (rel, text) in manifests {
        match text.parse::<toml::Table>() {
            Ok(table) => {
                let lints = table.get("lints");
                if lints
                    .and_then(|l| l.get("workspace"))
                    .and_then(toml::Value::as_bool)
                    != Some(true)
                {
                    problems.push(format!("{rel}: [lints] must set `workspace = true`"));
                }
                for lint in SECTION_LINTS {
                    if let Some(value) = lints
                        .and_then(|l| l.get("clippy"))
                        .and_then(|c| c.get(lint))
                    {
                        if !is_enforced(Some(value)) {
                            problems.push(format!("{rel}: [lints.clippy] sets {lint}"));
                        }
                    }
                }
            }
            Err(e) => problems.push(format!("{rel}: {e}")),
        }
    }
    for (rel, text) in sources {
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let trimmed = lines[i].trim_start();
            if !(trimmed.starts_with("#[") || trimmed.starts_with("#![")) {
                i += 1;
                continue;
            }
            let end = attribute_end(&lines, i);
            let attribute = lines[i..end].join(" ");
            let suppresses = attribute.contains("allow(") || attribute.contains("expect(");
            for lint in SECTION_LINTS {
                if suppresses && attribute.contains(&format!("clippy::{lint}")) {
                    problems.push(format!("{rel}:{} allows clippy::{lint}", i + 1));
                }
            }
            i = end.max(i + 1);
        }
    }
    problems
}

#[test]
fn lib_doc_002_the_section_lint_check_finds_an_allow() {
    let workspace = "[workspace.lints.clippy]\npedantic = { level = \"warn\", priority = -1 }\n";
    let manifest = || {
        vec![(
            "crates/a/Cargo.toml".to_owned(),
            "[lints]\nworkspace = true\n".to_owned(),
        )]
    };
    assert_eq!(
        section_lint_problems(workspace, &manifest(), &[]),
        Vec::<String>::new(),
        "LIB-DOC-002: pedantic at warn, inherited, with no allow, passes"
    );
    assert_eq!(
        section_lint_problems(
            "[workspace.lints.clippy]\npedantic = \"deny\"\n",
            &manifest(),
            &[]
        ),
        Vec::<String>::new(),
        "LIB-DOC-002: pedantic at deny passes"
    );
    for (what, workspace) in [
        (
            "without pedantic",
            "[workspace.lints.clippy]\ntodo = \"warn\"\n",
        ),
        (
            "with pedantic allowed",
            "[workspace.lints.clippy]\npedantic = \"allow\"\n",
        ),
        (
            "with missing_errors_doc allowed",
            "[workspace.lints.clippy]\npedantic = \"warn\"\nmissing_errors_doc = \"allow\"\n",
        ),
    ] {
        assert_eq!(
            section_lint_problems(workspace, &manifest(), &[]).len(),
            1,
            "LIB-DOC-002: a workspace manifest {what} must be reported"
        );
    }
    let allowing = vec![(
        "crates/a/Cargo.toml".to_owned(),
        "[lints.clippy]\nmissing_panics_doc = \"allow\"\n".to_owned(),
    )];
    assert_eq!(
        section_lint_problems(workspace, &allowing, &[]).len(),
        2,
        "LIB-DOC-002: a crate manifest that allows missing_panics_doc, and does not inherit the \
         workspace lints, must be reported twice"
    );
    let sources = vec![(
        "crates/a/src/lib.rs".to_owned(),
        "#![allow(clippy::missing_errors_doc)]\n#[expect(\n    clippy::missing_panics_doc,\n    reason = \"x\"\n)]\nfn f() {}\n#[cfg_attr(test, allow(clippy::pedantic))]\nmod m;\n#[warn(clippy::missing_errors_doc)]\nfn g() {}\n"
            .to_owned(),
    )];
    assert_eq!(
        section_lint_problems(workspace, &manifest(), &sources),
        [
            "crates/a/src/lib.rs:1 allows clippy::missing_errors_doc",
            "crates/a/src/lib.rs:2 allows clippy::missing_panics_doc",
            "crates/a/src/lib.rs:7 allows clippy::pedantic",
        ],
        "LIB-DOC-002: an inner `allow`, a multi-line `expect` and a `cfg_attr` `allow` are \
         reported; a `warn` is not"
    );
}

/// The files with extension `ext` under `dir`, recursively, in a stable order.
fn files_with_extension(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry is readable").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files_with_extension(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

#[test]
fn lib_doc_002_errors_and_panics_sections_are_enforced_by_clippy() {
    let crates = repository_root().join("crates");
    let read_all = |paths: &[PathBuf]| -> Vec<(String, String)> {
        paths
            .iter()
            .map(|path| {
                let text = fs::read_to_string(path)
                    .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
                (repository_relative(path), text)
            })
            .collect()
    };
    let mut rust = Vec::new();
    files_with_extension(&crates, "rs", &mut rust);
    let mut tomls = Vec::new();
    files_with_extension(&crates, "toml", &mut tomls);
    let manifests: Vec<(String, String)> = read_all(&tomls)
        .into_iter()
        .filter(|(rel, _)| rel.ends_with("/Cargo.toml"))
        .collect();
    assert!(
        manifests.len() >= 2 && rust.len() > 10,
        "LIB-DOC-002: the crate manifests and sources under crates/ must be found; found {} \
         manifests and {} sources",
        manifests.len(),
        rust.len()
    );
    let problems = section_lint_problems(&read("Cargo.toml"), &manifests, &read_all(&rust));
    assert!(
        problems.is_empty(),
        "LIB-DOC-002: clippy pedantic must enforce the `# Errors` and `# Panics` sections \
         (missing_errors_doc, missing_panics_doc): pedantic at warn or deny in \
         [workspace.lints.clippy], inherited by every crate, and never allowed under crates/; \
         found {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-009: no diagram in rustdoc
// ---------------------------------------------------------------------------

/// Whether `line` opens a Mermaid fence: three or more backticks or tildes,
/// then `mermaid` as the info string.
fn opens_mermaid_fence(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' || c == '~' {
            let run = chars[i..].iter().take_while(|d| **d == c).count();
            if run >= 3 {
                let info: String = chars[i + run..].iter().collect();
                if info
                    .trim_start()
                    .to_ascii_lowercase()
                    .starts_with("mermaid")
                {
                    return true;
                }
            }
            i += run;
        } else {
            i += 1;
        }
    }
    false
}

/// The diagrams in a Rust source, as `line: text` problems.
fn diagrams(source: &str) -> Vec<String> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            opens_mermaid_fence(line) || line.to_ascii_lowercase().contains("aquamarine")
        })
        .map(|(i, line)| format!("{}: {}", i + 1, line.trim()))
        .collect()
}

/// The `.rs` files under `dir`, recursively, in a stable order.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry is readable").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn lib_doc_009_rustdoc_holds_no_diagram() {
    // Controls: the check finds what it looks for.
    for line in [
        "//! ```mermaid",
        "/// ~~~ Mermaid",
        "    /// ````mermaid",
        "#[cfg_attr(doc, aquamarine::aquamarine)]",
    ] {
        assert_eq!(
            diagrams(line).len(),
            1,
            "LIB-DOC-009: the diagram check must report `{line}`"
        );
    }
    for line in [
        "//! ```text",
        "/// A merman.",
        "//! ```",
        "/// Use `mermaid` here.",
    ] {
        assert!(
            diagrams(line).is_empty(),
            "LIB-DOC-009: `{line}` is not a diagram, but was reported"
        );
    }

    let crates = repository_root().join("crates");
    let mut files = Vec::new();
    let mut dirs: Vec<PathBuf> = fs::read_dir(&crates)
        .unwrap_or_else(|e| panic!("read {}: {e}", crates.display()))
        .map(|entry| {
            entry
                .expect("a directory entry is readable")
                .path()
                .join("src")
        })
        .filter(|src| src.is_dir())
        .collect();
    dirs.sort();
    for src in &dirs {
        rust_files(src, &mut files);
    }
    assert!(
        files.len() > 10,
        "LIB-DOC-009: the crates' sources must be found under crates/*/src; found {files:?}"
    );
    let mut problems = Vec::new();
    for path in &files {
        let text =
            fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rel = path
            .strip_prefix(repository_root())
            .unwrap_or(path)
            .display()
            .to_string()
            .replace('\\', "/");
        problems.extend(diagrams(&text).into_iter().map(|p| format!("{rel}:{p}")));
    }
    assert!(
        problems.is_empty(),
        "LIB-DOC-009: rustdoc holds no diagram (no Mermaid fence, no aquamarine); found {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// Links
// ---------------------------------------------------------------------------

/// The destinations of the links in the Markdown `text`, as a renderer
/// resolves them (inline and reference links; not code spans).
fn link_destinations(text: &str) -> Vec<String> {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    Parser::new_ext(text, Options::ENABLE_TABLES)
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.into_string()),
            _ => None,
        })
        .collect()
}

/// `dest` without its `#fragment`.
fn without_fragment(dest: &str) -> &str {
    dest.split_once('#').map_or(dest, |(path, _)| path)
}

/// The repository path a relative link `dest` in the file `doc` names, or
/// `None` for a URL, an absolute path or a path that leaves the repository.
fn resolve_relative(doc: &str, dest: &str) -> Option<String> {
    let path = without_fragment(dest);
    if path.is_empty() || path.contains("://") || path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<String> = Path::new(doc)
        .parent()
        .into_iter()
        .flat_map(|p| p.components())
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    for component in Path::new(path).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// Whether `dest` is a GitHub URL of the repository file `target`, on any
/// branch or revision.
fn is_github_link_to(dest: &str, target: &str) -> bool {
    without_fragment(dest)
        .strip_prefix(GITHUB)
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(revision, path)| !revision.is_empty() && path == target)
}

/// Whether the document `doc`, of Markdown `text`, links the repository file
/// `target`: by a GitHub URL, or, if `relative` is allowed, by a relative
/// path from `doc`'s directory.
fn links_to(doc: &str, text: &str, target: &str, relative: bool) -> bool {
    link_destinations(text).iter().any(|dest| {
        is_github_link_to(dest, target)
            || (relative && resolve_relative(doc, dest).as_deref() == Some(target))
    })
}

// ---------------------------------------------------------------------------
// LIB-DOC-009: the skill links the style guide
// ---------------------------------------------------------------------------

#[test]
fn lib_doc_009_the_skill_links_the_style_guide() {
    // Controls: the link check resolves relative links from the file.
    assert!(
        links_to(SKILL, "[guide](../../../docs/style.md)", STYLE_GUIDE, true),
        "LIB-DOC-009: a relative link from the skill to docs/style.md must be found"
    );
    assert!(
        !links_to(SKILL, "[guide](docs/style.md)", STYLE_GUIDE, true),
        "LIB-DOC-009: `docs/style.md` from the skill's directory names another file"
    );
    assert!(
        !links_to(SKILL, "`docs/style.md`", STYLE_GUIDE, true),
        "LIB-DOC-009: a code span is not a link"
    );

    let skill = read(SKILL);
    assert!(
        links_to(SKILL, &skill, STYLE_GUIDE, true),
        "LIB-DOC-009: {SKILL} must link {STYLE_GUIDE}"
    );
    assert!(
        read_optional(STYLE_GUIDE).is_some(),
        "LIB-DOC-009: {STYLE_GUIDE} must exist"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-006: the entry documents link the functionality matrix
// ---------------------------------------------------------------------------

#[test]
fn lib_doc_006_the_crate_root_and_readmes_link_the_matrix() {
    // Controls: the matrix link is a GitHub URL on any revision, with or
    // without a fragment, or a relative path that resolves to the matrix.
    for (doc, text) in [
        (
            "crates/sacm/README.md",
            "[m](https://github.com/lasrod/libSACM/blob/main/docs/matrix/functionality-matrix.md)",
        ),
        (
            "crates/sacm/README.md",
            "[m]\n\n[m]: https://github.com/lasrod/libSACM/blob/v0.5.0/docs/matrix/functionality-matrix.md#m7",
        ),
        ("README.md", "[m](docs/matrix/functionality-matrix.md)"),
        (
            "crates/sacm/README.md",
            "[m](../../docs/matrix/functionality-matrix.md)",
        ),
    ] {
        assert!(
            links_to(doc, text, MATRIX, true),
            "LIB-DOC-006: `{text}` in {doc} links the matrix, but was not found"
        );
    }
    for (doc, text) in [
        (
            "crates/sacm/README.md",
            "[m](docs/matrix/functionality-matrix.md)",
        ),
        ("README.md", "`docs/matrix/functionality-matrix.md`"),
        (
            "README.md",
            "[m](https://github.com/lasrod/libSACM/blob/main/docs/matrix/functionality-matrix.toml)",
        ),
        (
            "README.md",
            "[m](https://github.com/someone/else/blob/main/docs/matrix/functionality-matrix.md)",
        ),
        (
            "README.md",
            "[m](https://github.com/lasrod/libSACM/blob//docs/matrix/functionality-matrix.md)",
        ),
    ] {
        assert!(
            !links_to(doc, text, MATRIX, true),
            "LIB-DOC-006: `{text}` in {doc} does not link the matrix, but was found"
        );
    }

    let mut missing = Vec::new();
    // Rustdoc resolves a relative link against the rendered page, not the
    // repository, so the crate root must use the GitHub URL.
    let crate_root = joined(&inner_doc_lines(&read(CRATE_ROOT)));
    if !links_to(CRATE_ROOT, &crate_root, MATRIX, false) {
        missing.push(CRATE_ROOT);
    }
    for readme in READMES {
        if !links_to(readme, &read(readme), MATRIX, true) {
            missing.push(readme);
        }
    }
    assert!(
        missing.is_empty(),
        "LIB-DOC-006: the crate root and each README must link the functionality matrix \
         ({MATRIX}) for current status; missing in {missing:?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-003, LIB-DOC-005, LIB-DOC-004: the guide, the primer and the examples
// ---------------------------------------------------------------------------

/// The user guide (LIB-DOC-003), shipped with the crate.
const GUIDE: &str = "crates/sacm/GUIDE.md";

/// The SACM primer (LIB-DOC-005), shipped with the crate.
const PRIMER: &str = "crates/sacm/PRIMER.md";

/// The crate README, which may list the examples instead of the guide.
const SACM_README: &str = "crates/sacm/README.md";

/// The manifest of the `sacm` crate.
const SACM_MANIFEST: &str = "crates/sacm/Cargo.toml";

/// The example programs of `crates/sacm/examples/` (LIB-DOC-004), by name.
const EXAMPLES: [&str; 4] = [
    "read_and_validate",
    "build_and_save",
    "edit_in_place",
    "translate_diagnostics",
];

/// The info strings of the code fences of the Markdown `text`, each with the
/// 1-based line number of its opening fence.
fn fence_infos(text: &str) -> Vec<(usize, String)> {
    let mut infos = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for (number, line) in markdown_lines(text) {
        let trimmed = line.trim();
        if let Some(fence_open) = open {
            if closes(trimmed, fence_open) {
                open = None;
            }
            continue;
        }
        if let Some(opened) = fence(trimmed) {
            open = Some(opened);
            infos.push((
                number,
                trimmed.trim_start_matches(opened.0).trim().to_owned(),
            ));
        }
    }
    infos
}

/// Whether a fence's info string keeps rustdoc from running it: an `ignore`
/// token (`ignore` or `ignore-<target>`) or `no_run`.
fn is_not_run(info: &str) -> bool {
    info.split(|c: char| c == ',' || c.is_whitespace())
        .any(|token| token.starts_with("ignore") || token == "no_run")
}

/// Whether the Rust `source` has a `#[cfg(doctest)]` item whose docs are
/// `#[doc = include_str!("../<file>")]`, the attribute and the `cfg` among
/// the same item's attributes and `///` lines.
fn includes_as_doctests(source: &str, file: &str) -> bool {
    let squeezed: Vec<String> = source
        .lines()
        .map(|line| line.chars().filter(|c| !c.is_whitespace()).collect())
        .collect();
    let include = format!("#[doc=include_str!(\"../{file}\")]");
    let of_item = |line: &&String| line.starts_with("#[") || line.starts_with("///");
    squeezed.iter().enumerate().any(|(i, line)| {
        *line == include
            && squeezed[..i]
                .iter()
                .rev()
                .take_while(of_item)
                .chain(squeezed[i + 1..].iter().take_while(of_item))
                .any(|line| line == "#[cfg(doctest)]")
    })
}

/// Whether the manifest `manifest` lists `file` in `package.include`.
fn manifest_includes(manifest: &str, file: &str) -> bool {
    manifest
        .parse::<toml::Table>()
        .ok()
        .and_then(|table| {
            table
                .get("package")
                .and_then(|package| package.get("include"))
                .and_then(toml::Value::as_array)
                .map(|include| include.iter().any(|entry| entry.as_str() == Some(file)))
        })
        .unwrap_or(false)
}

/// Whether the Markdown `text` links a file named `file` by a URL: rustdoc
/// resolves a relative link against the rendered page, not the repository.
fn links_by_url_to_file(text: &str, file: &str) -> bool {
    link_destinations(text).iter().any(|dest| {
        let path = without_fragment(dest);
        path.contains("://") && path.rsplit('/').next() == Some(file)
    })
}

/// The problems of the document `rel` against the four-line rule, or that it
/// is missing or holds next to nothing.
fn short_prose_problems(rel: &str) -> Vec<String> {
    match read_optional(rel) {
        None => vec![format!("{rel}: missing")],
        Some(text) => {
            let lines = markdown_lines(&text);
            let mut problems = long_block_problems(rel, &lines);
            if lines.len() <= 10 {
                problems.push(format!("{rel}: {} lines, next to nothing", lines.len()));
            }
            problems
        }
    }
}

/// The problems of running the Markdown document `rel`, named `file` beside
/// the manifest, as doctests and shipping it: the crate root's
/// `#[cfg(doctest)]` include, the manifest's `include`, no fence rustdoc
/// does not run and, if `needs_rust`, at least one runnable Rust fence.
fn doctest_problems(rel: &str, file: &str, needs_rust: bool) -> Vec<String> {
    let mut problems = Vec::new();
    if !includes_as_doctests(&read(CRATE_ROOT), file) {
        problems.push(format!(
            "{CRATE_ROOT}: no `#[cfg(doctest)]` item with `#[doc = include_str!(\"../{file}\")]`"
        ));
    }
    if !manifest_includes(&read(SACM_MANIFEST), file) {
        problems.push(format!(
            "{SACM_MANIFEST}: `package.include` does not list `{file}`"
        ));
    }
    match read_optional(rel) {
        None => problems.push(format!("{rel}: missing")),
        Some(text) => {
            let infos = fence_infos(&text);
            for (line, info) in &infos {
                if is_not_run(info) {
                    problems.push(format!("{rel}:{line}: fence `{info}` is not run"));
                }
            }
            if needs_rust && !infos.iter().any(|(_, info)| is_runnable_info(info)) {
                problems.push(format!("{rel}: no runnable Rust code fence"));
            }
        }
    }
    problems
}

#[test]
fn lib_doc_003_the_doctest_and_link_readers_find_what_they_look_for() {
    // Controls for the readers the guide and primer checks use.
    let markdown = "\
```rust
let a = 1;
```

- item

  ```rust,no_run
  ```

````text
```ignore
````

~~~
~~~
";
    let infos = fence_infos(markdown);
    assert_eq!(
        infos,
        vec![
            (1, "rust".to_owned()),
            (7, "rust,no_run".to_owned()),
            (10, "text".to_owned()),
            (14, String::new()),
        ],
        "LIB-DOC-003: the fence reader must find each fence's info string, not a fence \
         inside another"
    );
    for info in ["ignore", "rust,ignore", "ignore-wasm32", "rust,no_run"] {
        assert!(
            is_not_run(info),
            "LIB-DOC-003: a fence `{info}` is not run, but was taken as run"
        );
    }
    for info in ["", "rust", "text", "rust,should_panic"] {
        assert!(
            !is_not_run(info),
            "LIB-DOC-003: a fence `{info}` is run (or is not Rust), but was taken as not run"
        );
    }

    let source = "\
/// The guide.
#[cfg(doctest)]
#[doc = include_str!(\"../GUIDE.md\")]
struct GuideDoctests;

#[doc = include_str!(\"../PRIMER.md\")]
struct Primer;
";
    assert!(
        includes_as_doctests(source, "GUIDE.md"),
        "LIB-DOC-003: a `#[cfg(doctest)]` include of the guide must be found"
    );
    assert!(
        !includes_as_doctests(source, "PRIMER.md"),
        "LIB-DOC-005: an include without `#[cfg(doctest)]` on its item is not the doctest item"
    );
    assert!(
        !includes_as_doctests(
            "#[cfg(doctest)]\nstruct A;\n#[doc = include_str!(\"../GUIDE.md\")]\nstruct B;\n",
            "GUIDE.md"
        ),
        "LIB-DOC-003: a `#[cfg(doctest)]` on another item does not count"
    );

    assert!(
        manifest_includes(
            "[package]\ninclude = [\"src/**\", \"GUIDE.md\"]\n",
            "GUIDE.md"
        ),
        "LIB-DOC-003: a listed file must be found in `package.include`"
    );
    assert!(
        !manifest_includes("[package]\ninclude = [\"src/**\"]\n", "GUIDE.md"),
        "LIB-DOC-003: an unlisted file was found in `package.include`"
    );

    for text in [
        "[g](https://github.com/lasrod/libSACM/blob/main/crates/sacm/GUIDE.md)",
        "[g]\n\n[g]: https://docs.rs/crate/sacm/latest/source/GUIDE.md#editing",
    ] {
        assert!(
            links_by_url_to_file(text, "GUIDE.md"),
            "LIB-DOC-003: `{text}` links the guide, but was not found"
        );
    }
    for text in [
        "[g](GUIDE.md)",
        "`https://github.com/lasrod/libSACM/blob/main/crates/sacm/GUIDE.md`",
        "[g](https://github.com/lasrod/libSACM/blob/main/crates/sacm/MYGUIDE.md)",
    ] {
        assert!(
            !links_by_url_to_file(text, "GUIDE.md"),
            "LIB-DOC-003: `{text}` does not link the guide from rustdoc, but was found"
        );
    }
}

#[test]
fn lib_doc_003_no_paragraph_or_list_item_in_the_guide_runs_over_four_lines() {
    let problems = short_prose_problems(GUIDE);
    assert!(
        problems.is_empty(),
        "LIB-DOC-003: {GUIDE} must exist, and no prose paragraph or list item in it may run \
         over {MAX_LINES} display lines of {DISPLAY_WIDTH} characters (docs/style.md). \
         Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_005_no_paragraph_or_list_item_in_the_primer_runs_over_four_lines() {
    let problems = short_prose_problems(PRIMER);
    assert!(
        problems.is_empty(),
        "LIB-DOC-005: {PRIMER} must exist, and no prose paragraph or list item in it may run \
         over {MAX_LINES} display lines of {DISPLAY_WIDTH} characters (docs/style.md). \
         Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_003_the_guide_runs_as_doctests_and_ships_with_the_crate() {
    let problems = doctest_problems(GUIDE, "GUIDE.md", true);
    assert!(
        problems.is_empty(),
        "LIB-DOC-003: the guide's code must run as doctests (a `#[cfg(doctest)]` include in \
         the crate root, runnable Rust fences, none `ignore` or `no_run`) and the guide must \
         ship with the crate. Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_005_the_primer_runs_as_doctests_and_ships_with_the_crate() {
    let problems = doctest_problems(PRIMER, "PRIMER.md", false);
    assert!(
        problems.is_empty(),
        "LIB-DOC-005: the primer's code, if any, must run as doctests (a `#[cfg(doctest)]` \
         include in the crate root, no fence `ignore` or `no_run`) and the primer must ship \
         with the crate. Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_003_the_crate_root_links_the_guide_and_primer() {
    let crate_root = joined(&inner_doc_lines(&read(CRATE_ROOT)));
    let missing: Vec<&str> = ["GUIDE.md", "PRIMER.md"]
        .into_iter()
        .filter(|file| !links_by_url_to_file(&crate_root, file))
        .collect();
    assert!(
        missing.is_empty(),
        "LIB-DOC-003: the crate root's `//!` docs must link the guide and the primer by URL \
         (rustdoc resolves a relative link against the rendered page); missing {missing:?}"
    );
}

#[test]
fn lib_doc_004_the_guide_or_readme_lists_every_example() {
    let texts: Vec<String> = [GUIDE, SACM_README]
        .into_iter()
        .filter_map(read_optional)
        .collect();
    let missing: Vec<&str> = EXAMPLES
        .into_iter()
        .filter(|name| !texts.iter().any(|text| text.contains(name)))
        .collect();
    assert!(
        missing.is_empty(),
        "LIB-DOC-004: {GUIDE} or {SACM_README} must name each example of \
         crates/sacm/examples/; not named: {missing:?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-009: the threat model
// ---------------------------------------------------------------------------

/// The threat model (LIB-SEC-009).
const THREAT_MODEL: &str = "docs/threat-model.md";

#[test]
fn lib_sec_009_the_threat_model_keeps_the_four_line_rule() {
    let problems = short_prose_problems(THREAT_MODEL);
    assert!(
        problems.is_empty(),
        "LIB-SEC-009: {THREAT_MODEL} must exist, and no prose paragraph or list item in it may \
         run over {MAX_LINES} display lines of {DISPLAY_WIDTH} characters (docs/style.md). \
         Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-DOC-016: the page for safety tooling built on libSACM
// ---------------------------------------------------------------------------

/// The page for teams building safety tooling on libSACM (LIB-DOC-016).
const QUALIFIED_TOOLCHAIN: &str = "docs/qualified-toolchain.md";

/// The page's `#` and `##` headings, in order.
const QUALIFIED_TOOLCHAIN_HEADINGS: [&str; 8] = [
    "# Using libSACM in a qualified toolchain",
    "## libSACM is not qualified",
    "## What tool qualification means",
    "## Where a tool that uses libSACM may sit",
    "## The evidence libSACM provides",
    "## What you still do yourself",
    "## No warranty, no legal advice",
    "## Sources",
];

/// The statement the page must make, with white space normalised.
const NOT_QUALIFIED: &str = "libSACM is not certified or qualified";

/// The standards and their tool levels or classes the page names.
const QUALIFICATION_TERMS: [&str; 9] = [
    "DO-178C",
    "DO-330",
    "TQL",
    "ISO 26262-8",
    "TCL",
    "IEC 61508-3",
    "EN 50716",
    "EN 50128",
    "T1",
];

/// The repository files the page links as the evidence libSACM provides.
const EVIDENCE: [&str; 18] = [
    "docs/matrix/functionality-matrix.md",
    "docs/matrix/README.md",
    "docs/verification/README.md",
    "docs/quality/mutants-triage.md",
    "fuzz/README.md",
    "crates/sacm/tests/properties.rs",
    ".github/workflows/ci.yml",
    "docs/sacm/decisions.md",
    "docs/sacm/compliance-points.md",
    "docs/sacm/reference/specification-defects.md",
    "docs/sacm/diagnostics.md",
    "Cargo.toml",
    "CHANGELOG.md",
    "docs/threat-model.md",
    "docs/releasing.md",
    "SECURITY.md",
    "LICENSE",
    "docs/loop.md",
];

/// The documents that link the page.
const QUALIFIED_TOOLCHAIN_LINKED_FROM: [&str; 2] = ["README.md", "docs/README.md"];

/// The `#` and `##` headings of a Markdown text, outside code fences.
/// (Copied from `supply_chain.rs`.)
fn top_headings(text: &str) -> Vec<&str> {
    let mut in_fence = false;
    let mut headings = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && (line.starts_with("# ") || line.starts_with("## ")) {
            headings.push(line.trim_end());
        }
    }
    headings
}

/// The relative links of `text`, in the file `doc`, that name no file or
/// directory of the repository, as `doc: dest`. URLs and `#fragment` links
/// are not checked; a link that leaves the repository is reported.
fn broken_relative_links(doc: &str, text: &str) -> Vec<String> {
    link_destinations(text)
        .into_iter()
        .filter(|d| !d.contains("://") && !d.starts_with('#') && !d.starts_with("mailto:"))
        .filter(|d| resolve_relative(doc, d).is_none_or(|p| !repository_root().join(p).exists()))
        .map(|d| format!("{doc}: {d}"))
        .collect()
}

/// The page's text; a missing page fails the test with LIB-DOC-016's message.
fn qualified_toolchain_text() -> String {
    read_optional(QUALIFIED_TOOLCHAIN)
        .unwrap_or_else(|| panic!("LIB-DOC-016: {QUALIFIED_TOOLCHAIN} is missing"))
}

#[test]
fn lib_doc_016_the_qualified_toolchain_page_has_its_sections_in_order() {
    let text = qualified_toolchain_text();
    let headings = top_headings(&text);
    assert_eq!(
        headings, QUALIFIED_TOOLCHAIN_HEADINGS,
        "LIB-DOC-016: the `#` and `##` headings of {QUALIFIED_TOOLCHAIN} must be exactly these, \
         in order"
    );
}

/// The statement and the terms of the page that `text` does not hold, with
/// its white space normalised: a phrase wrapped across lines counts.
fn missing_qualification_phrases(text: &str) -> Vec<&'static str> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    std::iter::once(NOT_QUALIFIED)
        .chain(QUALIFICATION_TERMS)
        .filter(|needle| !text.contains(needle))
        .collect()
}

#[test]
fn lib_doc_016_the_qualified_toolchain_page_says_libsacm_is_not_qualified() {
    let missing = missing_qualification_phrases(&qualified_toolchain_text());
    assert!(
        missing.is_empty(),
        "LIB-DOC-016: {QUALIFIED_TOOLCHAIN} must say \"{NOT_QUALIFIED}\" and name each of \
         {QUALIFICATION_TERMS:?}; missing {missing:?}"
    );

    // Control: each phrase wrapped across lines, as a paragraph may wrap it,
    // is found; a missing one is reported.
    let wrapped = format!(
        "Note: libSACM is not\ncertified or  qualified.\n\n{}\n",
        QUALIFICATION_TERMS
            .map(|term| term.replace(' ', "\n   "))
            .join(",\n")
    );
    assert!(
        wrapped.contains("libSACM is not\ncertified") && wrapped.contains("ISO\n   26262-8"),
        "LIB-DOC-016: setup: the control wraps the statement and a term across lines"
    );
    assert_eq!(
        missing_qualification_phrases(&wrapped),
        Vec::<&str>::new(),
        "LIB-DOC-016: a statement or term wrapped across lines is found"
    );
    assert_eq!(
        missing_qualification_phrases(&wrapped.replace("not\ncertified", "not\nyet")),
        [NOT_QUALIFIED],
        "LIB-DOC-016: a page without the statement is reported"
    );
}

#[test]
fn lib_doc_016_the_link_check_reports_links_to_no_file() {
    let doc = QUALIFIED_TOOLCHAIN;
    for text in [
        "[m](matrix/functionality-matrix.md)",
        "[d](verification/)",
        "[u](https://example.com/a.md)",
        "[f](#sources)",
    ] {
        assert_eq!(
            broken_relative_links(doc, text),
            Vec::<String>::new(),
            "LIB-DOC-016: `{text}` in {doc} names a file or directory, a URL or a fragment, \
             and must not be reported"
        );
    }
    for (text, dest) in [
        ("[x](matrix/no-such-file.md)", "matrix/no-such-file.md"),
        ("[o](../../outside.md)", "../../outside.md"),
    ] {
        assert_eq!(
            broken_relative_links(doc, text),
            [format!("{doc}: {dest}")],
            "LIB-DOC-016: `{text}` in {doc} names no file of the repository and must be reported"
        );
    }
}

#[test]
fn lib_doc_016_the_qualified_toolchain_page_links_each_evidence_file_and_every_link_resolves() {
    let text = qualified_toolchain_text();
    let unlinked: Vec<&str> = EVIDENCE
        .into_iter()
        .filter(|target| !links_to(QUALIFIED_TOOLCHAIN, &text, target, true))
        .collect();
    let broken = broken_relative_links(QUALIFIED_TOOLCHAIN, &text);
    assert!(
        unlinked.is_empty() && broken.is_empty(),
        "LIB-DOC-016: {QUALIFIED_TOOLCHAIN} must link each evidence file, and each relative link \
         must name a file or directory of the repository; not linked {unlinked:#?}, broken \
         {broken:#?}"
    );
}

#[test]
fn lib_doc_016_the_qualified_toolchain_page_keeps_the_four_line_rule() {
    let problems = short_prose_problems(QUALIFIED_TOOLCHAIN);
    assert!(
        problems.is_empty(),
        "LIB-DOC-016: {QUALIFIED_TOOLCHAIN} must exist, hold more than 10 lines, and no prose \
         paragraph or list item in it may run over {MAX_LINES} display lines of \
         {DISPLAY_WIDTH} characters (docs/style.md). Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_016_the_readme_and_the_docs_map_link_the_page() {
    let missing: Vec<&str> = QUALIFIED_TOOLCHAIN_LINKED_FROM
        .into_iter()
        .filter(|doc| !links_to(doc, &read(doc), QUALIFIED_TOOLCHAIN, true))
        .collect();
    assert!(
        missing.is_empty(),
        "LIB-DOC-016: README.md and docs/README.md must link {QUALIFIED_TOOLCHAIN}; missing in \
         {missing:?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-019, LIB-SEC-020: the security evidence pages
// ---------------------------------------------------------------------------

/// The OWASP mapping (LIB-SEC-019).
const OWASP_PAGE: &str = "docs/security/owasp.md";

/// The `OpenSSF` Best Practices answers (LIB-SEC-020).
const OPENSSF_PAGE: &str = "docs/security/openssf-best-practices.md";

/// Asserts that the evidence page `page` of `row` exists, keeps the four-line
/// rule, and has no relative link that names no file of the repository.
fn assert_evidence_page_style(row: &str, page: &str) {
    let problems = short_prose_problems(page);
    assert!(
        problems.is_empty(),
        "{row}: {page} must exist, hold more than 10 lines, and no prose paragraph or list item \
         in it may run over {MAX_LINES} display lines of {DISPLAY_WIDTH} characters \
         (docs/style.md). Found: {problems:#?}"
    );
    let broken = broken_relative_links(page, &read(page));
    assert!(
        broken.is_empty(),
        "{row}: each relative link of {page} must name a file or directory of the repository; \
         broken {broken:#?}"
    );
}

#[test]
fn lib_sec_019_the_owasp_page_keeps_the_four_line_rule() {
    assert_evidence_page_style("LIB-SEC-019", OWASP_PAGE);
}

#[test]
fn lib_sec_020_the_openssf_page_keeps_the_four_line_rule() {
    assert_evidence_page_style("LIB-SEC-020", OPENSSF_PAGE);
}

// ---------------------------------------------------------------------------
// LIB-DOC-017: every link in the repository resolves
// ---------------------------------------------------------------------------

/// The tracked Markdown files whose links are not checked, each with its
/// reason.
const LINK_CHECK_TEMPLATES: [(&str, &str); 1] = [(
    ".claude/skills/sacm-slice/references/verification-record.md",
    "a template: its links resolve from docs/verification/, where it is copied",
)];

/// The broken links of a repository whose tracked files are `tracked`, in
/// that order, each as `<file>:<line>: <destination>`, in file order.
/// `text` gives a tracked file's text, or `None` if it cannot be read.
///
/// Checked are the tracked `.md` files except [`LINK_CHECK_TEMPLATES`]
/// (rules 1 to 3), and the `.rs` files under `crates/*/src/` (rule 2 only).
fn broken_links(tracked: &[String], text: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let repository = Repository::new(tracked, text);
    let mut broken = Vec::new();
    for file in tracked {
        let is_template = LINK_CHECK_TEMPLATES.iter().any(|(path, _)| path == file);
        if is_markdown(file) && !is_template {
            if let Some(body) = text(file) {
                broken.extend(repository.broken_markdown_links(file, &body));
            }
        } else if is_crate_source(file) {
            if let Some(body) = text(file) {
                broken.extend(repository.broken_source_links(file, &body));
            }
        }
    }
    broken
}

/// The URL of a file of this repository on `main`; `<this><path>`.
const BLOB_MAIN: &str = "https://github.com/lasrod/libSACM/blob/main/";

/// The URL of a directory of this repository on `main`; `<this><path>`.
const TREE_MAIN: &str = "https://github.com/lasrod/libSACM/tree/main/";

/// Whether the repository path `path` is a Markdown file.
fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|ext| ext == "md")
}

/// Whether the repository path `path` is a Rust source under `crates/*/src/`.
fn is_crate_source(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(parts.as_slice(), ["crates", _, "src", ..])
        && Path::new(path).extension().is_some_and(|ext| ext == "rs")
}

/// Whether `dest` starts with a URL scheme (`https:`, `mailto:`, ...).
fn has_scheme(dest: &str) -> bool {
    dest.split_once(':').is_some_and(|(scheme, _)| {
        let mut chars = scheme.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// `dest` split into its path, whether it has a `?query`, and its fragment
/// (empty if none).
fn split_destination(dest: &str) -> (&str, bool, &str) {
    let (before, fragment) = dest.split_once('#').unwrap_or((dest, ""));
    match before.split_once('?') {
        Some((path, _)) => (path, true, fragment),
        None => (before, false, fragment),
    }
}

/// The repository path `path` names from the file `file`, or `None` if it
/// leaves the repository.
fn resolve_from(file: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The line of the byte `offset` in a text whose lines start at
/// `line_starts`, from 1.
fn line_at(line_starts: &[usize], offset: usize) -> usize {
    line_starts.partition_point(|start| *start <= offset)
}

/// The byte offsets at which the lines of `text` start.
fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

/// The anchor of a heading of text `heading`, before duplicates are numbered:
/// lowercased, keeping letters, digits, `-`, `_` and spaces, spaces as `-`.
fn heading_slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The `id` and `name` values of the `<a>` tags in the HTML `html`.
fn html_anchors(html: &str) -> Vec<String> {
    let mut anchors = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let tag = &rest[..rest.find('>').unwrap_or(rest.len())];
        let Some(attributes) = tag
            .strip_prefix(['a', 'A'])
            .filter(|attrs| attrs.starts_with(char::is_whitespace))
        else {
            continue;
        };
        anchors.extend(
            ["id", "name"]
                .into_iter()
                .filter_map(|key| attribute_value(attributes, key)),
        );
    }
    anchors
}

/// The value of the attribute `key` in the attributes `attributes` of a tag.
fn attribute_value(attributes: &str, key: &str) -> Option<String> {
    let mut rest = attributes;
    while let Some(at) = rest.find(key) {
        let before = &rest[..at];
        let after = rest[at + key.len()..].trim_start();
        rest = &rest[at + key.len()..];
        if !before.is_empty() && !before.ends_with(char::is_whitespace) {
            continue;
        }
        let Some(value) = after.strip_prefix('=').map(str::trim_start) else {
            continue;
        };
        return Some(match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].split(quote).next().unwrap_or("").to_owned(),
            _ => value
                .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .next()
                .unwrap_or("")
                .to_owned(),
        });
    }
    None
}

/// The anchors of the Markdown `text`: its headings' anchors, the second of
/// equal ones given `-1`, the third `-2`, and the `id` and `name` of its HTML
/// `<a>` tags; all lowercased.
fn markdown_anchors(text: &str) -> BTreeSet<String> {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut anchors = BTreeSet::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut heading: Option<String> = None;
    for event in Parser::new_ext(text, link_check_options()) {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                if let Some(text) = heading.take() {
                    let slug = heading_slug(&text);
                    let count = seen.entry(slug.clone()).or_insert(0);
                    anchors.insert(if *count == 0 {
                        slug
                    } else {
                        format!("{slug}-{count}")
                    });
                    *count += 1;
                }
            }
            Event::Text(part) | Event::Code(part) => {
                if let Some(text) = heading.as_mut() {
                    text.push_str(&part);
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                anchors.extend(html_anchors(&html).iter().map(|a| a.to_lowercase()));
            }
            _ => {}
        }
    }
    anchors
}

/// The Markdown extensions GitHub renders that change what is a link.
fn link_check_options() -> pulldown_cmark::Options {
    use pulldown_cmark::Options;
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
}

/// The tracked files and directories of a repository, and the anchors of its
/// Markdown files.
struct Repository<'a> {
    files: BTreeSet<&'a str>,
    directories: BTreeSet<&'a str>,
    text: &'a dyn Fn(&str) -> Option<String>,
    anchors: std::cell::RefCell<BTreeMap<String, BTreeSet<String>>>,
}

impl<'a> Repository<'a> {
    fn new(tracked: &'a [String], text: &'a dyn Fn(&str) -> Option<String>) -> Self {
        let files: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
        let mut directories = BTreeSet::from([""]);
        for file in &files {
            let mut end = file.len();
            while let Some(slash) = file[..end].rfind('/') {
                directories.insert(&file[..slash]);
                end = slash;
            }
        }
        Self {
            files,
            directories,
            text,
            anchors: std::cell::RefCell::default(),
        }
    }

    /// Whether `path`, without a trailing `/`, names a tracked file or a
    /// directory that holds one.
    fn exists(&self, path: &str) -> bool {
        let path = path.trim_end_matches('/');
        self.files.contains(path) || self.directories.contains(path)
    }

    /// Whether the tracked Markdown file `file` has the anchor `fragment`,
    /// compared lowercased.
    fn has_anchor(&self, file: &str, fragment: &str) -> bool {
        let mut anchors = self.anchors.borrow_mut();
        anchors
            .entry(file.to_owned())
            .or_insert_with(|| {
                (self.text)(file)
                    .map(|text| markdown_anchors(&text))
                    .unwrap_or_default()
            })
            .contains(&fragment.to_lowercase())
    }

    /// Whether `fragment` names an anchor of the tracked `target`, or need
    /// not: it is empty, or `target` is not a Markdown file.
    fn fragment_resolves(&self, target: &str, fragment: &str) -> bool {
        fragment.is_empty() || !is_markdown(target) || self.has_anchor(target, fragment)
    }

    /// Whether the link `dest` in the Markdown file `file` resolves (rules 1
    /// to 3).
    fn markdown_link_resolves(&self, file: &str, dest: &str) -> bool {
        if let Some(rest) = dest
            .strip_prefix(BLOB_MAIN)
            .or_else(|| dest.strip_prefix(TREE_MAIN))
        {
            let (path, query, fragment) = split_destination(rest);
            let path = path.trim_end_matches('/');
            return self.exists(path) && (query || self.fragment_resolves(path, fragment));
        }
        if has_scheme(dest) {
            return true;
        }
        let (path, _, fragment) = split_destination(dest);
        if dest.starts_with('#') {
            return self.fragment_resolves(file, fragment);
        }
        if path.starts_with('/') {
            return false;
        }
        resolve_from(file, path)
            .is_some_and(|target| self.exists(&target) && self.fragment_resolves(&target, fragment))
    }

    /// The broken links of the Markdown file `file` of text `text`.
    fn broken_markdown_links(&self, file: &str, text: &str) -> Vec<String> {
        use pulldown_cmark::{Event, LinkType, Parser, Tag};
        let starts = line_starts(text);
        Parser::new_ext(text, link_check_options())
            .into_offset_iter()
            .filter_map(|(event, range)| match event {
                Event::Start(
                    Tag::Link {
                        link_type,
                        dest_url,
                        ..
                    }
                    | Tag::Image {
                        link_type,
                        dest_url,
                        ..
                    },
                ) if link_type != LinkType::Email => Some((range.start, dest_url)),
                _ => None,
            })
            .filter(|(_, dest)| !self.markdown_link_resolves(file, dest))
            .map(|(offset, dest)| format!("{file}:{}: {dest}", line_at(&starts, offset)))
            .collect()
    }

    /// The `blob/main` and `tree/main` URLs of the Rust source `file` of text
    /// `text` that name no tracked file or directory (rule 2 only).
    fn broken_source_links(&self, file: &str, text: &str) -> Vec<String> {
        let mut broken = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("https://github.com/") {
                let candidate = &rest[at..];
                let end = candidate
                    .find(|c: char| c.is_whitespace() || "\"'<>()[]`".contains(c))
                    .unwrap_or(candidate.len());
                let url = candidate[..end].trim_end_matches(['.', ',', ';', ':']);
                rest = &candidate[end..];
                let Some(path) = url
                    .strip_prefix(BLOB_MAIN)
                    .or_else(|| url.strip_prefix(TREE_MAIN))
                else {
                    continue;
                };
                let (path, _, _) = split_destination(path);
                if !self.exists(path) {
                    broken.push(format!("{file}:{}: {url}", index + 1));
                }
            }
        }
        broken
    }
}

/// The files `git ls-files` lists, sorted; a failure to run `git` fails the
/// test.
fn tracked_files() -> Vec<String> {
    let output = std::process::Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repository_root())
        .output()
        .unwrap_or_else(|e| panic!("LIB-DOC-017: cannot run `git ls-files`: {e}"));
    assert!(
        output.status.success(),
        "LIB-DOC-017: `git ls-files` failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let list = String::from_utf8(output.stdout).unwrap_or_else(|e| {
        panic!("LIB-DOC-017: `git ls-files` printed a path that is not UTF-8: {e}")
    });
    let mut files: Vec<String> = list
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();
    files.sort();
    files
}

#[test]
fn lib_doc_017_every_link_in_the_repository_resolves() {
    let tracked = tracked_files();
    assert!(
        tracked.iter().any(|path| path == STYLE_GUIDE),
        "LIB-DOC-017: `git ls-files` must list {STYLE_GUIDE}; it listed {} files",
        tracked.len()
    );
    let broken = broken_links(&tracked, &read_optional);
    assert!(
        broken.is_empty(),
        "LIB-DOC-017: every link must name a tracked file, directory or heading (docs/style.md); \
         {} broken:\n{}",
        broken.len(),
        broken.join("\n")
    );
}

/// One case of the LIB-DOC-017 control: its name, its Markdown block, and the
/// destination reported for it, if any.
type LinkCase = (&'static str, String, Option<String>);

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_doc_017_the_link_check_reports_each_kind_of_broken_link() {
    const DOC: &str = "docs/links.md";
    const GUIDE_DOC: &str = "docs/guide.md";
    const RUST: &str = "crates/sacm/src/xmi/mod.rs";
    const OTHER_RUST: &str = "xtask/src/main.rs";
    const NOTES: &str = "docs/sub/notes.txt";
    const TEMPLATE: &str = ".claude/skills/sacm-slice/references/verification-record.md";
    const BLOB: &str = "https://github.com/lasrod/libSACM/blob/main";
    const TREE: &str = "https://github.com/lasrod/libSACM/tree/main";

    assert_eq!(
        LINK_CHECK_TEMPLATES.map(|(path, _)| path),
        [TEMPLATE],
        "LIB-DOC-017: the skipped templates must be exactly the verification record template"
    );
    assert!(
        LINK_CHECK_TEMPLATES
            .iter()
            .all(|(_, reason)| !reason.trim().is_empty()),
        "LIB-DOC-017: each skipped template must give its reason"
    );

    let guide = "# Guide\n\
                 \n\
                 ## Getting started\n\
                 \n\
                 ## D33 — XMI 2.5.1 asks\n\
                 \n\
                 ## Reading `sacm::xmi`\n\
                 \n\
                 ## Read [the primer](../README.md) first\n\
                 \n\
                 ## Example\n\
                 \n\
                 One.\n\
                 \n\
                 ## Example\n\
                 \n\
                 Two.\n\
                 \n\
                 ## Example\n\
                 \n\
                 Three.\n\
                 \n\
                 ## Über Größe\n\
                 \n\
                 Setext title\n\
                 ============\n\
                 \n\
                 <p><a id=\"custom-anchor\"></a></p>\n\
                 \n\
                 Text <a name=\"named-anchor\"></a> here.\n\
                 \n\
                 <p><a id=\"Upper-Anchor\"></a> <A name=\"caps\"></A></p>\n\
                 \n\
                 <p><abbr id=\"abbr-anchor\">A</abbr> <a data-id=\"data-anchor\"></a></p>\n\
                 \n\
                 ## lib_doc-017 rules\n";

    let not_reported =
        |name: &'static str, block: &str| -> LinkCase { (name, block.to_owned(), None) };
    let reported = |name: &'static str, block: String, dest: &str| -> LinkCase {
        (name, block, Some(dest.to_owned()))
    };
    let cases: Vec<LinkCase> = vec![
        not_reported("the document's own heading", "# Links"),
        // Reported.
        reported(
            "a missing relative file",
            "[m](missing.md)".into(),
            "missing.md",
        ),
        reported(
            "a link that leaves the repository",
            "[o](../../outside.md)".into(),
            "../../outside.md",
        ),
        reported(
            "a `/`-rooted path",
            "[r](/docs/guide.md)".into(),
            "/docs/guide.md",
        ),
        reported(
            "an existing file that is not tracked",
            "[u](untracked.md)".into(),
            "untracked.md",
        ),
        reported(
            "a missing `blob/main` file",
            format!("[b]({BLOB}/docs/missing.md)"),
            &format!("{BLOB}/docs/missing.md"),
        ),
        reported(
            "a missing `tree/main` directory",
            format!("[t]({TREE}/docs/no-such-dir/)"),
            &format!("{TREE}/docs/no-such-dir/"),
        ),
        reported(
            "a missing heading on a relative link",
            "[h](guide.md#no-such-heading)".into(),
            "guide.md#no-such-heading",
        ),
        reported(
            "a missing heading on a same-file link",
            "[h](#no-such-heading)".into(),
            "#no-such-heading",
        ),
        reported(
            "a missing heading on a `blob/main` URL",
            format!("[h]({BLOB}/docs/guide.md#no-such-heading)"),
            &format!("{BLOB}/docs/guide.md#no-such-heading"),
        ),
        reported("a missing image", "![i](missing.png)".into(), "missing.png"),
        reported(
            "a reference link to a missing file",
            "[r][missing-ref]".into(),
            "missing-ref.md",
        ),
        // Not reported.
        not_reported("a tracked file", "[t](guide.md)"),
        not_reported("a directory", "[d](sub/)"),
        not_reported("a directory without a trailing `/`", "[d](sub)"),
        not_reported("an existing heading", "[h](guide.md#getting-started)"),
        not_reported(
            "a heading with inline code and punctuation",
            "[h](guide.md#d33--xmi-251-asks)",
        ),
        not_reported(
            "a heading with inline code",
            "[h](guide.md#reading-sacmxmi)",
        ),
        not_reported(
            "a heading with link text",
            "[h](guide.md#read-the-primer-first)",
        ),
        not_reported(
            "the second of two equal headings as `-1`",
            "[h](guide.md#example-1)",
        ),
        not_reported("a setext heading", "[h](guide.md#setext-title)"),
        not_reported("an `<a id>` anchor", "[a](guide.md#custom-anchor)"),
        not_reported("an `<a name>` anchor", "[a](guide.md#named-anchor)"),
        not_reported(
            "a fragment compared lowercased",
            "[h](guide.md#Getting-Started)",
        ),
        not_reported("an empty fragment", "[h](guide.md#)"),
        not_reported("an existing heading of the same file", "[h](#links)"),
        not_reported(
            "a fragment on a non-Markdown file",
            "[f](../crates/sacm/src/lib.rs#L5)",
        ),
        not_reported(
            "an existing `blob/main` file",
            &format!("[b]({BLOB}/docs/guide.md)"),
        ),
        not_reported(
            "an existing heading on a `blob/main` URL",
            &format!("[b]({BLOB}/docs/guide.md#getting-started)"),
        ),
        not_reported(
            "an existing `tree/main` directory",
            &format!("[t]({TREE}/docs/sub/)"),
        ),
        not_reported(
            "`?plain=1#L5`",
            &format!("[p]({BLOB}/docs/guide.md?plain=1#L5)"),
        ),
        not_reported(
            "a `blob/v0.5.0/` URL to a missing file",
            "[v](https://github.com/lasrod/libSACM/blob/v0.5.0/docs/missing.md)",
        ),
        not_reported("another site", "[s](https://example.com/docs/missing.md)"),
        not_reported("`mailto:`", "[m](mailto:maintainer@example.com)"),
        not_reported("a link in a code span", "`[c](missing.md)`"),
        not_reported("a link in fenced code", "```text\n[c](missing.md)\n```"),
        not_reported("the reference definition", "[missing-ref]: missing-ref.md"),
        reported(
            "a link that leaves the repository and names a tracked file's name",
            "[o](../../README.md)".into(),
            "../../README.md",
        ),
        not_reported(
            "a heading with `-` and `_`",
            "[h](guide.md#lib_doc-017-rules)",
        ),
        not_reported("an e-mail autolink", "<user@example.com>"),
        // Each a hand mutant of slice 0115's verification reads wrongly.
        reported(
            "a fragment that only an `<abbr id>` gives, which is no `<a>`",
            "[a](guide.md#abbr-anchor)".into(),
            "guide.md#abbr-anchor",
        ),
        reported(
            "a fragment that only an `<a data-id>` gives, which is no `id`",
            "[a](guide.md#data-anchor)".into(),
            "guide.md#data-anchor",
        ),
        reported(
            "a destination with an empty scheme",
            "[e](:missing.md)".into(),
            ":missing.md",
        ),
        not_reported(
            "the third of three equal headings as `-2`",
            "[h](guide.md#example-2)",
        ),
        not_reported("a heading of non-ASCII letters", "[h](guide.md#über-größe)"),
        not_reported(
            "an `<a id>` in capitals, compared lowercased",
            "[a](guide.md#upper-anchor)",
        ),
        not_reported("an `<A name>` anchor", "[a](guide.md#caps)"),
        not_reported("a `./` path", "[d](./guide.md)"),
        not_reported(
            "a directory that holds no file of its own",
            "[c](../crates/)",
        ),
        not_reported("the repository's root", "[r](../)"),
    ];

    // The linking document: the cases' blocks, one blank line apart; each
    // case's lines are recorded.
    let mut doc = String::new();
    let mut lines_of: Vec<std::ops::RangeInclusive<usize>> = Vec::new();
    let mut next = 1;
    for (_, block, _) in &cases {
        if !doc.is_empty() {
            doc.push_str("\n\n");
            next += 1;
        }
        let count = block.lines().count();
        lines_of.push(next..=next + count - 1);
        next += count;
        doc.push_str(block);
    }
    doc.push('\n');

    let rust = format!(
        "//! The XMI module.\n\
         //!\n\
         //! See <{BLOB}/docs/guide.md> and the\n\
         //! [missing page]({BLOB}/docs/missing-from-rust.md).\n\
         //! A relative [link](missing.md) is not checked in Rust.\n\
         // The docs: {TREE}/docs/sub\n\
         const GUIDE: &str = \"{BLOB}/docs/guide.md\";\n\
         //! The page {BLOB}/docs/missing-sentence.md.\n\
         // Gone: {TREE}/docs/no-such-dir\n\
         // Two: {BLOB}/docs/guide.md and {BLOB}/docs/second-missing.md\n\
         // A directory: {TREE}/docs/sub/\n\
         //! In code: `{BLOB}/docs/guide.md`.\n\
         //! With a fragment: {BLOB}/docs/guide.md#x\n"
    );
    let rust_dest = format!("{BLOB}/docs/missing-from-rust.md");
    let rust_sentence = format!("{RUST}:8: {BLOB}/docs/missing-sentence.md");
    let rust_tree = format!("{RUST}:9: {TREE}/docs/no-such-dir");
    let rust_second = format!("{RUST}:10: {BLOB}/docs/second-missing.md");
    let rooted_from_root = "README.md:3: /docs/guide.md".to_owned();
    let outside_crate_sources = [
        "xtask/src/sub/main.rs",
        "crates/sacm/tests/x.rs",
        "crates/sacm/src/data.txt",
        "tools/sacm/src/lib.rs",
    ];

    let mut files: BTreeMap<&str, String> = [
        (TEMPLATE, "[m](../slices/NNNN-name.md)\n".to_owned()),
        ("README.md", "# libSACM\n\n[g](/docs/guide.md)\n".to_owned()),
        ("crates/sacm/src/lib.rs", "//! The crate.\n".to_owned()),
        (RUST, rust),
        (GUIDE_DOC, guide.to_owned()),
        (DOC, doc),
        ("docs/slices/0001-first.md", "# Slice\n".to_owned()),
        (NOTES, "[n](missing.md)\n".to_owned()),
        ("docs/untracked.md", "# Untracked\n".to_owned()),
        (OTHER_RUST, format!("// {BLOB}/docs/missing.md\n")),
    ]
    .into_iter()
    .collect();
    for file in outside_crate_sources {
        files.insert(file, format!("// {BLOB}/docs/missing.md\n"));
    }
    let tracked: Vec<String> = files
        .keys()
        .filter(|path| **path != "docs/untracked.md")
        .map(|path| (*path).to_owned())
        .collect();
    assert!(
        tracked.windows(2).all(|w| w[0] < w[1]),
        "LIB-DOC-017: the control's tracked files are sorted"
    );

    let found = broken_links(&tracked, &|path| files.get(path).cloned());

    // Each reported case, exactly once.
    let mut expected = vec![
        rooted_from_root.clone(),
        format!("{RUST}:4: {rust_dest}"),
        rust_sentence.clone(),
        rust_tree.clone(),
        rust_second.clone(),
    ];
    for ((name, block, dest), lines) in cases.iter().zip(&lines_of) {
        if let Some(dest) = dest {
            let want = format!("{DOC}:{}: {dest}", lines.start());
            let times = found.iter().filter(|f| **f == want).count();
            assert_eq!(
                times, 1,
                "LIB-DOC-017: {name} (`{block}`) must be reported once as `{want}`; found {found:#?}"
            );
            expected.push(want);
        }
    }
    let want = format!("{RUST}:4: {rust_dest}");
    assert_eq!(
        found.iter().filter(|f| **f == want).count(),
        1,
        "LIB-DOC-017: a missing `blob/main` file in a `.rs` file under crates/*/src/ must be \
         reported once as `{want}`; found {found:#?}"
    );
    for (name, want) in [
        (
            "a `/`-rooted link to a tracked file from the root-level README.md",
            &rooted_from_root,
        ),
        (
            "a missing `blob/main` file at the end of a sentence in a `.rs` file, without the `.`",
            &rust_sentence,
        ),
        (
            "a missing `tree/main` directory in a `.rs` file",
            &rust_tree,
        ),
        (
            "a missing `blob/main` file second on a line of a `.rs` file",
            &rust_second,
        ),
    ] {
        assert_eq!(
            found.iter().filter(|f| *f == want).count(),
            1,
            "LIB-DOC-017: {name} must be reported once as `{want}`; found {found:#?}"
        );
    }

    // No not-reported case, on any of its lines.
    for ((name, block, dest), lines) in cases.iter().zip(&lines_of) {
        if dest.is_none() {
            for line in lines.clone() {
                let prefix = format!("{DOC}:{line}:");
                assert!(
                    !found.iter().any(|f| f.starts_with(&prefix)),
                    "LIB-DOC-017: {name} (`{block}`) must not be reported; found {found:#?}"
                );
            }
        }
    }
    for (name, file) in [
        ("a link in the skipped template", TEMPLATE),
        ("a link in a file that is neither Markdown nor Rust", NOTES),
        ("a URL in a `.rs` file outside crates/*/src/", OTHER_RUST),
        ("a file that is not tracked", "docs/untracked.md"),
        (
            "a URL in a `.rs` file outside crates/*/src/",
            outside_crate_sources[0],
        ),
        (
            "a URL in a `.rs` file under crates/*/tests/",
            outside_crate_sources[1],
        ),
        (
            "a URL in a file under crates/*/src/ that is not Rust",
            outside_crate_sources[2],
        ),
        (
            "a URL in a `.rs` file under */src/ outside crates/",
            outside_crate_sources[3],
        ),
    ] {
        let prefix = format!("{file}:");
        assert!(
            !found.iter().any(|f| f.starts_with(&prefix)),
            "LIB-DOC-017: {name} ({file}) must not be reported; found {found:#?}"
        );
    }
    for line in [3, 5, 6, 7, 11, 12, 13] {
        let prefix = format!("{RUST}:{line}:");
        assert!(
            !found.iter().any(|f| f.starts_with(&prefix)),
            "LIB-DOC-017: line {line} of {RUST} (an existing `blob/main` file or `tree/main` \
             directory, with a trailing `/`, in backticks or with a fragment, or a relative link \
             in Rust) must not be reported; found {found:#?}"
        );
    }

    // Exactly these, in file order.
    assert_eq!(
        found, expected,
        "LIB-DOC-017: the report must list exactly the broken links, by file in tracked order and \
         by line within a file"
    );
}

// ---------------------------------------------------------------------------
// Sections and relative links, for LIB-DOC-018 and LIB-DOC-019
// ---------------------------------------------------------------------------

/// The problems of the level-2 sections of `text`, the document `rel`,
/// against `sections`: one per section missing, matched exactly, and one if
/// those present are not in the order of `sections`.
fn section_problems(rel: &str, text: &str, sections: &[&str]) -> Vec<String> {
    let headings: Vec<&str> = top_headings(text)
        .into_iter()
        .filter(|heading| heading.starts_with("## "))
        .collect();
    let mut problems = Vec::new();
    let mut positions = Vec::new();
    for section in sections {
        match headings.iter().position(|heading| heading == section) {
            Some(position) => positions.push(position),
            None => problems.push(format!("{rel}: no `{section}` section")),
        }
    }
    if !positions.windows(2).all(|pair| pair[0] < pair[1]) {
        problems.push(format!(
            "{rel}: the sections are not in the order {sections:?}"
        ));
    }
    problems
}

/// Whether the document `doc`, of Markdown `text`, links the repository file
/// `target` by a relative path from `doc`'s directory (docs/style.md: links
/// that last).
fn links_relatively(doc: &str, text: &str, target: &str) -> bool {
    link_destinations(text)
        .iter()
        .any(|dest| resolve_relative(doc, dest).as_deref() == Some(target))
}

// ---------------------------------------------------------------------------
// LIB-DOC-018: the governance model and the roles
// ---------------------------------------------------------------------------

/// The governance model and the roles (LIB-DOC-018).
const GOVERNANCE: &str = "GOVERNANCE.md";

/// The level-2 sections of the governance document, in order.
const GOVERNANCE_SECTIONS: [&str; 3] = ["## Decisions", "## Roles", "## Continuity"];

/// The documents that must link the governance document.
const GOVERNANCE_LINKED_FROM: [&str; 2] = ["README.md", "CONTRIBUTING.md"];

/// The problems of the governance document, of text `governance` (`None` if
/// it is missing), and of its links from README.md and CONTRIBUTING.md, of
/// texts `readme` and `contributing`: one per missing item.
fn governance_problems(governance: Option<&str>, readme: &str, contributing: &str) -> Vec<String> {
    let mut problems = match governance {
        None => vec![format!("{GOVERNANCE}: missing")],
        Some(text) => section_problems(GOVERNANCE, text, &GOVERNANCE_SECTIONS),
    };
    for (doc, text) in GOVERNANCE_LINKED_FROM
        .into_iter()
        .zip([readme, contributing])
    {
        if !links_relatively(doc, text, GOVERNANCE) {
            problems.push(format!("{doc}: no link to {GOVERNANCE}"));
        }
    }
    problems
}

#[test]
fn lib_doc_018_governance_has_its_sections_and_is_linked() {
    let governance = read_optional(GOVERNANCE);
    let mut problems = governance_problems(
        governance.as_deref(),
        &read("README.md"),
        &read("CONTRIBUTING.md"),
    );
    if let Some(text) = &governance {
        problems.extend(long_block_problems(GOVERNANCE, &markdown_lines(text)));
    }
    assert!(
        problems.is_empty(),
        "LIB-DOC-018: {GOVERNANCE} must exist with the sections {GOVERNANCE_SECTIONS:?} in that \
         order, no prose paragraph or list item in it may run over {MAX_LINES} display lines \
         (docs/style.md), and {GOVERNANCE_LINKED_FROM:?} must each link it by a relative path. \
         Found: {problems:#?}"
    );
}

#[test]
fn lib_doc_018_the_governance_check_reports_each_problem() {
    let good = "# Governance\n\nWho decides.\n\n## Decisions\n\nD.\n\n### A sub-section\n\n\
                ## Roles\n\nR.\n\n## Continuity\n\nC.\n";
    let readme = "# libSACM\n\nSee [governance](GOVERNANCE.md).\n";
    let contributing = "Read [how decisions are made](./GOVERNANCE.md#decisions).\n";
    assert_eq!(
        governance_problems(Some(good), readme, contributing),
        Vec::<String>::new(),
        "LIB-DOC-018: a document with the three sections in order, linked relatively from both \
         files (with `./` and a fragment), has no problem"
    );

    let out_of_order = good
        .replace("## Roles", "## SWAP")
        .replace("## Continuity", "## Roles")
        .replace("## SWAP", "## Continuity");
    let cases: [(&str, Option<String>, &str, &str, String); 8] = [
        (
            "a missing document",
            None,
            readme,
            contributing,
            format!("{GOVERNANCE}: missing"),
        ),
        (
            "a missing section",
            Some(good.replace("## Roles", "## People")),
            readme,
            contributing,
            format!("{GOVERNANCE}: no `## Roles` section"),
        ),
        (
            "a section at level 3, not 2",
            Some(good.replace("## Continuity", "### Continuity")),
            readme,
            contributing,
            format!("{GOVERNANCE}: no `## Continuity` section"),
        ),
        (
            "a section heading only inside a code fence",
            Some(good.replace("## Decisions", "```text\n## Decisions\n```")),
            readme,
            contributing,
            format!("{GOVERNANCE}: no `## Decisions` section"),
        ),
        (
            "sections out of order",
            Some(out_of_order),
            readme,
            contributing,
            format!("{GOVERNANCE}: the sections are not in the order {GOVERNANCE_SECTIONS:?}"),
        ),
        (
            "README.md naming the file in a code span, not a link",
            Some(good.to_owned()),
            "See `GOVERNANCE.md`.\n",
            contributing,
            format!("README.md: no link to {GOVERNANCE}"),
        ),
        (
            "README.md linking another file",
            Some(good.to_owned()),
            "See [governance](docs/GOVERNANCE.md).\n",
            contributing,
            format!("README.md: no link to {GOVERNANCE}"),
        ),
        (
            "CONTRIBUTING.md without a link",
            Some(good.to_owned()),
            readme,
            "Open a pull request.\n",
            format!("CONTRIBUTING.md: no link to {GOVERNANCE}"),
        ),
    ];
    for (what, governance, readme, contributing, problem) in cases {
        assert_eq!(
            governance_problems(governance.as_deref(), readme, contributing),
            [problem],
            "LIB-DOC-018: {what} must be reported, once, and nothing else"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-DOC-019: the one-year roadmap
// ---------------------------------------------------------------------------

/// The roadmap (LIB-DOC-019).
const ROADMAP: &str = "docs/roadmap.md";

/// The level-2 sections of the roadmap, in order.
const ROADMAP_SECTIONS: [&str; 2] = ["## Planned", "## Not planned"];

/// The fewest days the roadmap's horizon may lie after its review date.
const MIN_HORIZON_DAYS: i64 = 365;

/// The days from 1970-01-01 to the proleptic Gregorian date `year`-`month`-
/// `day` (H. Hinnant's `days_from_civil`); the date must be valid.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date `YYYY-MM-DD` as days from 1970-01-01, or `None` if `text` is not
/// a valid date in that form.
fn parse_date(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || !text.is_ascii() || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = &text[from..to];
        if digits.bytes().all(|b| b.is_ascii_digit()) {
            digits.parse().ok()
        } else {
            None
        }
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days_in_month)
        .contains(&day)
        .then(|| days_from_civil(year, month, day))
}

/// The date of the line `<label>: YYYY-MM-DD`, a trailing `.` optional, as
/// days from 1970-01-01; `None` for any other line.
fn dated_line(line: &str, label: &str) -> Option<i64> {
    let date = line.trim().strip_prefix(label)?.strip_prefix(':')?.trim();
    parse_date(date.strip_suffix('.').unwrap_or(date))
}

/// The opening paragraph of a Markdown text: its first run of non-blank lines
/// that are not headings, each trimmed.
fn opening_paragraph(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .skip_while(|line| line.is_empty() || is_heading(line))
        .take_while(|line| !line.is_empty() && !is_heading(line))
        .collect()
}

/// The problems of the roadmap, of text `roadmap` (`None` if it is missing),
/// and of its link from README.md, of text `readme`: one per missing item.
fn roadmap_problems(roadmap: Option<&str>, readme: &str) -> Vec<String> {
    let mut problems = Vec::new();
    match roadmap {
        None => problems.push(format!("{ROADMAP}: missing")),
        Some(text) => {
            let opening = opening_paragraph(text);
            let reviewed = opening
                .first()
                .and_then(|line| dated_line(line, "Reviewed"));
            let horizon = opening.iter().find_map(|line| dated_line(line, "Horizon"));
            if reviewed.is_none() {
                problems.push(format!(
                    "{ROADMAP}: the opening paragraph does not start with a \
                     `Reviewed: YYYY-MM-DD` line"
                ));
            }
            if horizon.is_none() {
                problems.push(format!(
                    "{ROADMAP}: the opening paragraph has no `Horizon: YYYY-MM-DD` line"
                ));
            }
            if let (Some(reviewed), Some(horizon)) = (reviewed, horizon) {
                let days = horizon - reviewed;
                if days < MIN_HORIZON_DAYS {
                    problems.push(format!(
                        "{ROADMAP}: the horizon is {days} days after the review date, fewer \
                         than {MIN_HORIZON_DAYS}"
                    ));
                }
            }
            problems.extend(section_problems(ROADMAP, text, &ROADMAP_SECTIONS));
        }
    }
    if !links_relatively("README.md", readme, ROADMAP) {
        problems.push(format!("README.md: no link to {ROADMAP}"));
    }
    problems
}

#[test]
fn lib_doc_019_the_roadmap_has_its_sections_horizon_and_link() {
    let roadmap = read_optional(ROADMAP);
    let mut problems = roadmap_problems(roadmap.as_deref(), &read("README.md"));
    if let Some(text) = &roadmap {
        problems.extend(long_block_problems(ROADMAP, &markdown_lines(text)));
    }
    assert!(
        problems.is_empty(),
        "LIB-DOC-019: {ROADMAP} must exist, open with a `Reviewed: YYYY-MM-DD` line and a \
         `Horizon: YYYY-MM-DD` line at least {MIN_HORIZON_DAYS} days after it, have the sections \
         {ROADMAP_SECTIONS:?} in that order, no prose paragraph or list item in it may run over \
         {MAX_LINES} display lines (docs/style.md), and README.md must link it by a relative \
         path. Found: {problems:#?}"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_doc_019_the_roadmap_check_reports_each_problem() {
    // The date reader: day counts across leap years, and invalid dates.
    assert_eq!(
        parse_date("1970-01-01"),
        Some(0),
        "LIB-DOC-019: 1970-01-01 is day 0"
    );
    for (from, to, days) in [
        ("2025-12-09", "2026-12-09", 365),
        ("2023-12-09", "2024-12-09", 366),
        ("2027-03-01", "2028-03-01", 366),
        ("1999-03-01", "2000-03-01", 366),
        ("1899-03-01", "1900-03-01", 365),
    ] {
        assert_eq!(
            parse_date(to).zip(parse_date(from)).map(|(t, f)| t - f),
            Some(days),
            "LIB-DOC-019: {from} to {to} is {days} days"
        );
    }
    for invalid in [
        "2027-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-04-31",
        "2026-12-00",
        "2026-1-09",
        "2026/12/09",
        "2026-12-9x",
        "+026-12-09",
    ] {
        assert_eq!(
            parse_date(invalid),
            None,
            "LIB-DOC-019: `{invalid}` is not a date"
        );
    }
    assert!(
        parse_date("2000-02-29").is_some() && parse_date("2028-02-29").is_some(),
        "LIB-DOC-019: 2000-02-29 and 2028-02-29 are dates"
    );

    let good = "# Roadmap\n\nReviewed: 2026-12-09.\nHorizon: 2027-12-09.\n\nWhat we intend.\n\n\
                ## Planned\n\n- SACM 2.4.\n\n## Not planned\n\n- A GUI.\n";
    let readme = "# libSACM\n\nSee the [roadmap](docs/roadmap.md).\n";
    assert_eq!(
        roadmap_problems(Some(good), readme),
        Vec::<String>::new(),
        "LIB-DOC-019: a roadmap reviewed 2026-12-09 with the horizon 2027-12-09, exactly \
         {MIN_HORIZON_DAYS} days later, its sections in order and linked from README.md, has no \
         problem"
    );
    for (what, roadmap) in [
        (
            "dates without a trailing `.`",
            good.replace("2026-12-09.", "2026-12-09")
                .replace("2027-12-09.", "2027-12-09"),
        ),
        (
            "a horizon 365 days later across a leap day",
            good.replace("2026-12-09", "2027-03-01")
                .replace("2027-12-09", "2028-02-29"),
        ),
        (
            "a horizon more than a year later",
            good.replace("2027-12-09", "2028-06-30"),
        ),
    ] {
        assert_eq!(
            roadmap_problems(Some(&roadmap), readme),
            Vec::<String>::new(),
            "LIB-DOC-019: {what} must be accepted"
        );
    }

    let no_reviewed = format!(
        "{ROADMAP}: the opening paragraph does not start with a `Reviewed: YYYY-MM-DD` line"
    );
    let no_horizon = format!("{ROADMAP}: the opening paragraph has no `Horizon: YYYY-MM-DD` line");
    let short = |days: i64| {
        format!(
            "{ROADMAP}: the horizon is {days} days after the review date, fewer than \
             {MIN_HORIZON_DAYS}"
        )
    };
    let out_of_order = good
        .replace("## Planned", "## SWAP")
        .replace("## Not planned", "## Planned")
        .replace("## SWAP", "## Not planned");
    let cases: Vec<(&str, Option<String>, &str, String)> = vec![
        (
            "a missing roadmap",
            None,
            readme,
            format!("{ROADMAP}: missing"),
        ),
        (
            "a missing Reviewed line",
            Some(good.replace("Reviewed: 2026-12-09.\n", "")),
            readme,
            no_reviewed.clone(),
        ),
        (
            "a Reviewed line that is not the first of the opening paragraph",
            Some(good.replace("Reviewed:", "Intro.\nReviewed:")),
            readme,
            no_reviewed.clone(),
        ),
        (
            "a Reviewed line with an invalid date",
            Some(good.replace("2026-12-09", "2026-02-30")),
            readme,
            no_reviewed,
        ),
        (
            "a missing Horizon line",
            Some(good.replace("Horizon: 2027-12-09.\n", "")),
            readme,
            no_horizon.clone(),
        ),
        (
            "a Horizon line after the opening paragraph",
            Some(good.replace("Horizon: 2027-12-09.\n", "\nHorizon: 2027-12-09.\n")),
            readme,
            no_horizon.clone(),
        ),
        (
            "a Horizon line with an invalid date",
            Some(good.replace("2027-12-09", "2027-02-29")),
            readme,
            no_horizon,
        ),
        (
            "a horizon 364 days after the review date",
            Some(good.replace("2027-12-09", "2027-12-08")),
            readme,
            short(364),
        ),
        (
            "a horizon 364 days later across a leap day",
            Some(
                good.replace("2026-12-09", "2027-03-01")
                    .replace("2027-12-09", "2028-02-28"),
            ),
            readme,
            short(364),
        ),
        (
            "a horizon before the review date",
            Some(good.replace("2027-12-09", "2026-12-01")),
            readme,
            short(-8),
        ),
        (
            "a missing Not planned section",
            Some(good.replace("## Not planned", "## Later")),
            readme,
            format!("{ROADMAP}: no `## Not planned` section"),
        ),
        (
            "a missing Planned section",
            Some(good.replace("## Planned", "## Intended")),
            readme,
            format!("{ROADMAP}: no `## Planned` section"),
        ),
        (
            "sections out of order",
            Some(out_of_order),
            readme,
            format!("{ROADMAP}: the sections are not in the order {ROADMAP_SECTIONS:?}"),
        ),
        (
            "README.md naming the roadmap in a code span, not a link",
            Some(good.to_owned()),
            "See `docs/roadmap.md`.\n",
            format!("README.md: no link to {ROADMAP}"),
        ),
        (
            "README.md linking another file",
            Some(good.to_owned()),
            "See the [roadmap](roadmap.md).\n",
            format!("README.md: no link to {ROADMAP}"),
        ),
    ];
    for (what, roadmap, readme, problem) in cases {
        assert_eq!(
            roadmap_problems(roadmap.as_deref(), readme),
            [problem],
            "LIB-DOC-019: {what} must be reported, once, and nothing else"
        );
    }
}

// ---------------------------------------------------------------------------
// Slice 0125: what the docs say of the fuzz smoke run (LIB-QA-040), of
// installing the CLI and of `test-support` (LIB-DOC-020), of the no-I/O
// deny-list (LIB-SEC-025) and of a replaced output (LIB-CLI-012)
// ---------------------------------------------------------------------------

/// The prose blocks of a Markdown document, in document order, each as one
/// line: every paragraph, every list item without its nested items, and
/// every table row. Code, headings and other markup are left out.
fn text_blocks(text: &str) -> Vec<String> {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let kinds = classify(&lines);
    // Each block by the index of its first line.
    let mut blocks: BTreeMap<usize, String> = BTreeMap::new();
    let mut paragraph: Option<usize> = None;
    let mut items: BTreeMap<usize, usize> = BTreeMap::new();
    for (index, (line, kind)) in lines.iter().zip(&kinds).enumerate() {
        let first = match kind {
            LineKind::Prose => Some(*paragraph.get_or_insert(index)),
            LineKind::Item(number) => {
                paragraph = None;
                Some(*items.entry(*number).or_insert(index))
            }
            LineKind::Other if line.trim_start().starts_with('|') => {
                paragraph = None;
                Some(index)
            }
            LineKind::Blank | LineKind::Other => {
                paragraph = None;
                None
            }
        };
        if let Some(first) = first {
            let block = blocks.entry(first).or_default();
            if !block.is_empty() {
                block.push(' ');
            }
            block.push_str(line.trim());
        }
    }
    blocks.into_values().collect()
}

/// `text` as the phrase checks compare it: lower-cased, without backticks
/// and asterisks, with a typographic apostrophe as `'`, and with each run of
/// white space as one space.
fn normalised(text: &str) -> String {
    let text: String = text
        .chars()
        .filter(|c| *c != '`' && *c != '*')
        .map(|c| if c == '\u{2019}' { '\'' } else { c })
        .collect();
    text.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The sentences of a normalised block: it split after each `. `.
fn sentences(block: &str) -> Vec<&str> {
    block
        .split(". ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The phrases of `phrases` the normalised `text` does not hold.
fn missing_phrases<'a>(text: &str, phrases: &[&'a str]) -> Vec<&'a str> {
    let text = normalised(text);
    phrases
        .iter()
        .copied()
        .filter(|phrase| !text.contains(phrase))
        .collect()
}

/// The problems of `rel` when no block of `text` holds every phrase of
/// `phrases` (normalised): one problem naming the phrases.
fn phrase_block_problems(rel: &str, text: &str, what: &str, phrases: &[&str]) -> Vec<String> {
    let found = text_blocks(text)
        .iter()
        .any(|block| missing_phrases(block, phrases).is_empty());
    if found {
        Vec::new()
    } else {
        vec![format!(
            "{rel}: no paragraph, list item or table row {what} with each of {phrases:?}"
        )]
    }
}

/// LIB-QA-040: the documents that must call the fuzz smoke run a required
/// check.
const FUZZ_SMOKE_DOCS: [&str; 3] = ["CONTRIBUTING.md", GOVERNANCE, "fuzz/README.md"];

/// LIB-QA-040: the number of main's required checks (ADR 0046 amendment 1).
const REQUIRED_CHECK_COUNT: usize = 17;

/// Whether a normalised sentence says that what it is about advises, or is
/// no required check: a word starting `advis`, or `required` with `not`,
/// `nor`, `neither`, `isn't` or `aren't`. `cannot` is not `not`.
fn denies_required(sentence: &str) -> bool {
    let words: Vec<&str> = sentence
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().any(|word| word.starts_with("advis"))
        || (words.contains(&"required")
            && words
                .iter()
                .any(|word| matches!(*word, "not" | "nor" | "neither" | "isn't" | "aren't")))
}

/// Whether a normalised sentence is about the fuzz smoke run: it mentions
/// fuzzing, as every sentence of `fuzz/README.md` does, and it is not only
/// about the weekly run (it names `weekly` or `fuzz.yml`, and neither
/// `smoke` nor a pull request).
fn about_fuzz_smoke(sentence: &str, fuzz_doc: bool) -> bool {
    let weekly_only = (sentence.contains("weekly") || sentence.contains("fuzz.yml"))
        && !sentence.contains("smoke")
        && !sentence.contains("pull request");
    (fuzz_doc || sentence.contains("fuzz")) && !weekly_only
}

/// LIB-QA-040: the problems of the document `rel` of text `text`: each
/// sentence about the fuzz smoke run that calls it advisory or no required
/// check, and the lack of a sentence that names `fuzz (smoke)` and calls it
/// a required check.
fn fuzz_smoke_doc_problems(rel: &str, text: &str) -> Vec<String> {
    let fuzz_doc = rel.starts_with("fuzz/");
    let mut problems = Vec::new();
    let mut says_required = false;
    for block in text_blocks(text) {
        let block = normalised(&block);
        for sentence in sentences(&block) {
            let denies = denies_required(sentence);
            if denies && about_fuzz_smoke(sentence, fuzz_doc) {
                problems.push(format!(
                    "{rel}: \"{sentence}\" says the fuzz smoke run is advisory or no required check"
                ));
            }
            if !denies && sentence.contains("fuzz (smoke)") && sentence.contains("required check") {
                says_required = true;
            }
        }
    }
    if !says_required {
        problems.push(format!(
            "{rel}: no sentence names `fuzz (smoke)` and calls it a required check"
        ));
    }
    problems
}

/// LIB-QA-040: the problems of `GOVERNANCE.md`'s required-checks item, the
/// list item (with its nested items) that opens with `- **N required CI
/// checks.**`: N must be [`REQUIRED_CHECK_COUNT`], and the item must name
/// `fuzz (smoke)` in a code span.
fn governance_fuzz_smoke_problems(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|line| line.starts_with("- **") && line.contains(" required CI checks.**"))
    else {
        return vec![format!(
            "{GOVERNANCE}: no list item opens with `- **N required CI checks.**`"
        )];
    };
    let item = std::iter::once(lines[start])
        .chain(
            lines[start + 1..]
                .iter()
                .copied()
                .take_while(|line| !line.trim().is_empty() && indent(line) > 0),
        )
        .collect::<Vec<_>>()
        .join(" ");
    let mut problems = Vec::new();
    let count = item["- **".len()..]
        .split(' ')
        .next()
        .and_then(|n| n.parse::<usize>().ok());
    if count != Some(REQUIRED_CHECK_COUNT) {
        problems.push(format!(
            "{GOVERNANCE}: the required-checks item counts {count:?}, not {REQUIRED_CHECK_COUNT}"
        ));
    }
    if !item.contains("`fuzz (smoke)`") {
        problems.push(format!(
            "{GOVERNANCE}: the required-checks item does not name `fuzz (smoke)`"
        ));
    }
    problems
}

#[test]
fn lib_qa_040_the_docs_call_the_fuzz_smoke_run_a_required_check() {
    let good = "## Fuzzing\n\n- **Fuzzing:** CI fuzzes each pull request that changes code \
                (`fuzz (smoke)`, a required check).\n- A pull request cannot merge while \
                `fuzz (smoke)` fails.\n\nThe weekly `fuzz.yml` run and coverage are reports, \
                not required checks.\n";
    assert_eq!(
        fuzz_smoke_doc_problems("CONTRIBUTING.md", good),
        Vec::<String>::new(),
        "LIB-QA-040: a document that calls `fuzz (smoke)` a required check, and only the weekly \
         run and coverage not required, has no problem"
    );
    for (what, rel, text, count) in [
        (
            "\"Neither the fuzz run nor coverage is a required check\"",
            "CONTRIBUTING.md",
            format!("{good}\nNeither the fuzz run nor coverage is a required check.\n"),
            1,
        ),
        (
            "a pull-request fuzz run and coverage that \"are not required checks\"",
            GOVERNANCE,
            format!(
                "{good}\n- **Fuzzing.** CI fuzzes each pull request that changes code, and \
                 weekly, and its coverage job fails below 98% of `sacm`'s lines; those two are \
                 not required checks.\n"
            ),
            1,
        ),
        (
            "\"It advises; it is not a required check.\" in the fuzz README",
            "fuzz/README.md",
            "- **Pull requests:** the `fuzz (smoke)` job of `ci.yml` runs `xmi_read` for 60 \
             seconds. It advises; it is not a required check.\n"
                .to_owned(),
            2,
        ),
        (
            "no sentence that calls `fuzz (smoke)` a required check",
            "CONTRIBUTING.md",
            "CI fuzzes each pull request briefly (`fuzz (smoke)`).\n".to_owned(),
            1,
        ),
    ] {
        let problems = fuzz_smoke_doc_problems(rel, &text);
        assert_eq!(
            problems.len(),
            count,
            "LIB-QA-040: {what} must give {count} problem(s); found {problems:#?}"
        );
    }
    let governance = "## Decisions\n\n- **17 required CI checks.** Each pull request needs:\n  \
                      - `rustfmt`, `clippy`;\n  - `fuzz (smoke)` and `zizmor`.\n- **Next.**\n";
    assert_eq!(
        governance_fuzz_smoke_problems(governance),
        Vec::<String>::new(),
        "LIB-QA-040: a required-checks item that counts 17 and names `fuzz (smoke)` in a nested \
         item has no problem"
    );
    for (what, text) in [
        ("a count of 16", governance.replace("**17 ", "**16 ")),
        (
            "no `fuzz (smoke)`",
            governance.replace("`fuzz (smoke)` and ", ""),
        ),
        (
            "no required-checks item",
            governance.replace(" required CI checks.**", " checks.**"),
        ),
    ] {
        assert_eq!(
            governance_fuzz_smoke_problems(&text).len(),
            1,
            "LIB-QA-040: {what} in {GOVERNANCE} must be reported once"
        );
    }

    let mut problems = Vec::new();
    for rel in FUZZ_SMOKE_DOCS {
        problems.extend(fuzz_smoke_doc_problems(rel, &read(rel)));
    }
    problems.extend(governance_fuzz_smoke_problems(&read(GOVERNANCE)));
    assert!(
        problems.is_empty(),
        "LIB-QA-040: {FUZZ_SMOKE_DOCS:?} must call `fuzz (smoke)` a required check and never \
         call the fuzz run of pull requests advisory or not required (a sentence that says a \
         check is not required names only the weekly `fuzz.yml` run or coverage), and \
         {GOVERNANCE} must count {REQUIRED_CHECK_COUNT} required CI checks and name \
         `fuzz (smoke)`. Found: {problems:#?}"
    );
}

/// LIB-DOC-020: the directories whose Markdown the install check skips: the
/// slice and verification records, and the matrix, whose requirement text
/// quotes the command it forbids.
const INSTALL_CHECK_SKIPS: [&str; 3] = ["docs/slices/", "docs/verification/", "docs/matrix/"];

/// LIB-DOC-020: the Markdown files git tracks, or would track (untracked
/// and not ignored, so never `target/`), outside [`INSTALL_CHECK_SKIPS`],
/// sorted.
fn install_check_files() -> Vec<String> {
    let output = std::process::Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(repository_root())
        .output()
        .unwrap_or_else(|e| panic!("LIB-DOC-020: cannot run `git ls-files`: {e}"));
    assert!(
        output.status.success(),
        "LIB-DOC-020: `git ls-files` failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let list = String::from_utf8(output.stdout).unwrap_or_else(|e| {
        panic!("LIB-DOC-020: `git ls-files` printed a path that is not UTF-8: {e}")
    });
    let files: BTreeSet<String> = list
        .split('\0')
        .filter(|path| {
            Path::new(path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                && !INSTALL_CHECK_SKIPS
                    .iter()
                    .any(|skip| path.starts_with(skip))
        })
        .map(str::to_owned)
        .collect();
    files.into_iter().collect()
}

/// LIB-DOC-020: each `cargo install` of `sacm-cli` in `text` that does not
/// pass `--locked`, as `rel:line: command`. The command runs to the end of
/// its line or code span.
fn unlocked_installs(rel: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        for (at, _) in line.match_indices("cargo install") {
            let command = line[at..].split('`').next().unwrap_or_default();
            let tokens: Vec<&str> = command
                .split_whitespace()
                .map(|token| token.trim_end_matches(['.', ',', ';', ':', ')']))
                .collect();
            let installs_cli = tokens
                .iter()
                .any(|token| *token == "sacm-cli" || token.starts_with("sacm-cli@"));
            if installs_cli && !tokens.contains(&"--locked") {
                found.push(format!("{rel}:{}: {}", index + 1, command.trim()));
            }
        }
    }
    found
}

#[test]
fn lib_doc_020_cargo_install_sacm_cli_is_locked() {
    let good = "```sh\n$ cargo install sacm-cli --locked\ncargo install --locked sacm-cli@0.7.0\n\
                cargo install cargo-fuzz --version 0.13.2\n```\n\nOr run \
                `cargo install sacm-cli --locked`, then `cargo install sacm-cli-extra`.\n";
    assert_eq!(
        unlocked_installs("README.md", good),
        Vec::<String>::new(),
        "LIB-DOC-020: installs of sacm-cli with `--locked`, and of other crates, are fine"
    );
    for (what, text) in [
        ("a shell line", "```sh\n$ cargo install sacm-cli\n```\n"),
        (
            "a code span",
            "Run `cargo install sacm-cli`, then `--locked` elsewhere.\n",
        ),
        ("a pinned version", "cargo install sacm-cli@0.7.0\n"),
        ("prose", "Install it with cargo install sacm-cli.\n"),
    ] {
        assert_eq!(
            unlocked_installs("README.md", text).len(),
            1,
            "LIB-DOC-020: {what} without `--locked` must be reported once"
        );
    }

    let files = install_check_files();
    assert!(
        files.iter().any(|file| file == "README.md")
            && files.iter().any(|file| file == "crates/sacm-cli/README.md"),
        "LIB-DOC-020: the check reads the READMEs; it found {files:?}"
    );
    let problems: Vec<String> = files
        .iter()
        .filter_map(|rel| read_optional(rel).map(|text| unlocked_installs(rel, &text)))
        .flatten()
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-DOC-020: every `cargo install` of sacm-cli in a Markdown file outside \
         {INSTALL_CHECK_SKIPS:?} must pass `--locked`, so the tool is built with the \
         dependency versions CI checked. Found: {problems:#?}"
    );
}

/// LIB-DOC-020: what the `test-support` feature's comment, the crate docs'
/// `test-support` bullet and the threat model say of it, normalised: it
/// changes a document without `edit`'s checks, it is for `sacm`'s own
/// tests, and it is outside the security claim.
const TEST_SUPPORT_PHRASES: [&str; 3] = [
    "without edit's checks",
    "sacm's own tests",
    "outside the security claim",
];

/// The comment lines directly above the line `<feature> = ` of `manifest`,
/// without their `#`, joined by spaces.
fn feature_comment(manifest: &str, feature: &str) -> String {
    let lines: Vec<&str> = manifest.lines().collect();
    let head = format!("{feature} =");
    let Some(at) = lines.iter().position(|line| line.starts_with(&head)) else {
        return String::new();
    };
    let mut comment: Vec<&str> = lines[..at]
        .iter()
        .rev()
        .take_while(|line| line.trim_start().starts_with('#'))
        .map(|line| line.trim().trim_start_matches('#').trim())
        .collect();
    comment.reverse();
    comment.join(" ")
}

/// The crate docs' bullet of `lib_rs` whose text starts with `marker`: its
/// line and the lines indented under it, joined by spaces.
fn crate_doc_bullet(lib_rs: &str, marker: &str) -> String {
    let lines: Vec<String> = inner_doc_lines(lib_rs)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    let Some(at) = lines
        .iter()
        .position(|line| line.trim_start().starts_with(marker))
    else {
        return String::new();
    };
    let base = indent(&lines[at]);
    std::iter::once(lines[at].as_str())
        .chain(
            lines[at + 1..]
                .iter()
                .take_while(|line| !line.trim().is_empty() && indent(line) > base)
                .map(String::as_str),
        )
        .collect::<Vec<_>>()
        .join(" ")
}

/// LIB-DOC-020: the problems of the three places that describe
/// `test-support`: each must hold every phrase of [`TEST_SUPPORT_PHRASES`].
fn test_support_problems(manifest: &str, lib_rs: &str, threat_model: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (place, text) in [
        (
            "crates/sacm/Cargo.toml: the comment above `test-support`",
            feature_comment(manifest, "test-support"),
        ),
        (
            "crates/sacm/src/lib.rs: the `test-support` bullet",
            crate_doc_bullet(lib_rs, "- **`test-support`.**"),
        ),
    ] {
        let missing = missing_phrases(&text, &TEST_SUPPORT_PHRASES);
        if !missing.is_empty() {
            problems.push(format!("{place} lacks {missing:?}"));
        }
    }
    problems.extend(phrase_block_problems(
        THREAT_MODEL,
        threat_model,
        "on `test-support`",
        &TEST_SUPPORT_PHRASES,
    ));
    problems
}

#[test]
fn lib_doc_020_test_support_is_outside_the_security_claim() {
    let manifest = "[features]\n# Public seams that change a document without `edit`'s checks, for\n\
                    # `sacm`'s own tests only; outside the security claim.\ntest-support = []\n";
    let lib_rs = "//! - **`serde`.** Serde.\n//! - **`test-support`.** It changes a document \
                  without `edit`'s\n//!   checks, for `sacm`'s own tests only, and is outside \
                  the security claim.\n//!   - `Document::insert`.\n//!\n//! Next.\n";
    let threat_model = "- **`test-support`.** A caller that enables it can change a document \
                        without `edit`'s checks. It is for `sacm`'s own tests and outside the \
                        security claim.\n";
    assert_eq!(
        test_support_problems(manifest, lib_rs, threat_model),
        Vec::<String>::new(),
        "LIB-DOC-020: the three places that say each phrase have no problem"
    );
    for (what, problems) in [
        (
            "the comment above another feature",
            test_support_problems(
                &manifest.replace("test-support = []", "serde = []\ntest-support = []"),
                lib_rs,
                threat_model,
            ),
        ),
        (
            "the bullet without the claim",
            test_support_problems(
                manifest,
                &lib_rs.replace("outside the security claim", "unstable"),
                threat_model,
            ),
        ),
        (
            "the threat model's phrases split between blocks",
            test_support_problems(
                manifest,
                lib_rs,
                &threat_model.replace(". It is for", ".\n\nIt is for"),
            ),
        ),
    ] {
        assert_eq!(
            problems.len(),
            1,
            "LIB-DOC-020: {what} must be reported once; found {problems:#?}"
        );
    }

    let problems = test_support_problems(
        &read("crates/sacm/Cargo.toml"),
        &read(CRATE_ROOT),
        &read(THREAT_MODEL),
    );
    assert!(
        problems.is_empty(),
        "LIB-DOC-020: the `test-support` comment in crates/sacm/Cargo.toml, its bullet in the \
         crate docs and a block of {THREAT_MODEL} must each say {TEST_SUPPORT_PHRASES:?}. \
         Found: {problems:#?}"
    );
}

/// LIB-DOC-020: what the threat model says to a crate that depends on
/// `sacm`, normalised.
const DEPENDENT_PHRASES: [&str; 3] = ["resolves its own versions", "cargo-deny", "cargo-audit"];

#[test]
fn lib_doc_020_the_threat_model_says_a_dependent_crate_checks_its_own_versions() {
    let good = "| Dependencies | A crate that depends on `sacm` resolves its own versions: run \
                cargo-deny or cargo-audit on it | LIB-DOC-020 |\n";
    assert_eq!(
        phrase_block_problems(
            THREAT_MODEL,
            good,
            "on dependent crates",
            &DEPENDENT_PHRASES
        ),
        Vec::<String>::new(),
        "LIB-DOC-020: a table row with the three phrases has no problem"
    );
    assert_eq!(
        phrase_block_problems(
            THREAT_MODEL,
            &good.replace("cargo-audit", "an audit"),
            "on dependent crates",
            &DEPENDENT_PHRASES
        )
        .len(),
        1,
        "LIB-DOC-020: a row without cargo-audit must be reported"
    );
    let problems = phrase_block_problems(
        THREAT_MODEL,
        &read(THREAT_MODEL),
        "on dependent crates",
        &DEPENDENT_PHRASES,
    );
    assert!(
        problems.is_empty(),
        "LIB-DOC-020: {THREAT_MODEL} must say that a crate that depends on `sacm` resolves its \
         own versions and should run cargo-deny or cargo-audit itself. Found: {problems:#?}"
    );
}

/// LIB-SEC-025: what the threat model's "No I/O" item says of the deny-list,
/// normalised.
const NO_IO_PHRASES: [&str; 2] = ["sacm's own code", "not linted"];

/// LIB-SEC-025: the problems of the threat model's "No I/O" list item.
fn no_io_problems(threat_model: &str) -> Vec<String> {
    let blocks: Vec<String> = text_blocks(threat_model)
        .iter()
        .map(|block| normalised(block))
        .filter(|block| block.starts_with("- no i/o."))
        .collect();
    match blocks.as_slice() {
        [item] => {
            let missing = missing_phrases(item, &NO_IO_PHRASES);
            if missing.is_empty() {
                Vec::new()
            } else {
                vec![format!(
                    "{THREAT_MODEL}: the \"No I/O\" item lacks {missing:?}"
                )]
            }
        }
        _ => vec![format!(
            "{THREAT_MODEL}: {} list items open with **No I/O.**, not one",
            blocks.len()
        )],
    }
}

#[test]
fn lib_sec_025_the_threat_model_says_dependencies_are_trusted_not_linted() {
    let good = "- **No I/O.** The library touches no file. Clippy denies those APIs in `sacm`'s \
                own code; dependencies are trusted, not linted.\n- **No `unsafe`.**\n";
    assert_eq!(
        no_io_problems(good),
        Vec::<String>::new(),
        "LIB-SEC-025: a No I/O item with both phrases has no problem"
    );
    for (what, text) in [
        ("no scope", good.replace("in `sacm`'s own code", "")),
        (
            "no word on dependencies",
            good.replace("trusted, not linted", "trusted"),
        ),
        ("no No I/O item", good.replace("**No I/O.**", "**I/O.**")),
    ] {
        assert_eq!(
            no_io_problems(&text).len(),
            1,
            "LIB-SEC-025: {what} must be reported once"
        );
    }
    let problems = no_io_problems(&read(THREAT_MODEL));
    assert!(
        problems.is_empty(),
        "LIB-SEC-025: {THREAT_MODEL}'s \"No I/O\" item must say that the deny-list covers \
         `sacm`'s own code and that dependencies are trusted, not linted ({NO_IO_PHRASES:?}). \
         Found: {problems:#?}"
    );
}

/// LIB-CLI-012: what the CLI README and the threat model say a replaced
/// output gets, normalised: the owner, group and access-control list of a
/// new file.
const REPLACED_OUTPUT_PHRASES: [&str; 3] = ["owner", "group", "access-control list"];

/// LIB-CLI-012: the documents that say what a replaced output keeps.
const REPLACED_OUTPUT_DOCS: [&str; 2] = ["crates/sacm-cli/README.md", THREAT_MODEL];

#[test]
fn lib_cli_012_the_docs_say_a_replaced_output_takes_a_new_files_owner_group_and_acl() {
    let good = "- `<out>` keeps its permission bits, without setuid, setgid or sticky; its owner, \
                group and access-control list become those a new file gets in its directory.\n";
    assert_eq!(
        phrase_block_problems(
            "README.md",
            good,
            "on a replaced output",
            &REPLACED_OUTPUT_PHRASES
        ),
        Vec::<String>::new(),
        "LIB-CLI-012: an item with the three phrases has no problem"
    );
    assert_eq!(
        phrase_block_problems(
            "README.md",
            "- `<out>` keeps its permission bits, not its owner.\n",
            "on a replaced output",
            &REPLACED_OUTPUT_PHRASES
        )
        .len(),
        1,
        "LIB-CLI-012: the 0.7.0 wording, which names only the owner, must be reported"
    );
    let problems: Vec<String> = REPLACED_OUTPUT_DOCS
        .iter()
        .flat_map(|rel| {
            phrase_block_problems(
                rel,
                &read(rel),
                "on a replaced output",
                &REPLACED_OUTPUT_PHRASES,
            )
        })
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-CLI-012: {REPLACED_OUTPUT_DOCS:?} must each say, in one paragraph, list item or \
         table row, that a replaced output takes the owner, group and access-control list a new \
         file gets in its directory. Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// Slice 0126: the threat model's trust boundaries and the security case
// (LIB-SEC-024), the record of the 0.7.0 security review (LIB-DOC-024) and
// the record of the first Assurance Forge review (LIB-DOC-021)
// ---------------------------------------------------------------------------

/// The text of the section headed exactly `heading` (`## ...`) in `text`:
/// its lines up to the next `#` or `##` heading outside code fences. `None`
/// if no line of `text` is `heading`.
fn section_text(text: &str, heading: &str) -> Option<String> {
    let mut in_fence = false;
    let mut inside = false;
    let mut found = false;
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let fence_line = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        if !in_fence && !fence_line && (line.starts_with("# ") || line.starts_with("## ")) {
            if inside {
                break;
            }
            if line.trim_end() == heading {
                inside = true;
                found = true;
                continue;
            }
        }
        if fence_line {
            in_fence = !in_fence;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    found.then_some(out)
}

/// The first cell of each table row of `text`, without backticks, asterisks
/// and surrounding white space.
fn first_cells(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .filter_map(|line| line.split('|').nth(1))
        .map(|cell| {
            cell.chars()
                .filter(|c| *c != '`' && *c != '*')
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .collect()
}

/// The words of `text` made of ASCII letters and digits only: `F41, F43`
/// holds `F41` and `F43`, and `F410` is not `F41`.
fn alphanumeric_words(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether `token` has the shape of a matrix row id: `LIB-<AREA>-<n>` or
/// `SACM23-<AREA>-<n>`, the area in capitals and `n` in digits.
fn is_row_id_shape(token: &str) -> bool {
    let parts: Vec<&str> = token.split('-').collect();
    match parts.as_slice() {
        [prefix, area, number] => {
            matches!(*prefix, "LIB" | "SACM23")
                && !area.is_empty()
                && area.chars().all(|c| c.is_ascii_uppercase())
                && !number.is_empty()
                && number.chars().all(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

/// The matrix row ids `text` cites, in order of first appearance.
fn cited_row_ids(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .map(|token| token.trim_matches('-'))
        .filter(|token| is_row_id_shape(token))
        .filter(|token| seen.insert(*token))
        .map(str::to_owned)
        .collect()
}

/// The ids of the rows of the functionality matrix.
fn matrix_row_ids() -> BTreeSet<String> {
    let table: toml::Table = read("docs/matrix/functionality-matrix.toml")
        .parse()
        .expect("the functionality matrix is TOML");
    table
        .get("row")
        .and_then(toml::Value::as_array)
        .expect("the functionality matrix has rows")
        .iter()
        .filter_map(|row| row.get("id").and_then(toml::Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// The problems of the row ids `text`, the document `rel`, cites that
/// `matrix` does not hold: one per id.
fn unknown_row_problems(rel: &str, text: &str, matrix: &BTreeSet<String>) -> Vec<String> {
    cited_row_ids(text)
        .into_iter()
        .filter(|id| !matrix.contains(id))
        .map(|id| format!("{rel}: cites {id}, which the matrix does not hold"))
        .collect()
}

/// LIB-SEC-024: the heading of the threat model's trust boundaries.
const TRUST_BOUNDARIES_HEADING: &str = "## Trust boundaries";

/// LIB-SEC-024: each trust boundary the case argues over, as the bold name
/// its list item opens with, and the phrases (normalised) the item holds.
const TRUST_BOUNDARIES: [(&str, &[&str]); 5] = [
    ("Input bytes.", &["xmi::read"]),
    ("JSON records.", &["deserializ", "operation", "diagnostic"]),
    ("The CLI's files.", &["file", "argument"]),
    ("Code reaching main.", &["pull request", "main"]),
    ("The release chain.", &["tag", "crates.io"]),
];

/// LIB-SEC-024: the problems of the threat model's trust-boundaries section:
/// one if it has none, else one per boundary with no list item that opens
/// with its bold name, or whose item lacks a phrase.
fn trust_boundary_problems(threat_model: &str) -> Vec<String> {
    let Some(section) = section_text(threat_model, TRUST_BOUNDARIES_HEADING) else {
        return vec![format!(
            "{THREAT_MODEL}: no `{TRUST_BOUNDARIES_HEADING}` section"
        )];
    };
    let blocks = text_blocks(&section);
    let mut problems = Vec::new();
    for (name, phrases) in TRUST_BOUNDARIES {
        let opener = format!("**{name}**");
        let items: Vec<&String> = blocks
            .iter()
            .filter(|block| {
                block
                    .strip_prefix("- ")
                    .or_else(|| block.strip_prefix("* "))
                    .is_some_and(|rest| rest.starts_with(&opener))
            })
            .collect();
        match items.as_slice() {
            [] => problems.push(format!(
                "{THREAT_MODEL}: no list item of `{TRUST_BOUNDARIES_HEADING}` opens with {opener}"
            )),
            [item, ..] => {
                let missing = missing_phrases(item, phrases);
                if !missing.is_empty() {
                    problems.push(format!(
                        "{THREAT_MODEL}: the {opener} item lacks {missing:?}"
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn lib_sec_024_the_threat_model_names_its_trust_boundaries() {
    let good = "# Threat model\n\n## What libSACM trusts\n\n- **Rust.**\n\n\
                ## Trust boundaries\n\n\
                - **Input bytes.** Every byte given to `xmi::read`.\n\
                - **JSON records.** Operations and diagnostics deserialized from JSON.\n\
                - **The CLI's files.** The files and arguments given to `sacm`.\n\
                - **Code reaching main.** A pull request reaches `main` only through the \
                required checks.\n\
                - **The release chain.** From a `v*` tag to crates.io.\n\n\
                ## Supply chain\n\n- **Dependencies.**\n";
    assert_eq!(
        trust_boundary_problems(good),
        Vec::<String>::new(),
        "LIB-SEC-024: a section naming the five boundaries has no problem"
    );
    for (what, text, count) in [
        (
            "no section",
            good.replace("## Trust boundaries", "## Boundaries"),
            1,
        ),
        (
            "the section one level down",
            good.replace("## Trust boundaries", "### Trust boundaries"),
            1,
        ),
        (
            "a boundary missing",
            good.replace(
                "- **The release chain.** From a `v*` tag to crates.io.\n",
                "",
            ),
            1,
        ),
        (
            "a name not in bold",
            good.replace("**Input bytes.**", "Input bytes."),
            1,
        ),
        (
            "an item without its phrase",
            good.replace("given to `xmi::read`", "given to the reader"),
            1,
        ),
        (
            "a boundary named only outside the section",
            good.replace(
                "- **Code reaching main.** A pull request reaches `main` only through the \
                 required checks.\n",
                "",
            )
            .replace(
                "- **Dependencies.**",
                "- **Code reaching main.** A pull request reaches `main`.",
            ),
            1,
        ),
    ] {
        assert_eq!(
            trust_boundary_problems(&text).len(),
            count,
            "LIB-SEC-024: {what} must be reported once: {:#?}",
            trust_boundary_problems(&text)
        );
    }
    let problems = trust_boundary_problems(&read(THREAT_MODEL));
    assert!(
        problems.is_empty(),
        "LIB-SEC-024: {THREAT_MODEL} must have a `{TRUST_BOUNDARIES_HEADING}` section whose list \
         items open with the bold names {:?}, each with its phrases. Found: {problems:#?}",
        TRUST_BOUNDARIES.map(|(name, _)| name)
    );
}

/// LIB-SEC-024: the security assurance case.
const SECURITY_CASE: &str = "docs/security/assurance.sacm";

/// LIB-SEC-024: the start of a URL into the repository, lower-cased.
const REPOSITORY_URL: &str = "https://github.com/lasrod/libsacm/";

/// Whether `reference` names a commit: 40 lower-case hexadecimal digits.
fn is_commit(reference: &str) -> bool {
    reference.len() == 40
        && reference
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// Whether `reference` names a release tag: `v` and a semantic version,
/// `MAJOR.MINOR.PATCH` with an optional `-pre-release` or `+build`.
fn is_release_tag(reference: &str) -> bool {
    let Some(version) = reference.strip_prefix('v') else {
        return false;
    };
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let numbers: Vec<&str> = core.split('.').collect();
    let suffix = &version[core.len()..];
    numbers.len() == 3
        && numbers
            .iter()
            .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        && (suffix.is_empty()
            || (suffix.len() > 1
                && suffix[1..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))))
}

/// LIB-SEC-024: the URLs into the repository in `text`, as written.
fn repository_urls(text: &str) -> Vec<&str> {
    let lower = text.to_ascii_lowercase();
    lower
        .match_indices(REPOSITORY_URL)
        .map(|(start, _)| {
            let rest = &text[start..];
            let end = rest
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '&' | ')' | ']')
                })
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect()
}

/// LIB-SEC-024: whether the repository URL `url` names a commit or a release
/// tag: `blob/<ref>/`, `tree/<ref>`, `commit/<sha>` or `releases/tag/<tag>`,
/// where `<ref>` is a commit or a release tag.
fn names_commit_or_tag(url: &str) -> bool {
    let path = &url[REPOSITORY_URL.len()..];
    let segments: Vec<&str> = path.split('/').collect();
    match segments.as_slice() {
        ["blob" | "tree", reference, ..] => is_commit(reference) || is_release_tag(reference),
        ["commit", reference, ..] => is_commit(reference),
        ["releases", "tag", reference, ..] => is_release_tag(reference),
        _ => false,
    }
}

/// LIB-SEC-024: the problems of the case `text`: one if it cites no URL into
/// the repository, else one per URL that names no commit or release tag.
fn uncommitted_evidence_problems(text: &str) -> Vec<String> {
    let urls = repository_urls(text);
    if urls.is_empty() {
        return vec![format!(
            "{SECURITY_CASE}: no evidence location into the repository"
        )];
    }
    urls.into_iter()
        .filter(|url| !names_commit_or_tag(url))
        .map(|url| format!("{SECURITY_CASE}: {url} names no commit or release tag"))
        .collect()
}

#[test]
fn lib_sec_024_the_case_cites_evidence_at_a_commit() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let element = |url: &str| format!("<location content=\"{url}\"/>\n");
    for url in [
        format!("https://github.com/lasrod/libSACM/blob/{sha}/docs/threat-model.md"),
        format!("https://github.com/lasrod/libSACM/tree/{sha}/crates/sacm/tests"),
        "https://github.com/lasrod/libSACM/blob/v0.7.0/deny.toml".to_owned(),
        "https://github.com/lasrod/libSACM/blob/v1.0.0-rc.1/GOVERNANCE.md".to_owned(),
        format!("https://github.com/lasrod/libSACM/commit/{sha}"),
        "https://github.com/lasrod/libSACM/releases/tag/v0.7.0".to_owned(),
    ] {
        assert_eq!(
            uncommitted_evidence_problems(&element(&url)),
            Vec::<String>::new(),
            "LIB-SEC-024: {url} names a commit or a tag"
        );
    }
    for url in [
        "https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md".to_owned(),
        "https://github.com/lasrod/libSACM/tree/main/crates".to_owned(),
        "https://github.com/lasrod/libsacm/blob/main/deny.toml".to_owned(),
        "https://github.com/lasrod/libSACM/blob/slice/0126-security-records/x.md".to_owned(),
        "https://github.com/lasrod/libSACM/blob/0123456/deny.toml".to_owned(),
        format!(
            "https://github.com/lasrod/libSACM/blob/{}/deny.toml",
            sha.to_uppercase()
        ),
        "https://github.com/lasrod/libSACM/blob/v0.7/deny.toml".to_owned(),
        "https://github.com/lasrod/libSACM/actions/runs/48133986624".to_owned(),
        "https://github.com/lasrod/libSACM/".to_owned(),
    ] {
        let text = format!(
            "{}{}",
            element(&format!(
                "https://github.com/lasrod/libSACM/blob/{sha}/README.md"
            )),
            element(&url)
        );
        assert_eq!(
            uncommitted_evidence_problems(&text),
            vec![format!(
                "{SECURITY_CASE}: {url} names no commit or release tag"
            )],
            "LIB-SEC-024: {url} must be reported, and only it"
        );
    }
    assert_eq!(
        uncommitted_evidence_problems("<location content=\"docs/threat-model.md\"/>").len(),
        1,
        "LIB-SEC-024: a case with no URL into the repository must be reported"
    );
    let problems = uncommitted_evidence_problems(&read(SECURITY_CASE));
    assert!(
        problems.is_empty(),
        "LIB-SEC-024: every evidence location of {SECURITY_CASE} into lasrod/libSACM must name \
         a commit (40 hex digits) or a release tag (v<semver>), not a branch. Found: \
         {problems:#?}"
    );
}

/// LIB-SEC-024: the page that gives each Solution of the case its evidence,
/// one section each.
const EVIDENCE_PAGE: &str = "docs/security/evidence.md";

/// LIB-SEC-024: the namespace of `xmi:type`, `xmi:id` and `xmi:idref`.
const XMI_NAMESPACE: &str = "http://www.omg.org/spec/XMI/20131001";

/// LIB-SEC-024: the key of the tagged value in which Assurance Forge keeps a
/// node's GSN identifier.
const GSN_IDENTIFIER_KEY: &str = "assuranceForge.gsn.identifier";

/// LIB-SEC-024: the path, after the commit, of an evidence location.
const EVIDENCE_LOCATION_PATH: &str = "docs/security/evidence.md#";

/// LIB-SEC-024: the SACM type of `node`, its `xmi:type` without the prefix.
fn sacm_type<'a>(node: roxmltree::Node<'a, '_>) -> Option<&'a str> {
    node.attribute((XMI_NAMESPACE, "type"))
        .map(|name| name.rsplit(':').next().unwrap_or(name))
}

/// LIB-SEC-024: the ids `node` refers to by `name`: the attribute's
/// space-separated ids, and the `xmi:idref` of each child element `name`.
fn references<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Vec<&'a str> {
    let mut ids: Vec<&str> = node
        .attribute(name)
        .map(|value| value.split_whitespace().collect())
        .unwrap_or_default();
    ids.extend(
        node.children()
            .filter(|child| child.tag_name().name() == name)
            .filter_map(|child| child.attribute((XMI_NAMESPACE, "idref"))),
    );
    ids
}

/// LIB-SEC-024: the `content` of each `value` of the child element `name`
/// of `node` (a `MultiLangString` or a `LangString`).
fn child_values<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Vec<&'a str> {
    node.children()
        .filter(|child| child.tag_name().name() == name)
        .flat_map(|child| child.children())
        .filter(|value| value.tag_name().name() == "value")
        .filter_map(|value| value.attribute("content"))
        .collect()
}

/// LIB-SEC-024: the GSN identifier Assurance Forge gives `node`, else its
/// `xmi:id`.
fn gsn_identifier(node: roxmltree::Node<'_, '_>) -> String {
    node.children()
        .filter(|child| child.tag_name().name() == "taggedValue")
        .find(|tagged| child_values(*tagged, "key") == [GSN_IDENTIFIER_KEY])
        .and_then(|tagged| child_values(tagged, "content").first().copied())
        .or_else(|| node.attribute((XMI_NAMESPACE, "id")))
        .unwrap_or("(no id)")
        .to_owned()
}

/// LIB-SEC-024: the GSN Solutions of the case `text`, in document order, each
/// with its GSN identifier and its evidence locations. A Solution is an
/// `ArtifactReference` that an `AssertedEvidence` starts from (a Context is
/// one that an `AssertedContext` starts from); its locations are the
/// `location` values of the `Resource`s it references.
fn case_solutions(text: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let document =
        roxmltree::Document::parse(text).map_err(|e| format!("{SECURITY_CASE}: not XML: {e}"))?;
    let typed: Vec<roxmltree::Node<'_, '_>> = document
        .descendants()
        .filter(|node| node.is_element() && sacm_type(*node).is_some())
        .collect();
    let by_id: BTreeMap<&str, roxmltree::Node<'_, '_>> = typed
        .iter()
        .filter_map(|node| Some((node.attribute((XMI_NAMESPACE, "id"))?, *node)))
        .collect();
    let evidenced: BTreeSet<&str> = typed
        .iter()
        .filter(|node| sacm_type(**node) == Some("AssertedEvidence"))
        .flat_map(|node| references(*node, "source"))
        .collect();
    Ok(typed
        .iter()
        .filter(|node| sacm_type(**node) == Some("ArtifactReference"))
        .filter(|node| {
            node.attribute((XMI_NAMESPACE, "id"))
                .is_some_and(|id| evidenced.contains(id))
        })
        .map(|node| {
            let locations = references(*node, "referencedArtifactElement")
                .into_iter()
                .filter_map(|id| by_id.get(id).copied())
                .filter(|artifact| sacm_type(*artifact) == Some("Resource"))
                .flat_map(|artifact| child_values(artifact, "location"))
                .map(str::to_owned)
                .collect();
            (gsn_identifier(*node), locations)
        })
        .collect())
}

/// LIB-SEC-024: the anchor of an evidence location `url`, if it is
/// `https://github.com/lasrod/libSACM/blob/<40 hex>/docs/security/evidence.md#<anchor>`.
fn evidence_anchor(url: &str) -> Option<&str> {
    let (commit, path) = url.strip_prefix(GITHUB)?.split_once('/')?;
    let anchor = path.strip_prefix(EVIDENCE_LOCATION_PATH)?;
    (is_commit(commit) && !anchor.is_empty()).then_some(anchor)
}

/// LIB-SEC-024: the anchors GitHub gives the headings of the Markdown
/// `text`: each heading's slug, the second of equal ones given `-1`, the
/// third `-2`.
fn heading_anchors(text: &str) -> BTreeSet<String> {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut anchors = BTreeSet::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut heading: Option<String> = None;
    for event in Parser::new_ext(text, link_check_options()) {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                if let Some(text) = heading.take() {
                    let slug = heading_slug(&text);
                    let count = seen.entry(slug.clone()).or_insert(0);
                    anchors.insert(if *count == 0 {
                        slug
                    } else {
                        format!("{slug}-{count}")
                    });
                    *count += 1;
                }
            }
            Event::Text(part) | Event::Code(part) => {
                if let Some(text) = heading.as_mut() {
                    text.push_str(&part);
                }
            }
            _ => {}
        }
    }
    anchors
}

/// LIB-SEC-024: the problems of the Solutions of the case `case` against the
/// evidence page `evidence`: one if the case has no Solution or the page is
/// missing, and one per Solution with other than one evidence location, or
/// with one that is not a commit link to a heading of the page.
fn solution_evidence_problems(case: &str, evidence: Option<&str>) -> Vec<String> {
    let solutions = match case_solutions(case) {
        Ok(solutions) => solutions,
        Err(problem) => return vec![problem],
    };
    let mut problems = Vec::new();
    if solutions.is_empty() {
        problems.push(format!(
            "{SECURITY_CASE}: no Solution (an ArtifactReference an AssertedEvidence starts from)"
        ));
    }
    if evidence.is_none() {
        problems.push(format!("{EVIDENCE_PAGE}: missing"));
    }
    let anchors = evidence.map(heading_anchors).unwrap_or_default();
    for (solution, locations) in &solutions {
        match locations.as_slice() {
            [location] => match evidence_anchor(location) {
                None => problems.push(format!(
                    "{SECURITY_CASE}: Solution {solution}: {location} is not \
                     {GITHUB}<commit>/{EVIDENCE_LOCATION_PATH}<anchor>"
                )),
                Some(anchor) if !anchors.contains(anchor) => problems.push(format!(
                    "{SECURITY_CASE}: Solution {solution}: #{anchor} is not a heading of \
                     {EVIDENCE_PAGE}"
                )),
                Some(_) => {}
            },
            _ => problems.push(format!(
                "{SECURITY_CASE}: Solution {solution} has {} evidence locations {locations:?}; \
                 it must have exactly one",
                locations.len()
            )),
        }
    }
    problems
}

#[test]
fn lib_sec_024_each_solution_links_one_evidence_section() {
    let problems = solution_evidence_problems(
        &read(SECURITY_CASE),
        read_optional(EVIDENCE_PAGE).as_deref(),
    );
    assert!(
        problems.is_empty(),
        "LIB-SEC-024: each Solution of {SECURITY_CASE} must have exactly one evidence location, \
         {GITHUB}<40 hex>/{EVIDENCE_LOCATION_PATH}<anchor>, where <anchor> is a heading of \
         {EVIDENCE_PAGE}. Found: {problems:#?}"
    );
}

/// LIB-SEC-024: a node's GSN identifier as Assurance Forge writes it.
fn gsn_tag(identifier: &str) -> String {
    format!(
        "<taggedValue><content><value content=\"{identifier}\"/></content>\
         <key><value content=\"{GSN_IDENTIFIER_KEY}\"/></key></taggedValue>"
    )
}

/// LIB-SEC-024: a small case as Assurance Forge writes one: a goal, a
/// context and two Solutions, each Solution linking a section of the page.
fn solution_case() -> String {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let resource = |id: &str, url: &str| {
        format!(
            "<artifactElement xmi:type=\"sacm:Resource\" xmi:id=\"{id}\"><name/>\
             <location><value lang=\"en\" content=\"{url}\"/></location></artifactElement>\n"
        )
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <sacm:AssuranceCasePackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"{XMI_NAMESPACE}\" xmi:id=\"package\">\n\
         <argumentPackage xmi:id=\"arguments\">\n\
         <argumentElement xmi:type=\"sacm:Claim\" xmi:id=\"claim\"><name/>{g1}</argumentElement>\n\
         <argumentElement xmi:type=\"sacm:ArtifactReference\" xmi:id=\"context\" \
         referencedArtifactElement=\"resource_context\"><name/>{c1}</argumentElement>\n\
         <argumentElement xmi:type=\"sacm:AssertedContext\" xmi:id=\"asserted_context\" \
         source=\"context\" target=\"claim\"/>\n\
         <argumentElement xmi:type=\"sacm:ArtifactReference\" xmi:id=\"solution_1\" \
         referencedArtifactElement=\"resource_1\"><name/>{sn1}</argumentElement>\n\
         <argumentElement xmi:type=\"sacm:AssertedEvidence\" xmi:id=\"asserted_evidence_1\" \
         source=\"solution_1\" target=\"claim\"/>\n\
         <argumentElement xmi:type=\"sacm:ArtifactReference\" xmi:id=\"solution_2\" \
         referencedArtifactElement=\"resource_2\"><name/>{sn2}</argumentElement>\n\
         <argumentElement xmi:type=\"sacm:AssertedEvidence\" xmi:id=\"asserted_evidence_2\" \
         source=\"solution_2\" target=\"claim\"/>\n\
         </argumentPackage>\n<artifactPackage xmi:id=\"artifacts\">\n{context}{one}{two}\
         </artifactPackage>\n</sacm:AssuranceCasePackage>\n",
        g1 = gsn_tag("G1"),
        c1 = gsn_tag("C1"),
        sn1 = gsn_tag("Sn1"),
        sn2 = gsn_tag("Sn2"),
        context = resource(
            "resource_context",
            "https://github.com/lasrod/libSACM/blob/main/docs/threat-model.md"
        ),
        one = resource(
            "resource_1",
            &format!("{GITHUB}{sha}/docs/security/evidence.md#sn1-threat-model")
        ),
        two = resource(
            "resource_2",
            &format!("{GITHUB}{sha}/docs/security/evidence.md#sn2-security-reviews")
        ),
    )
}

/// LIB-SEC-024: the evidence page of [`solution_case`].
const SOLUTION_EVIDENCE: &str = "# Evidence for the security case\n\n\
                                 ## Sn1: threat model\n\n- LIB-SEC-009\n\n\
                                 ## Sn2: security reviews\n\n- LIB-SEC-016\n";

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_sec_024_the_solution_check_reports_each_wrong_location() {
    let good = solution_case();
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let sn1 = format!("{GITHUB}{sha}/docs/security/evidence.md#sn1-threat-model");
    assert_eq!(
        case_solutions(&good)
            .map(|solutions| solutions.into_iter().map(|(id, _)| id).collect::<Vec<_>>()),
        Ok(vec!["Sn1".to_owned(), "Sn2".to_owned()]),
        "LIB-SEC-024: the Solutions are the ArtifactReferences an AssertedEvidence starts from; \
         the context is not one"
    );
    assert_eq!(
        solution_evidence_problems(&good, Some(SOLUTION_EVIDENCE)),
        Vec::<String>::new(),
        "LIB-SEC-024: Solutions that each link one heading of the page have no problem; the \
         context's branch link is not a Solution's"
    );
    assert_eq!(
        solution_evidence_problems(
            &good.replace("#sn2-security-reviews", "#sn2-security-reviews-1"),
            Some(&format!(
                "{SOLUTION_EVIDENCE}\n## Sn2: security reviews\n\n- LIB-DOC-021\n"
            )),
        ),
        Vec::<String>::new(),
        "LIB-SEC-024: the anchor of a repeated heading, numbered as GitHub does, is a heading"
    );
    let renamed_heading = SOLUTION_EVIDENCE.replace("## Sn2: security reviews", "## Sn2: reviews");
    let two_resources = good.replace(
        "referencedArtifactElement=\"resource_2\"",
        "referencedArtifactElement=\"resource_2 resource_1\"",
    );
    for (what, case, evidence, count, marker) in [
        (
            "a location on a branch",
            good.replace(&sn1, &sn1.replace(sha, "main")),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn1",
        ),
        (
            "a location in another file",
            good.replace(&sn1, &sn1.replace("evidence.md", "owasp.md")),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn1",
        ),
        (
            "a location with no anchor",
            good.replace(&sn1, &sn1.replace("#sn1-threat-model", "")),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn1",
        ),
        (
            "a commit in capitals",
            good.replace(&sn1, &sn1.replace(sha, &sha.to_uppercase())),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn1",
        ),
        (
            "another repository",
            good.replace(
                &sn1,
                &sn1.replace("lasrod/libSACM", "lasrod/assurance-forge"),
            ),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn1",
        ),
        (
            "an anchor that is no heading",
            good.replace("#sn1-threat-model", "#sn1-threat-models"),
            Some(SOLUTION_EVIDENCE),
            1,
            "#sn1-threat-models",
        ),
        (
            "two resources",
            two_resources.clone(),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn2 has 2",
        ),
        (
            "two locations in one resource",
            good.replace(
                "#sn2-security-reviews\"/>",
                &format!("#sn2-security-reviews\"/><value lang=\"de\" content=\"{sn1}\"/>"),
            ),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn2 has 2",
        ),
        (
            "no location",
            good.replace(
                "xmi:id=\"solution_2\" referencedArtifactElement=\"resource_2\"",
                "xmi:id=\"solution_2\"",
            ),
            Some(SOLUTION_EVIDENCE),
            1,
            "Solution Sn2 has 0",
        ),
        (
            "two wrong Solutions, each reported",
            two_resources.replace(&sn1, &sn1.replace(sha, "main")),
            Some(SOLUTION_EVIDENCE),
            2,
            "Solution Sn1",
        ),
        (
            "a heading renamed on the page",
            good.clone(),
            Some(renamed_heading.as_str()),
            1,
            "#sn2-security-reviews",
        ),
        ("no page", good.clone(), None, 3, EVIDENCE_PAGE),
        (
            "no Solution",
            good.replace("sacm:AssertedEvidence", "sacm:AssertedContext"),
            Some(SOLUTION_EVIDENCE),
            1,
            "no Solution",
        ),
        (
            "a case that is not XML",
            good.replace("</argumentPackage>", ""),
            Some(SOLUTION_EVIDENCE),
            1,
            "not XML",
        ),
    ] {
        assert!(
            case != good || evidence != Some(SOLUTION_EVIDENCE),
            "LIB-SEC-024: the mutation \"{what}\" must change the case or the page"
        );
        let problems = solution_evidence_problems(&case, evidence);
        assert!(
            problems.len() == count && problems.iter().any(|problem| problem.contains(marker)),
            "LIB-SEC-024: {what} must be reported {count} time(s), naming `{marker}`; found \
             {problems:#?}"
        );
    }
}

/// LIB-DOC-024: the record of the security review of 0.7.0.
const REVIEW_RECORD: &str = "docs/security/review-2026-12-10.md";

/// LIB-DOC-024: the commits that bound the reviewed changes: 0.5.3 and main
/// after 0.7.0.
const REVIEW_RANGE: [&str; 2] = ["0ad6c32", "3125817"];

/// LIB-DOC-024: the review's findings.
const REVIEW_FINDINGS: [&str; 11] = [
    "R1", "R2", "R3", "C1", "C2", "C3", "C4", "C5", "E1", "E2", "E3",
];

/// LIB-DOC-024: the sections of the record, in the order of
/// `review-2026-12-07.md`.
const REVIEW_SECTIONS: [&str; 4] = [
    "## Method and limits",
    "## Findings",
    "## Checked and found sound",
    "## Dispositions",
];

/// LIB-DOC-024: the problems of the review record `record` against the
/// matrix rows `matrix`.
fn review_record_problems(record: Option<&str>, matrix: &BTreeSet<String>) -> Vec<String> {
    let Some(text) = record else {
        return vec![format!("{REVIEW_RECORD}: missing")];
    };
    let mut problems = section_problems(REVIEW_RECORD, text, &REVIEW_SECTIONS);
    for commit in REVIEW_RANGE {
        if !text.contains(commit) {
            problems.push(format!("{REVIEW_RECORD}: does not name commit {commit}"));
        }
    }
    let findings = first_cells(&section_text(text, "## Findings").unwrap_or_default());
    let dispositions: Vec<String> =
        first_cells(&section_text(text, "## Dispositions").unwrap_or_default())
            .iter()
            .flat_map(|cell| cell.split(',').map(|id| id.trim().to_owned()))
            .collect();
    for id in REVIEW_FINDINGS {
        if !findings.iter().any(|cell| cell == id) {
            problems.push(format!(
                "{REVIEW_RECORD}: no row of the findings table is finding {id}"
            ));
        }
        if !dispositions.iter().any(|cell| cell == id) {
            problems.push(format!(
                "{REVIEW_RECORD}: no row of the dispositions table names finding {id}"
            ));
        }
    }
    problems.extend(unknown_row_problems(REVIEW_RECORD, text, matrix));
    problems
}

#[test]
fn lib_doc_024_the_security_review_record_is_complete() {
    let matrix = matrix_row_ids();
    let findings: String = REVIEW_FINDINGS
        .iter()
        .map(|id| format!("| {id} | Low | Library | A finding | By reading |\n"))
        .collect::<Vec<_>>()
        .concat();
    let dispositions: String = REVIEW_FINDINGS
        .iter()
        .map(|id| format!("| {id} | Fix | LIB-SEC-027 | 0125 |\n"))
        .collect::<Vec<_>>()
        .concat();
    let good = format!(
        "# Security review, 2026-12-10\n\nThe changes from 0.5.3 (`0ad6c32`) to `3125817`.\n\n\
         ## Method and limits\n\n- **Who.** An agent.\n\n## Findings\n\n\
         | Id | Severity | Area | Finding | Confirmed |\n|---|---|---|---|---|\n{findings}\n\
         ## Checked and found sound\n\n- **Recursion.** None.\n\n## Dispositions\n\n\
         | Finding | Disposition | Row | Slice |\n|---|---|---|---|\n{dispositions}"
    );
    assert_eq!(
        review_record_problems(Some(&good), &matrix),
        Vec::<String>::new(),
        "LIB-DOC-024: a complete record has no problem"
    );
    assert_eq!(
        review_record_problems(None, &matrix),
        vec![format!("{REVIEW_RECORD}: missing")],
        "LIB-DOC-024: a missing record must be reported"
    );
    for (what, text, count) in [
        (
            "the start of the range missing",
            good.replace("`0ad6c32`", "0.5.3"),
            1,
        ),
        (
            "the end of the range missing",
            good.replace("`3125817`", "main"),
            1,
        ),
        (
            "a finding with no row",
            good.replace("| C4 | Low | Library | A finding | By reading |\n", ""),
            1,
        ),
        (
            "two findings in one row",
            good.replace(
                "| E1 | Low | Library | A finding | By reading |\n\
                 | E2 | Low | Library | A finding | By reading |\n",
                "| E1, E2 | Low | Library | A finding | By reading |\n",
            ),
            2,
        ),
        (
            "a finding with no disposition",
            good.replace("| R3 | Fix | LIB-SEC-027 | 0125 |\n", ""),
            1,
        ),
        (
            "a row id the matrix does not hold",
            good.replace("| C1 | Fix | LIB-SEC-027 |", "| C1 | Fix | LIB-SEC-999 |"),
            1,
        ),
        (
            "a section missing",
            good.replace("## Checked and found sound", "## Sound"),
            1,
        ),
    ] {
        assert_eq!(
            review_record_problems(Some(&text), &matrix).len(),
            count,
            "LIB-DOC-024: {what} must be reported {count} time(s): {:#?}",
            review_record_problems(Some(&text), &matrix)
        );
    }
    assert_eq!(
        review_record_problems(
            Some(&good.replace("| R1 | Fix |", "| R1, R2 | Fix |")),
            &matrix
        ),
        Vec::<String>::new(),
        "LIB-DOC-024: one disposition row may name several findings, as in review-2026-12-07.md"
    );
    let problems = review_record_problems(read_optional(REVIEW_RECORD).as_deref(), &matrix);
    assert!(
        problems.is_empty(),
        "LIB-DOC-024: {REVIEW_RECORD} must exist with the sections {REVIEW_SECTIONS:?}, name \
         commits {REVIEW_RANGE:?}, give each of {REVIEW_FINDINGS:?} its own row in the findings \
         table and a row in the dispositions table, and cite only rows the matrix holds. Found: \
         {problems:#?}"
    );
}

/// LIB-DOC-021: the record of the first Assurance Forge review.
const AF_RECORD: &str = "docs/security/assurance-forge-review-2026-12-10.md";

/// LIB-DOC-021: the review request the record is of.
const AF_REQUEST: &str = "R1";

/// LIB-DOC-021: the count of the review's findings, normalised.
const AF_FINDING_COUNT: &str = "82 findings";

/// LIB-DOC-021: the findings of the review that named a gap outside the case.
const AF_GAP_FINDINGS: [&str; 9] = [
    "F41", "F43", "F48", "F51", "F64", "F75", "F76", "F77", "F80",
];

/// LIB-DOC-021: the problems of the Assurance Forge review record `record`
/// against the matrix rows `matrix`.
fn af_record_problems(record: Option<&str>, matrix: &BTreeSet<String>) -> Vec<String> {
    let Some(text) = record else {
        return vec![format!("{AF_RECORD}: missing")];
    };
    let mut problems = Vec::new();
    let words = alphanumeric_words(text);
    if !words.contains(AF_REQUEST) {
        problems.push(format!("{AF_RECORD}: does not name request {AF_REQUEST}"));
    }
    if !normalised(text).contains(AF_FINDING_COUNT) {
        problems.push(format!("{AF_RECORD}: does not say {AF_FINDING_COUNT:?}"));
    }
    for id in AF_GAP_FINDINGS {
        if !words.contains(id) {
            problems.push(format!("{AF_RECORD}: does not name finding {id}"));
        }
    }
    problems.extend(unknown_row_problems(AF_RECORD, text, matrix));
    problems
}

#[test]
fn lib_doc_021_the_assurance_forge_record_is_complete() {
    let matrix = matrix_row_ids();
    let gaps: String = AF_GAP_FINDINGS
        .iter()
        .map(|id| format!("| {id} | A gap | LIB-SEC-025 |\n"))
        .collect::<Vec<_>>()
        .concat();
    let good = format!(
        "# The first Assurance Forge review, 2026-12-10\n\n\
         Request R1 of the case gave **82 findings**.\n\n\
         | Finding | Gap | Row |\n|---|---|---|\n{gaps}"
    );
    assert_eq!(
        af_record_problems(Some(&good), &matrix),
        Vec::<String>::new(),
        "LIB-DOC-021: a complete record has no problem"
    );
    assert_eq!(
        af_record_problems(None, &matrix),
        vec![format!("{AF_RECORD}: missing")],
        "LIB-DOC-021: a missing record must be reported"
    );
    for (what, text) in [
        ("no request", good.replace("Request R1", "Request R12")),
        ("no count", good.replace("82 findings", "many findings")),
        ("another count", good.replace("82 findings", "81 findings")),
        ("a gap finding missing", good.replace("| F77 |", "| F770 |")),
        (
            "a row id the matrix does not hold",
            good.replace(
                "| F43 | A gap | LIB-SEC-025 |",
                "| F43 | A gap | LIB-SEC-999 |",
            ),
        ),
    ] {
        assert_eq!(
            af_record_problems(Some(&text), &matrix).len(),
            1,
            "LIB-DOC-021: {what} must be reported once: {:#?}",
            af_record_problems(Some(&text), &matrix)
        );
    }
    let problems = af_record_problems(read_optional(AF_RECORD).as_deref(), &matrix);
    assert!(
        problems.is_empty(),
        "LIB-DOC-021: {AF_RECORD} must exist, name request {AF_REQUEST} and say \
         {AF_FINDING_COUNT:?}, name each of {AF_GAP_FINDINGS:?}, and cite only rows the matrix \
         holds. Found: {problems:#?}"
    );
}

/// LIB-DOC-026: the start of the heading of the record's section on request
/// R2; the heading may go on, as `## Review R2, 2026-12-11`.
const AF_R2_HEADING: &str = "## Review R2";

/// LIB-DOC-026: the start of the heading, inside the R2 section, of the
/// subsection on how the findings were worked.
const AF_R2_WORKED_HEADING: &str = "### How the findings were worked";

/// LIB-DOC-026: the count of R2's new findings, normalised.
const AF_R2_COUNT: &str = "37 new findings";

/// LIB-DOC-026: R2's new findings, F83 to F119.
const AF_R2_FINDINGS: std::ops::RangeInclusive<u32> = 83..=119;

/// LIB-DOC-026: the R1 findings R2 cited again.
const AF_R2_CITED_R1: [&str; 12] = [
    "F12", "F19", "F29", "F31", "F37", "F39", "F41", "F51", "F52", "F63", "F66", "F69",
];

/// LIB-DOC-026: the security evidence index.
const SECURITY_INDEX: &str = "docs/security/README.md";

/// LIB-DOC-026: the index's section on how the security case is kept.
const CASE_KEPT_HEADING: &str = "## How the security case is kept";

/// Whether the heading line `line` is `heading` or goes on after it with a
/// character that is not a letter or a digit.
fn heading_starts(line: &str, heading: &str) -> bool {
    line.trim_end()
        .strip_prefix(heading)
        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
}

/// The text of the first section of `text` whose heading starts as
/// `heading` does (see [`heading_starts`]): its lines up to the next heading
/// of the same or a higher level, outside code fences.
fn section_starting(text: &str, heading: &str) -> Option<String> {
    let level = heading.chars().take_while(|&c| c == '#').count();
    let mut in_fence = false;
    let mut inside = false;
    let mut found = false;
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let fence_line = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if !in_fence && !fence_line && hashes > 0 && line[hashes..].starts_with(' ') {
            if inside && hashes <= level {
                break;
            }
            if !found && heading_starts(line, heading) {
                inside = true;
                found = true;
                continue;
            }
        }
        if fence_line {
            in_fence = !in_fence;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    found.then_some(out)
}

/// Whether the normalised `text` holds the phrase `phrase` not as the end of
/// a longer number: `137 new findings` is not `37 new findings`.
fn has_count(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase)
        .any(|(at, _)| !text[..at].ends_with(|c: char| c.is_ascii_digit()))
}

/// LIB-DOC-026: the problems of the Assurance Forge review record `record`
/// and of the security evidence index `index` against the matrix rows
/// `matrix`.
fn af_r2_problems(
    record: Option<&str>,
    index: Option<&str>,
    matrix: &BTreeSet<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    match record {
        None => problems.push(format!("{AF_RECORD}: missing")),
        Some(text) => {
            match section_starting(text, AF_R2_HEADING) {
                None => problems.push(format!("{AF_RECORD}: no section headed `{AF_R2_HEADING}`")),
                Some(section) => {
                    if !has_count(&normalised(&section), AF_R2_COUNT) {
                        problems.push(format!(
                            "{AF_RECORD}: the R2 section does not say {AF_R2_COUNT:?}"
                        ));
                    }
                    let words = alphanumeric_words(&section);
                    for id in AF_R2_FINDINGS.map(|n| format!("F{n}")) {
                        if !words.contains(id.as_str()) {
                            problems.push(format!(
                                "{AF_RECORD}: the R2 section does not name finding {id}"
                            ));
                        }
                    }
                    for id in AF_R2_CITED_R1 {
                        if !words.contains(id) {
                            problems.push(format!(
                                "{AF_RECORD}: the R2 section does not name R1 finding {id}, \
                                 which R2 cited"
                            ));
                        }
                    }
                    if section_starting(&section, AF_R2_WORKED_HEADING).is_none() {
                        problems.push(format!(
                            "{AF_RECORD}: the R2 section has no subsection headed \
                             `{AF_R2_WORKED_HEADING}`"
                        ));
                    }
                }
            }
            problems.extend(unknown_row_problems(AF_RECORD, text, matrix));
        }
    }
    let record_name = AF_RECORD.rsplit('/').next().unwrap_or(AF_RECORD);
    match index.and_then(|text| section_text(text, CASE_KEPT_HEADING)) {
        None => problems.push(format!(
            "{SECURITY_INDEX}: no section headed `{CASE_KEPT_HEADING}`"
        )),
        Some(section) => {
            if !link_destinations(&section)
                .iter()
                .any(|dest| without_fragment(dest) == record_name)
            {
                problems.push(format!(
                    "{SECURITY_INDEX}: `{CASE_KEPT_HEADING}` does not link {record_name}"
                ));
            }
        }
    }
    problems
}

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_doc_026_the_r2_review_is_recorded() {
    let matrix = matrix_row_ids();
    let findings: String = AF_R2_FINDINGS
        .map(|n| format!("| F{n} | Fixed | LIB-SEC-031 |\n"))
        .collect::<Vec<_>>()
        .concat();
    let cited = AF_R2_CITED_R1.join(", ");
    let good = format!(
        "# Assurance Forge review of the security case, 2026-12-10\n\n\
         Request R1 gave **82 findings**.\n\n## Findings by guideline\n\nF120 and F7.\n\n\
         ## Review R2, 2026-12-11\n\n\
         Request R2 gave **37 new findings** and cited R1 findings {cited} again.\n\n\
         | Finding | Verdict | Row |\n|---|---|---|\n{findings}\n\
         ### How the findings were worked\n\n- **Evidence.** Read at the pinned commit.\n\n\
         ### Settings read\n\nNone.\n\n## Assurance Forge issues\n\nNone.\n"
    );
    let index = "# Security evidence\n\n## Review records\n\nNone.\n\n\
                 ## How the security case is kept\n\n1. Review the case in Assurance Forge.\n\
                 2. Record it in \
                 [assurance-forge-review-2026-12-10.md](assurance-forge-review-2026-12-10.md).\n\n\
                 ## How evidence is kept\n\n- **One finding, one disposition.**\n";
    assert_eq!(
        af_r2_problems(Some(&good), Some(index), &matrix),
        Vec::<String>::new(),
        "LIB-DOC-026: a complete R2 section and index have no problem"
    );
    assert_eq!(
        af_r2_problems(
            Some(
                good.replace("## Review R2, 2026-12-11", "## Review R2")
                    .as_str()
            ),
            Some(
                index
                    .replace(
                        "(assurance-forge-review-2026-12-10.md)",
                        "(assurance-forge-review-2026-12-10.md#review-r2)"
                    )
                    .as_str()
            ),
            &matrix
        ),
        Vec::<String>::new(),
        "LIB-DOC-026: the heading may be `## Review R2` alone, and the link may name a section"
    );
    assert_eq!(
        af_r2_problems(None, Some(index), &matrix),
        vec![format!("{AF_RECORD}: missing")],
        "LIB-DOC-026: a missing record must be reported"
    );
    let moved = good
        .replace("| F119 | Fixed | LIB-SEC-031 |\n", "")
        .replace(
            "## Assurance Forge issues\n\nNone.",
            "## Assurance Forge issues\n\nF119.",
        );
    for (what, record, index_text, marker) in [
        (
            "no R2 section",
            good.replace("## Review R2, 2026-12-11", "## Review R3, 2026-12-11"),
            index.to_owned(),
            AF_R2_HEADING,
        ),
        (
            "an R20 section only",
            good.replace("## Review R2, 2026-12-11", "## Review R20"),
            index.to_owned(),
            AF_R2_HEADING,
        ),
        (
            "the R2 section one level down",
            good.replace("## Review R2, 2026-12-11", "### Review R2, 2026-12-11"),
            index.to_owned(),
            AF_R2_HEADING,
        ),
        (
            "no count",
            good.replace("37 new findings", "new findings"),
            index.to_owned(),
            AF_R2_COUNT,
        ),
        (
            "another count",
            good.replace("37 new findings", "137 new findings"),
            index.to_owned(),
            AF_R2_COUNT,
        ),
        (
            "a new finding missing",
            good.replace("| F101 |", "| F1010 |"),
            index.to_owned(),
            "F101",
        ),
        (
            "a new finding named only outside the section",
            moved,
            index.to_owned(),
            "F119",
        ),
        (
            "a cited R1 finding missing",
            good.replace("F63, ", ""),
            index.to_owned(),
            "F63",
        ),
        (
            "a row id the matrix does not hold",
            good.replace(
                "| F90 | Fixed | LIB-SEC-031 |",
                "| F90 | Fixed | LIB-SEC-999 |",
            ),
            index.to_owned(),
            "LIB-SEC-999",
        ),
        (
            "no subsection on how the findings were worked",
            good.replace("### How the findings were worked", "### Evidence"),
            index.to_owned(),
            AF_R2_WORKED_HEADING,
        ),
        (
            "the worked subsection outside the R2 section",
            good.replace(
                "### How the findings were worked\n\n- **Evidence.** Read at the pinned \
                 commit.\n\n",
                "",
            )
            .replace(
                "## Assurance Forge issues\n\nNone.\n",
                "## Assurance Forge issues\n\nNone.\n\n### How the findings were worked\n\n\
                 - **Evidence.** Read.\n",
            ),
            index.to_owned(),
            AF_R2_WORKED_HEADING,
        ),
        (
            "no section on how the case is kept",
            good.clone(),
            index.replace(CASE_KEPT_HEADING, "## The case"),
            CASE_KEPT_HEADING,
        ),
        (
            "no link to the record",
            good.clone(),
            index.replace(
                "[assurance-forge-review-2026-12-10.md](assurance-forge-review-2026-12-10.md)",
                "the record",
            ),
            "does not link",
        ),
        (
            "the link only outside the section",
            good.clone(),
            index
                .replace(
                    "[assurance-forge-review-2026-12-10.md](assurance-forge-review-2026-12-10.md)",
                    "the record",
                )
                .replace(
                    "## Review records\n\nNone.",
                    "## Review records\n\n\
                     [assurance-forge-review-2026-12-10.md](assurance-forge-review-2026-12-10.md)",
                ),
            "does not link",
        ),
    ] {
        assert!(
            record != good || index_text != index,
            "LIB-DOC-026: the mutation \"{what}\" must change the record or the index"
        );
        let problems = af_r2_problems(Some(&record), Some(&index_text), &matrix);
        assert!(
            problems.len() == 1 && problems[0].contains(marker),
            "LIB-DOC-026: {what} must be reported once, naming `{marker}`; found {problems:#?}"
        );
    }
    let problems = af_r2_problems(
        read_optional(AF_RECORD).as_deref(),
        read_optional(SECURITY_INDEX).as_deref(),
        &matrix,
    );
    assert!(
        problems.is_empty(),
        "LIB-DOC-026: {AF_RECORD} must have a section headed `{AF_R2_HEADING}` that says \
         {AF_R2_COUNT:?}, names F83 to F119 and the R1 findings {AF_R2_CITED_R1:?}, and has a \
         subsection `{AF_R2_WORKED_HEADING}`; the record cites only rows the matrix holds; and \
         {SECURITY_INDEX} has `{CASE_KEPT_HEADING}` linking the record. Found: {problems:#?}"
    );
}
