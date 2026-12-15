//! Finding an entry of `CHANGELOG.md`, for every test that pins one
//! (LIB-QA-005).
//!
//! Each test that includes it declares it with `#[path]`. An entry not yet
//! released stands in `## [Unreleased]` until step 2 of `docs/releasing.md`
//! dates that section, and in the newest dated section after: the helper
//! finds it in either, so dating the CHANGELOG breaks no test. Once a later
//! release is dated above it, the test names the release that shipped it.

/// Where a pinned entry stands.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Release<'a> {
    /// Not yet released: `## [Unreleased]`, or the newest dated section.
    Next,
    /// Released in this version: `## [<version>] - <date>`.
    Shipped(&'a str),
}

/// Finds `entry` under `### {kind}` of the section `release` names in
/// `changelog`. White space runs compare as one space, so a wrapped entry
/// matches its one-line form.
///
/// # Errors
///
/// What is missing, as a message that starts with `row`: the section, or
/// the entry under `### {kind}` of it.
pub(crate) fn changelog_entry(
    row: &str,
    changelog: &str,
    release: Release<'_>,
    kind: &str,
    entry: &str,
) -> Result<(), String> {
    let sections = sections(changelog);
    let candidates: Vec<&(&str, Vec<&str>)> = match release {
        Release::Next => {
            let unreleased = sections
                .iter()
                .find(|(heading, _)| *heading == "## [Unreleased]");
            let newest = sections.iter().find(|(heading, _)| is_dated(heading));
            unreleased.into_iter().chain(newest).collect()
        }
        Release::Shipped(version) => {
            let start = format!("## [{version}] - ");
            sections
                .iter()
                .filter(|(heading, _)| heading.starts_with(&start) && is_dated(heading))
                .collect()
        }
    };
    if candidates.is_empty() {
        return Err(format!(
            "{row}: CHANGELOG.md has no section for {release:?}"
        ));
    }
    let wanted = collapsed(entry);
    let heading = format!("### {kind}");
    for (_, lines) in &candidates {
        let under: Vec<&str> = lines
            .iter()
            .skip_while(|line| **line != heading)
            .skip(1)
            .take_while(|line| !line.starts_with("### "))
            .copied()
            .collect();
        if collapsed(&under.join("\n")).contains(&wanted) {
            return Ok(());
        }
    }
    let searched: Vec<&str> = candidates.iter().map(|(heading, _)| *heading).collect();
    Err(format!(
        "{row}: CHANGELOG.md does not hold, under {heading:?} of {searched:?}, the entry {entry:?}"
    ))
}

/// Each `## ` section of `changelog`: its heading line and the lines under
/// it, up to the next `## ` heading.
fn sections(changelog: &str) -> Vec<(&str, Vec<&str>)> {
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in changelog.lines() {
        if line.starts_with("## ") {
            sections.push((line, Vec::new()));
        } else if let Some((_, lines)) = sections.last_mut() {
            lines.push(line);
        }
    }
    sections
}

/// Whether `heading` is a dated release heading, `## [X.Y.Z] - YYYY-MM-DD`.
fn is_dated(heading: &str) -> bool {
    let Some(rest) = heading.strip_prefix("## [") else {
        return false;
    };
    let Some((_, date)) = rest.split_once("] - ") else {
        return false;
    };
    let lengths: Vec<usize> = date.split('-').map(str::len).collect();
    lengths == [4, 2, 2]
        && date
            .bytes()
            .all(|byte| byte == b'-' || byte.is_ascii_digit())
}

/// `text` with every run of white space made one space.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
