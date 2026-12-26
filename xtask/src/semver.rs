//! The semver check of `sacm`'s public API, `cargo xtask semver`
//! (LIB-QA-006, LIB-QA-047; ADR 0046 D4 and its amendment 1).
//!
//! cargo-semver-checks compares the crate with the newest release on
//! crates.io, with the `serde` feature only (ADR 0045 D7). [`semver_plan`]
//! decides how, from three inputs:
//!
//! - **Baseline.** The highest `vX.Y.Z` tag, compared numerically; tags with
//!   a pre-release are not releases. On the release commit, where that tag
//!   names the workspace version and is on the commit checked (`HEAD`), it is
//!   left out, because the release may not be on crates.io yet: the tag
//!   before it is the baseline. [`cmd_semver`] leaves it out before it calls
//!   [`semver_plan`].
//! - **Declared break.** A section of `CHANGELOG.md` has a line `### Breaking`
//!   followed by a `- ` entry before the next `### ` or `## ` heading. It is a
//!   break of the Rust API when the entry starts with `- **API:** `. The
//!   section is `## [Unreleased]`, or `## [X.Y.Z]` when the workspace version
//!   X.Y.Z differs from the baseline.
//! - **Workspace version.** It says which rule applies:
//!
//! | Workspace version | A break is declared | Release type |
//! |---|---|---|
//! | 0.x, no bump or a minor bump | of the API | `major`, and the breaks are reported |
//! | 0.x, a patch bump | of the API | the versions decide, so the break fails |
//! | 0.x | not of the API, or none | `minor`, so any API break fails |
//! | from 1.0, no bump | any | an error: it needs the major bump |
//! | from 1.0, no bump | none | `minor` |
//! | from 1.0, a bump, also 0.x to 1.0.0 | not read | the versions decide |
//!
//! cargo-semver-checks' `--release-type` is absolute: at `minor`, a 0.x
//! break fails even though Cargo would accept it in a 0.x minor bump.
//!
//! A check that fails because the baseline is not in the registry (its
//! output says `not found in registry`) is reported as such, naming the
//! version, not as a break.

use std::fs::{self, OpenOptions};
use std::io::{BufRead as _, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::output_error;

/// The error for a declared break after 1.0 without the major bump.
const AFTER_1_0: &str =
    "a breaking change after 1.0 needs the major version bump in this pull request";

/// What cargo-semver-checks writes when the baseline version is not in the
/// registry (`crate sacm version 0.7.2 not found in registry`).
const NOT_IN_REGISTRY: &str = "not found in registry";

/// The heading of the declared breaks in a section of `CHANGELOG.md`.
const BREAKING: &str = "### Breaking";

/// How an entry under [`BREAKING`] that declares a break of the Rust API
/// starts.
const API_ENTRY: &str = "- **API:** ";

/// The heading of the section for the next release.
const UNRELEASED: &str = "## [Unreleased]";

/// The release type cargo-semver-checks checks against (`--release-type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseType {
    /// Any change is allowed: a declared API break before 1.0.
    Major,
    /// A breaking change fails the check.
    Minor,
}

impl ReleaseType {
    /// The name cargo-semver-checks takes: `"major"` or `"minor"`.
    ///
    /// ```
    /// assert_eq!(xtask::semver::ReleaseType::Major.as_str(), "major");
    /// ```
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }
}

/// How `cargo xtask semver` runs cargo-semver-checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemverPlan {
    /// The release to compare with, `X.Y.Z` without the tag's `v`.
    pub baseline: String,
    /// The release type to pass, or `None` when the versions decide.
    pub release_type: Option<ReleaseType>,
    /// Whether to list the breaks in the output and the job summary: for a
    /// declared API break before 1.0, or a major version bump.
    pub report_breaks: bool,
}

