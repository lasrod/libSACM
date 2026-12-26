//! Statements the docs must make, read from the source files (LIB-DOC-022,
//! LIB-DOC-023).
//!
//! - **The read-peak table** in `xmi`'s rustdoc gives a reference end listing
//!   one id 16,000,000 times, strict and tolerant, as its last two rows, and a
//!   bullet says that the budget counts neither ids nor small elements,
//!   together the worst input known (LIB-DOC-022; security reviews 2026-12-10, R3, and
//!   2026-12-26, R8).
//! - **Freeing an id** checks only typed references and XMI metadata: the
//!   rustdoc of `DeleteElement` and `DiscardPreservedContent`, and the
//!   guide's "Edit" section, say that a reference inside another element's
//!   preserved content is kept (LIB-DOC-023; security review 2026-12-10, E3).

use std::path::Path;

/// The text of `relative`, a path from the crate's directory.
fn text_of(row: &str, relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{row}: setup: cannot read {}: {error}", path.display()))
}

/// `text` with every run of white space one space.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `///` lines of `source`, each without `///` and the one space after
/// it.
fn doc_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("///"))
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect()
}

/// Whether `text` is a number written with commas between thousands, such as
/// `32,000,300`, and its value.
fn grouped_number(text: &str) -> Option<u64> {
    let groups: Vec<&str> = text.split(',').collect();
    let (first, rest) = groups.split_first()?;
    let well_formed = (1..=3).contains(&first.len())
        && rest.iter().all(|group| group.len() == 3)
        && groups
            .iter()
            .all(|group| group.chars().all(|character| character.is_ascii_digit()));
    if !well_formed {
        return None;
    }
    groups.concat().parse().ok()
}

/// Whether `text` is a decimal number such as `1.25` or `3`.
fn decimal(text: &str) -> Option<f64> {
    let digits = text
        .chars()
        .all(|character| character.is_ascii_digit() || character == '.');
    if digits && !text.is_empty() {
        text.parse().ok()
    } else {
        None
    }
}

// --- LIB-DOC-022 ---------------------------------------------------------------------------

const ROW_022: &str = "LIB-DOC-022";

/// The header of the read-peak table.
const PEAK_HEADER: &str = "| Input | Peak | Time |";

/// The input cell of the strict id-list row, up to its size.
const STRICT_ID_LIST: &str =
    "strict: one AssertedInference whose `source` lists `a` 16,000,000 times: ";

/// The input cell of the tolerant id-list row.
const TOLERANT_ID_LIST: &str = "tolerant: the same input";

/// The bullet after "Preserved content", up to its factor.
const ID_LISTS_BULLET: &str = "- **Small elements and id lists.** The budget counts neither. Together, \
    up to the node and size limits, they are the worst input known, at 2,774 MiB. Small elements \
    alone take up to about 110 times their bytes. Each id a reference end lists is held on its \
    own, so the last two take about ";

/// `row`, a table row `| a | b | c |`, as its cells.
fn cells(row: &str) -> Vec<&str> {
    row.trim()
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split(" | ")
        .map(str::trim)
        .collect()
}

/// `peak` is a whole number of MiB, and `time` a range `a to b s` with a no
/// more than b.
fn assert_measured(what: &str, peak: &str, time: &str) {
    let mib = peak
        .strip_suffix(" MiB")
        .and_then(grouped_number)
        .unwrap_or_else(|| panic!("{ROW_022}: {what}: the peak {peak:?} is not a number of MiB"));
    assert!(mib > 0, "{ROW_022}: {what}: the peak is 0 MiB");
    let range = time
        .strip_suffix(" s")
        .and_then(|range| range.split_once(" to "))
        .and_then(|(low, high)| Some((decimal(low)?, decimal(high)?)));
    let Some((low, high)) = range else {
        panic!("{ROW_022}: {what}: the time {time:?} is not a range \"a to b s\"");
    };
    assert!(
        low <= high,
        "{ROW_022}: {what}: the time {time:?} runs from more to less"
    );
}