/// Decide how to check the API, from the text of `CHANGELOG.md`, the
/// workspace version and the repository's tags.
///
/// ```
/// use xtask::semver::{ReleaseType, semver_plan};
///
/// let changelog = "## [Unreleased]\n\n### Breaking\n\n- **API:** removed `x`\n\n## [0.4.0] - 2026-11-26\n";
/// let plan = semver_plan(changelog, "0.4.0", &["v0.3.0", "v0.4.0"])?;
/// assert_eq!(plan.baseline, "0.4.0");
/// assert_eq!(plan.release_type, Some(ReleaseType::Major));
/// assert!(plan.report_breaks);
///
/// // Without the marker, the entry declares no break of the Rust API.
/// let plan = semver_plan(&changelog.replace("**API:** ", ""), "0.4.0", &["v0.4.0"])?;
/// assert_eq!(plan.release_type, Some(ReleaseType::Minor));
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// Returns a message naming what is missing, the first that applies of:
/// `CHANGELOG.md` has no `## [Unreleased]` line; no tag is `vX.Y.Z`; the
/// workspace version is no `X.Y.Z`; it is below the baseline; from 1.0, a
/// break is declared with the version unchanged.
pub fn semver_plan(
    changelog: &str,
    workspace_version: &str,
    tags: &[&str],
) -> Result<SemverPlan, String> {
    let unreleased = breaking_entries(changelog, |line| line == UNRELEASED)
        .ok_or_else(|| format!("CHANGELOG.md has no `{UNRELEASED}` line"))?;
    let (base, baseline) = tags
        .iter()
        .filter_map(|tag| tag.strip_prefix('v'))
        .filter_map(|tag| version(tag).map(|parsed| (parsed, tag)))
        .max()
        .ok_or_else(|| {
            "no release tag vX.Y.Z, so there is no baseline to check against".to_owned()
        })?;
    let current = version(workspace_version).ok_or_else(|| {
        format!("the workspace version {workspace_version:?} is no X.Y.Z version")
    })?;
    if current < base {
        return Err(format!(
            "the workspace version {workspace_version} is below the baseline {baseline}"
        ));
    }
    let plan = |release_type, report_breaks| SemverPlan {
        baseline: (*baseline).to_owned(),
        release_type,
        report_breaks,
    };
    let bumped = current != base;
    if current.0 > 0 {
        return match (bumped, unreleased.is_empty()) {
            (true, _) => Ok(plan(None, current.0 != base.0)),
            (false, true) => Ok(plan(Some(ReleaseType::Minor), false)),
            (false, false) => Err(AFTER_1_0.to_owned()),
        };
    }
    let entries = if bumped {
        let heading = format!("## [{workspace_version}]");
        breaking_entries(changelog, |line| line.starts_with(&heading)).unwrap_or_default()
    } else {
        unreleased
    };
    if !entries.iter().any(|entry| entry.starts_with(API_ENTRY)) {
        return Ok(plan(Some(ReleaseType::Minor), false));
    }
    if bumped && current.1 == base.1 {
        // A patch bump allows no break, declared or not.
        return Ok(plan(None, false));
    }
    Ok(plan(Some(ReleaseType::Major), true))
}

/// The first line of each entry under `### Breaking` in the first section
/// whose heading `is_heading` accepts, or `None` when there is no such section.
fn breaking_entries(changelog: &str, is_heading: impl Fn(&str) -> bool) -> Option<Vec<&str>> {
    let mut lines = changelog.lines().skip_while(|line| !is_heading(line));
    lines.next()?;
    let mut in_breaking = false;
    let mut entries = Vec::new();
    for line in lines.take_while(|line| !line.starts_with("## ")) {
        if line == BREAKING {
            in_breaking = true;
        } else if line.starts_with("### ") {
            in_breaking = false;
        } else if in_breaking && line.starts_with("- ") {
            entries.push(line);
        }
    }
    Some(entries)
}

/// `X.Y.Z` as numbers, or `None` for anything else.
fn version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.');
    let mut number = || {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let parsed = (number()?, number()?, number()?);
    parts.next().is_none().then_some(parsed)
}

/// The cargo arguments that check `sacm` against `baseline` with the `serde`
/// feature only, at `release_type` when given.
///
/// ```
/// use xtask::semver::{ReleaseType, semver_args};
///
/// let args = semver_args("0.4.0", Some(ReleaseType::Minor));
/// assert_eq!(args[..2], ["semver-checks", "--package"]);
/// assert_eq!(args[args.len() - 2..], ["--release-type", "minor"]);
/// ```
#[must_use]
pub fn semver_args(baseline: &str, release_type: Option<ReleaseType>) -> Vec<String> {
    let mut args: Vec<String> = [
        "semver-checks",
        "--package",
        "sacm",
        "--baseline-version",
        baseline,
        "--only-explicit-features",
        "--features",
        "serde",
    ]
    .iter()
    .map(|&arg| arg.to_owned())
    .collect();
    if let Some(release_type) = release_type {
        args.push("--release-type".to_owned());
        args.push(release_type.as_str().to_owned());
    }
    args
}

/// `cargo xtask semver`: check `sacm`'s public API in the repository at
/// `root` against the last release, as [`semver_plan`] decides.
///
/// On the release commit, the release tag is left out of the tags first (see
/// the module documentation). Writes the plan to `out`, then runs
/// `cargo semver-checks` with its output on the terminal. When the plan
/// reports breaks, it runs the check again at `minor`, writes what it found
/// to `out` and, when `GITHUB_STEP_SUMMARY` is set, appends it to that file;
/// this second run never fails the command.
///
/// # Errors
///
/// Returns a message when `CHANGELOG.md`, the workspace version in
/// `Cargo.toml` or the tags cannot be read, when [`semver_plan`] fails, when
/// cargo-semver-checks is not installed or cannot be run, when the baseline
/// is not on crates.io, when cargo-semver-checks finds a break the plan does
/// not allow, or when writing to `out` or the job summary fails.
pub fn cmd_semver(root: &Path, out: &mut dyn Write) -> Result<(), String> {
    let changelog = read(&root.join("CHANGELOG.md"))?;
    let workspace_version = workspace_version(root)?;
    let all_tags = tags(root, &[])?;
    let head_tags = tags(root, &["--points-at", "HEAD"])?;
    let tags = baseline_tags(&all_tags, &head_tags, &workspace_version);
    let plan = semver_plan(&changelog, &workspace_version, &tags)?;
    let release_type = plan
        .release_type
        .map_or("from the versions", ReleaseType::as_str);
    writeln!(
        out,
        "semver: sacm {workspace_version} against {} (crates.io), features: serde only, \
         release type: {release_type}",
        plan.baseline
    )
    .and_then(|()| out.flush())
    .map_err(output_error)?;

    // Without the tool, cargo fails as a break would; say which it is.
    let installed = cargo(root)
        .args(["semver-checks", "--version"])
        .output()
        .map_err(could_not_run)?;
    if !installed.status.success() {
        return Err(
            "cargo-semver-checks is not installed: `cargo semver-checks --version` failed"
                .to_owned(),
        );
    }
    let (status, stderr) =
        run_showing_stderr(cargo(root).args(semver_args(&plan.baseline, plan.release_type)))?;
    if !status.success() {
        if stderr.contains(NOT_IN_REGISTRY) {
            return Err(format!(
                "cargo semver-checks {status}: the baseline sacm {} is not on crates.io yet, so \
                 the API cannot be compared with it",
                plan.baseline
            ));
        }
        return Err(match plan.release_type {
            Some(ReleaseType::Minor) if version(&plan.baseline).is_some_and(|v| v.0 == 0) => {
                let section = if workspace_version == plan.baseline {
                    "Unreleased"
                } else {
                    &workspace_version
                };
                format!(
                    "cargo semver-checks {status}: a break of the Rust API that CHANGELOG.md does \
                     not list under [{section}] {BREAKING}, in an entry that starts with `{}`",
                    API_ENTRY.trim_end()
                )
            }
            Some(ReleaseType::Minor) => AFTER_1_0.to_owned(),
            Some(ReleaseType::Major) => format!("cargo semver-checks {status}"),
            None => format!(
                "the change needs a larger version bump than {} → {workspace_version}",
                plan.baseline
            ),
        });
    }
    if plan.report_breaks {
        report_breaks(root, &plan.baseline, out)?;
    }
    Ok(())
}