#[test]
fn lib_doc_022_the_read_peak_table_gives_the_id_list_rows() {
    let source = text_of(ROW_022, "src/xmi.rs");
    let lines = doc_lines(&source);
    let Some(header) = lines.iter().position(|line| *line == PEAK_HEADER) else {
        panic!("{ROW_022}: src/xmi.rs has no table with the header {PEAK_HEADER:?}");
    };
    let rows: Vec<&str> = lines
        .get(header + 2..)
        .unwrap_or_default()
        .iter()
        .copied()
        .take_while(|line| line.starts_with('|'))
        .collect();
    assert!(
        rows.len() >= 8,
        "{ROW_022}: the read-peak table has {} rows, not the six it had and the two id-list \
         rows after them: {rows:#?}",
        rows.len()
    );
    let [.., strict, tolerant] = rows.as_slice() else {
        panic!("{ROW_022}: the read-peak table has fewer than two rows");
    };

    let strict = cells(strict);
    let [input, peak, time] = strict.as_slice() else {
        panic!("{ROW_022}: the strict id-list row has not three cells: {strict:?}");
    };
    let size = input
        .strip_prefix(STRICT_ID_LIST)
        .and_then(|rest| rest.strip_suffix(" bytes"))
        .unwrap_or_else(|| {
            panic!(
                "{ROW_022}: the last row but one is not the strict id-list row \
                 \"{STRICT_ID_LIST}N bytes\": {input:?}"
            )
        });
    let bytes = grouped_number(size).unwrap_or_else(|| {
        panic!("{ROW_022}: the strict id-list row's size {size:?} is no number")
    });
    assert!(
        (32_000_000..32_100_000).contains(&bytes),
        "{ROW_022}: the strict id-list input is {bytes} bytes, not about 32,000,300: 16,000,000 \
         ids of two bytes"
    );
    assert_measured("the strict id-list row", peak, time);

    let tolerant = cells(tolerant);
    let [input, peak, time] = tolerant.as_slice() else {
        panic!("{ROW_022}: the tolerant id-list row has not three cells: {tolerant:?}");
    };
    assert_eq!(
        *input, TOLERANT_ID_LIST,
        "{ROW_022}: the last row is not the tolerant id-list row"
    );
    assert_measured("the tolerant id-list row", peak, time);

    // The bullet that says why, right after the "Preserved content" bullet,
    // and at most four lines (LIB-DOC-015).
    let Some(bullet) = lines
        .iter()
        .position(|line| line.starts_with("- **Small elements and id lists.**"))
    else {
        panic!("{ROW_022}: src/xmi.rs has no bullet \"- **Small elements and id lists.**\"");
    };
    let previous = lines
        .get(..bullet)
        .unwrap_or_default()
        .iter()
        .rev()
        .find(|line| line.starts_with("- "));
    assert!(
        previous.is_some_and(|line| line.starts_with("- **Preserved content.**")),
        "{ROW_022}: the bullet before \"Id lists\" is {previous:?}, not \"Preserved content\""
    );
    let length = lines
        .get(bullet + 1..)
        .unwrap_or_default()
        .iter()
        .take_while(|line| line.starts_with("  "))
        .count()
        + 1;
    assert!(
        length <= 4,
        "{ROW_022}: the \"Id lists\" bullet is {length} lines, more than four"
    );
    let text = collapsed(
        &lines
            .get(bullet..bullet + length)
            .unwrap_or_default()
            .join(" "),
    );
    let factor = text
        .strip_prefix(ID_LISTS_BULLET)
        .and_then(|rest| rest.strip_suffix(" times their bytes."))
        .unwrap_or_else(|| {
            panic!(
                "{ROW_022}: the bullet is not \"{ID_LISTS_BULLET}K times their bytes.\": {text:?}"
            )
        });
    assert!(
        grouped_number(factor).is_some_and(|factor| factor > 1),
        "{ROW_022}: the bullet's factor {factor:?} is not a whole number over 1"
    );
}

// --- LIB-DOC-023 ---------------------------------------------------------------------------

const ROW_023: &str = "LIB-DOC-023";

/// What freeing an id does not check.
const NOT_CHECKED: &str = "Only typed references and XMI metadata are checked when an id is \
                           freed: a reference inside another element's preserved content, such \
                           as `href=\"#n1\"`, is kept, and resolves to whatever later takes the \
                           id.";

/// The doc lines of `source` from the one starting with `from` to the next
/// that starts with `until`, `from`'s included, collapsed into one text.
fn section(row: &str, file: &str, lines: &[&str], from: &str, until: &str) -> String {
    let Some(start) = lines.iter().position(|line| line.starts_with(from)) else {
        panic!("{row}: {file} has no doc line {from:?}");
    };
    let rest = lines.get(start + 1..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|line| line.starts_with(until))
        .unwrap_or(rest.len());
    collapsed(&lines.get(start..=start + end).unwrap_or_default().join(" "))
}

/// `text` holds `bullet` after `after`.
fn assert_after(what: &str, text: &str, after: &str, bullet: &str) {
    let Some(at) = text.find(bullet) else {
        panic!("{ROW_023}: {what} does not hold {bullet:?}: {text}");
    };
    let Some(before) = text.find(after) else {
        panic!("{ROW_023}: {what} does not hold {after:?}: {text}");
    };
    assert!(
        before < at,
        "{ROW_023}: {what}: {bullet:?} is not after {after:?}"
    );
}

#[test]
fn lib_doc_023_freeing_an_id_says_preserved_references_are_not_checked() {
    let bullet = format!("- **Preserved references are not checked.** {NOT_CHECKED}");

    let delete = text_of(ROW_023, "src/edit/delete.rs");
    let references = section(
        ROW_023,
        "src/edit/delete.rs",
        &doc_lines(&delete),
        "# What happens to references",
        "# ",
    );
    assert_after(
        "DeleteElement's \"What happens to references\"",
        &references,
        "- **Preserved content**",
        &bullet,
    );

    let discard = text_of(ROW_023, "src/edit/discard.rs");
    let lines = doc_lines(&discard);
    let doc = section(
        ROW_023,
        "src/edit/discard.rs",
        &lines,
        "Removes all of one element's preserved content",
        "# ",
    );
    assert_after(
        "DiscardPreservedContent's rustdoc",
        &doc,
        "- **A reference to a freed id**",
        &bullet,
    );

    let guide = text_of(ROW_023, "GUIDE.md");
    let Some(start) = guide.find("\n## Edit\n") else {
        panic!("{ROW_023}: GUIDE.md has no section \"## Edit\"");
    };
    let rest = guide.get(start + 1..).unwrap_or_default();
    let end = rest
        .get(1..)
        .and_then(|after| after.find("\n## "))
        .map_or(rest.len(), |end| end + 1);
    let edit = collapsed(rest.get(..end).unwrap_or_default());
    assert_after(
        "GUIDE.md's \"Edit\"",
        &edit,
        "- **Content rules are not refused.**",
        &format!(
            "- **Preserved references are not checked** by `DeleteElement` and \
             `DiscardPreservedContent`. {NOT_CHECKED}"
        ),
    );
}