/// The tags that can be the baseline: `tags`, without the release tag on
/// the release commit. That is the highest `vX.Y.Z` tag when it names
/// `workspace_version` and is one of `head_tags`, the tags on the commit
/// checked; its release may not be on crates.io yet.
fn baseline_tags<'t>(
    tags: &'t [String],
    head_tags: &[String],
    workspace_version: &str,
) -> Vec<&'t str> {
    let highest = tags
        .iter()
        .filter_map(|tag| Some((version(tag.strip_prefix('v')?)?, tag.as_str())))
        .max()
        .map(|(_, tag)| tag);
    let release = format!("v{workspace_version}");
    let skip = highest.filter(|tag| *tag == release && head_tags.iter().any(|head| head == tag));
    tags.iter()
        .map(String::as_str)
        .filter(|tag| Some(*tag) != skip)
        .collect()
}

/// Run `command` with its stdout on the terminal and its stderr passed on to
/// this process's stderr as it comes, and return its status with what it
/// wrote to stderr.
fn run_showing_stderr(command: &mut Command) -> Result<(std::process::ExitStatus, String), String> {
    let mut child = command
        .stderr(Stdio::piped())
        .spawn()
        .map_err(could_not_run)?;
    let mut seen = String::new();
    if let Some(stderr) = child.stderr.take() {
        let mut reader = BufReader::new(stderr);
        let mut line = Vec::new();
        let mut terminal = std::io::stderr();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    // The terminal is a courtesy; a failed write loses no result.
                    let _ = terminal.write_all(&line);
                    seen.push_str(&String::from_utf8_lossy(&line));
                }
            }
        }
    }
    let status = child.wait().map_err(could_not_run)?;
    Ok((status, seen))
}

/// Run the check at `minor`, ignoring its status, and write what it found to
/// `out` and the job summary.
fn report_breaks(root: &Path, baseline: &str, out: &mut dyn Write) -> Result<(), String> {
    let output = cargo(root)
        .args(semver_args(baseline, Some(ReleaseType::Minor)))
        .output()
        .map_err(could_not_run)?;
    let mut found = String::from_utf8_lossy(&output.stdout).into_owned();
    found.push_str(&String::from_utf8_lossy(&output.stderr));
    let heading = format!("### Breaking changes against {baseline} (declared; LIB-QA-006)");
    writeln!(out, "{heading}\n{found}").map_err(output_error)?;
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let summary = Path::new(&summary);
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(summary)
            .and_then(|mut file| {
                let fence = if found.ends_with('\n') { "" } else { "\n" };
                write!(file, "{heading}\n\n```text\n{found}{fence}```\n")
            })
            .map_err(|e| format!("write {}: {e}", summary.display()))?;
    }
    Ok(())
}

/// The cargo that runs xtask, in `root`.
fn cargo(root: &Path) -> Command {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(program);
    command.current_dir(root);
    command
}

/// The error for a cargo-semver-checks that cannot be started.
// Takes the error by value so that it can be passed to `map_err` directly.
#[allow(clippy::needless_pass_by_value)]
fn could_not_run(error: std::io::Error) -> String {
    format!("could not run cargo semver-checks (is cargo-semver-checks installed?): {error}")
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// The `[workspace.package] version` of the root `Cargo.toml`.
fn workspace_version(root: &Path) -> Result<String, String> {
    let path = root.join("Cargo.toml");
    let manifest: toml::Table = read(&path)?
        .parse()
        .map_err(|e| format!("parse {}: {e}", path.display()))?;
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{} has no [workspace.package] version", path.display()))
}

/// The tags `git tag --list v*` gives in `root`, with `filter` (such as
/// `--points-at HEAD`) before `--list`.
fn tags(root: &Path, filter: &[&str]) -> Result<Vec<String>, String> {
    let command = std::iter::once("git tag")
        .chain(filter.iter().copied())
        .chain(["--list", "v*"])
        .collect::<Vec<_>>()
        .join(" ");
    let output = Command::new("git")
        .arg("tag")
        .args(filter)
        .args(["--list", "v*"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("could not run {command}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{command} {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{ReleaseType, baseline_tags, semver_plan, version};

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|&item| item.to_owned()).collect()
    }

    #[test]
    fn baseline_tags_leave_out_the_release_tag_on_the_release_commit() {
        let tags = strings(&["v0.7.1", "v0.7.3", "v0.8.0-rc.1", "v0.7.2", "x"]);
        let all: Vec<&str> = tags.iter().map(String::as_str).collect();
        let without = |left_out: &str| -> Vec<&str> {
            all.iter().copied().filter(|tag| *tag != left_out).collect()
        };
        for (what, head, version, expected) in [
            (
                "the release commit",
                &["v0.7.3"][..],
                "0.7.3",
                without("v0.7.3"),
            ),
            (
                "the release commit with another tag on it",
                &["x", "v0.7.3"][..],
                "0.7.3",
                without("v0.7.3"),
            ),
            ("a commit after the release", &[][..], "0.7.3", all.clone()),
            (
                "the highest tag on HEAD, naming another version",
                &["v0.7.3"][..],
                "0.7.4",
                all.clone(),
            ),
            (
                "a lower tag on HEAD naming the version",
                &["v0.7.2"][..],
                "0.7.2",
                all.clone(),
            ),
            (
                "a pre-release on HEAD",
                &["v0.8.0-rc.1"][..],
                "0.8.0-rc.1",
                all.clone(),
            ),
        ] {
            assert_eq!(
                baseline_tags(&tags, &strings(head), version),
                expected,
                "LIB-QA-006: {what}"
            );
        }
        assert_eq!(
            baseline_tags(&strings(&["v0.1.0"]), &strings(&["v0.1.0"]), "0.1.0"),
            Vec::<&str>::new(),
            "LIB-QA-006: the first release commit leaves no baseline"
        );
    }

    #[test]
    fn a_bump_without_its_own_section_does_not_read_unreleased() {
        let changelog = "## [Unreleased]\n\n### Breaking\n\n- **API:** a break\n";
        assert_eq!(
            semver_plan(changelog, "0.5.0", &["v0.4.0"]).map(|plan| plan.release_type),
            Ok(Some(ReleaseType::Minor)),
            "LIB-QA-047: 0.4.0 -> 0.5.0 with no [0.5.0] section"
        );
    }

    #[test]
    fn a_dash_inside_a_line_starts_no_entry() {
        let changelog = "## [Unreleased]\n\n### Breaking\n\nNothing yet - see below.\n";
        assert_eq!(
            semver_plan(changelog, "1.0.0", &["v1.0.0"]).map(|plan| plan.release_type),
            Ok(Some(ReleaseType::Minor)),
            "LIB-QA-006: prose under ### Breaking declares no break"
        );
    }

    #[test]
    fn version_is_three_runs_of_digits() {
        assert_eq!(version("0.10.2"), Some((0, 10, 2)));
        // `u64::from_str` alone would take a leading `+`.
        for bad in [
            "+0.4.0", "0.+4.0", "0.4.+0", "", "0.4", "0.4.0.1", "0..0", "v0.4.0",
        ] {
            assert_eq!(version(bad), None, "{bad:?} is no X.Y.Z version");
        }
    }
}
