//! Supply-chain and release checks of the repository's own files (slices 0104
//! and 0105).
//!
//! - LIB-QA-020: every action is pinned to a commit SHA, every workflow's
//!   top-level token is read-only, and Dependabot updates the actions.
//! - LIB-QA-021: `release.yml` publishes by crates.io trusted publishing.
//! - LIB-QA-022: a release needs a signed tag on `main`.
//! - LIB-QA-023: each release carries SBOMs and build provenance.
//! - LIB-QA-024: the Scorecard workflow runs weekly and on `main`.
//! - LIB-SEC-009: `docs/threat-model.md` covers each defence and the supply chain.
//! - LIB-SEC-010: its `## OpenSSF Scorecard` dates the run, and its table names
//!   real Scorecard checks, with scores, and the two accepted gaps.
//! - LIB-SEC-015: it names the M9 defences beyond the read and the accepted
//!   risks (slice 0110).
//! - LIB-SEC-016: each finding of a security review record has one
//!   disposition, and `docs/security/README.md` lists each record with its
//!   counts (slice 0110).
//! - LIB-QA-028: `codeql.yml` analyses the code with the extended security
//!   queries (slice 0112).
//! - LIB-QA-029: `ci.yml`'s `zizmor` job fails on any finding, and every
//!   zizmor ignore gives its reason.
//! - LIB-QA-031: no checkout keeps the token, and no `run:` script expands a
//!   workflow expression.
//! - LIB-QA-032: `advisories.yml` checks both lockfiles daily, and every
//!   Dependabot update waits seven days.
//! - LIB-QA-033: `release.yml` publishes, attests and releases only what its
//!   `check` job packaged, by SHA-256 (slice 0113).
//! - LIB-QA-034: its jobs use one pinned toolchain, and each SBOM is attested
//!   to its crate.
//! - LIB-SEC-018: the threat model says what the repository tooling checks
//!   and what the agent write guard leaves open.
//! - LIB-SEC-019: `docs/security/owasp.md` gives every item of the OWASP
//!   references a disposition and its evidence; its counts, its gaps and the
//!   rows it cites hold (slice 0114).
//! - LIB-SEC-020: `docs/security/openssf-best-practices.md` answers each of
//!   the 67 passing criteria once, in order, with a URL that resolves.
//! - LIB-QA-041: `codeql.yml` models local sources too (slice 0125).
//! - LIB-QA-042: `release.yml`'s `check` job fails unless each of main's
//!   required checks succeeded or was skipped on the tagged commit, and
//!   `GOVERNANCE.md` counts and names those checks.
//! - LIB-SEC-031: the threat model says how its threats were found, names the
//!   dependencies it trusts and its shared state, and gathers the risks it
//!   accepts under `## Residual risk`.
//! - LIB-QA-044: every release-mode `cargo test` in a workflow has overflow
//!   checks on, and every `cargo fuzz run` passes `--debug-assertions`.
//! - LIB-QA-043: the record of the code-scanning alerts on `main` gives each alert
//!   one group, with its count, GitHub reason and why no untrusted input
//!   reaches it, and `docs/security/README.md` links it (slice 0130).
//! - LIB-QA-045: `codeql.yml` skips the test folders and nothing else, and
//!   the threat model says so.
//! - LIB-QA-046: `release.yml`'s CI gate counts only the check runs of a push
//!   to `main`, and accepts `skipped` only for `MSRV`, which a docs-only
//!   change skips, and `fuzz (smoke)`, which runs only on pull requests
//!   (slice 0134).
//! - LIB-QA-048: `release.yml` installs Rust with the runner's `rustup`.
//! - LIB-QA-049: every package name in a lockfile is on a reviewed list.
//!
//! The checks read the YAML line by line, as `repo_checks.rs` does. The
//! LIB-QA-020 checks are also pinned by synthetic text; nothing on disk is changed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SECURITY_DIR: &str = "docs/security";
const SECURITY_INDEX: &str = "docs/security/README.md";
const MATRIX: &str = "docs/matrix/functionality-matrix.toml";
const WORKFLOWS: &str = ".github/workflows";
const DEPENDABOT: &str = ".github/dependabot.yml";
const RELEASE: &str = ".github/workflows/release.yml";
const SCORECARD: &str = ".github/workflows/scorecard.yml";
const RELEASING: &str = "docs/releasing.md";
const THREAT_MODEL: &str = "docs/threat-model.md";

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

/// The text of `rel`; a missing file fails the test with `row`'s message.
fn read_for(row: &str, rel: &str, what: &str) -> String {
    read_optional(rel).unwrap_or_else(|| panic!("{row}: {rel} is missing; {what}"))
}

/// The workflows, `(path, text)`, sorted by path.
fn workflows() -> Vec<(String, String)> {
    let dir = repository_root().join(WORKFLOWS);
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {WORKFLOWS}: {e}"))
        .map(|entry| entry.unwrap_or_else(|e| panic!("read {WORKFLOWS}: {e}")))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|ext| ext == "yml" || ext == "yaml")
        })
        .map(|name| {
            let rel = format!("{WORKFLOWS}/{name}");
            let text = read_optional(&rel).unwrap_or_else(|| panic!("read {rel}: not found"));
            (rel, text)
        })
        .collect();
    files.sort();
    files
}

fn require(problems: &mut Vec<String>, ok: bool, text: impl Into<String>) {
    if !ok {
        problems.push(text.into());
    }
}

// ---------------------------------------------------------------------------
// Reading YAML line by line
// ---------------------------------------------------------------------------

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_comment_or_blank(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// `line` without a trailing ` # comment`, and without trailing spaces.
fn without_comment(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    line.find(" #").map_or(line, |at| &line[..at]).trim_end()
}

/// The entry `key:` at the shallowest indent of `lines`: its inline value,
/// without a comment, and the lines nested under it. Comments and blank lines
/// are skipped.
fn section<'a>(lines: &[&'a str], key: &str) -> Option<(String, Vec<&'a str>)> {
    let lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !is_comment_or_blank(line))
        .collect();
    let depth = lines.iter().map(|line| indent(line)).min()?;
    let head = format!("{key}:");
    let start = lines.iter().position(|line| {
        let text = without_comment(line).trim();
        indent(line) == depth && (text == head || text.starts_with(&format!("{head} ")))
    })?;
    let value = without_comment(lines[start]).trim()[head.len()..]
        .trim()
        .to_owned();
    let body = lines[start + 1..]
        .iter()
        .take_while(|line| indent(line) > depth)
        .copied()
        .collect();
    Some((value, body))
}

/// The lines at the shallowest indent of `lines`, without comments, trimmed.
fn entries(lines: &[&str]) -> Vec<String> {
    let lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !is_comment_or_blank(line))
        .collect();
    let Some(depth) = lines.iter().map(|line| indent(line)).min() else {
        return Vec::new();
    };
    lines
        .iter()
        .filter(|line| indent(line) == depth)
        .map(|line| without_comment(line).trim().to_owned())
        .collect()
}

/// The keys at the shallowest indent of `lines`, in order.
fn keys(lines: &[&str]) -> Vec<String> {
    entries(lines)
        .iter()
        .map(|entry| entry.split(':').next().unwrap_or_default().to_owned())
        .collect()
}

/// The entries of a `permissions:` block, sorted; `None` when the value is inline.
fn permission_entries(lines: &[&str]) -> Option<Vec<String>> {
    let (value, body) = section(lines, "permissions")?;
    if !value.is_empty() {
        return None;
    }
    let mut entries = entries(&body);
    entries.sort();
    Some(entries)
}

/// The jobs of a workflow, in order: each key two spaces deep under `jobs:`,
/// with the lines of its body. Comment lines are dropped; blank lines kept.
/// (Copied from `repo_checks.rs`.)
fn workflow_jobs(ci: &str) -> Vec<(String, Vec<&str>)> {
    let mut jobs: Vec<(String, Vec<&str>)> = Vec::new();
    let mut in_jobs = false;
    for line in ci.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if !trimmed.is_empty() && indent(line) == 0 {
            in_jobs = trimmed == "jobs:";
            continue;
        }
        if !in_jobs {
            continue;
        }
        if indent(line) == 2 && !trimmed.contains(' ') {
            if let Some(name) = trimmed.strip_suffix(':') {
                jobs.push((name.to_owned(), Vec::new()));
                continue;
            }
        }
        if let Some((_, body)) = jobs.last_mut() {
            body.push(line);
        }
    }
    jobs
}

/// The body of the job `name`, empty when there is none. (Copied from
/// `repo_checks.rs`.)
fn job<'a>(jobs: &'a [(String, Vec<&'a str>)], name: &str) -> &'a [&'a str] {
    jobs.iter()
        .find(|(job, _)| job == name)
        .map_or(&[], |(_, body)| body.as_slice())
}

/// A step line without its indent and `- ` list marker.
fn step_line(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix("- ").unwrap_or(line)
}

/// The steps of the job `body`: each `- ` item six spaces deep under its
/// `steps:`, with its lines. (Copied from `repo_checks.rs`.)
fn job_steps<'a>(body: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut steps: Vec<Vec<&str>> = Vec::new();
    let mut in_steps = false;
    for &line in body {
        if line.trim().is_empty() {
            continue;
        }
        if indent(line) <= 4 {
            in_steps = line.trim() == "steps:";
            continue;
        }
        if !in_steps {
            continue;
        }
        if indent(line) == 6 && line.trim_start().starts_with("- ") {
            steps.push(vec![line]);
        } else if let Some(step) = steps.last_mut() {
            step.push(line);
        }
    }
    steps
}

/// The step's own entry `key`: its inline value and the lines under it.
fn step_entry(step: &[&str], key: &str) -> Option<(String, Vec<String>)> {
    let first = step.first()?;
    let head = format!("{}{}", " ".repeat(indent(first) + 2), step_line(first));
    let mut lines: Vec<&str> = vec![head.as_str()];
    lines.extend(step.iter().skip(1).copied());
    section(&lines, key).map(|(value, body)| (value, body.into_iter().map(str::to_owned).collect()))
}

/// The step's inline value of `key`.
fn step_value(step: &[&str], key: &str) -> Option<String> {
    step_entry(step, key).map(|(value, _)| value)
}

/// The action a step uses, without `@<ref>`; empty for a step with no `uses:`.
fn step_action(step: &[&str]) -> String {
    step_value(step, "uses")
        .map(|uses| uses.split('@').next().unwrap_or_default().to_owned())
        .unwrap_or_default()
}

/// The value of `key` under the step's `parent:` map (`with:`, `env:`).
fn step_nested(step: &[&str], parent: &str, key: &str) -> Option<String> {
    let (_, body) = step_entry(step, parent)?;
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    section(&body, key).map(|(value, _)| value)
}

/// The step's `run:` script, each line trimmed; empty when it has none.
fn step_run(step: &[&str]) -> String {
    match step_entry(step, "run") {
        Some((value, body)) if value.starts_with('|') || value.starts_with('>') => body
            .iter()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join("\n"),
        Some((value, _)) => value,
        None => String::new(),
    }
}

/// Every `run:` script of a job, joined.
fn job_runs(body: &[&str]) -> String {
    job_steps(body)
        .iter()
        .map(|step| step_run(step))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The index of the first step of `steps` that `matches`.
fn step_index(steps: &[Vec<&str>], matches: impl Fn(&[&str]) -> bool) -> Option<usize> {
    steps.iter().position(|step| matches(step))
}

/// The text of the Markdown section under `heading`, up to the next heading
/// of the same or a higher level.
fn markdown_section(text: &str, heading: &str) -> Option<String> {
    let level = heading.chars().take_while(|&c| c == '#').count();
    let mut lines = text.lines().skip_while(|line| line.trim_end() != heading);
    lines.next()?;
    Some(
        lines
            .take_while(|line| {
                let hashes = line.chars().take_while(|&c| c == '#').count();
                !(hashes > 0 && hashes <= level && line[hashes..].starts_with(' '))
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// ---------------------------------------------------------------------------
// LIB-QA-020: pinned actions, read-only tokens, Dependabot
// ---------------------------------------------------------------------------

/// The `uses:` lines of a workflow: `(line number, trimmed line, value)`.
/// Comment lines are not `uses:` lines.
fn uses_lines(text: &str) -> Vec<(usize, &str, &str)> {
    text.lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let trimmed = line.trim();
            let item = trimmed.strip_prefix("- ").unwrap_or(trimmed);
            item.strip_prefix("uses:")
                .map(|value| (i + 1, trimmed, value))
        })
        .collect()
}

fn is_commit_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_action_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// Why the value after `uses:` is not `<owner>/<repo>[/<path>]@<sha> # <ref>`
/// or `./<path>`; `None` when it is.
fn pin_problem(value: &str) -> Option<String> {
    let Some(value) = value.strip_prefix(' ') else {
        return Some("`uses:` is not followed by one space".to_owned());
    };
    if let Some(path) = value.strip_prefix("./") {
        return (path.is_empty() || path.contains(char::is_whitespace))
            .then(|| "a local action needs `./<path>`, with no spaces".to_owned());
    }
    let (spec, reference) = match value.split_once(" # ") {
        Some((spec, reference)) => (spec, Some(reference)),
        None => match value.strip_suffix(" #") {
            Some(spec) => (spec, Some("")),
            None => (value, None),
        },
    };
    let Some((name, sha)) = spec.split_once('@') else {
        return Some("not `<owner>/<repo>[/<path>]@<commit SHA>`".to_owned());
    };
    if !is_action_name(name) {
        return Some(format!("`{name}` is not `<owner>/<repo>[/<path>]`"));
    }
    if !is_commit_sha(sha) {
        return Some(format!(
            "`@{sha}` is not a full 40-character lowercase commit SHA"
        ));
    }
    match reference {
        None => Some("no ` # <ref>` comment naming the tag or branch of the SHA".to_owned()),
        Some(reference) if reference.is_empty() || reference.contains(char::is_whitespace) => {
            Some("the ` # <ref>` comment is empty or holds a space".to_owned())
        }
        Some(_) => None,
    }
}

/// Every `uses:` of the workflow `file` that is not pinned, as `<file>:<line>: <reason>`.
fn pin_problems(file: &str, text: &str) -> Vec<String> {
    uses_lines(text)
        .into_iter()
        .filter_map(|(line, trimmed, value)| {
            pin_problem(value).map(|reason| format!("{file}:{line}: {reason}: `{trimmed}`"))
        })
        .collect()
}

/// The problems of the workflow `file`'s top-level `permissions:`; it must be
/// `read-all`, `{}` or a block whose only entry is `contents: read`.
fn permission_problems(file: &str, text: &str) -> Vec<String> {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line))
        .filter(|(_, line)| !is_comment_or_blank(line))
        .collect();
    let tops: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, (_, line))| {
            let text = without_comment(line);
            indent(line) == 0 && (text == "permissions:" || text.starts_with("permissions: "))
        })
        .map(|(k, _)| k)
        .collect();
    let k = match tops.as_slice() {
        [] => {
            return vec![format!(
                "{file}: no top-level `permissions:`; set `contents: read`, `read-all` or `{{}}`"
            )];
        }
        [k] => *k,
        more => {
            return vec![format!(
                "{file}: `permissions:` is set {} times at the top level",
                more.len()
            )];
        }
    };
    let (number, line) = lines[k];
    match without_comment(line)["permissions:".len()..].trim() {
        "read-all" | "{}" => Vec::new(),
        "" => {
            let body: Vec<(usize, &str)> = lines[k + 1..]
                .iter()
                .take_while(|(_, line)| indent(line) > 0)
                .copied()
                .collect();
            if body.is_empty() {
                return vec![format!(
                    "{file}:{number}: the top-level `permissions:` block is empty"
                )];
            }
            body.iter()
                .filter(|(_, line)| without_comment(line).trim() != "contents: read")
                .map(|(number, line)| {
                    format!(
                        "{file}:{number}: top-level `{}`; only `contents: read` may be granted there",
                        without_comment(line).trim()
                    )
                })
                .collect()
        }
        other => vec![format!(
            "{file}:{number}: top-level `permissions: {other}` is not `contents: read`, \
             `read-all` or `{{}}`"
        )],
    }
}

/// Whether the Dependabot configuration has an update with `package-ecosystem:
/// github-actions` and `directory: /`.
fn dependabot_updates_actions(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let Some((_, body)) = section(&lines, "updates") else {
        return false;
    };
    let Some(depth) = body.iter().map(|line| indent(line)).min() else {
        return false;
    };
    let mut updates: Vec<Vec<String>> = Vec::new();
    for line in body {
        if indent(line) == depth && line.trim_start().starts_with("- ") {
            updates.push(vec![without_comment(step_line(line)).to_owned()]);
        } else if indent(line) == depth + 2 {
            if let Some(update) = updates.last_mut() {
                update.push(without_comment(line).trim().to_owned());
            }
        }
    }
    let unquoted = |value: &str| value.trim().trim_matches('"').trim_matches('\'').to_owned();
    updates.iter().any(|update| {
        let has = |key: &str, want: &str| {
            update.iter().any(|entry| {
                entry
                    .split_once(':')
                    .is_some_and(|(k, v)| k == key && unquoted(v) == want)
            })
        };
        has("package-ecosystem", "github-actions") && has("directory", "/")
    })
}

#[test]
fn lib_qa_020_every_action_is_pinned_to_a_commit_sha() {
    let workflows = workflows();
    let checked: usize = workflows
        .iter()
        .map(|(_, text)| uses_lines(text).len())
        .sum();
    assert!(
        checked > 0,
        "LIB-QA-020: no `uses:` line found in {WORKFLOWS}/*.yml; the check would be vacuous"
    );
    let problems: Vec<String> = workflows
        .iter()
        .flat_map(|(file, text)| pin_problems(file, text))
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-QA-020: every `uses:` must be `<owner>/<repo>[/<path>]@<40 lowercase hex> # <ref>` \
         or `./<path>`, GitHub's own `actions/*` included. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_020_every_workflow_has_read_only_top_level_permissions() {
    let mut problems: Vec<String> = workflows()
        .iter()
        .flat_map(|(file, text)| permission_problems(file, text))
        .collect();
    let dependabot = read_for("LIB-QA-020", DEPENDABOT, "it keeps the action pins fresh");
    require(
        &mut problems,
        dependabot_updates_actions(&dependabot),
        format!(
            "{DEPENDABOT}: no update with `package-ecosystem: github-actions` and `directory: /`"
        ),
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-020: every workflow needs a top-level `permissions:` of `contents: read`, \
         `read-all` or `{{}}`, and Dependabot must update the actions. Found: {problems:#?}"
    );
}

/// A workflow of one job whose one step is `step`, with `permissions` as its
/// top-level permissions text (no line when empty).
fn synthetic_workflow(permissions: &str, step: &str) -> String {
    let mut text = String::from("name: t\non: push\n");
    if !permissions.is_empty() {
        text.push_str(permissions);
        text.push('\n');
    }
    text.push_str("jobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n");
    text.push_str(step);
    text.push('\n');
    text
}

/// A commit SHA for the synthetic workflows.
const SHA: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";

#[test]
fn lib_qa_020_the_checks_report_each_unpinned_or_writable_form() {
    assert_pin_controls();
    assert_permission_controls();
    assert_dependabot_controls();
}

/// Each unpinned `uses:` form is reported at its line; pinned and exempt
/// forms are not.
fn assert_pin_controls() {
    let sha = SHA;
    let read_only = "permissions:\n  contents: read";

    let reported = [
        ("`@v7`", "      - uses: actions/checkout@v7".to_owned()),
        ("`@main`", "      - uses: a/b@main # main".to_owned()),
        ("a 7-hex SHA", "      - uses: a/b@3d3c42e # v7".to_owned()),
        (
            "an uppercase SHA",
            format!("      - uses: a/b@{} # v7", sha.to_uppercase()),
        ),
        ("a SHA with no comment", format!("      - uses: a/b@{sha}")),
        ("an empty ref", format!("      - uses: a/b@{sha} # ")),
        (
            "an empty ref, trimmed",
            format!("      - uses: a/b@{sha} #"),
        ),
        (
            "a quoted value",
            format!("      - uses: \"a/b@{sha} # v1\""),
        ),
        (
            "a Docker image",
            "      - uses: docker://alpine:3.20".to_owned(),
        ),
        (
            "a `uses:` under `- name:`",
            "      - name: x\n        uses: actions/cache@v6".to_owned(),
        ),
    ];
    for (what, step) in &reported {
        let text = synthetic_workflow(read_only, step);
        let line = text.lines().count();
        let problems = pin_problems("w.yml", &text);
        assert!(
            problems.len() == 1 && problems[0].starts_with(&format!("w.yml:{line}: ")),
            "LIB-QA-020: {what} must be reported once, at w.yml:{line}; got {problems:#?}"
        );
        assert_eq!(
            permission_problems("w.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-020: the read-only control workflow for {what} has no permission problem"
        );
    }

    let accepted = [
        format!("      - uses: actions/cache/restore@{sha} # v6.1.0"),
        format!("      - name: x\n        uses: actions/checkout@{sha} # v7.0.1"),
        "      - uses: ./.github/actions/x".to_owned(),
        "      # - uses: a/b@v1".to_owned(),
        "      - run: echo uses: a/b@v1".to_owned(),
    ];
    for step in &accepted {
        let text = synthetic_workflow(read_only, step);
        assert_eq!(
            pin_problems("w.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-020: `{step}` is pinned or exempt, but was reported"
        );
    }
}

/// Each writable or missing top-level `permissions:` is reported; read-only
/// ones, and a job's own permissions, are not.
fn assert_permission_controls() {
    let step = format!("      - uses: a/b@{SHA} # v1");
    let writable = [
        ("a missing top-level `permissions`", "", "w.yml: "),
        ("`write-all`", "permissions: write-all", "w.yml:3: "),
        (
            "a top-level `contents: write`",
            "permissions:\n  contents: write",
            "w.yml:4: ",
        ),
        (
            "a top-level `id-token: write`",
            "permissions:\n  contents: read\n  id-token: write # for OIDC",
            "w.yml:5: ",
        ),
        ("an empty top-level block", "permissions:", "w.yml:3: "),
    ];
    for (what, permissions, prefix) in writable {
        let text = synthetic_workflow(permissions, &step);
        let problems = permission_problems("w.yml", &text);
        assert!(
            problems.len() == 1 && problems[0].starts_with(prefix),
            "LIB-QA-020: {what} must be reported once, as `{prefix}…`; got {problems:#?}"
        );
    }
    let job_level = format!(
        "{step}\n  b:\n    permissions:\n      contents: write\n      id-token: write\n    \
         runs-on: ubuntu-latest"
    );
    for permissions in [
        "permissions: {}",
        "permissions: read-all",
        "permissions:\n  contents: read",
        "permissions:\n  # Read-only by default.\n  contents: read # clone",
    ] {
        for step in [step.as_str(), job_level.as_str()] {
            let text = synthetic_workflow(permissions, step);
            assert_eq!(
                permission_problems("w.yml", &text),
                Vec::<String>::new(),
                "LIB-QA-020: top-level `{permissions}` is read-only, and a job's own \
                 permissions are not top-level, but this was reported:\n{text}"
            );
        }
    }
}

/// Dependabot must update `github-actions` at `directory: /`.
fn assert_dependabot_controls() {
    let actions = "version: 2\nupdates:\n  - package-ecosystem: cargo\n    directory: /\n  \
                   - package-ecosystem: github-actions\n    directory: /\n    schedule:\n      \
                   interval: weekly\n";
    assert!(
        dependabot_updates_actions(actions),
        "LIB-QA-020: an update of `github-actions` at `directory: /` was not found"
    );
    for (what, text) in [
        (
            "only cargo",
            "version: 2\nupdates:\n  - package-ecosystem: cargo\n    directory: /\n",
        ),
        (
            "actions in another directory",
            "version: 2\nupdates:\n  - package-ecosystem: github-actions\n    directory: /fuzz\n",
        ),
        (
            "the directory of another update",
            "version: 2\nupdates:\n  - package-ecosystem: github-actions\n    directory: /x\n  \
             - package-ecosystem: cargo\n    directory: /\n",
        ),
        (
            "a commented-out update",
            "version: 2\nupdates:\n  # - package-ecosystem: github-actions\n  #   directory: /\n  \
             - package-ecosystem: cargo\n    directory: /fuzz\n",
        ),
    ] {
        assert!(
            !dependabot_updates_actions(text),
            "LIB-QA-020: Dependabot with {what} does not update the actions, but was accepted"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-021: trusted publishing
// ---------------------------------------------------------------------------

#[test]
fn lib_qa_021_the_release_workflow_publishes_by_trusted_publishing() {
    let release = read_for(
        "LIB-QA-021",
        RELEASE,
        "it publishes sacm and sacm-cli by crates.io trusted publishing",
    );
    let releasing = read_for("LIB-QA-021", RELEASING, "it gives the one-time setup");
    let mut problems = release_top_level_problems(&release);
    problems.extend(publish_job_problems(&workflow_jobs(&release)));
    problems.extend(one_time_setup_problems(&releasing));
    assert!(
        problems.is_empty(),
        "LIB-QA-021: {RELEASE} must publish sacm, then sacm-cli, by trusted publishing from a \
         `v*` tag, in the `release` environment, with no secret and no cache. Found: {problems:#?}"
    );
}

/// The problems of `release.yml`'s top level: its triggers, token and caches.
fn release_top_level_problems(release: &str) -> Vec<String> {
    let top: Vec<&str> = release.lines().collect();
    let mut problems = Vec::new();

    match section(&top, "on") {
        Some((value, body)) if value.is_empty() => {
            require(
                &mut problems,
                keys(&body) == ["push", "workflow_dispatch"],
                format!(
                    "`on:` must hold exactly `push:` and `workflow_dispatch:`, not {:?}",
                    keys(&body)
                ),
            );
            require(
                &mut problems,
                section(&body, "push")
                    .is_some_and(|(v, b)| v.is_empty() && entries(&b) == [r#"tags: ["v*"]"#]),
                r#"`push:` must hold exactly `tags: ["v*"]`"#,
            );
            require(
                &mut problems,
                section(&body, "workflow_dispatch")
                    .is_some_and(|(v, b)| v.is_empty() && b.is_empty()),
                "`workflow_dispatch:` must take no inputs",
            );
        }
        _ => problems.push("no top-level `on:` block".to_owned()),
    }
    require(
        &mut problems,
        permission_entries(&top).is_some_and(|e| e == ["contents: read"]),
        "top-level `permissions:` must be the block `contents: read`",
    );
    require(
        &mut problems,
        section(&top, "cache-mode").is_some_and(|(v, _)| v == "none"),
        "top-level `cache-mode: none` is missing (no cache)",
    );
    require(
        &mut problems,
        !release.contains("secrets."),
        "`secrets.` is read: no stored token or repository secret",
    );
    for (line, trimmed, value) in uses_lines(release) {
        let action = value.trim();
        if action.starts_with("actions/cache") || action.starts_with("Swatinem/rust-cache") {
            problems.push(format!("{RELEASE}:{line}: a cache: `{trimmed}`"));
        }
    }
    problems
}

/// The problems of the `publish` job, and of any other job that could reach
/// the crates.io token.
fn publish_job_problems(jobs: &[(String, Vec<&str>)]) -> Vec<String> {
    let mut problems = Vec::new();
    let publish = job(jobs, "publish");
    require(&mut problems, !publish.is_empty(), "no job `publish`");
    require(
        &mut problems,
        section(publish, "needs").is_some_and(|(v, _)| v == "check" || v == "[check]"),
        "`publish` must have `needs: check`",
    );
    require(
        &mut problems,
        section(publish, "environment").is_some_and(|(v, b)| v == "release" && b.is_empty()),
        "`publish` must have `environment: release`",
    );
    require(
        &mut problems,
        permission_entries(publish).is_some_and(|e| e == ["contents: read", "id-token: write"]),
        "`publish` permissions must be exactly `contents: read` and `id-token: write`",
    );
    require(
        &mut problems,
        permission_entries(job(jobs, "check"))
            .is_some_and(|e| e == ["actions: read", "checks: read", "contents: read"]),
        "`check` permissions must be exactly `contents: read`, `checks: read` and \
         `actions: read`",
    );
    let steps = job_steps(publish);
    let auth = step_index(&steps, |step| {
        step_action(step) == "rust-lang/crates-io-auth-action"
            && step_value(step, "id").as_deref() == Some("auth")
    });
    require(
        &mut problems,
        auth.is_some(),
        "`publish` needs a step `uses: rust-lang/crates-io-auth-action@…` with `id: auth`",
    );
    let publishing = step_index(&steps, |step| {
        step_nested(step, "env", "CARGO_REGISTRY_TOKEN").as_deref()
            == Some("${{ steps.auth.outputs.token }}")
    });
    match publishing {
        None => problems.push(
            "`publish` needs a step with `CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}`"
                .to_owned(),
        ),
        Some(index) => {
            require(
                &mut problems,
                auth.is_some_and(|auth| auth < index),
                "the token step must come after the `auth` step",
            );
            let run = step_run(&steps[index]);
            let at = |needle: &str| run.find(needle);
            let order = [
                "for crate in sacm sacm-cli; do",
                "https://index.crates.io/sa/cm/$crate",
                "select(.vers == $v)",
                r#"cargo publish -p "$crate" --locked --no-verify"#,
            ];
            for needle in order {
                require(
                    &mut problems,
                    at(needle).is_some(),
                    format!("the publish run lacks `{needle}`"),
                );
            }
            let positions: Vec<usize> = order.iter().filter_map(|needle| at(needle)).collect();
            require(
                &mut problems,
                positions.windows(2).all(|pair| pair[0] < pair[1]),
                "the publish run must loop over sacm then sacm-cli, check the index, then publish",
            );
        }
    }
    for (name, body) in jobs {
        if name == "publish" {
            continue;
        }
        require(
            &mut problems,
            section(body, "environment").is_none(),
            format!("only `publish` may have `environment:`, but `{name}` has one"),
        );
        require(
            &mut problems,
            !body.iter().any(|line| line.contains("steps.auth")),
            format!("only `publish` may read `steps.auth`, but `{name}` does"),
        );
    }
    problems
}

/// The problems of `docs/releasing.md`'s one-time setup of the trusted publishers.
fn one_time_setup_problems(releasing: &str) -> Vec<String> {
    let mut problems = Vec::new();
    match markdown_section(releasing, "## One-time setup") {
        None => problems.push(format!("{RELEASING}: no `## One-time setup` section")),
        Some(setup) => {
            for needle in [
                "`lasrod`",
                "`libSACM`",
                "`release.yml`",
                "`release`",
                "Trusted Publishing only",
            ] {
                require(
                    &mut problems,
                    setup.contains(needle),
                    format!("{RELEASING}: `## One-time setup` does not name {needle}"),
                );
            }
            require(
                &mut problems,
                setup
                    .lines()
                    .any(|line| line.trim() == "| Environment | `release` |"),
                format!(
                    "{RELEASING}: the `## One-time setup` table lacks the row \
                     | Environment | `release` |"
                ),
            );
        }
    }
    problems
}

// ---------------------------------------------------------------------------
// LIB-QA-022: a signed tag on main
// ---------------------------------------------------------------------------

/// The six refusals of the `check` job's `tag` step, in order: a guard and
/// the `fail` call on the same line.
const REFUSALS: [(&str, &str); 6] = [
    (
        r#"[ "$REF_TYPE" = tag ]"#,
        r#"fail "run release.yml from a release tag, not from the $REF_TYPE $TAG""#,
    ),
    (
        r#"[ "$TAG" = "v$version" ]"#,
        r#"fail "the tag $TAG is not v$version, the workspace version""#,
    ),
    (
        r#"[ "$(jq -r .object.type <<< "$ref")" = tag ]"#,
        r#"fail "$TAG is a lightweight tag; a release tag is annotated and signed (git tag -s)""#,
    ),
    (
        r#"[ "$(jq -r .verification.verified <<< "$tag")" = true ]"#,
        r#"fail "$TAG is not signed with a key GitHub verifies (reason: "#,
    ),
    (
        r#"[ "$commit" = "$head" ]"#,
        r#"fail "$TAG points at $commit, not at the checked-out commit $head""#,
    ),
    (
        r#"case "$status" in identical | behind) ;;"#,
        r#"fail "$TAG is not on main (compare status: $status)""#,
    ),
];

#[test]
fn lib_qa_022_a_release_needs_a_signed_tag_on_main() {
    let release = read_for(
        "LIB-QA-022",
        RELEASE,
        "its `check` job refuses a tag that is not signed and on main",
    );
    let releasing = read_for("LIB-QA-022", RELEASING, "it gives the signed tag commands");
    let jobs = workflow_jobs(&release);
    let mut problems = tag_step_problems(job(&jobs, "check"));
    problems.extend(later_job_problems(&jobs));
    problems.extend(signing_doc_problems(&releasing));
    assert!(
        problems.is_empty(),
        "LIB-QA-022: {RELEASE}'s `check` job must refuse, in order, a run not from a tag, a \
         tag that is not the workspace version, lightweight, unverified, not the checked-out \
         commit or not on main; later jobs check out that commit. Found: {problems:#?}"
    );
}

/// The problems of the `check` job's `tag` step and of the job's outputs.
fn tag_step_problems(check: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    require(&mut problems, !check.is_empty(), "no job `check`");

    let steps = job_steps(check);
    let run = step_index(&steps, |step| {
        step_value(step, "id").as_deref() == Some("tag")
    })
    .map(|index| step_run(&steps[index]))
    .unwrap_or_default();
    require(
        &mut problems,
        !run.is_empty(),
        "`check` needs a step `id: tag` with a `run:` script",
    );
    require(
        &mut problems,
        run.contains(r#"fail() { echo "::error::$1"; exit 1; }"#),
        r#"the tag step must define `fail() { echo "::error::$1"; exit 1; }`"#,
    );
    require(
        &mut problems,
        run.contains(r#"gh api "repos/$REPO/compare/main...$commit""#),
        "the tag step must compare the tag's commit with `main`",
    );
    let lines: Vec<&str> = run.lines().collect();
    let mut after = 0;
    for (n, (guard, refusal)) in REFUSALS.iter().enumerate() {
        match lines
            .iter()
            .position(|line| line.contains(guard) && line.contains(refusal))
        {
            Some(index) if index >= after => after = index + 1,
            Some(_) => problems.push(format!("refusal {} is out of order: `{refusal}`", n + 1)),
            None => problems.push(format!(
                "refusal {} is missing: `{guard} … {refusal}`",
                n + 1
            )),
        }
    }
    let (guard, refusal) = REFUSALS[4];
    let refusal_5 = lines
        .iter()
        .position(|line| line.contains(guard) && line.contains(refusal));
    let heads: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("head="))
        .map(|(index, _)| index)
        .collect();
    require(
        &mut problems,
        matches!(heads.as_slice(), [index]
            if lines[*index] == "head=$(git rev-parse HEAD)"
                && refusal_5.is_some_and(|refusal_5| *index < refusal_5)),
        "the tag step must set `head=$(git rev-parse HEAD)` once, before refusal 5",
    );
    for output in [
        r#"echo "version=$version" >> "$GITHUB_OUTPUT""#,
        r#"echo "commit=$commit" >> "$GITHUB_OUTPUT""#,
    ] {
        require(
            &mut problems,
            lines
                .iter()
                .position(|line| *line == output)
                .is_some_and(|index| index >= after),
            format!("the tag step must end with `{output}`, after the six refusals"),
        );
    }
    let outputs = section(check, "outputs")
        .map(|(_, body)| entries(&body))
        .unwrap_or_default();
    for output in [
        "version: ${{ steps.tag.outputs.version }}",
        "commit: ${{ steps.tag.outputs.commit }}",
    ] {
        require(
            &mut problems,
            outputs.iter().any(|entry| entry == output),
            format!("`check.outputs` lacks `{output}`"),
        );
    }
    problems
}

/// The problems of the jobs after `check`: each checks out the tag's commit
/// by SHA, never the tag.
fn later_job_problems(jobs: &[(String, Vec<&str>)]) -> Vec<String> {
    let mut problems = Vec::new();
    let commit = "${{ needs.check.outputs.commit }}";
    let publish_checks_out = job_steps(job(jobs, "publish")).iter().any(|step| {
        step_action(step) == "actions/checkout"
            && step_nested(step, "with", "ref").as_deref() == Some(commit)
    });
    require(
        &mut problems,
        publish_checks_out,
        format!("`publish` must check out `ref: {commit}`"),
    );
    for (name, body) in jobs {
        if name == "check" {
            continue;
        }
        for step in job_steps(body) {
            if step_action(&step) == "actions/checkout" {
                require(
                    &mut problems,
                    step_nested(&step, "with", "ref").as_deref() == Some(commit),
                    format!("`{name}` checks out something other than `ref: {commit}`"),
                );
            }
        }
    }
    require(
        &mut problems,
        section(job(jobs, "github-release"), "needs").is_some_and(|(v, _)| v == "[check, publish]"),
        "`github-release` must have `needs: [check, publish]`",
    );
    problems
}

/// The problems of `docs/releasing.md`'s signing setup and tag commands.
fn signing_doc_problems(releasing: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for needle in [r#"git tag -s vX.Y.Z -m "sacm X.Y.Z""#, "git tag -v vX.Y.Z"] {
        require(
            &mut problems,
            releasing.contains(needle),
            format!("{RELEASING} lacks `{needle}`"),
        );
    }
    require(
        &mut problems,
        !releasing.contains("git tag -a"),
        format!("{RELEASING} still has an unsigned `git tag -a`"),
    );
    let setup = markdown_section(releasing, "## One-time setup").unwrap_or_default();
    for needle in [
        "gpg.format ssh",
        "user.signingkey",
        "tag.gpgSign true",
        "Signing Key",
    ] {
        require(
            &mut problems,
            setup.contains(needle),
            format!("{RELEASING}: `## One-time setup` does not name `{needle}`"),
        );
    }
    problems
}

// ---------------------------------------------------------------------------
// LIB-QA-042: a release needs green CI on the tagged commit (slice 0125)
// ---------------------------------------------------------------------------

/// Main's required checks, as branch protection lists them (`gh api
/// repos/lasrod/libSACM/branches/main/protection`, 2026-12-10; ADR 0046
/// amendment 1). The workflow's token cannot read branch protection, so
/// `release.yml` keeps the list, and `GOVERNANCE.md` names it; a change to
/// the required checks changes the three together.
const MAIN_REQUIRED_CHECKS: [&str; 17] = [
    "rustfmt",
    "clippy",
    "test (ubuntu-latest)",
    "test (windows-latest)",
    "test (macos-latest)",
    "MSRV",
    "rustdoc",
    "functionality matrix",
    "cargo-deny",
    "agent hook tests",
    "SACM XML Schema",
    "semver checks",
    "Analyze (actions)",
    "Analyze (python)",
    "Analyze (rust)",
    "zizmor",
    "fuzz (smoke)",
];

/// The governance document, which names main's required checks.
const GOVERNANCE: &str = "GOVERNANCE.md";

/// The env entry that holds the required checks in the CI gate step.
const REQUIRED_CHECKS_ENV: &str = "REQUIRED_CHECKS";

/// The value the CI gate step takes the tagged commit from.
const TAG_COMMIT: &str = "${{ steps.tag.outputs.commit }}";

/// The lines of the step's `env:` entry `key` when it is a block scalar
/// (`|`), trimmed, without blank lines; `None` when there is no such entry
/// or it is inline.
fn step_env_block(step: &[&str], key: &str) -> Option<Vec<String>> {
    let (_, env) = step_entry(step, "env")?;
    let env: Vec<&str> = env.iter().map(String::as_str).collect();
    let (value, body) = section(&env, key)?;
    value.starts_with('|').then(|| {
        body.iter()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    })
}

/// LIB-QA-042: the jq filter that keeps the check runs of GitHub Actions
/// (app 15368), the app main's branch protection binds the required checks
/// to; a check run of the same name from another app does not count (slice
/// 0131).
const GITHUB_ACTIONS_RUNS: &str = ".check_runs[] | select(.app.id == 15368) |";

/// LIB-QA-042: the problems of the `check` job's CI gate, the step at
/// `gate` of `steps`: it runs after the `tag` step, from whose commit it
/// reads the check runs, those of GitHub Actions only; it cannot be skipped
/// or let fail; it accepts `success` and `skipped` only and fails with
/// `::error::`; and its `REQUIRED_CHECKS` list is main's required checks.
fn gate_step_problems(steps: &[Vec<&str>], gate: usize) -> Vec<String> {
    let mut problems = Vec::new();
    let step = &steps[gate];
    let tag = step_index(steps, |step| {
        step_value(step, "id").as_deref() == Some("tag")
    });
    require(
        &mut problems,
        tag.is_some_and(|tag| tag < gate),
        "the CI gate must run after the `id: tag` step, whose commit it checks",
    );
    let env = step_entry(step, "env").map_or_else(Vec::new, |(_, body)| {
        entries(&body.iter().map(String::as_str).collect::<Vec<_>>())
    });
    require(
        &mut problems,
        env.iter()
            .any(|entry| entry.split_once(": ").is_some_and(|(_, v)| v == TAG_COMMIT)),
        format!("the CI gate must take the tagged commit from `{TAG_COMMIT}` in its `env:`"),
    );
    let run = step_run(step);
    for (needle, what) in [
        (
            "commits/",
            "read the check runs of the commit (`commits/<commit>/check-runs`)",
        ),
        (
            REQUIRED_CHECKS_ENV,
            "read the required checks from `REQUIRED_CHECKS`",
        ),
        (
            GITHUB_ACTIONS_RUNS,
            "count only the check runs of GitHub Actions, the app branch protection binds \
             (`select(.app.id == 15368)`)",
        ),
        ("success", "accept a check run that succeeded"),
        ("skipped", "accept a check run that was skipped"),
        ("::error::", "fail with `::error::` and a message"),
    ] {
        require(
            &mut problems,
            run.contains(needle),
            format!("the CI gate's script must {what}"),
        );
    }
    for key in ["if", "continue-on-error"] {
        require(
            &mut problems,
            step_entry(step, key).is_none(),
            format!("the CI gate must have no `{key}:`"),
        );
    }
    match step_env_block(step, REQUIRED_CHECKS_ENV) {
        None => problems.push(format!(
            "the CI gate must list the required checks in its `env:` as `{REQUIRED_CHECKS_ENV}: |`, \
             one per line"
        )),
        Some(listed) => {
            let unique: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
            let expected: BTreeSet<&str> = MAIN_REQUIRED_CHECKS.into_iter().collect();
            require(
                &mut problems,
                unique == expected && unique.len() == listed.len(),
                format!(
                    "`{REQUIRED_CHECKS_ENV}` must list main's {} required checks once each; \
                     missing {:?}, extra {:?}, {} lines",
                    MAIN_REQUIRED_CHECKS.len(),
                    expected.difference(&unique).collect::<Vec<_>>(),
                    unique.difference(&expected).collect::<Vec<_>>(),
                    listed.len()
                ),
            );
        }
    }
    problems
}

/// LIB-QA-042: the problems of `release.yml`'s CI gate: one step of `check`
/// whose script reads the tagged commit's check runs, as
/// [`gate_step_problems`] checks it, and `publish`, which needs `check`.
fn ci_gate_problems(release: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let jobs = workflow_jobs(release);
    let check = job(&jobs, "check");
    let steps = job_steps(check);
    let gates: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| step_run(step).contains("/check-runs"))
        .map(|(index, _)| index)
        .collect();
    match gates.as_slice() {
        [gate] => problems.extend(gate_step_problems(&steps, *gate)),
        found => problems.push(format!(
            "`check` must have one step whose script reads the tagged commit's check runs \
             (`/check-runs`); found {}",
            found.len()
        )),
    }
    require(
        &mut problems,
        !check.iter().any(|line| {
            indent(line) == 4
                && without_comment(line)
                    .trim()
                    .starts_with("continue-on-error:")
        }),
        "`check` must have no job-level `continue-on-error:`",
    );
    require(
        &mut problems,
        section(job(&jobs, "publish"), "needs").is_some_and(|(value, _)| {
            value == "check"
                || value
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .is_some_and(|v| v.split(',').any(|need| need.trim() == "check"))
        }),
        "`publish` must need `check`",
    );
    problems
}

/// LIB-QA-042: the problems of `GOVERNANCE.md`'s required-checks item, the
/// list item that opens with `**N required CI checks.**`: N must be the
/// count of main's required checks, and the item must name each in a code
/// span.
fn governance_required_checks_problems(governance: &str) -> Vec<String> {
    let lines: Vec<&str> = governance.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|line| line.starts_with("- **") && line.contains(" required CI checks.**"))
    else {
        return vec![format!(
            "{GOVERNANCE} has no list item opening with `**N required CI checks.**`"
        )];
    };
    let item: String = std::iter::once(lines[start])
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
    require(
        &mut problems,
        count == Some(MAIN_REQUIRED_CHECKS.len()),
        format!(
            "{GOVERNANCE} must count {} required CI checks, not {count:?}",
            MAIN_REQUIRED_CHECKS.len()
        ),
    );
    let spans: BTreeSet<&str> = item.split('`').skip(1).step_by(2).collect();
    for name in MAIN_REQUIRED_CHECKS {
        require(
            &mut problems,
            spans.contains(name),
            format!("{GOVERNANCE}'s required-checks item does not name `{name}` in a code span"),
        );
    }
    problems
}

/// A `release.yml` reduced to what the CI gate concerns, as designed (slice
/// 0125): the `tag` step, the gate after it, and `publish` needing `check`.
fn ci_gate_golden() -> String {
    let names: String = MAIN_REQUIRED_CHECKS
        .iter()
        .flat_map(|name| ["            ", name, "\n"])
        .collect();
    format!(
        r#"name: release

jobs:
  check:
    name: release checks
    runs-on: ubuntu-latest
    steps:
      - id: tag
        name: The tag is a signed release tag on main (LIB-QA-022)
        run: |
          set -euo pipefail
          echo "commit=$commit" >> "$GITHUB_OUTPUT"
      - name: CI passed on the tagged commit (LIB-QA-042)
        env:
          GH_TOKEN: ${{{{ github.token }}}}
          REPO: ${{{{ github.repository }}}}
          COMMIT: {TAG_COMMIT}
          REQUIRED_CHECKS: |
{names}        run: |
          set -euo pipefail
          fail() {{ echo "::error::$1"; exit 1; }}
          runs=$(gh api --paginate "repos/$REPO/commits/$COMMIT/check-runs?per_page=100" --jq '.check_runs[] | select(.app.id == 15368) | [.name, .status, .conclusion] | @tsv')
          while IFS= read -r name; do
            found=$(awk -F '\t' -v n="$name" '$1 == n {{ print $2 "/" $3 }}' <<< "$runs")
            case "$found" in completed/success | completed/skipped) ;; "") fail "$name has no check run on $COMMIT" ;; *) fail "$name is $found on $COMMIT" ;; esac
          done <<< "$REQUIRED_CHECKS"
      - name: Package
        run: cargo publish --dry-run --workspace --locked

  publish:
    name: publish to crates.io
    needs: check
    runs-on: ubuntu-latest
"#
    )
}

/// LIB-QA-042: the designed CI gate passes the check, and each weakened
/// form of it is reported once.
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn assert_ci_gate_controls() {
    let good = ci_gate_golden();
    assert_eq!(
        ci_gate_problems(&good),
        Vec::<String>::new(),
        "LIB-QA-042: the designed CI gate has no problem"
    );
    let gate_start = "      - name: CI passed on the tagged commit (LIB-QA-042)\n";
    let gate_end = "          done <<< \"$REQUIRED_CHECKS\"\n";
    let gate = good
        .find(gate_start)
        .and_then(|start| {
            good[start..]
                .find(gate_end)
                .map(|end| good[start..start + end + gate_end.len()].to_owned())
        })
        .unwrap_or_else(|| panic!("LIB-QA-042: the golden holds the gate step"));
    let tag_start = "      - id: tag\n";
    let mutations: Vec<(&str, String, &str)> = vec![
        ("the gate removed", good.replace(&gate, ""), "found 0"),
        (
            "the gate before the tag step",
            good.replace(&gate, "")
                .replace(tag_start, &format!("{gate}{tag_start}")),
            "after the `id: tag` step",
        ),
        (
            "another commit checked",
            good.replace(
                &format!("COMMIT: {TAG_COMMIT}"),
                "COMMIT: ${{ github.sha }}",
            ),
            "take the tagged commit",
        ),
        (
            "a required check left out",
            good.replace("            fuzz (smoke)\n", ""),
            "missing [\"fuzz (smoke)\"]",
        ),
        (
            "a check that is not required",
            good.replace(
                "            zizmor\n",
                "            zizmor\n            coverage\n",
            ),
            "extra [\"coverage\"]",
        ),
        (
            "a required check listed twice",
            good.replace(
                "            zizmor\n",
                "            zizmor\n            zizmor\n",
            ),
            "18 lines",
        ),
        (
            "an inline list",
            good.replace(
                "          REQUIRED_CHECKS: |\n",
                "          REQUIRED_CHECKS: rustfmt\n",
            ),
            "`REQUIRED_CHECKS: |`",
        ),
        (
            "a skipped check refused",
            good.replace("completed/success | completed/skipped", "completed/success"),
            "was skipped",
        ),
        (
            "the check runs of any app counted",
            good.replace(" | select(.app.id == 15368)", ""),
            "count only the check runs of GitHub Actions",
        ),
        (
            "the check runs of another app counted",
            good.replace(".app.id == 15368", ".app.id == 15369"),
            "count only the check runs of GitHub Actions",
        ),
        (
            "the check runs of any app named GitHub Actions counted",
            good.replace(".app.id == 15368", ".app.name == \"GitHub Actions\""),
            "count only the check runs of GitHub Actions",
        ),
        (
            "an `if:` on the gate",
            good.replace(
                gate_start,
                &format!("{gate_start}        if: github.event_name == 'push'\n"),
            ),
            "no `if:`",
        ),
        (
            "`continue-on-error:` on the gate",
            good.replace(
                gate_start,
                &format!("{gate_start}        continue-on-error: true\n"),
            ),
            "no `continue-on-error:`",
        ),
        (
            "`publish` not needing `check`",
            good.replace("    needs: check\n", ""),
            "`publish` must need `check`",
        ),
    ];
    for (what, mutated, needle) in &mutations {
        assert_ne!(
            mutated, &good,
            "LIB-QA-042: the mutation \"{what}\" changes the text"
        );
        let problems = ci_gate_problems(mutated);
        assert!(
            problems.len() == 1 && problems[0].contains(needle),
            "LIB-QA-042: {what} must be reported once, with `{needle}`; found {problems:#?}"
        );
    }
}

/// LIB-QA-042: a required-checks item that counts and names the checks
/// passes the check, and each wrong one is reported once.
fn assert_governance_checks_controls() {
    let names = MAIN_REQUIRED_CHECKS
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let governance = format!("# Governance\n\n- **17 required CI checks.** {names}.\n- Next.\n");
    assert_eq!(
        governance_required_checks_problems(&governance),
        Vec::<String>::new(),
        "LIB-QA-042: a required-checks item that counts and names the 17 checks has no problem"
    );
    for (what, mutated) in [
        ("a wrong count", governance.replace("**17 ", "**16 ")),
        (
            "a check left out",
            governance.replace("`fuzz (smoke)`", "fuzzing"),
        ),
        (
            "no such item",
            governance.replace("required CI checks", "checks"),
        ),
    ] {
        assert_eq!(
            governance_required_checks_problems(&mutated).len(),
            1,
            "LIB-QA-042: {what} in {GOVERNANCE} must be reported once"
        );
    }
}

#[test]
fn lib_qa_042_the_release_checks_ci_on_the_tagged_commit_before_publishing() {
    assert_ci_gate_controls();
    assert_governance_checks_controls();

    let release = read_for("LIB-QA-042", RELEASE, "its `check` job checks CI");
    let mut problems = ci_gate_problems(&release);
    problems.extend(governance_required_checks_problems(&read_for(
        "LIB-QA-042",
        GOVERNANCE,
        "it names main's required checks",
    )));
    let releasing = read_for("LIB-QA-042", RELEASING, "it says the workflow checks CI");
    require(
        &mut problems,
        releasing.split("\n\n").any(|paragraph| {
            paragraph.contains("LIB-QA-042") && paragraph.contains("required check")
        }),
        format!(
            "{RELEASING} has no paragraph that names LIB-QA-042 and says the workflow checks \
             each required check"
        ),
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-042: {RELEASE}'s `check` job must, after the tag step, read the tagged commit's \
         check runs and fail unless each of main's {} required checks succeeded or was \
         skipped, and `publish` must need `check`; {GOVERNANCE} counts and names those checks, \
         and {RELEASING} says the workflow checks them. Found: {problems:#?}",
        MAIN_REQUIRED_CHECKS.len()
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-046: the required checks of a push to main (slice 0134)
// ---------------------------------------------------------------------------

/// The script of the `check` job's CI gate, dedented; `None` when `release`
/// has no such step.
fn gate_script(release: &str) -> Option<String> {
    let jobs = workflow_jobs(release);
    let steps = job_steps(job(&jobs, "check"));
    let gate = steps
        .iter()
        .find(|step| step_run(step).contains("/check-runs"))?;
    let (_, body) = step_entry(gate, "run")?;
    let margin = body.iter().map(|line| indent(line)).min()?;
    let mut script = String::new();
    for line in &body {
        script.push_str(&line[margin..]);
        script.push('\n');
    }
    Some(script)
}

/// A shell function that stands in for `gh`. It answers the gate's two
/// queries from tab-separated files in `$STUB_DIR`, and fails for any other
/// path or `--jq` filter.
///
/// - `workflow-runs` holds `<check suite> <event> <branch>` for each workflow
///   run of `$COMMIT`. As GitHub does, the stand-in keeps the runs that the
///   `event` and `branch` parameters of the URL name, and all without them.
/// - `check-runs` holds `<check suite> <name> <status> <conclusion>`, all of
///   GitHub Actions.
const GATE_STUB: &str = r#"gh() {
  local path="" filter="" suite event branch
  if [ "$1" != api ]; then echo "stub gh: unexpected command: $*" >&2; return 97; fi
  shift
  while [ $# -gt 0 ]; do
    case "$1" in
      --paginate) ;;
      --jq) filter=$2; shift ;;
      *) path=$1 ;;
    esac
    shift
  done
  case "$path" in
    "repos/$REPO/actions/runs?head_sha=$COMMIT"*)
      if [ "$filter" != '.workflow_runs[].check_suite_id' ]; then
        echo "stub gh: unsupported filter: $filter" >&2
        return 97
      fi
      while IFS=$'\t' read -r suite event branch; do
        case "$path&" in *"&event=$event&"*) ;; *"&event="*) continue ;; esac
        case "$path&" in *"&branch=$branch&"*) ;; *"&branch="*) continue ;; esac
        echo "$suite"
      done < "$STUB_DIR/workflow-runs" ;;
    "repos/$REPO/commits/$COMMIT/check-runs?per_page=100")
      if [ "$filter" != '.check_runs[] | select(.app.id == 15368) | [.check_suite.id, .name, .status, .conclusion // "none"] | @tsv' ]; then
        echo "stub gh: unsupported filter: $filter" >&2
        return 97
      fi
      cat "$STUB_DIR/check-runs" ;;
    *)
      echo "stub gh: unexpected path: $path" >&2
      return 97 ;;
  esac
}
"#;

/// A workflow run of a gate case: its check suite, event and branch.
type WorkflowRun = (u32, &'static str, &'static str);

/// The three workflow runs a push to `main` starts: CI, `CodeQL`, Scorecard.
const PUSHED: [WorkflowRun; 3] = [
    (11, "push", "main"),
    (12, "push", "main"),
    (13, "push", "main"),
];

/// One case of the gate.
struct GateCase {
    what: &'static str,
    /// The workflow runs of the commit. Each has a successful run of every
    /// required check, except as `changed` says.
    workflow_runs: &'static [WorkflowRun],
    /// `(check suite, check, state)`: the state, `<status>/<conclusion>`, a
    /// check has instead in a suite; empty for no check run.
    changed: &'static [(u32, &'static str, &'static str)],
    /// The checks the `::error::` lines name, one line each, in the order of
    /// the required checks; `None` when the gate passes.
    refused: Option<&'static [&'static str]>,
}

/// The cases of LIB-QA-046's gate.
const GATE_CASES: [GateCase; 9] = [
    GateCase {
        what: "a push to main where every check succeeded",
        workflow_runs: &PUSHED,
        changed: &[],
        refused: None,
    },
    GateCase {
        what: "a push to main of a docs-only change",
        workflow_runs: &[(11, "push", "main")],
        changed: &[
            (11, "MSRV", "completed/skipped"),
            (11, "fuzz (smoke)", "completed/skipped"),
        ],
        refused: None,
    },
    GateCase {
        what: "a commit only a pull request's CI tested",
        workflow_runs: &[(21, "pull_request", "release/1.2.3")],
        changed: &[],
        refused: Some(&MAIN_REQUIRED_CHECKS),
    },
    GateCase {
        what: "a pull request from a branch that is also named main",
        workflow_runs: &[(21, "pull_request", "main")],
        changed: &[],
        refused: Some(&MAIN_REQUIRED_CHECKS),
    },
    GateCase {
        what: "a push to another branch",
        workflow_runs: &[(31, "push", "release/1.2.3")],
        changed: &[],
        refused: Some(&MAIN_REQUIRED_CHECKS),
    },
    GateCase {
        what: "a skipped `clippy` on a push to main",
        workflow_runs: &[(11, "push", "main")],
        changed: &[(11, "clippy", "completed/skipped")],
        refused: Some(&["clippy"]),
    },
    GateCase {
        what: "checks unfinished, failed or missing on the push that passed on the pull request",
        workflow_runs: &[(21, "pull_request", "release/1.2.3"), (11, "push", "main")],
        changed: &[
            (11, "rustdoc", "in_progress/none"),
            (11, "zizmor", "completed/failure"),
            (11, "fuzz (smoke)", ""),
        ],
        refused: Some(&["rustdoc", "zizmor", "fuzz (smoke)"]),
    },
    GateCase {
        what: "a check that failed in one of the push's workflow runs",
        workflow_runs: &PUSHED,
        changed: &[(12, "zizmor", "completed/failure")],
        refused: Some(&["zizmor"]),
    },
    GateCase {
        what: "a check that failed on the pull request and passed on the push",
        workflow_runs: &[(21, "pull_request", "release/1.2.3"), (11, "push", "main")],
        changed: &[(21, "clippy", "completed/failure")],
        refused: None,
    },
];

/// Weakened forms of the designed gate: what is weakened, the text replaced
/// and its replacement, and the case of [`GATE_CASES`] that must then end
/// wrongly.
const GATE_WEAKENED: [(&str, &str, &str, usize); 6] = [
    ("no push filter", "&event=push", "", 3),
    ("no branch filter", "&branch=main", "", 4),
    (
        "the check runs of every workflow run counted",
        "$1 in pushed'",
        "1'",
        2,
    ),
    (
        "`skipped` accepted for every check",
        r#""MSRV: completed/skipped""#,
        r#"*": completed/skipped""#,
        5,
    ),
    (
        "`skipped` accepted for `clippy` too",
        r#""MSRV: completed/skipped""#,
        r#""MSRV: completed/skipped" | "clippy: completed/skipped""#,
        5,
    ),
    (
        "a missing check passed over",
        "    failed=1\n    continue\n",
        "    continue\n",
        2,
    ),
];

/// Whether `program --version` runs and succeeds. (Copied from
/// `repo_checks.rs`.)
fn runs(program: &Path) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A bash to run the workflow's scripts with, as GitHub's runners do. On
/// Windows, `bash` would resolve to System32's WSL launcher before `PATH`,
/// so a Git for Windows or MSYS2 bash is looked for on `PATH` and next to
/// `git`. (Copied from `repo_checks.rs`.)
fn find_bash() -> Option<PathBuf> {
    if !cfg!(windows) {
        let bash = PathBuf::from("bash");
        return runs(&bash).then_some(bash);
    }
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let lower = dir.to_string_lossy().to_lowercase();
            if !lower.contains("system32") && !lower.contains("windowsapps") {
                candidates.push(dir.join("bash.exe"));
            }
        }
    }
    if let Ok(output) = Command::new("git").arg("--exec-path").output() {
        // <root>/mingw64/libexec/git-core, or <root>/ucrt64/libexec/git-core.
        let exec_path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        if let Some(root) = exec_path.ancestors().nth(3) {
            candidates.push(root.join("bin").join("bash.exe"));
            candidates.push(root.join("usr").join("bin").join("bash.exe"));
        }
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file() && runs(candidate))
}

/// The bash to run the gate with, or `None` to skip because bash is missing
/// on this machine. On CI, where it always exists, a missing bash fails the
/// test instead.
#[expect(
    clippy::print_stderr,
    reason = "a skipped LIB-QA-046 check must be seen in the test output"
)]
fn gate_script_runner() -> Option<PathBuf> {
    let bash = find_bash();
    if bash.is_none() {
        assert!(
            std::env::var_os("CI").is_none(),
            "LIB-QA-046: bash is not available on CI"
        );
        eprintln!("LIB-QA-046: the gate's cases: skipped: bash is not available on this machine");
    }
    bash
}

/// A fresh directory under the system temp directory, removed on drop.
struct GateScratch(PathBuf);

impl GateScratch {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root =
            std::env::temp_dir().join(format!("xtask-lib-qa-046-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root)
            .unwrap_or_else(|e| panic!("LIB-QA-046: create {}: {e}", root.display()));
        Self(root)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::write(&path, text)
            .unwrap_or_else(|e| panic!("LIB-QA-046: write {}: {e}", path.display()));
    }
}

impl Drop for GateScratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs the gate `script` for `case`, and returns what is wrong with how it
/// ended; empty when the case ends as it must.
fn gate_case_problems(
    bash: &Path,
    scratch: &GateScratch,
    script: &str,
    case: &GateCase,
) -> Vec<String> {
    let commit = "c".repeat(40);
    let mut workflow_runs = String::new();
    let mut check_runs = String::new();
    for (suite, event, branch) in case.workflow_runs {
        let _ = writeln!(workflow_runs, "{suite}\t{event}\t{branch}");
        for name in MAIN_REQUIRED_CHECKS {
            let state = case
                .changed
                .iter()
                .find(|(of, check, _)| of == suite && *check == name)
                .map_or("completed/success", |(_, _, state)| *state);
            if let Some((status, conclusion)) = state.split_once('/') {
                let _ = writeln!(check_runs, "{suite}\t{name}\t{status}\t{conclusion}");
            }
        }
    }
    scratch.write("workflow-runs", &workflow_runs);
    scratch.write("check-runs", &check_runs);
    scratch.write("script.sh", &format!("{GATE_STUB}\n{script}"));
    // GitHub's runners run a `run:` script with `bash --noprofile --norc -eo pipefail`.
    let output = Command::new(bash)
        .args(["--noprofile", "--norc", "-eo", "pipefail", "script.sh"])
        .current_dir(&scratch.0)
        .env("STUB_DIR", ".")
        .env("REPO", "owner/repo")
        .env("COMMIT", &commit)
        // As the block scalar of the workflow gives it.
        .env(
            REQUIRED_CHECKS_ENV,
            format!("{}\n", MAIN_REQUIRED_CHECKS.join("\n")),
        )
        .output()
        .unwrap_or_else(|e| panic!("LIB-QA-046: run {}: {e}", bash.display()));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let errors: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("::error::"))
        .collect();
    let refused = case.refused.unwrap_or_default();
    let named = errors.len() == refused.len()
        && errors
            .iter()
            .zip(refused)
            .all(|(line, name)| line.contains(&format!("\"{name}\"")) && line.contains(&commit));
    let code = i32::from(case.refused.is_some());
    if named && output.status.code() == Some(code) {
        return Vec::new();
    }
    vec![format!(
        "{}: must end with status {code} and one `::error::` line for each of {refused:?}, but \
         ended with {:?}, stdout {stdout:?}, stderr {stderr:?}",
        case.what,
        output.status.code()
    )]
}

#[test]
fn lib_qa_046_the_release_counts_only_the_checks_of_a_push_to_main() {
    let Some(designed) = gate_script(RELEASE_GOLDEN) else {
        panic!("LIB-QA-046: the designed release.yml has no CI gate");
    };
    if let Some(bash) = gate_script_runner() {
        // First the cases themselves, on the designed script: it passes each,
        // and each weakened form of it ends one case wrongly.
        let scratch = GateScratch::new();
        for case in &GATE_CASES {
            assert_eq!(
                gate_case_problems(&bash, &scratch, &designed, case),
                Vec::<String>::new(),
                "LIB-QA-046: the designed gate"
            );
        }
        for (what, from, to, case) in GATE_WEAKENED {
            let case = &GATE_CASES[case];
            let problems = gate_case_problems(&bash, &scratch, &swap(&designed, from, to), case);
            assert!(
                problems.len() == 1 && problems[0].contains("but ended with Some(0)"),
                "LIB-QA-046: a gate with {what} must wrongly pass the case \"{}\"; found \
                 {problems:#?}",
                case.what
            );
        }
    }
    // The real gate is the designed one, with the token permission it needs;
    // this holds without bash too.
    assert_release_is_the_golden("LIB-QA-046");
}

#[test]
fn lib_qa_046_the_documents_say_the_checks_are_those_of_a_push_to_main() {
    let mut problems = Vec::new();
    for doc in [RELEASING, THREAT_MODEL] {
        let text = read_for("LIB-QA-046", doc, "it says which check runs count");
        // A paragraph, or one row of a table.
        let said = text.split("\n\n").any(|block| {
            let blocks: Vec<String> = if block.starts_with('|') {
                block.lines().map(str::to_owned).collect()
            } else {
                vec![block.split_whitespace().collect::<Vec<_>>().join(" ")]
            };
            blocks
                .iter()
                .any(|block| names_id(block, "LIB-QA-046") && block.contains("push to `main`"))
        });
        require(
            &mut problems,
            said,
            format!("{doc} has no paragraph or table row with LIB-QA-046 and \"push to `main`\""),
        );
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-046: the documents must say that a release needs the required checks of a push \
         to `main`. Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-023: SBOMs and provenance
// ---------------------------------------------------------------------------

/// Whether `text` is a version `X.Y.Z` of numbers.
fn is_exact_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

#[test]
fn lib_qa_023_each_release_carries_sboms_and_provenance() {
    let release = read_for(
        "LIB-QA-023",
        RELEASE,
        "it attaches SBOMs and provenance to each release",
    );
    let releasing = read_for("LIB-QA-023", RELEASING, "it names the release assets");
    let jobs = workflow_jobs(&release);
    let mut problems = sbom_problems(job(&jobs, "check"));
    problems.extend(github_release_problems(job(&jobs, "github-release")));
    for needle in [
        "sacm-X.Y.Z.crate",
        "sacm-cli-X.Y.Z.crate",
        "sacm-X.Y.Z.cdx.json",
        "sacm-cli-X.Y.Z.cdx.json",
        "sacm-X.Y.Z.sigstore.json",
        "gh attestation verify",
    ] {
        require(
            &mut problems,
            releasing.contains(needle),
            format!("{RELEASING} does not name `{needle}`"),
        );
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-023: {RELEASE} must write the SBOMs before the publish, and after it attest the \
         published `.crate` files and create the release with its five assets. Found: {problems:#?}"
    );
}

/// The problems of the `check` job's SBOMs and release notes.
fn sbom_problems(check: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let check_steps = job_steps(check);
    require(
        &mut problems,
        check_steps.iter().any(|step| {
            step_action(step) == "taiki-e/install-action"
                && step_nested(step, "with", "tool")
                    .and_then(|tool| tool.strip_prefix("cargo-cyclonedx@").map(is_exact_version))
                    == Some(true)
        }),
        "`check` must install `tool: cargo-cyclonedx@X.Y.Z` with taiki-e/install-action",
    );
    let check_runs = job_runs(check);
    for needle in [
        "cargo cyclonedx --format json --spec-version 1.5 --all-features --target all",
        "sacm-$VERSION.cdx.json",
        "sacm-cli-$VERSION.cdx.json",
        "CHANGELOG.md > target/release-files/notes.md",
        "::error::CHANGELOG.md has no ## [$VERSION] section with notes",
    ] {
        require(
            &mut problems,
            check_runs.contains(needle),
            format!("`check` does not run `{needle}`"),
        );
    }
    require(
        &mut problems,
        check_steps.iter().any(|step| {
            step_action(step) == "actions/upload-artifact"
                && step_nested(step, "with", "name").as_deref() == Some("release-files")
        }),
        "`check` must upload the artifact `release-files`",
    );
    problems
}

/// The release step's line that moves the two SBOMs, each by its name, to
/// the release assets.
const MOVING_THE_SBOMS: &str = r#"mv "release-files/sacm-$VERSION.cdx.json" "release-files/sacm-cli-$VERSION.cdx.json" assets/"#;

/// The line that moved every `*.cdx.json` of the artifact instead.
const MOVING_A_GLOB: &str = "mv release-files/*.cdx.json assets/";

#[test]
fn lib_qa_023_the_check_reports_sboms_moved_by_a_glob_or_not_at_all() {
    let good = RELEASE_GOLDEN;
    let check = |text: &str| github_release_problems(job(&workflow_jobs(text), "github-release"));
    assert_eq!(
        check(good),
        Vec::<String>::new(),
        "LIB-QA-023: the designed release.yml moves the two SBOMs by name"
    );
    let sacm = r#""release-files/sacm-$VERSION.cdx.json" "#;
    let sacm_cli = r#""release-files/sacm-cli-$VERSION.cdx.json" "#;
    let glob = "not the glob `release-files/*.cdx.json`";
    let named = "the release step does not run `mv \"release-files/sacm-$VERSION.cdx.json\"";
    assert_each_reported(
        "LIB-QA-023",
        check,
        good,
        &[
            (
                "a glob beside the two named SBOMs",
                swap(
                    good,
                    MOVING_THE_SBOMS,
                    &format!("{MOVING_THE_SBOMS}\n          {MOVING_A_GLOB}"),
                ),
                glob,
            ),
            (
                "a glob after a quoted directory, beside the two named SBOMs",
                swap(
                    good,
                    MOVING_THE_SBOMS,
                    &format!("{MOVING_THE_SBOMS}\n          cp \"release-files/\"* assets/"),
                ),
                "not the glob `release-files/\"*`",
            ),
            ("the sacm SBOM not moved", swap(good, sacm, ""), named),
            (
                "the sacm-cli SBOM not moved",
                swap(good, sacm_cli, ""),
                named,
            ),
            (
                "the SBOMs without `$VERSION`",
                swap(
                    good,
                    MOVING_THE_SBOMS,
                    &MOVING_THE_SBOMS.replace("-$VERSION", ""),
                ),
                named,
            ),
            (
                "the SBOMs moved elsewhere",
                swap(
                    good,
                    &format!("{MOVING_THE_SBOMS}\n"),
                    &format!("{MOVING_THE_SBOMS}old/\n"),
                ),
                named,
            ),
        ],
    );

    // The glob in place of the two names, as the workflow had it: both the
    // glob and the missing names are reported.
    let problems = check(&swap(good, MOVING_THE_SBOMS, MOVING_A_GLOB));
    assert!(
        problems.len() == 2
            && problems.iter().any(|problem| problem.contains(glob))
            && problems.iter().any(|problem| problem.contains(named)),
        "LIB-QA-023: a glob in place of the two named SBOMs must be reported as a glob and as \
         the names not moved; found {problems:#?}"
    );
}

/// The problems of the `github-release` job: checksums, provenance and the
/// draft release with its assets.
fn github_release_problems(github_release: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    require(
        &mut problems,
        permission_entries(github_release).is_some_and(|e| {
            e == [
                "artifact-metadata: write",
                "attestations: write",
                "contents: write",
                "id-token: write",
            ]
        }),
        "`github-release` permissions must be exactly `contents: write`, `id-token: write`, \
         `attestations: write` and `artifact-metadata: write`",
    );
    let steps = job_steps(github_release);
    require(
        &mut problems,
        !steps
            .iter()
            .any(|step| step_action(step) == "actions/checkout"),
        "`github-release` must not check out the repository",
    );
    let checksum = step_index(&steps, |step| {
        let run = step_run(step);
        run.contains("https://static.crates.io/crates/")
            && run.contains("https://index.crates.io/sa/cm/$crate")
            && run.contains("sha256sum --check --strict")
    });
    let attest = step_index(&steps, |step| {
        step_action(step) == "actions/attest"
            && step_nested(step, "with", "subject-path").as_deref() == Some("assets/*.crate")
    });
    let download = step_index(&steps, |step| {
        step_action(step) == "actions/download-artifact"
            && step_nested(step, "with", "name").as_deref() == Some("release-files")
    });
    let create = r#"gh release create "v$VERSION" --verify-tag --draft --title "sacm $VERSION" --notes-file release-files/notes.md assets/*"#;
    let publish = r#"gh release edit "v$VERSION" --draft=false"#;
    let creating = step_index(&steps, |step| step_run(step).contains(create));
    require(
        &mut problems,
        checksum.is_some(),
        "`github-release` must download each `.crate` from https://static.crates.io/crates/ and \
         check it with `sha256sum --check --strict` against the index",
    );
    require(
        &mut problems,
        attest.is_some(),
        "`github-release` must attest `subject-path: assets/*.crate` with actions/attest",
    );
    require(
        &mut problems,
        download.is_some(),
        "`github-release` must download the artifact `release-files`",
    );
    match creating {
        None => problems.push(format!("`github-release` does not run `{create}`")),
        Some(index) => {
            let run = step_run(&steps[index]);
            let bundle = r#"cp "$BUNDLE" "assets/sacm-$VERSION.sigstore.json""#;
            require(
                &mut problems,
                run.contains(bundle),
                format!("the release step does not run `{bundle}`"),
            );
            // The two SBOMs by name: a glob would also release a file of the
            // artifact that `SHA256SUMS` does not list.
            require(
                &mut problems,
                run.lines().any(|line| line == MOVING_THE_SBOMS),
                format!("the release step does not run `{MOVING_THE_SBOMS}`"),
            );
            for word in run.split_whitespace() {
                let word = word.trim_matches(|c| c == '"' || c == '\'');
                require(
                    &mut problems,
                    !(word.starts_with("release-files/") && word.contains('*')),
                    format!(
                        "the release step must name each file it takes from `release-files`, \
                         not the glob `{word}`"
                    ),
                );
            }
            require(
                &mut problems,
                run.find(create)
                    .zip(run.find(publish))
                    .is_some_and(|(made, published)| made < published),
                format!("the release step must run `{publish}` after the draft is created"),
            );
            require(
                &mut problems,
                step_nested(&steps[index], "env", "BUNDLE").as_deref()
                    == Some("${{ steps.attest.outputs.bundle-path }}"),
                "the release step must take `BUNDLE` from `steps.attest.outputs.bundle-path`",
            );
        }
    }
    let order = [checksum, attest, creating];
    require(
        &mut problems,
        order.iter().all(Option::is_some) && order.windows(2).all(|pair| pair[0] < pair[1]),
        "`github-release` must check the checksums, then attest, then create the release",
    );
    require(
        &mut problems,
        download.zip(creating).is_some_and(|(d, c)| d < c),
        "`github-release` must download `release-files` before it creates the release",
    );
    problems
}

// ---------------------------------------------------------------------------
// LIB-QA-024: OpenSSF Scorecard
// ---------------------------------------------------------------------------

/// The actions a publishing Scorecard workflow may use (ossf/scorecard-action
/// README, "Workflow Restrictions").
const SCORECARD_ACTIONS: [&str; 4] = [
    "actions/checkout",
    "ossf/scorecard-action",
    "actions/upload-artifact",
    "github/codeql-action/upload-sarif",
];

/// The README's Scorecard badge.
const SCORECARD_BADGE: &str = "[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/lasrod/libSACM/badge)](https://scorecard.dev/viewer/?uri=github.com/lasrod/libSACM)";

#[test]
fn lib_qa_024_scorecard_runs_weekly_and_on_main() {
    let scorecard = read_for(
        "LIB-QA-024",
        SCORECARD,
        "it runs OpenSSF Scorecard weekly and on main",
    );
    let mut problems = scorecard_top_level_problems(&scorecard);
    problems.extend(analysis_job_problems(&workflow_jobs(&scorecard)));

    let readme = read_for("LIB-QA-024", "README.md", "it shows the Scorecard badge");
    require(
        &mut problems,
        readme.lines().any(|line| line.trim() == SCORECARD_BADGE),
        format!("README.md lacks the badge line `{SCORECARD_BADGE}`"),
    );
    require(
        &mut problems,
        read_optional(THREAT_MODEL)
            .is_some_and(|text| markdown_section(&text, "## OpenSSF Scorecard").is_some()),
        format!("{THREAT_MODEL} has no `## OpenSSF Scorecard` (LIB-SEC-010 checks its contents)"),
    );

    assert!(
        problems.is_empty(),
        "LIB-QA-024: {SCORECARD} must run Scorecard weekly, on main and on branch-protection \
         changes, within the action's publishing restrictions. Found: {problems:#?}"
    );
}

/// The problems of `scorecard.yml`'s top level: its triggers, token, `env`
/// and `defaults`.
fn scorecard_top_level_problems(scorecard: &str) -> Vec<String> {
    let top: Vec<&str> = scorecard.lines().collect();
    let mut problems = Vec::new();

    match section(&top, "on") {
        Some((value, body)) if value.is_empty() => {
            let mut triggers = keys(&body);
            triggers.sort();
            require(
                &mut problems,
                triggers == ["branch_protection_rule", "push", "schedule"],
                format!(
                    "`on:` must hold exactly `branch_protection_rule:`, `schedule:` and `push:`, \
                     not {triggers:?}"
                ),
            );
            require(
                &mut problems,
                section(&body, "branch_protection_rule")
                    .is_some_and(|(v, b)| v.is_empty() && b.is_empty()),
                "`branch_protection_rule:` must take no filter",
            );
            require(
                &mut problems,
                section(&body, "schedule").is_some_and(|(v, b)| {
                    let crons = entries(&b);
                    v.is_empty() && crons.len() == 1 && crons[0].starts_with("- cron: ")
                }),
                "`schedule:` must hold exactly one `- cron:`",
            );
            require(
                &mut problems,
                section(&body, "push")
                    .is_some_and(|(v, b)| v.is_empty() && entries(&b) == ["branches: [main]"]),
                "`push:` must hold exactly `branches: [main]`",
            );
        }
        _ => problems.push("no top-level `on:` block".to_owned()),
    }
    require(
        &mut problems,
        section(&top, "permissions").is_some_and(|(v, b)| v == "{}" && b.is_empty()),
        "top-level `permissions: {}` is missing",
    );
    for key in ["env", "defaults"] {
        require(
            &mut problems,
            section(&top, key).is_none(),
            format!("a top-level `{key}:` stops Scorecard publishing its results"),
        );
    }
    problems
}

/// The problems of the one job, `analysis`, within the action's publishing
/// restrictions.
fn analysis_job_problems(jobs: &[(String, Vec<&str>)]) -> Vec<String> {
    let mut problems = Vec::new();
    let names: Vec<&str> = jobs.iter().map(|(name, _)| name.as_str()).collect();
    require(
        &mut problems,
        names == ["analysis"],
        format!("there must be one job, `analysis`, not {names:?}"),
    );
    let analysis = job(jobs, "analysis");
    require(
        &mut problems,
        section(analysis, "runs-on").is_some_and(|(v, _)| v == "ubuntu-latest"),
        "`analysis` must have `runs-on: ubuntu-latest`",
    );
    require(
        &mut problems,
        permission_entries(analysis)
            .is_some_and(|e| e == ["id-token: write", "security-events: write"]),
        "`analysis` permissions must be exactly `security-events: write` and `id-token: write`",
    );
    for key in ["env", "defaults", "container", "services"] {
        require(
            &mut problems,
            section(analysis, key).is_none(),
            format!("`analysis` must have no `{key}:`"),
        );
    }
    require(
        &mut problems,
        !analysis
            .iter()
            .any(|line| step_line(line).starts_with("run:")),
        "`analysis` must have no `run:` step",
    );
    let steps = job_steps(analysis);
    require(&mut problems, !steps.is_empty(), "`analysis` has no steps");
    for step in &steps {
        let action = step_action(step);
        require(
            &mut problems,
            SCORECARD_ACTIONS.contains(&action.as_str()),
            format!("`analysis` uses `{action}`, which is not one of {SCORECARD_ACTIONS:?}"),
        );
    }
    require(
        &mut problems,
        steps.iter().any(|step| {
            step_action(step) == "ossf/scorecard-action"
                && step_nested(step, "with", "publish_results").as_deref() == Some("true")
                && step_nested(step, "with", "results_format").as_deref() == Some("sarif")
        }),
        "the scorecard step must have `publish_results: true` and `results_format: sarif`",
    );
    require(
        &mut problems,
        steps.iter().any(|step| {
            step_action(step) == "github/codeql-action/upload-sarif"
                && step_nested(step, "with", "sarif_file").as_deref() == Some("results.sarif")
        }),
        "an upload-sarif step must upload `sarif_file: results.sarif` to code scanning",
    );
    problems
}

// ---------------------------------------------------------------------------
// LIB-SEC-009: the threat model
// ---------------------------------------------------------------------------

/// The threat model's `#` and `##` headings, in order. `## Residual risk`
/// gathers the accepted risks (LIB-SEC-031).
const THREAT_MODEL_HEADINGS: [&str; 10] = [
    "# Threat model",
    "## What libSACM trusts",
    "## What it does not trust",
    "## Trust boundaries",
    "## Defences against hostile input",
    "## Supply chain",
    "## Verifying a release",
    "## Out of scope",
    "## Residual risk",
    "## OpenSSF Scorecard",
];

/// The rows the threat model names: the defences and the supply-chain controls.
const THREAT_MODEL_ROWS: [&str; 15] = [
    "LIB-SEC-001",
    "LIB-SEC-002",
    "LIB-SEC-003",
    "LIB-SEC-004",
    "LIB-SEC-005",
    "LIB-SEC-006",
    "LIB-SEC-007",
    "LIB-SEC-008",
    "LIB-QA-003",
    "LIB-QA-017",
    "LIB-QA-020",
    "LIB-QA-021",
    "LIB-QA-022",
    "LIB-QA-023",
    "LIB-QA-024",
];

/// The `#` and `##` headings of a Markdown text, outside code fences.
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

/// Whether `text` names the row `id`, not a longer id that starts with it.
fn names_id(text: &str, id: &str) -> bool {
    text.match_indices(id).any(|(at, _)| {
        !text[at + id.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

#[test]
fn lib_sec_009_the_threat_model_covers_each_defence_and_the_supply_chain() {
    let threat_model = read_for(
        "LIB-SEC-009",
        THREAT_MODEL,
        "it says what libSACM trusts and how it defends itself",
    );
    let mut problems = Vec::new();
    let headings = top_headings(&threat_model);
    require(
        &mut problems,
        headings == THREAT_MODEL_HEADINGS,
        format!("the headings must be {THREAT_MODEL_HEADINGS:#?}, in order; found {headings:#?}"),
    );
    for id in THREAT_MODEL_ROWS {
        require(
            &mut problems,
            names_id(&threat_model, id),
            format!("{THREAT_MODEL} does not name {id}"),
        );
    }
    for needle in ["D-PRESERVE", r#"unsafe_code = "forbid""#] {
        require(
            &mut problems,
            threat_model.contains(needle),
            format!("{THREAT_MODEL} does not name `{needle}`"),
        );
    }
    let security = read_for("LIB-SEC-009", "SECURITY.md", "it links the threat model");
    require(
        &mut problems,
        security.contains("(docs/threat-model.md)"),
        "SECURITY.md does not link `docs/threat-model.md`",
    );
    assert!(
        problems.is_empty(),
        "LIB-SEC-009: {THREAT_MODEL} must cover what libSACM trusts, each defence and \
         supply-chain control with its row, how to verify a release, what is out of scope and \
         the accepted Scorecard results; SECURITY.md links it. Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-015: the threat model beyond the read
// ---------------------------------------------------------------------------

/// The rows of the M9 defences the threat model names.
const M9_ROWS: [&str; 5] = [
    "LIB-SEC-012",
    "LIB-SEC-013",
    "LIB-SEC-014",
    "LIB-QA-026",
    "LIB-QA-027",
];

/// The start of the table row that limits the read limits to the read.
const READ_LIMITS_ROW: &str = "| Memory and time exhaustion by a read |";

/// The start of the row it replaces, which read as if the limits bound
/// validation and edits too.
const UNQUALIFIED_LIMITS_ROW: &str = "| Memory and time exhaustion |";

/// What the threat model's `text` lacks of the M9 defences and accepted
/// risks: each row of [`M9_ROWS`], the code `SACM-SEC-004`, the target
/// `wasm32-unknown-unknown`, and a table row for the read's limits that says
/// they are the read's.
fn m9_threat_model_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for id in M9_ROWS {
        require(
            &mut problems,
            names_id(text, id),
            format!("{THREAT_MODEL} does not name {id}"),
        );
    }
    for needle in ["SACM-SEC-004", "wasm32-unknown-unknown"] {
        require(
            &mut problems,
            names_id(text, needle),
            format!("{THREAT_MODEL} does not name `{needle}`"),
        );
    }
    let starts = |start: &str| text.lines().any(|line| line.trim().starts_with(start));
    require(
        &mut problems,
        starts(READ_LIMITS_ROW),
        format!("{THREAT_MODEL} has no table row starting `{READ_LIMITS_ROW}`"),
    );
    require(
        &mut problems,
        !starts(UNQUALIFIED_LIMITS_ROW),
        format!(
            "{THREAT_MODEL} has a table row starting `{UNQUALIFIED_LIMITS_ROW}`: the limits \
             bound a read only"
        ),
    );
    problems
}

#[test]
fn lib_sec_015_the_threat_model_names_the_m9_defences_and_accepted_risks() {
    let threat_model = read_for(
        "LIB-SEC-015",
        THREAT_MODEL,
        "it says what is bounded beyond the read and what is accepted",
    );

    // First the check itself, on synthetic text: nothing on disk is changed.
    let good = format!(
        "| Threat | Defence | Row |\n|---|---|---|\n{READ_LIMITS_ROW} Limits | LIB-SEC-003 |\n\
         | Validation | SACM-SEC-004 | LIB-SEC-012 |\n| Edits | Linear | LIB-SEC-013 |\n\
         | Text | Escaped | LIB-SEC-014 |\n| Panics | Denied | LIB-QA-026 |\n\n\
         - **No I/O.** (LIB-QA-017, LIB-QA-027)\n- Hash seeds on `wasm32-unknown-unknown`.\n"
    );
    assert_eq!(
        m9_threat_model_problems(&good),
        Vec::<String>::new(),
        "LIB-SEC-015: a page with each name and the read's row has no problem"
    );
    let mutations = [
        ("LIB-SEC-012 |", "LIB-SEC-0120 |", "LIB-SEC-012"),
        ("LIB-SEC-013", "LIB-SEC-003", "LIB-SEC-013"),
        ("LIB-SEC-014", "", "LIB-SEC-014"),
        ("LIB-QA-026", "LIB-QA-017", "LIB-QA-026"),
        ("LIB-QA-027", "", "LIB-QA-027"),
        ("SACM-SEC-004", "SACM-SEC-003", "SACM-SEC-004"),
        ("wasm32-unknown-unknown", "wasm32", "wasm32-unknown-unknown"),
        (
            READ_LIMITS_ROW,
            "| Memory exhaustion by a read |",
            READ_LIMITS_ROW,
        ),
        (
            READ_LIMITS_ROW,
            UNQUALIFIED_LIMITS_ROW,
            UNQUALIFIED_LIMITS_ROW,
        ),
    ];
    for (from, to, marker) in mutations {
        let mutated = good.replace(from, to);
        assert_ne!(
            mutated, good,
            "LIB-SEC-015: the mutation `{from}` to `{to}` must change the good page"
        );
        let problems = m9_threat_model_problems(&mutated);
        assert!(
            problems.iter().any(|problem| problem.contains(marker)),
            "LIB-SEC-015: `{from}` replaced by `{to}` must give a problem naming `{marker}`; \
             found {problems:#?}"
        );
    }

    let problems = m9_threat_model_problems(&threat_model);
    assert!(
        problems.is_empty(),
        "LIB-SEC-015: {THREAT_MODEL} must name the defences beyond the read (LIB-SEC-012, \
         LIB-SEC-013, LIB-SEC-014, LIB-QA-026, LIB-QA-027, SACM-SEC-004), the accepted risk on \
         `wasm32-unknown-unknown`, and limit its read-limits row to the read. Found: \
         {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-031: how the threats were found, and the residual risk
// ---------------------------------------------------------------------------

/// The section of the threat model that names what libSACM trusts.
const TRUSTED_SECTION: &str = "## What libSACM trusts";

/// The section of the threat model that gathers the risks it accepts.
const RESIDUAL_RISK_SECTION: &str = "## Residual risk";

/// The dependencies on the input path that the trusted part names: the XML
/// parser and its one dependency, `serde` behind its feature, and `clap` in
/// the CLI.
const TRUSTED_DEPENDENCIES: [&str; 4] = ["roxmltree", "memchr", "serde", "clap"];

/// `text` as the phrase checks compare it: lower-cased, without backticks
/// and asterisks, each run of white space one space.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| *c != '`' && *c != '*')
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The prose blocks of the Markdown `text`, each as one plain line (see
/// [`plain`]): every paragraph, every list item and every table line.
/// Headings and code are left out.
fn prose_blocks(text: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    let mut open = false;
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            open = false;
            continue;
        }
        if in_fence || trimmed.is_empty() || trimmed.starts_with('#') {
            open = false;
            continue;
        }
        let starts_item = trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed.starts_with('|')
            || trimmed
                .split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        match blocks.last_mut() {
            Some(block) if open && !starts_item => {
                block.push(' ');
                block.push_str(trimmed);
            }
            _ => blocks.push(trimmed.to_owned()),
        }
        // A table line is a block of its own.
        open = !trimmed.starts_with('|');
    }
    blocks.iter().map(|block| plain(block)).collect()
}

/// Whether `text` names `word` as a whole word: neither neighbour is an
/// ASCII letter, digit, `_` or `-`.
fn names_word(text: &str, word: &str) -> bool {
    let joins = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    text.match_indices(word)
        .any(|(at, _)| !text[..at].ends_with(joins) && !text[at + word.len()..].starts_with(joins))
}

/// Whether the plain sentence `sentence` says how the threats were found,
/// naming OWASP and the security reviews.
fn is_method_sentence(sentence: &str) -> bool {
    sentence.contains("threats")
        && (sentence.contains("found") || sentence.contains("identified"))
        && sentence.contains("owasp")
        && sentence.contains("security review")
}

/// The list items and table body rows of the Markdown `text`.
fn item_count(text: &str) -> usize {
    let list_items = text
        .lines()
        .map(str::trim_start)
        .filter(|line| {
            line.starts_with("- ")
                || line.starts_with("* ")
                || line
                    .split_once(". ")
                    .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .count();
    list_items + table_rows(text).len().saturating_sub(1)
}

/// What the threat model's `text` lacks of LIB-SEC-031: the sentence on how
/// its threats were found, the dependencies on the input path in
/// [`TRUSTED_SECTION`], the shared-state statement, a
/// [`RESIDUAL_RISK_SECTION`] with at least one item; and each row id it
/// cites that `matrix` does not hold.
fn threat_model_method_problems(text: &str, matrix: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let blocks = prose_blocks(text);
    require(
        &mut problems,
        blocks
            .iter()
            .any(|block| block.split(". ").any(is_method_sentence)),
        format!(
            "{THREAT_MODEL} has no sentence saying how its threats were found that names OWASP \
             and the security reviews"
        ),
    );
    match markdown_section(text, TRUSTED_SECTION) {
        None => problems.push(format!("{THREAT_MODEL} has no `{TRUSTED_SECTION}`")),
        Some(section) => {
            for dependency in TRUSTED_DEPENDENCIES {
                require(
                    &mut problems,
                    names_word(&section, dependency),
                    format!("{THREAT_MODEL}: `{TRUSTED_SECTION}` does not name `{dependency}`"),
                );
            }
        }
    }
    require(
        &mut problems,
        blocks.iter().any(|block| {
            block.contains("shared state")
                && block.contains("revision counter")
                && block.contains("test-support")
        }),
        format!(
            "{THREAT_MODEL} has no `Shared state` statement naming the revision counter and what \
             exists only with `test-support`"
        ),
    );
    match markdown_section(text, RESIDUAL_RISK_SECTION) {
        None => problems.push(format!("{THREAT_MODEL} has no `{RESIDUAL_RISK_SECTION}`")),
        Some(section) => require(
            &mut problems,
            item_count(&section) > 0,
            format!("{THREAT_MODEL}: `{RESIDUAL_RISK_SECTION}` lists no risk"),
        ),
    }
    let cited: BTreeSet<String> = cited_rows(text).into_iter().map(|(id, _)| id).collect();
    for id in cited.iter().filter(|id| !matrix.contains(*id)) {
        problems.push(format!(
            "{THREAT_MODEL} cites {id}, which the matrix does not hold"
        ));
    }
    problems
}

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_sec_031_the_threat_model_says_how_threats_were_found_and_what_risk_remains() {
    let matrix = matrix_row_ids(&read_for("LIB-SEC-031", MATRIX, "it holds the rows"));
    let threat_model = read_for(
        "LIB-SEC-031",
        THREAT_MODEL,
        "it says how its threats were found and what risk it accepts",
    );

    // First the check itself, on synthetic text: nothing on disk is changed.
    let good = "# Threat model\n\nlibSACM reads assurance cases; it parses XML with roxmltree. \
                Its threats were found by a first analysis, then by the security reviews, \
                checked against the OWASP guidance in [a page](security/guidance.md).\n\n\
                ## What libSACM trusts\n\n| Trusted | Because |\n|---|---|\n\
                | Its dependencies on the input path: `roxmltree` with `memchr`, `serde` with \
                the `serde` feature, `clap` in the CLI | Few, and policed by cargo-deny \
                (LIB-QA-003) |\n\n\
                - **Shared state.** The only process-wide state is the revision counter; the \
                rest exists only with `test-support`.\n\n\
                ## Residual risk\n\n- **Timing.** Accepted: side channels are out of scope.\n\n\
                ## OpenSSF Scorecard\n\nLatest results.\n";
    assert_eq!(
        threat_model_method_problems(good, &matrix),
        Vec::<String>::new(),
        "LIB-SEC-031: a page with each part has no problem"
    );
    assert_eq!(
        threat_model_method_problems(
            &swap(
                good,
                "- **Timing.** Accepted: side channels are out of scope.\n",
                "| Risk | Why |\n|---|---|\n| Timing | Out of scope |\n",
            ),
            &matrix,
        ),
        Vec::<String>::new(),
        "LIB-SEC-031: residual risks in a table count as items"
    );
    let method = "how its threats were found";
    let shared = "`Shared state`";
    assert_each_reported(
        "LIB-SEC-031",
        |page| threat_model_method_problems(page, &matrix),
        good,
        &[
            (
                "no OWASP in the method sentence",
                swap(good, "the OWASP guidance", "the guidance"),
                method,
            ),
            (
                "no security reviews in the method sentence",
                swap(good, "the security reviews", "the reviews"),
                method,
            ),
            (
                "no method sentence",
                swap(good, "Its threats were found by", "It was checked by"),
                method,
            ),
            (
                "roxmltree named only outside the trusted part",
                swap(
                    good,
                    "`roxmltree` with `memchr`",
                    "the XML parser with `memchr`",
                ),
                "`roxmltree`",
            ),
            (
                "memchr not named",
                swap(good, "`roxmltree` with `memchr`", "`roxmltree`"),
                "`memchr`",
            ),
            (
                "serde not named",
                swap(good, "`serde` with the `serde` feature, ", ""),
                "`serde`",
            ),
            (
                "serde_json is not serde",
                swap(
                    good,
                    "`serde` with the `serde` feature",
                    "`serde_json` with the JSON feature",
                ),
                "`serde`",
            ),
            (
                "clap not named",
                swap(good, "`clap` in the CLI", "the CLI's parser"),
                "`clap`",
            ),
            (
                "no trusted part",
                swap(good, TRUSTED_SECTION, "## What it relies on"),
                TRUSTED_SECTION,
            ),
            (
                "no shared-state statement",
                swap(good, "**Shared state.** The only", "The only"),
                shared,
            ),
            (
                "no revision counter",
                swap(good, "the revision counter", "a counter"),
                shared,
            ),
            (
                "no test-support",
                swap(good, "; the rest exists only with `test-support`", ""),
                shared,
            ),
            (
                "no residual-risk section",
                swap(good, RESIDUAL_RISK_SECTION, "## Risks"),
                RESIDUAL_RISK_SECTION,
            ),
            (
                "an empty residual-risk section",
                swap(
                    good,
                    "- **Timing.** Accepted: side channels are out of scope.\n",
                    "None.\n",
                ),
                RESIDUAL_RISK_SECTION,
            ),
            (
                "a row id the matrix does not hold",
                swap(good, "(LIB-QA-003)", "(LIB-QA-999)"),
                "LIB-QA-999",
            ),
        ],
    );

    let problems = threat_model_method_problems(&threat_model, &matrix);
    assert!(
        problems.is_empty(),
        "LIB-SEC-031: {THREAT_MODEL} must say how its threats were found (naming OWASP and the \
         security reviews), name {TRUSTED_DEPENDENCIES:?} in `{TRUSTED_SECTION}`, state its \
         shared state (the revision counter, and what exists only with `test-support`), list \
         each accepted risk under `{RESIDUAL_RISK_SECTION}`, and cite only rows the matrix holds. \
         Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-010: the threat model's Scorecard section
// ---------------------------------------------------------------------------

/// The checks Scorecard runs (ossf/scorecard `docs/checks.md`).
const SCORECARD_CHECKS: [&str; 20] = [
    "Binary-Artifacts",
    "Branch-Protection",
    "CI-Tests",
    "CII-Best-Practices",
    "Code-Review",
    "Contributors",
    "Dangerous-Workflow",
    "Dependency-Update-Tool",
    "Fuzzing",
    "License",
    "Maintained",
    "Packaging",
    "Pinned-Dependencies",
    "SAST",
    "SBOM",
    "Security-Policy",
    "Signed-Releases",
    "Token-Permissions",
    "Vulnerabilities",
    "Webhooks",
];

/// The checks whose low score is accepted: human review stays optional (the
/// maintainer, 2026-12-06).
const SCORECARD_ACCEPTED: [&str; 2] = ["Code-Review", "Contributors"];

/// The Scorecard viewer of the repository's published result.
const SCORECARD_VIEWER: &str = "https://scorecard.dev/viewer/?uri=github.com/lasrod/libSACM";

/// The rows of the first table of the Markdown `text`: the first run of lines
/// starting with `|`, each split on `|` inside its outer pipes, cells
/// trimmed. The delimiter row (every cell non-empty and only `-` or `:`) is
/// dropped; the header is the first row.
fn table_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(str::trim)
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let inner = line.strip_prefix('|').unwrap_or(line);
            let inner = inner.strip_suffix('|').unwrap_or(inner);
            inner
                .split('|')
                .map(|cell| cell.trim().to_owned())
                .collect::<Vec<String>>()
        })
        .filter(|cells| {
            !cells
                .iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':'))
        })
        .collect()
}

/// The destinations of the links in the Markdown `text`.
fn link_destinations(text: &str) -> Vec<String> {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    Parser::new_ext(text, Options::ENABLE_TABLES)
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.into_string()),
            _ => None,
        })
        .collect()
}

/// Whether `date` is a calendar date `YYYY-MM-DD` that exists in the
/// Gregorian calendar.
fn is_real_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) =
        (year.parse::<u16>(), month.parse::<u8>(), day.parse::<u8>())
    else {
        return false;
    };
    // February has 29 days in a year divisible by 4, except a century not
    // divisible by 400.
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// The date of the first line of `section` before its first table that
/// starts `On YYYY-MM-DD`: four, two and two digits, a real date or not.
fn scorecard_dated_line(section: &str) -> Option<&str> {
    section
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with('|'))
        .find_map(|line| {
            let rest = line.strip_prefix("On ")?;
            let date = rest
                .split(|c: char| !(c.is_ascii_digit() || c == '-'))
                .next()?;
            let shape = date.len() == 10
                && date.char_indices().all(|(i, c)| {
                    if i == 4 || i == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                });
            shape.then_some(date)
        })
}

/// The problems of the threat model's `## OpenSSF Scorecard` section, its
/// text `section`: the viewer link, then a line before the table that starts
/// `On YYYY-MM-DD` with a real date, then the table (its header, a row per
/// check below 10 with a whole-number score and a Why), then the accepted
/// gaps. Without a table, or with another header, the rows are not read.
fn scorecard_section_problems(section: &str) -> Vec<String> {
    let mut problems = Vec::new();
    require(
        &mut problems,
        link_destinations(section)
            .iter()
            .any(|dest| dest == SCORECARD_VIEWER),
        format!("the section does not link {SCORECARD_VIEWER}"),
    );
    match scorecard_dated_line(section) {
        None => problems
            .push("the section has no line starting `On YYYY-MM-DD` before its table".to_owned()),
        Some(date) => require(
            &mut problems,
            is_real_date(date),
            format!("the dated line's `{date}` is not a real date"),
        ),
    }
    let rows = table_rows(section);
    let Some((header, rows)) = rows.split_first() else {
        problems.push("the section has no table".to_owned());
        return problems;
    };
    if header != &["Check", "Score", "Why"] {
        problems.push(format!(
            "the table's header is `{}`, not `Check | Score | Why`",
            header.join(" | ")
        ));
        return problems;
    }
    require(&mut problems, !rows.is_empty(), "the table has no row");
    let mut seen: Vec<&str> = Vec::new();
    for row in rows {
        let check = row.first().map_or("", String::as_str);
        require(
            &mut problems,
            SCORECARD_CHECKS.contains(&check),
            format!("`{check}` is not a Scorecard check"),
        );
        require(
            &mut problems,
            !seen.contains(&check),
            format!("`{check}` is listed twice"),
        );
        seen.push(check);
        require(
            &mut problems,
            row.get(1)
                .and_then(|score| score.parse::<i8>().ok())
                .is_some_and(|score| (-1..=10).contains(&score)),
            format!("`{check}`'s score is not a whole number from -1 to 10"),
        );
        require(
            &mut problems,
            row.len() == 3 && !row[2].is_empty(),
            format!("`{check}` needs a Why"),
        );
    }
    for check in SCORECARD_ACCEPTED {
        require(
            &mut problems,
            rows.iter().any(|row| {
                row.first().is_some_and(|c| c == check)
                    && row.get(2).is_some_and(|why| why.starts_with("Accepted"))
            }),
            format!("`{check}` needs a row whose Why starts with `Accepted`"),
        );
    }
    problems
}

#[test]
fn lib_sec_010_the_scorecard_section_names_real_checks_and_the_accepted_gaps() {
    let threat_model = read_for(
        "LIB-SEC-010",
        THREAT_MODEL,
        "its `## OpenSSF Scorecard` explains the published result",
    );
    let problems = match markdown_section(&threat_model, "## OpenSSF Scorecard") {
        None => vec![format!("{THREAT_MODEL} has no `## OpenSSF Scorecard`")],
        Some(section) => scorecard_section_problems(&section),
    };
    assert!(
        problems.is_empty(),
        "LIB-SEC-010: {THREAT_MODEL}'s `## OpenSSF Scorecard` must link the viewer, date the \
         run on a line starting `On YYYY-MM-DD` (a real date) before the table, and list, in a \
         `Check | Score | Why` table, real Scorecard checks, each once, with a score from -1 \
         to 10 and a Why; Code-Review and Contributors are `Accepted`. Found: {problems:#?}"
    );
}

/// LIB-SEC-010: the section `good`, whose dated line is `dated` (starting
/// `On 2026-12-08`), with an impossible day, its dated line after the table,
/// or `On` not at the start of the line; each with the words its problem
/// names.
fn scorecard_date_mutations(
    good: &str,
    dated: &str,
) -> Vec<(&'static str, String, &'static [&'static str])> {
    vec![
        (
            "the date `2026-02-29`, in a year that is not a leap year",
            good.replace("On 2026-12-08", "On 2026-02-29"),
            &["`2026-02-29`", "not a real date"],
        ),
        (
            "the date `2026-12-00`",
            good.replace("On 2026-12-08", "On 2026-12-00"),
            &["`2026-12-00`", "not a real date"],
        ),
        (
            "the date `2026-04-31`, in a month of 30 days",
            good.replace("On 2026-12-08", "On 2026-04-31"),
            &["`2026-04-31`", "not a real date"],
        ),
        (
            "the dated line after the table",
            format!("{}\n{dated}\n", good.replace(&format!("{dated}\n"), "")),
            &["`On YYYY-MM-DD`", "before its table"],
        ),
        (
            "`On` not at the start of the line",
            good.replace(dated, &format!("Updated {dated}")),
            &["`On YYYY-MM-DD`"],
        ),
    ]
}

#[test]
fn lib_sec_010_the_scorecard_check_reports_each_wrong_section() {
    const LINK: &str =
        "[Latest results](https://scorecard.dev/viewer/?uri=github.com/lasrod/libSACM).";
    const HEADER: &str = "| Check | Score | Why |\n|---|---|---|";
    const CODE_REVIEW: &str = "| Code-Review | 0 | Accepted: one maintainer merges |";
    const CONTRIBUTORS: &str = "| Contributors | 0 | Accepted: one maintainer |";
    const SAST: &str = "| SAST | 0 | CodeQL from 2026-12-06 |";
    const DATED: &str = "On 2026-12-08 the run scored 7.7.";
    let good = format!("{LINK}\n{DATED}\n\n{HEADER}\n{CODE_REVIEW}\n{CONTRIBUTORS}\n{SAST}\n");
    assert_eq!(
        scorecard_section_problems(&good),
        Vec::<String>::new(),
        "LIB-SEC-010: a section with the viewer link, a dated line, the header and real checks, \
         the accepted gaps among them, has no problem"
    );

    let fixed: [(&str, String, &[&str]); 13] = [
        (
            "no dated line",
            good.replace(&format!("{DATED}\n"), ""),
            &["`On YYYY-MM-DD`"],
        ),
        (
            "the date `2026-13-08`",
            good.replace("On 2026-12-08", "On 2026-13-08"),
            &["`2026-13-08`", "not a real date"],
        ),
        (
            "SAST renamed `Fuzz`",
            good.replace("| SAST |", "| Fuzz |"),
            &["`Fuzz`", "not a Scorecard check"],
        ),
        (
            "SAST listed twice",
            format!("{good}{SAST}\n"),
            &["`SAST`", "listed twice"],
        ),
        (
            "SAST scored 11",
            good.replace("| SAST | 0 |", "| SAST | 11 |"),
            &["`SAST`", "score"],
        ),
        (
            "SAST scored `n/a`",
            good.replace("| SAST | 0 |", "| SAST | n/a |"),
            &["`SAST`", "score"],
        ),
        (
            "SAST with an empty Why",
            good.replace("| CodeQL from 2026-12-06 |", "| |"),
            &["`SAST`", "needs a Why"],
        ),
        (
            "Code-Review's Why `One maintainer`",
            good.replace(CODE_REVIEW, "| Code-Review | 0 | One maintainer |"),
            &["`Code-Review`", "starts with `Accepted`"],
        ),
        (
            "the Contributors row dropped",
            good.replace(&format!("{CONTRIBUTORS}\n"), ""),
            &["`Contributors`", "starts with `Accepted`"],
        ),
        (
            "the header `| Check | Why |`",
            good.replace(HEADER, "| Check | Why |\n|---|---|"),
            &["header"],
        ),
        (
            "the viewer link removed",
            good.replace(LINK, "Latest results."),
            &[SCORECARD_VIEWER],
        ),
        ("no table", format!("{LINK}\n\nNo checks.\n"), &["no table"]),
        (
            "a header and no row",
            format!("{LINK}\n\n{HEADER}\n"),
            &["no row"],
        ),
    ];
    let mutations: Vec<_> = fixed
        .into_iter()
        .chain(scorecard_date_mutations(&good, DATED))
        .collect();
    for (what, section, markers) in mutations {
        assert_ne!(
            section, good,
            "LIB-SEC-010: the mutation \"{what}\" must change the good section"
        );
        let problems = scorecard_section_problems(&section);
        assert!(
            problems
                .iter()
                .any(|problem| markers.iter().all(|marker| problem.contains(marker))),
            "LIB-SEC-010: {what} must give a problem naming {markers:?}; found {problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-SEC-016: security review records
// ---------------------------------------------------------------------------

/// The severities of a finding: the cell of a record's "Findings" table, and
/// the word the index counts it under.
const SEVERITIES: [(&str, &str); 4] = [
    ("High", "high"),
    ("Medium", "medium"),
    ("Low", "low"),
    ("Info", "informational"),
];

/// The "Row" cell of a disposition that is planned work.
const NOT_YET_A_ROW: &str = "not yet a row";

/// The review records, `(file name, text)`, sorted by name: every
/// `docs/security/review-*.md`.
fn review_records() -> Vec<(String, String)> {
    let dir = repository_root().join(SECURITY_DIR);
    let mut records: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {SECURITY_DIR}: {e}"))
        .map(|entry| entry.unwrap_or_else(|e| panic!("read {SECURITY_DIR}: {e}")))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_review_record(name))
        .map(|name| {
            let rel = format!("{SECURITY_DIR}/{name}");
            let text = read_optional(&rel).unwrap_or_else(|| panic!("read {rel}: not found"));
            (name, text)
        })
        .collect();
    records.sort();
    records
}

/// Whether `name` is the file name of a review record: `review-*.md`.
fn is_review_record(name: &str) -> bool {
    name.strip_prefix("review-")
        .and_then(|rest| rest.strip_suffix(".md"))
        .is_some_and(|date| !date.is_empty() && !date.contains('/'))
}

/// The ids of the matrix rows in the matrix's TOML `text`.
fn matrix_row_ids(text: &str) -> BTreeSet<String> {
    let matrix: toml::Table = text
        .parse()
        .unwrap_or_else(|e| panic!("parse {MATRIX}: {e}"));
    matrix
        .get("row")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| row.get("id").and_then(toml::Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// The rows below the header of the first table of the section `heading` of
/// `record`, if the section has a table whose header starts with `first`.
fn record_table(record: &str, heading: &str, first: &str) -> Option<Vec<Vec<String>>> {
    let rows = table_rows(&markdown_section(record, heading)?);
    let (header, rows) = rows.split_first()?;
    (header.first().map(String::as_str) == Some(first)).then(|| rows.to_vec())
}

/// The findings of `record`: the id and the severity cell of each row of its
/// "Findings" table, in order; `None` without that table.
fn review_findings(record: &str) -> Option<Vec<(String, String)>> {
    let rows = record_table(record, "## Findings", "Id")?;
    Some(
        rows.iter()
            .map(|row| {
                let cell = |at: usize| row.get(at).cloned().unwrap_or_default();
                (cell(0), cell(1))
            })
            .collect(),
    )
}

/// The findings a "Finding" cell names, each with its qualifier, if it has
/// one: `F2, F7 (file names)` names `F2` whole and the `file names` of `F7`.
/// A comma inside parentheses does not separate.
fn disposed_findings(cell: &str) -> Vec<(String, Option<String>)> {
    let mut items = Vec::new();
    let mut item = String::new();
    let mut depth = 0usize;
    for c in cell.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(std::mem::take(&mut item));
                continue;
            }
            _ => {}
        }
        item.push(c);
    }
    items.push(item);
    items
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| match item.split_once('(') {
            Some((id, qualifier)) => (
                id.trim().to_owned(),
                Some(qualifier.trim().trim_end_matches(')').trim().to_owned()),
            ),
            None => (item.to_owned(), None),
        })
        .collect()
}

/// LIB-SEC-016: what is wrong with the review record `record`, named `name`,
/// given the matrix's row ids.
///
/// - Each id of the "Findings" table, given once with a known severity, is in
///   exactly one row of the "Dispositions" table; or it is split by
///   qualifiers in parentheses over two rows or more, each qualifier once.
/// - No disposition names an id that is not a finding.
/// - Each disposition says what is done, and its "Row" cell is a matrix row
///   id or `not yet a row`.
fn review_record_problems(name: &str, record: &str, matrix: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(findings) = review_findings(record) else {
        return vec![format!(
            "{name} has no `## Findings` table whose header starts with `Id`"
        )];
    };
    require(
        &mut problems,
        !findings.is_empty(),
        format!("{name}: the `Findings` table has no row"),
    );
    let mut ids: Vec<&str> = Vec::new();
    for (id, severity) in &findings {
        require(
            &mut problems,
            !id.is_empty() && !ids.contains(&id.as_str()),
            format!("{name}: the finding id `{id}` is empty or listed twice"),
        );
        ids.push(id);
        require(
            &mut problems,
            SEVERITIES.iter().any(|(cell, _)| cell == severity),
            format!("{name}: the severity `{severity}` of finding `{id}` is not known"),
        );
    }
    let Some(dispositions) = record_table(record, "## Dispositions", "Finding") else {
        problems.push(format!(
            "{name} has no `## Dispositions` table whose header starts with `Finding`"
        ));
        return problems;
    };
    // Each finding id, with the qualifier of each disposition row naming it.
    let mut disposed: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
    for row in &dispositions {
        let cell = |at: usize| row.get(at).map_or("", String::as_str);
        let named = disposed_findings(cell(0));
        require(
            &mut problems,
            !named.is_empty(),
            format!(
                "{name}: a disposition names no finding: `{}`",
                row.join(" | ")
            ),
        );
        require(
            &mut problems,
            !cell(1).is_empty(),
            format!(
                "{name}: the disposition of `{}` does not say what is done",
                cell(0)
            ),
        );
        let matrix_row = cell(2);
        require(
            &mut problems,
            matrix_row == NOT_YET_A_ROW || matrix.contains(matrix_row),
            format!(
                "{name}: the Row `{matrix_row}` of `{}` is neither a matrix row id nor \
                 `{NOT_YET_A_ROW}`",
                cell(0)
            ),
        );
        for (id, qualifier) in named {
            disposed.entry(id).or_default().push(qualifier);
        }
    }
    for id in &ids {
        let Some(named) = disposed.get(*id) else {
            problems.push(format!("{name}: finding `{id}` has no disposition"));
            continue;
        };
        let parts: BTreeSet<&str> = named.iter().flatten().map(String::as_str).collect();
        let whole = named.iter().filter(|qualifier| qualifier.is_none()).count();
        match (whole, named.len()) {
            (1, 1) => {}
            // Split by qualifiers: each part once, and more than one part.
            (0, rows) if parts.len() == rows && rows > 1 => {}
            (0, 1) => problems.push(format!(
                "{name}: finding `{id}` has a disposition for a part only: `{}`",
                parts.iter().copied().collect::<Vec<_>>().join(", ")
            )),
            _ => problems.push(format!(
                "{name}: finding `{id}` has more than one disposition"
            )),
        }
    }
    for id in disposed.keys() {
        require(
            &mut problems,
            ids.contains(&id.as_str()),
            format!("{name}: a disposition names `{id}`, which is not a finding"),
        );
    }
    problems
}

/// How many findings of `record` have each severity of [`SEVERITIES`], by the
/// word the index uses, in that order.
fn severity_counts(record: &str) -> Vec<(&'static str, usize)> {
    let findings = review_findings(record).unwrap_or_default();
    SEVERITIES
        .iter()
        .map(|(cell, word)| {
            let count = findings
                .iter()
                .filter(|(_, severity)| severity == cell)
                .count();
            (*word, count)
        })
        .collect()
}

/// The counts a "Findings" cell of the index gives, by word: `1 high, 4
/// medium` gives one `high` and four `medium`. `None` if an item is not a
/// whole number and a word.
fn index_counts(cell: &str) -> Option<BTreeMap<String, usize>> {
    cell.split(',')
        .map(|item| {
            let (count, word) = item.trim().split_once(' ')?;
            Some((word.trim().to_owned(), count.parse().ok()?))
        })
        .collect()
}

/// LIB-SEC-016: what is wrong with the index `index` (`docs/security/README.md`),
/// given the review records `(file name, text)`.
///
/// - Its "Review records" table links each record, in one row.
/// - The counts by severity in that row's "Findings" cell equal the record's
///   "Findings" table; a severity without a finding may be left out.
/// - It links no review record that does not exist.
fn security_index_problems(index: &str, records: &[(String, String)]) -> Vec<String> {
    let Some(rows) = record_table(index, "## Review records", "Date") else {
        return vec![format!(
            "{SECURITY_INDEX} has no `## Review records` table whose header starts with `Date`"
        )];
    };
    let mut problems = Vec::new();
    let links = |row: &[String]| link_destinations(&row.join(" "));
    for (name, record) in records {
        let listed: Vec<&Vec<String>> = rows
            .iter()
            .filter(|row| links(row).iter().any(|dest| dest == name))
            .collect();
        let [row] = listed.as_slice() else {
            problems.push(format!(
                "{SECURITY_INDEX} must link `{name}` in one row of `Review records`; found {}",
                listed.len()
            ));
            continue;
        };
        let cell = row.get(2).map_or("", String::as_str);
        let expected: BTreeMap<String, usize> = severity_counts(record)
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(word, count)| (word.to_owned(), count))
            .collect();
        let given = index_counts(cell).map(|counts| {
            counts
                .into_iter()
                .filter(|(_, count)| *count > 0)
                .collect::<BTreeMap<_, _>>()
        });
        require(
            &mut problems,
            given.as_ref() == Some(&expected),
            format!(
                "{SECURITY_INDEX}: the counts of `{name}` are `{cell}`, but its `Findings` \
                 table has {expected:?}"
            ),
        );
    }
    for row in &rows {
        for dest in links(row) {
            require(
                &mut problems,
                !is_review_record(&dest) || records.iter().any(|(name, _)| *name == dest),
                format!("{SECURITY_INDEX} links `{dest}`, which is no review record"),
            );
        }
    }
    problems
}

#[test]
fn lib_sec_016_every_finding_of_a_review_record_has_one_disposition() {
    let matrix = matrix_row_ids(&read_for(
        "LIB-SEC-016",
        MATRIX,
        "a disposition names the row its fix is under",
    ));
    assert!(
        matrix.contains("LIB-SEC-016"),
        "LIB-SEC-016: setup: the matrix's row ids were not read: {} found",
        matrix.len()
    );
    let records = review_records();
    assert!(
        !records.is_empty(),
        "LIB-SEC-016: {SECURITY_DIR} must hold a review record `review-YYYY-MM-DD.md`"
    );
    let problems: Vec<String> = records
        .iter()
        .flat_map(|(name, record)| review_record_problems(name, record, &matrix))
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-SEC-016: each finding of a review record must be in exactly one row of its \
         `Dispositions` table (or split by qualifiers in parentheses), no disposition may name \
         another id, and each `Row` is a matrix row id or `{NOT_YET_A_ROW}`. Found: \
         {problems:#?}"
    );
}

#[test]
fn lib_sec_016_the_index_lists_every_review_record_with_its_counts() {
    let index = read_for(
        "LIB-SEC-016",
        SECURITY_INDEX,
        "it is the index of security evidence",
    );
    let records = review_records();
    assert!(
        !records.is_empty(),
        "LIB-SEC-016: {SECURITY_DIR} must hold a review record `review-YYYY-MM-DD.md`"
    );
    let problems = security_index_problems(&index, &records);
    assert!(
        problems.is_empty(),
        "LIB-SEC-016: {SECURITY_INDEX} must link each review record in one row of `Review \
         records`, with the counts by severity of the record's `Findings` table. Found: \
         {problems:#?}"
    );
    let docs = read_for(
        "LIB-SEC-016",
        "docs/README.md",
        "it links the security evidence",
    );
    let linked = link_destinations(&docs)
        .iter()
        .any(|dest| dest == "security/" || dest == "security/README.md");
    assert!(
        linked,
        "LIB-SEC-016: docs/README.md must link `security/`, the index of security evidence"
    );
}

/// The file name of the synthetic review record.
const RECORD_NAME: &str = "review-2026-01-02.md";
/// The "Findings" section of the synthetic review record.
const RECORD_FINDINGS: &str = "## Findings\n\n\
    | Id | Severity | Area | Finding | Confirmed |\n|---|---|---|---|---|\n\
    | F1 | High | Library | Unbounded output | Run: 131 MB |\n\
    | F2 | Medium | Library | Slow edit | Run: 84 s |\n\
    | F2b | Medium | Library | Slow delete | Run: 126 s |\n\
    | F3 | Low | CLI | Reads before the limit | By reading |\n\
    | F7 | Low | Library, CLI | Raw control characters | Run |\n\
    | F13 | Info | Hooks | Unlisted agent types | By reading |\n";
/// Its "Dispositions" section: ids that share a row, and one id split by
/// qualifiers over two rows.
const RECORD_DISPOSITIONS: &str = "## Dispositions\n\n\
    | Finding | Disposition | Row | Slice |\n|---|---|---|---|\n\
    | F1 | Fix: an output limit | LIB-SEC-012 | 0110 |\n\
    | F2, F2b | Fix: linear release | LIB-SEC-013 | 0110 |\n\
    | F7 (library) | Fix: `Display` escapes | LIB-SEC-014 | 0110 |\n\
    | F3, F7 (file names) | Planned: the CLI slice | not yet a row | planned |\n\
    | F13 | Planned: decide later | not yet a row | planned |\n";
/// An index that links the synthetic record with its counts.
const RECORD_INDEX: &str = "# Security evidence\n\n## Review records\n\n\
    | Date | Scope | Findings | Record |\n|---|---|---|---|\n\
    | 2026-01-02 | Library, CLI | 1 high, 2 medium, 2 low, 1 informational | \
    [review-2026-01-02.md](review-2026-01-02.md) |\n\n## How evidence is kept\n";
/// The synthetic record as the one review record.
fn synthetic_records(record: &str) -> Vec<(String, String)> {
    vec![(RECORD_NAME.to_owned(), record.to_owned())]
}

#[test]
fn lib_sec_016_the_checks_report_a_missing_disposition_or_row() {
    let matrix: BTreeSet<String> = ["LIB-SEC-012", "LIB-SEC-013", "LIB-SEC-014"]
        .map(str::to_owned)
        .into();
    let good = format!(
        "# Security review

{RECORD_FINDINGS}
## Settings

{RECORD_DISPOSITIONS}"
    );
    assert_eq!(
        review_record_problems(RECORD_NAME, &good, &matrix),
        Vec::<String>::new(),
        "LIB-SEC-016: a record whose findings each have one disposition, ids sharing a row and          one id split by qualifiers among them, has no problem"
    );
    assert_eq!(
        security_index_problems(RECORD_INDEX, &synthetic_records(&good)),
        Vec::<String>::new(),
        "LIB-SEC-016: an index that links the record with its counts has no problem"
    );
    assert_record_controls(&good, &matrix);
    assert_index_controls(&good);
}

/// LIB-SEC-016: each defect of the record `good` gives its problem.
fn assert_record_controls(good: &str, matrix: &BTreeSet<String>) {
    // Each defect of a record, and the one problem it must give.
    let record_mutations: [(&str, String, &[&str]); 9] = [
        (
            "a finding without a disposition",
            good.replace("| F2, F2b |", "| F2 |"),
            &["`F2b`", "has no disposition"],
        ),
        (
            "a finding named in two rows",
            good.replace("| F13 | Planned", "| F13, F1 | Planned"),
            &["`F1`", "more than one disposition"],
        ),
        (
            "a finding named whole and by a part",
            good.replace("| F3, F7 (file names) |", "| F3, F7 |"),
            &["`F7`", "more than one disposition"],
        ),
        (
            "a finding of which one part only is named",
            good.replace("| F3, F7 (file names) |", "| F3 |"),
            &["`F7`", "a part only", "library"],
        ),
        (
            "a disposition of an id that is no finding",
            good.replace("| F13 | Planned", "| F13, F99 | Planned"),
            &["`F99`", "not a finding"],
        ),
        (
            "a Row that is no matrix row",
            good.replace("| LIB-SEC-012 |", "| LIB-SEC-999 |"),
            &["`LIB-SEC-999`", "`F1`", "matrix row"],
        ),
        (
            "an empty Row",
            good.replace("| not yet a row | planned |\n| F13", "| | planned |\n| F13"),
            &["``", "`F3, F7 (file names)`", "matrix row"],
        ),
        (
            "a finding listed twice",
            good.replace("| F3 | Low | CLI |", "| F1 | Low | CLI |"),
            &["`F1`", "listed twice"],
        ),
        (
            "a severity that is not known",
            good.replace("| F13 | Info |", "| F13 | Minor |"),
            &["`Minor`", "`F13`", "not known"],
        ),
    ];
    for (what, record, markers) in record_mutations {
        assert_ne!(
            record, good,
            "LIB-SEC-016: the mutation \"{what}\" must change the good record"
        );
        let problems = review_record_problems(RECORD_NAME, &record, matrix);
        assert!(
            problems
                .iter()
                .any(|problem| markers.iter().all(|marker| problem.contains(marker))),
            "LIB-SEC-016: {what} must give a problem naming {markers:?}; found {problems:#?}"
        );
    }
    // The exact defects of the row's acceptance give exactly one problem.
    for (from, to) in [
        ("| F2, F2b |", "| F2 |"),
        ("| F13 | Planned", "| F13, F1 | Planned"),
        ("| F13 | Planned", "| F13, F99 | Planned"),
        ("| LIB-SEC-012 |", "| LIB-SEC-999 |"),
    ] {
        let problems = review_record_problems(RECORD_NAME, &good.replace(from, to), matrix);
        assert_eq!(
            problems.len(),
            1,
            "LIB-SEC-016: `{from}` replaced by `{to}` is one defect, reported once; found \
             {problems:#?}"
        );
    }
    for (what, record, marker) in [
        (
            "no Findings table",
            good.replace("## Findings", "## Found"),
            "no `## Findings` table",
        ),
        (
            "no Dispositions table",
            good.replace("## Dispositions", "## Done"),
            "no `## Dispositions` table",
        ),
    ] {
        let problems = review_record_problems(RECORD_NAME, &record, matrix);
        assert!(
            problems.iter().any(|problem| problem.contains(marker)),
            "LIB-SEC-016: a record with {what} must give a problem naming `{marker}`; found \
             {problems:#?}"
        );
    }
}

/// LIB-SEC-016: each defect of the index, or of the record `good` it lists,
/// gives its problem.
fn assert_index_controls(good: &str) {
    let index_mutations: [(&str, String, String, &[&str]); 5] = [
        (
            "a wrong count",
            RECORD_INDEX.replace("2 low", "3 low"),
            good.to_owned(),
            &["counts", RECORD_NAME, "3 low"],
        ),
        (
            "a count left out",
            RECORD_INDEX.replace("1 high, ", ""),
            good.to_owned(),
            &["counts", RECORD_NAME],
        ),
        (
            "a finding added to the record only",
            RECORD_INDEX.to_owned(),
            good.replace("| F13 | Info |", "| F13 | Low |"),
            &["counts", RECORD_NAME],
        ),
        (
            "a record that is not linked",
            RECORD_INDEX.replace("(review-2026-01-02.md)", "(review-2026-01-03.md)"),
            good.to_owned(),
            &["must link", RECORD_NAME, "found 0"],
        ),
        (
            "a link to a record that does not exist",
            RECORD_INDEX.replace("(review-2026-01-02.md)", "(review-2026-01-03.md)"),
            good.to_owned(),
            &["`review-2026-01-03.md`", "no review record"],
        ),
    ];
    for (what, index, record, markers) in index_mutations {
        assert!(
            index != RECORD_INDEX || record != good,
            "LIB-SEC-016: the mutation \"{what}\" must change the index or the record"
        );
        let problems = security_index_problems(&index, &synthetic_records(&record));
        assert!(
            problems
                .iter()
                .any(|problem| markers.iter().all(|marker| problem.contains(marker))),
            "LIB-SEC-016: {what} must give a problem naming {markers:?}; found {problems:#?}"
        );
    }
    let problems = security_index_problems("# Security evidence\n", &synthetic_records(good));
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("no `## Review records` table")),
        "LIB-SEC-016: an index without the table must be reported; found {problems:#?}"
    );
}

// ===========================================================================
// Slice 0112: CI and SAST (LIB-QA-028, LIB-QA-029, LIB-QA-031, LIB-QA-032)
// ===========================================================================

const CI: &str = ".github/workflows/ci.yml";
const CODEQL: &str = ".github/workflows/codeql.yml";
const ADVISORIES: &str = ".github/workflows/advisories.yml";

/// The start of the threat model's table row for the static analysers.
const STATIC_ANALYSIS_ROW: &str = "| Static analysis |";

/// `text` with its one occurrence of `from` replaced by `to`. Panics when
/// `from` does not occur exactly once, so a mutation is never a no-op.
fn swap(text: &str, from: &str, to: &str) -> String {
    assert_eq!(
        text.matches(from).count(),
        1,
        "mutation target `{from}` must occur exactly once"
    );
    text.replacen(from, to, 1)
}

/// Asserts that `check` reports each mutation `(what, text, marker)` of
/// `good` exactly once, with a problem that holds `marker`.
fn assert_each_reported(
    row: &str,
    check: impl Fn(&str) -> Vec<String>,
    good: &str,
    mutations: &[(&str, String, &str)],
) {
    for (what, mutated, marker) in mutations {
        assert_ne!(
            mutated, good,
            "{row}: the mutation \"{what}\" must change the text"
        );
        let problems = check(mutated);
        assert!(
            problems.len() == 1 && problems[0].contains(marker),
            "{row}: {what} must be reported once, naming `{marker}`; found {problems:#?}"
        );
    }
}

/// Whether the job `body` has the key `key`, on the job or on any of its steps.
fn job_has_key(body: &[&str], key: &str) -> bool {
    let head = format!("{key}:");
    body.iter().any(|line| {
        let text = without_comment(step_line(line));
        text == head || text.starts_with(&format!("{head} "))
    })
}

/// The lines under a workflow's top-level `on:` block; `None` when it has
/// none, or an inline value.
fn on_block<'a>(top: &[&'a str]) -> Option<Vec<&'a str>> {
    match section(top, "on") {
        Some((value, body)) if value.is_empty() => Some(body),
        _ => None,
    }
}

/// The schedule of an `on:` block that holds exactly one `- cron:`, unquoted.
fn single_cron(on: &[&str]) -> Option<String> {
    let (value, body) = section(on, "schedule")?;
    match entries(&body).as_slice() {
        [one] if value.is_empty() => one
            .strip_prefix("- cron: ")
            .map(|cron| cron.trim().trim_matches('"').trim_matches('\'').to_owned()),
        _ => None,
    }
}

/// The value of `key` under the job's `strategy:` / `matrix:`.
fn matrix_value(body: &[&str], key: &str) -> Option<String> {
    let (_, strategy) = section(body, "strategy")?;
    let (_, matrix) = section(&strategy, "matrix")?;
    section(&matrix, key).map(|(value, _)| value)
}

/// The commit a step's action is pinned to: the text after `@`.
fn step_commit(step: &[&str]) -> Option<String> {
    step_value(step, "uses")?
        .split_once('@')
        .map(|(_, commit)| commit.to_owned())
}

/// The entries of a step's `with:` map; empty when it has none.
fn step_with(step: &[&str]) -> Vec<String> {
    step_entry(step, "with").map_or_else(Vec::new, |(_, body)| {
        entries(&body.iter().map(String::as_str).collect::<Vec<_>>())
    })
}

/// What the threat model's `| Static analysis |` row lacks: the row itself,
/// or the name of the row `id` in it.
fn static_analysis_row_problems(threat_model: &str, id: &str) -> Vec<String> {
    let rows: Vec<&str> = threat_model
        .lines()
        .filter(|line| line.trim().starts_with(STATIC_ANALYSIS_ROW))
        .collect();
    if rows.is_empty() {
        return vec![format!(
            "{THREAT_MODEL} has no table row starting `{STATIC_ANALYSIS_ROW}`"
        )];
    }
    let mut problems = Vec::new();
    require(
        &mut problems,
        rows.iter().any(|row| names_id(row, id)),
        format!("{THREAT_MODEL}: the `{STATIC_ANALYSIS_ROW}` row does not name {id}"),
    );
    problems
}

// ---------------------------------------------------------------------------
// LIB-QA-028: CodeQL from a workflow, with the extended security queries
// ---------------------------------------------------------------------------

/// `.github/workflows/codeql.yml` as designed (slice 0112): the baseline of
/// the control.
const CODEQL_GOLDEN: &str = r#"name: CodeQL

# LIB-QA-028: CodeQL on the workflows, the hook scripts and the Rust code, with the
# extended security queries, on every pull request, on main and weekly. The three
# `Analyze` checks are required on main, so the pull request trigger has no filter.
# GitHub's default setup is off: it rejects results uploaded by a workflow.
on:
  push:
    branches: [main]
  pull_request:
  schedule:
    - cron: "0 6 * * 2"

permissions:
  contents: read

concurrency:
  group: codeql-${{ github.ref }}
  cancel-in-progress: true

jobs:
  analyze:
    name: Analyze (${{ matrix.language }})
    runs-on: ubuntu-latest
    timeout-minutes: 30
    permissions:
      contents: read
      security-events: write # upload the results to code scanning
    strategy:
      fail-fast: false
      matrix:
        language: [actions, python, rust]
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: github/codeql-action/init@915412ff23e8b7659517e607487dbeae018f2934 # v4.39.5
        with:
          languages: ${{ matrix.language }}
          build-mode: none
          queries: security-extended
      - uses: github/codeql-action/analyze@915412ff23e8b7659517e607487dbeae018f2934 # v4.39.5
        with:
          category: /language:${{ matrix.language }}
"#;

/// The problems of `codeql.yml`: its triggers, its token, and the one job
/// that analyses the three languages with the extended security queries.
fn codeql_problems(codeql: &str) -> Vec<String> {
    let top: Vec<&str> = codeql.lines().collect();
    let mut problems = Vec::new();

    match on_block(&top) {
        Some(on) => {
            let mut triggers = keys(&on);
            triggers.sort();
            require(
                &mut problems,
                triggers == ["pull_request", "push", "schedule"],
                format!(
                    "`on:` must hold exactly `push:`, `pull_request:` and `schedule:`, not \
                     {triggers:?}"
                ),
            );
            // A missing trigger is reported once, with the triggers above.
            if let Some((value, body)) = section(&on, "push") {
                require(
                    &mut problems,
                    value.is_empty() && entries(&body) == ["branches: [main]"],
                    "`push:` must hold exactly `branches: [main]`",
                );
            }
            if let Some((value, body)) = section(&on, "pull_request") {
                require(
                    &mut problems,
                    value.is_empty() && body.is_empty(),
                    format!(
                        "`pull_request:` must take no filter, so that each `Analyze` check \
                         always reports; found `{value}` {:?}",
                        entries(&body)
                    ),
                );
            }
            if section(&on, "schedule").is_some() {
                require(
                    &mut problems,
                    single_cron(&on).is_some(),
                    "`schedule:` must hold exactly one `- cron:`",
                );
            }
        }
        None => problems.push("no top-level `on:` block".to_owned()),
    }
    require(
        &mut problems,
        permission_entries(&top).is_some_and(|e| e == ["contents: read"]),
        "the top-level `permissions:` must be the block `contents: read`",
    );
    problems.extend(codeql_job_problems(&workflow_jobs(codeql)));
    problems
}

/// The problems of `codeql.yml`'s one job, `analyze`.
fn codeql_job_problems(jobs: &[(String, Vec<&str>)]) -> Vec<String> {
    let mut problems = Vec::new();
    let names: Vec<&str> = jobs.iter().map(|(name, _)| name.as_str()).collect();
    require(
        &mut problems,
        names == ["analyze"],
        format!("there must be one job, `analyze`, not {names:?}"),
    );
    let analyze = job(jobs, "analyze");
    require(
        &mut problems,
        section(analyze, "name").is_some_and(|(v, _)| v == "Analyze (${{ matrix.language }})"),
        "`analyze` must have `name: Analyze (${{ matrix.language }})` (the required checks)",
    );
    require(
        &mut problems,
        section(analyze, "runs-on").is_some_and(|(v, _)| v == "ubuntu-latest"),
        "`analyze` must have `runs-on: ubuntu-latest`",
    );
    require(
        &mut problems,
        permission_entries(analyze)
            .is_some_and(|e| e == ["contents: read", "security-events: write"]),
        "`analyze` permissions must be exactly `contents: read` and `security-events: write`",
    );
    require(
        &mut problems,
        matrix_value(analyze, "language").as_deref() == Some("[actions, python, rust]"),
        "the matrix of `analyze` must have `language: [actions, python, rust]`",
    );
    for key in ["if", "needs", "continue-on-error"] {
        require(
            &mut problems,
            !job_has_key(analyze, key),
            format!("`analyze` must have no `{key}:`, on the job or on a step"),
        );
    }
    require(
        &mut problems,
        !job_has_key(analyze, "run"),
        "`analyze` must have no `run:` step",
    );
    problems.extend(codeql_step_problems(analyze));
    problems
}

/// The problems of the steps of `codeql.yml`'s `analyze` job.
fn codeql_step_problems(analyze: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let steps = job_steps(analyze);
    let actions: Vec<String> = steps.iter().map(|step| step_action(step)).collect();
    require(
        &mut problems,
        actions
            == [
                "actions/checkout",
                "github/codeql-action/init",
                "github/codeql-action/analyze",
            ],
        format!(
            "the steps of `analyze` must be `actions/checkout`, `github/codeql-action/init` \
             and `github/codeql-action/analyze`, in order; found {actions:?}"
        ),
    );
    let step_using = |action: &str| steps.iter().find(|step| step_action(step) == action);
    let init = step_using("github/codeql-action/init");
    for (key, value) in [
        ("languages", "${{ matrix.language }}"),
        ("build-mode", "none"),
        ("queries", "security-extended"),
    ] {
        require(
            &mut problems,
            init.is_some_and(|step| step_nested(step, "with", key).as_deref() == Some(value)),
            format!("the init step must have `{key}: {value}`"),
        );
    }
    let analysis = step_using("github/codeql-action/analyze");
    require(
        &mut problems,
        analysis.is_some_and(|step| {
            step_nested(step, "with", "category").as_deref()
                == Some("/language:${{ matrix.language }}")
        }),
        "the analyze step must have `category: /language:${{ matrix.language }}`",
    );
    let init_commit = init.and_then(|step| step_commit(step));
    let analysis_commit = analysis.and_then(|step| step_commit(step));
    require(
        &mut problems,
        init_commit.is_some() && init_commit == analysis_commit,
        format!(
            "init and analyze must be pinned to the same commit; found {init_commit:?} and \
             {analysis_commit:?}"
        ),
    );
    problems
}

#[test]
fn lib_qa_028_codeql_runs_the_extended_security_queries_from_a_workflow() {
    let mut problems = match read_optional(CODEQL) {
        Some(codeql) => codeql_problems(&codeql),
        None => vec![format!("{CODEQL} is missing")],
    };
    let threat_model = read_for("LIB-QA-028", THREAT_MODEL, "it names the control");
    problems.extend(static_analysis_row_problems(&threat_model, "LIB-QA-028"));
    assert!(
        problems.is_empty(),
        "LIB-QA-028: {CODEQL} must analyse `actions`, `python` and `rust` with \
         `build-mode: none` and `queries: security-extended`, on every pull request, on main \
         and weekly, with a read-only token except `security-events: write`; {THREAT_MODEL} \
         names it. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_028_the_check_reports_each_weakened_form() {
    let good = CODEQL_GOLDEN;
    assert_eq!(
        codeql_problems(good),
        Vec::<String>::new(),
        "LIB-QA-028: the designed codeql.yml has no problem"
    );
    assert_designed_workflow_is_clean("LIB-QA-028", "codeql.yml", good);

    let init_commit = "init@915412ff23e8b7659517e607487dbeae018f2934";
    let queries = "          queries: security-extended\n";
    let runs_on = "    runs-on: ubuntu-latest\n";
    let mutations = [
        (
            "a removed `queries:` line",
            swap(good, queries, ""),
            "`queries: security-extended`",
        ),
        (
            "a commented-out `queries:` line",
            swap(good, queries, "          # queries: security-extended\n"),
            "`queries: security-extended`",
        ),
        (
            "`queries: security-and-quality`",
            swap(
                good,
                "queries: security-extended",
                "queries: security-and-quality",
            ),
            "`queries: security-extended`",
        ),
        (
            "a language removed from the matrix",
            swap(good, "[actions, python, rust]", "[actions, rust]"),
            "`language: [actions, python, rust]`",
        ),
        (
            "`paths-ignore:` under `pull_request:`",
            swap(
                good,
                "  pull_request:\n",
                "  pull_request:\n    paths-ignore: [\"docs/**\"]\n",
            ),
            "`pull_request:` must take no filter",
        ),
        (
            "`branches:` under `pull_request:`",
            swap(
                good,
                "  pull_request:\n",
                "  pull_request:\n    branches: [main]\n",
            ),
            "`pull_request:` must take no filter",
        ),
        (
            "a removed `pull_request:`",
            swap(good, "  pull_request:\n", ""),
            "`on:` must hold exactly",
        ),
        (
            "`build-mode: autobuild`",
            swap(good, "build-mode: none", "build-mode: autobuild"),
            "`build-mode: none`",
        ),
        (
            "init and analyze at different commits",
            swap(good, init_commit, &format!("init@{}", "0".repeat(40))),
            "the same commit",
        ),
        (
            "a missing `security-events: write`",
            swap(
                good,
                "      security-events: write # upload the results to code scanning\n",
                "",
            ),
            "`security-events: write`",
        ),
        (
            "`continue-on-error: true` on the job",
            swap(
                good,
                runs_on,
                "    runs-on: ubuntu-latest\n    continue-on-error: true\n",
            ),
            "`continue-on-error:`",
        ),
        (
            "`continue-on-error: true` on the analyze step",
            swap(
                good,
                "        with:\n          category:",
                "        continue-on-error: true\n        with:\n          category:",
            ),
            "`continue-on-error:`",
        ),
        (
            "an `if:` on the job",
            swap(
                good,
                runs_on,
                "    runs-on: ubuntu-latest\n    if: github.event_name != 'pull_request'\n",
            ),
            "`if:`",
        ),
        (
            "a weekly schedule removed",
            swap(good, "  schedule:\n    - cron: \"0 6 * * 2\"\n", ""),
            "`on:` must hold exactly",
        ),
        (
            "a push to every branch",
            swap(good, "  push:\n    branches: [main]\n", "  push:\n"),
            "`push:` must hold exactly",
        ),
        (
            "a writable top-level token",
            swap(
                good,
                "permissions:\n  contents: read\n",
                "permissions:\n  contents: read\n  security-events: write\n",
            ),
            "top-level `permissions:`",
        ),
    ];
    assert_each_reported("LIB-QA-028", codeql_problems, good, &mutations);

    // The threat model's row.
    let row = "| Link | Control | Row |\n|---|---|---|\n\
               | Static analysis | CodeQL and zizmor | LIB-QA-028, LIB-QA-029 |\n";
    for id in ["LIB-QA-028", "LIB-QA-029"] {
        assert_eq!(
            static_analysis_row_problems(row, id),
            Vec::<String>::new(),
            "{id}: a `{STATIC_ANALYSIS_ROW}` row that names {id} has no problem"
        );
        let mutations = [
            (
                "a page without the row",
                swap(row, STATIC_ANALYSIS_ROW, "| SAST |"),
                "no table row starting",
            ),
            (
                "a longer id",
                swap(row, id, &format!("{id}0")),
                "does not name",
            ),
            (
                "the id in another row only",
                format!("{}| CI | Pinned | {id} |\n", swap(row, id, "LIB-QA-020")),
                "does not name",
            ),
        ];
        assert_each_reported(
            id,
            |text| static_analysis_row_problems(text, id),
            row,
            &mutations,
        );
    }
}

/// The designed workflow `text` also passes the checks of the other rows:
/// pinned actions and a read-only token (LIB-QA-020), no kept token and no
/// expression in a script (LIB-QA-031).
fn assert_designed_workflow_is_clean(row: &str, file: &str, text: &str) {
    let mut problems = pin_problems(file, text);
    problems.extend(permission_problems(file, text));
    problems.extend(checkout_problems(file, text));
    problems.extend(run_expression_problems(file, text));
    assert_eq!(
        problems,
        Vec::<String>::new(),
        "{row}: the designed {file} must pass the LIB-QA-020 and LIB-QA-031 checks"
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-041: CodeQL models local sources too (slice 0125)
// ---------------------------------------------------------------------------

/// The text of the step's `with:` entry `key`: a block scalar (`|` or `>`)
/// dedented, without the lines `section` skips (comments and blank lines),
/// or the inline value; `None` when there is no such entry.
fn step_with_text(step: &[&str], key: &str) -> Option<String> {
    let (_, with) = step_entry(step, "with")?;
    let with: Vec<&str> = with.iter().map(String::as_str).collect();
    let (value, body) = section(&with, key)?;
    if !(value.starts_with('|') || value.starts_with('>')) {
        return Some(value);
    }
    let depth = body.iter().map(|line| indent(line)).min().unwrap_or(0);
    Some(
        body.iter()
            .map(|line| line.get(depth..).unwrap_or_default().trim_end())
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// The threat models the analysis configuration `config` names under its
/// top-level `threat-models:`: an inline value (`local`, `[remote, local]`)
/// or a block list (`- local`). A commented-out line names none.
fn threat_models(config: &str) -> Vec<String> {
    let lines: Vec<&str> = config.lines().collect();
    let Some((value, body)) = section(&lines, "threat-models") else {
        return Vec::new();
    };
    let items: Vec<String> = if value.is_empty() {
        entries(&body)
            .iter()
            .filter_map(|entry| entry.strip_prefix("- ").map(str::to_owned))
            .collect()
    } else {
        value
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split(',')
            .map(str::to_owned)
            .collect()
    };
    items
        .iter()
        .map(|item| item.trim().trim_matches('"').trim_matches('\'').to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

/// LIB-QA-041: what keeps `codeql.yml`'s init step from modelling local
/// sources: its analysis configuration, the `config:` input or else the file
/// its `config-file:` names (read with `read`, from the repository root),
/// must name the `local` threat model.
fn local_threat_model_problems(codeql: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let jobs = workflow_jobs(codeql);
    let steps = job_steps(job(&jobs, "analyze"));
    let Some(init) = steps
        .iter()
        .find(|step| step_action(step) == "github/codeql-action/init")
    else {
        return vec!["`analyze` has no `github/codeql-action/init` step".to_owned()];
    };
    let config = match (
        step_with_text(init, "config"),
        step_nested(init, "with", "config-file"),
    ) {
        (Some(text), _) => text,
        (None, Some(file)) => {
            let rel = file
                .trim_matches('"')
                .trim_matches('\'')
                .trim_start_matches("./")
                .to_owned();
            match read(&rel) {
                Some(text) => text,
                None => {
                    return vec![format!(
                        "the init step's `config-file: {file}` names no file in the repository"
                    )];
                }
            }
        }
        (None, None) => {
            return vec![
                "the init step has neither `config:` nor `config-file:`, so CodeQL models \
                 remote sources only"
                    .to_owned(),
            ];
        }
    };
    let models = threat_models(&config);
    if models.iter().any(|model| model == "local") {
        Vec::new()
    } else {
        vec![format!(
            "the CodeQL configuration's `threat-models:` must name `local`; found {models:?}"
        )]
    }
}

#[test]
fn lib_qa_041_codeql_models_local_sources() {
    let nothing = |_: &str| None;
    let queries = "          queries: security-extended\n";
    let with_config = |config: &str| {
        CODEQL_GOLDEN.replace(queries, &format!("{queries}          config: |\n{config}"))
    };
    let good = with_config("            threat-models: local\n");
    assert_eq!(
        local_threat_model_problems(&good, &nothing),
        Vec::<String>::new(),
        "LIB-QA-041: an init step whose `config:` sets `threat-models: local` has no problem"
    );
    assert_eq!(
        codeql_problems(&good),
        Vec::<String>::new(),
        "LIB-QA-041: the `config:` input keeps codeql.yml as LIB-QA-028 checks it"
    );
    for (what, text) in [
        (
            "a flow list with `remote` and `local`",
            with_config("            threat-models: [remote, local]\n"),
        ),
        (
            "a block list",
            with_config("            threat-models:\n              - local\n"),
        ),
        (
            "another key before it",
            with_config(
                "            paths-ignore:\n              - target\n            \
                 threat-models: local # and remote, which it includes\n",
            ),
        ),
    ] {
        assert_eq!(
            local_threat_model_problems(&text, &nothing),
            Vec::<String>::new(),
            "LIB-QA-041: {what} names `local`"
        );
    }
    let config_file = CODEQL_GOLDEN.replace(
        queries,
        &format!("{queries}          config-file: ./.github/codeql/codeql-config.yml\n"),
    );
    let local_file = |rel: &str| {
        (rel == ".github/codeql/codeql-config.yml").then(|| "threat-models: local\n".to_owned())
    };
    assert_eq!(
        local_threat_model_problems(&config_file, &local_file),
        Vec::<String>::new(),
        "LIB-QA-041: a `config-file:` whose file sets `threat-models: local` has no problem"
    );
    for (what, text, read) in [
        (
            "no configuration",
            CODEQL_GOLDEN.to_owned(),
            &nothing as &dyn Fn(&str) -> Option<String>,
        ),
        (
            "the remote threat model only",
            with_config("            threat-models: remote\n"),
            &nothing,
        ),
        (
            "a commented-out threat model",
            with_config("            # threat-models: local\n            paths-ignore: [target]\n"),
            &nothing,
        ),
        (
            "a `config-file:` that names no file",
            config_file.clone(),
            &nothing,
        ),
    ] {
        assert_eq!(
            local_threat_model_problems(&text, read).len(),
            1,
            "LIB-QA-041: {what} must be reported once"
        );
    }

    let codeql = read_for("LIB-QA-041", CODEQL, "it runs CodeQL");
    let problems = local_threat_model_problems(&codeql, &read_optional);
    assert!(
        problems.is_empty(),
        "LIB-QA-041: {CODEQL}'s init step must give CodeQL a configuration (`config:`, or a \
         file named by `config-file:`) with `threat-models: local`, so that command-line \
         arguments and files read are taint sources. Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-043: one disposition for each CodeQL alert on main (slice 0130)
// ---------------------------------------------------------------------------

/// The record of the code-scanning alerts open on `main` on 2026-12-15.
const CODEQL_RECORD: &str = "docs/security/codeql-alerts-2026-12-15.md";

/// Its file name, as `docs/security/README.md` links it.
const CODEQL_RECORD_NAME: &str = "codeql-alerts-2026-12-15.md";

/// How many alerts were open: the record's groups list this many.
const CODEQL_ALERTS: usize = 243;

/// The header of the record's table of groups.
const CODEQL_RECORD_HEADER: [&str; 5] = ["Group", "Query", "Where", "Count", "GitHub reason"];

/// The reasons GitHub offers for dismissing a code-scanning alert.
const DISMISSAL_REASONS: [&str; 3] = ["used in tests", "false positive", "won't fix"];

/// The label of the line that says why no untrusted input reaches a group.
const WHY_NOT_REACHED: &str = "**Why no untrusted input reaches it:**";

/// The start of the line that lists a group's alerts: `**Alerts (N):** 1, 2`.
const ALERTS_LINE: &str = "**Alerts (";

/// The `## <group>: <title>` sections of `record`: each group with the lines
/// under its heading. A `##` heading without `:` is no group, and ends the
/// section before it.
fn group_sections(record: &str) -> Vec<(String, Vec<&str>)> {
    let mut sections: Vec<(String, Vec<&str>)> = Vec::new();
    let mut in_group = false;
    for line in record.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            in_group = match heading.split_once(':') {
                Some((group, _)) => {
                    sections.push((group.trim().to_owned(), Vec::new()));
                    true
                }
                None => false,
            };
        } else if in_group {
            if let Some((_, lines)) = sections.last_mut() {
                lines.push(line);
            }
        }
    }
    sections
}

/// A group section's `**Alerts (N):**` line: the stated `N` and the items
/// of its list; `None` without that line.
fn group_alerts(lines: &[&str]) -> Option<(String, Vec<String>)> {
    let rest = lines
        .iter()
        .find_map(|line| line.trim().strip_prefix(ALERTS_LINE))?;
    let (stated, list) = rest.split_once("):**")?;
    let items = list
        .split(',')
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect();
    Some((stated.trim().to_owned(), items))
}

/// LIB-QA-043: the problems of the record's group `sections`, added to
/// `problems`: a section that does not say why no untrusted input reaches its
/// alerts, a list that is not of alert numbers or not of its stated length, an
/// alert listed twice, and a total other than [`CODEQL_ALERTS`]. Returns how
/// many alerts each group lists.
fn section_problems<'a>(
    sections: &'a [(String, Vec<&str>)],
    problems: &mut Vec<String>,
) -> BTreeMap<&'a str, usize> {
    let mut listed: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
    let mut listed_count = 0usize;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (group, lines) in sections {
        let why = lines
            .iter()
            .find_map(|line| line.trim().strip_prefix(WHY_NOT_REACHED))
            .map(str::trim);
        require(
            problems,
            why.is_some_and(|why| !why.is_empty()),
            format!(
                "{group}: its section must say, after `{WHY_NOT_REACHED}`, why no untrusted \
                 input reaches its alerts"
            ),
        );
        let Some((stated, items)) = group_alerts(lines) else {
            problems.push(format!(
                "{group}: its section has no `**Alerts (N):**` line"
            ));
            continue;
        };
        for item in &items {
            match item.parse::<u64>() {
                Ok(number) if number > 0 => listed.entry(number).or_default().push(group),
                _ => problems.push(format!("{group}: `{item}` is not an alert number")),
            }
        }
        listed_count += items.len();
        counts.insert(group, items.len());
        require(
            problems,
            stated == items.len().to_string(),
            format!(
                "{group}: its section says `Alerts ({stated})`, but lists {} alerts",
                items.len()
            ),
        );
    }
    for (number, in_groups) in &listed {
        require(
            problems,
            in_groups.len() == 1,
            format!(
                "alert `{number}` is listed {} times: {}",
                in_groups.len(),
                in_groups.join(", ")
            ),
        );
    }
    require(
        problems,
        listed_count == CODEQL_ALERTS,
        format!(
            "{CODEQL_RECORD_NAME}: the groups list {listed_count} alerts, so the counts do not \
             add up to {CODEQL_ALERTS}"
        ),
    );
    counts
}

/// LIB-QA-043: what is wrong with the code-scanning alert record `record`.
///
/// - Its first table has the header [`CODEQL_RECORD_HEADER`], one row per
///   group, naming the query and where, with a reason of
///   [`DISMISSAL_REASONS`], and one `Total` row that says [`CODEQL_ALERTS`].
/// - Each group row has one `## <group>:` section, and each such section a
///   row.
/// - Each section says why no untrusted input reaches its alerts, and lists
///   them on its `**Alerts (N):**` line; `N` and the table's count equal the
///   number listed.
/// - No alert number is listed twice, and the groups list
///   [`CODEQL_ALERTS`] in all.
fn codeql_alert_record_problems(record: &str) -> Vec<String> {
    let rows = table_rows(record);
    let Some((header, rows)) = rows.split_first() else {
        return vec![format!("{CODEQL_RECORD_NAME} has no table of groups")];
    };
    if header != &CODEQL_RECORD_HEADER {
        return vec![format!(
            "{CODEQL_RECORD_NAME}: the table's header must be {CODEQL_RECORD_HEADER:?}; found \
             {header:?}"
        )];
    }
    let mut problems = Vec::new();
    let (totals, groups): (Vec<&Vec<String>>, Vec<&Vec<String>>) =
        rows.iter().partition(|row| cell(row, 0) == "Total");
    match totals.as_slice() {
        [total] => require(
            &mut problems,
            cell(total, 3) == CODEQL_ALERTS.to_string(),
            format!(
                "{CODEQL_RECORD_NAME}: the `Total` row must say {CODEQL_ALERTS}; found `{}`",
                cell(total, 3)
            ),
        ),
        _ => problems.push(format!(
            "{CODEQL_RECORD_NAME}: the table must have one `Total` row; found {}",
            totals.len()
        )),
    }

    let sections = group_sections(record);
    let counts = section_problems(&sections, &mut problems);

    // The table's rows: one per group, each with its section.
    for row in &groups {
        let group = cell(row, 0);
        require(
            &mut problems,
            !group.is_empty()
                && groups
                    .iter()
                    .filter(|other| cell(other, 0) == group)
                    .count()
                    == 1,
            format!("{CODEQL_RECORD_NAME}: the group `{group}` is empty or in two rows"),
        );
        require(
            &mut problems,
            !cell(row, 1).is_empty() && !cell(row, 2).is_empty(),
            format!("{group}: the table row must name the query and where"),
        );
        let reason = cell(row, 4);
        require(
            &mut problems,
            DISMISSAL_REASONS.contains(&reason),
            format!("{group}: the GitHub reason `{reason}` is not one of {DISMISSAL_REASONS:?}"),
        );
        let found = sections.iter().filter(|(name, _)| name == group).count();
        if found != 1 {
            problems.push(format!(
                "{group}: the table row must have one `## {group}:` section; found {found}"
            ));
            continue;
        }
        if let Some(count) = counts.get(group) {
            require(
                &mut problems,
                cell(row, 3) == count.to_string(),
                format!(
                    "{group}: the table says `{}`, but its section lists {count} alerts",
                    cell(row, 3)
                ),
            );
        }
    }
    for (group, _) in &sections {
        require(
            &mut problems,
            groups.iter().any(|row| cell(row, 0) == group),
            format!("{CODEQL_RECORD_NAME}: the section `## {group}:` has no row in the table"),
        );
    }

    problems
}

/// LIB-QA-043: what keeps `docs/security/README.md` (`index`) from linking
/// the record in its `Question | Where` table.
fn codeql_record_index_problems(index: &str) -> Vec<String> {
    let rows = table_rows(index);
    let linked = rows
        .first()
        .is_some_and(|header| cell(header, 0) == "Question")
        && rows.iter().skip(1).any(|row| {
            link_destinations(&row.join(" "))
                .iter()
                .any(|dest| dest == CODEQL_RECORD_NAME)
        });
    if linked {
        Vec::new()
    } else {
        vec![format!(
            "{SECURITY_INDEX} must link `{CODEQL_RECORD_NAME}` in its `Question | Where` table"
        )]
    }
}

/// LIB-QA-043: the problems of the record `record` and of the index `index`
/// that must link it.
fn codeql_record_problems(record: &str, index: &str) -> Vec<String> {
    let mut problems = codeql_alert_record_problems(record);
    problems.extend(codeql_record_index_problems(index));
    problems
}

#[test]
fn lib_qa_043_the_codeql_record_gives_each_alert_one_disposition() {
    let index = read_for(
        "LIB-QA-043",
        SECURITY_INDEX,
        "it links the record of the CodeQL alerts",
    );
    let problems = if let Some(record) = read_optional(CODEQL_RECORD) {
        codeql_record_problems(&record, &index)
    } else {
        let mut problems = vec![format!("{CODEQL_RECORD} is missing")];
        problems.extend(codeql_record_index_problems(&index));
        problems
    };
    assert!(
        problems.is_empty(),
        "LIB-QA-043: {CODEQL_RECORD} must list each CodeQL alert open on main on 2026-12-15 \
         once, in one group with its query, place and count, a GitHub reason \
         ({DISMISSAL_REASONS:?}) and why no untrusted input reaches it; the groups list \
         {CODEQL_ALERTS} alerts, and {SECURITY_INDEX} links the record. Found: {problems:#?}"
    );
}

/// The groups of the synthetic alert record: group, query, where, count
/// and GitHub reason, as the slice brief gives them.
const CODEQL_GROUPS: [(&str, &str, &str, usize, &str); 8] = [
    (
        "G1",
        "rust/path-injection",
        "`crates/*/tests`, `xtask/tests`",
        169,
        "used in tests",
    ),
    (
        "G2",
        "rust/unsafe-deserialization",
        "`crates/*/tests`, `xtask/tests`",
        40,
        "used in tests",
    ),
    (
        "G3",
        "rust/log-injection",
        "`crates/sacm-cli/tests`, `xtask/tests`",
        5,
        "used in tests",
    ),
    (
        "G4",
        "rust/path-injection",
        "`crates/sacm/src/validation/metadata.rs`, `#[cfg(test)]` module",
        2,
        "used in tests",
    ),
    (
        "G5",
        "rust/path-injection",
        "`xtask/src`",
        22,
        "false positive",
    ),
    (
        "G6",
        "rust/command-line-injection",
        "`xtask/src`",
        2,
        "false positive",
    ),
    (
        "G7",
        "rust/unsafe-deserialization",
        "`xtask/src/matrix.rs`",
        1,
        "false positive",
    ),
    (
        "G8",
        "py/path-injection",
        "`.claude/hooks/agent_write_guard.py`",
        2,
        "false positive",
    ),
];

/// The table row of the synthetic record's last group, G8 (alerts 242 and 243).
const G8_ROW: &str =
    "| G8 | `py/path-injection` | `.claude/hooks/agent_write_guard.py` | 2 | false positive |";

/// The synthetic record: the groups of [`CODEQL_GROUPS`], numbered 1 to 243
/// in order, in the format of the slice's record.
fn synthetic_codeql_record() -> String {
    let mut rows = Vec::new();
    let mut sections = Vec::new();
    let mut next = 1;
    for (group, query, place, count, reason) in CODEQL_GROUPS {
        rows.push(format!(
            "| {group} | `{query}` | {place} | {count} | {reason} |\n"
        ));
        let numbers: Vec<String> = (next..next + count).map(|n| n.to_string()).collect();
        next += count;
        sections.push(format!(
            "\n## {group}: `{query}` in {place}\n\n{WHY_NOT_REACHED} Why for {group}.\n\n\
             **Alerts ({count}):** {}\n",
            numbers.join(", ")
        ));
    }
    let table = format!(
        "| Group | Query | Where | Count | GitHub reason |\n|---|---|---|---|---|\n{}",
        rows.concat()
    );
    let sections = sections.concat();
    format!(
        "# CodeQL alerts on main, 2026-12-15\n\nEach alert, its group and why it was \
         dismissed.\n\n{table}| Total | | | 243 | |\n{sections}"
    )
}

/// An index whose `Question | Where` table links the record.
const CODEQL_INDEX: &str = "# Security evidence\n\nWhere to find what libSACM claims.\n\n\
    | Question | Where |\n|---|---|\n\
    | How do I report a vulnerability? | [SECURITY.md](../../SECURITY.md) |\n\
    | Why were the CodeQL alerts on main dismissed? | \
    [codeql-alerts-2026-12-15.md](codeql-alerts-2026-12-15.md) |\n\n\
    ## Review records\n";

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_qa_043_the_check_reports_each_defect_of_the_record() {
    let good = synthetic_codeql_record();
    assert_eq!(
        codeql_record_problems(&good, CODEQL_INDEX),
        Vec::<String>::new(),
        "LIB-QA-043: a record that lists alerts 1 to 243 once each, in groups with their \
         counts, reasons and why, linked from the index, has no problem"
    );
    assert!(
        good.contains(G8_ROW) && good.contains("**Alerts (2):** 242, 243"),
        "LIB-QA-043: setup: the synthetic record ends with G8, alerts 242 and 243"
    );

    let g8_alerts = "**Alerts (2):** 242, 243";
    let g8_why = format!("{WHY_NOT_REACHED} Why for G8.");
    let total = "| Total | | | 243 | |";
    let mutations = [
        (
            "an alert listed in two groups",
            swap(&good, g8_alerts, "**Alerts (2):** 242, 1"),
            "alert `1` is listed 2 times: G1, G8",
        ),
        (
            "an alert listed twice in one group",
            swap(&good, g8_alerts, "**Alerts (2):** 242, 242"),
            "alert `242` is listed 2 times: G8, G8",
        ),
        (
            "counts that add up to 242",
            swap(
                &swap(&good, g8_alerts, "**Alerts (1):** 242"),
                G8_ROW,
                &G8_ROW.replace("| 2 |", "| 1 |"),
            ),
            "list 242 alerts, so the counts do not add up to 243",
        ),
        (
            "counts that add up to 244",
            swap(
                &swap(&good, g8_alerts, "**Alerts (3):** 242, 243, 244"),
                G8_ROW,
                &G8_ROW.replace("| 2 |", "| 3 |"),
            ),
            "list 244 alerts, so the counts do not add up to 243",
        ),
        (
            "a `Total` row that says 244",
            swap(&good, total, "| Total | | | 244 | |"),
            "the `Total` row must say 243; found `244`",
        ),
        (
            "a table count that differs from the numbers listed",
            swap(&good, G8_ROW, &G8_ROW.replace("| 2 |", "| 3 |")),
            "G8: the table says `3`, but its section lists 2 alerts",
        ),
        (
            "an `Alerts (N)` that differs from the numbers listed",
            swap(&good, g8_alerts, "**Alerts (3):** 242, 243"),
            "G8: its section says `Alerts (3)`, but lists 2 alerts",
        ),
        (
            "a table row without its section",
            swap(
                &good,
                total,
                &format!("| G9 | `py/path-injection` | `.github` | 0 | false positive |\n{total}"),
            ),
            "G9: the table row must have one `## G9:` section; found 0",
        ),
        (
            "a section without its table row",
            swap(&good, &format!("{G8_ROW}\n"), ""),
            "the section `## G8:` has no row in the table",
        ),
        (
            "a group in two sections",
            swap(
                &good,
                "\n## G7:",
                &format!("\n## G8: again\n\n{WHY_NOT_REACHED} Again.\n\n**Alerts (0):**\n\n## G7:"),
            ),
            "G8: the table row must have one `## G8:` section; found 2",
        ),
        (
            "a reason GitHub does not offer",
            swap(
                &good,
                G8_ROW,
                &G8_ROW.replace("false positive", "false alarm"),
            ),
            "G8: the GitHub reason `false alarm` is not one of",
        ),
        (
            "no reason",
            swap(&good, G8_ROW, &G8_ROW.replace("false positive", "")),
            "G8: the GitHub reason `` is not one of",
        ),
        (
            "an empty reason why no untrusted input reaches it",
            swap(&good, &g8_why, WHY_NOT_REACHED),
            "G8: its section must say, after",
        ),
        (
            "no reason why no untrusted input reaches it",
            swap(&good, &format!("{g8_why}\n"), ""),
            "G8: its section must say, after",
        ),
        (
            "a group without its query",
            swap(&good, G8_ROW, &G8_ROW.replace("`py/path-injection`", "")),
            "G8: the table row must name the query and where",
        ),
        (
            "an item that is no alert number",
            swap(&good, g8_alerts, "**Alerts (2):** 242, #243"),
            "G8: `#243` is not an alert number",
        ),
        (
            "alert number 0",
            swap(&good, g8_alerts, "**Alerts (2):** 242, 0"),
            "G8: `0` is not an alert number",
        ),
    ];
    assert_each_reported(
        "LIB-QA-043",
        |record| codeql_record_problems(record, CODEQL_INDEX),
        &good,
        &mutations,
    );

    // Defects that also change what the groups list, so give more than one
    // problem: a record without its table, its `Total` row or a list.
    for (what, record, marker) in [
        (
            "a group without its list of alerts",
            swap(&good, &format!("{g8_alerts}\n"), ""),
            "G8: its section has no `**Alerts (N):**` line",
        ),
        (
            "no table",
            good.lines()
                .filter(|line| !line.starts_with('|'))
                .collect::<Vec<_>>()
                .join("\n"),
            "has no table of groups",
        ),
        (
            "a table with another header",
            swap(&good, "| GitHub reason |", "| Reason |"),
            "the table's header must be",
        ),
        (
            "no `Total` row",
            swap(&good, &format!("{total}\n"), ""),
            "one `Total` row; found 0",
        ),
    ] {
        let problems = codeql_record_problems(&record, CODEQL_INDEX);
        assert!(
            problems.iter().any(|problem| problem.contains(marker)),
            "LIB-QA-043: a record with {what} must give a problem naming `{marker}`; found \
             {problems:#?}"
        );
    }

    // A table row given twice: each of the two rows is reported, and nothing
    // else is.
    let doubled = swap(&good, G8_ROW, &format!("{G8_ROW}\n{G8_ROW}"));
    let problems = codeql_record_problems(&doubled, CODEQL_INDEX);
    assert!(
        problems.len() == 2
            && problems
                .iter()
                .all(|problem| problem.contains("the group `G8` is empty or in two rows")),
        "LIB-QA-043: a table row given twice must be reported for each of its two rows, as \
         `the group `G8` is empty or in two rows`; found {problems:#?}"
    );

    // The index.
    let link_row = "| Why were the CodeQL alerts on main dismissed? | \
                    [codeql-alerts-2026-12-15.md](codeql-alerts-2026-12-15.md) |\n";
    let index_mutations = [
        (
            "an index that does not link the record",
            swap(CODEQL_INDEX, link_row, ""),
            "must link `codeql-alerts-2026-12-15.md`",
        ),
        (
            "an index that links the record outside its table only",
            swap(
                CODEQL_INDEX,
                link_row,
                "\nSee [the CodeQL alerts](codeql-alerts-2026-12-15.md).\n\n",
            ),
            "must link `codeql-alerts-2026-12-15.md`",
        ),
        (
            "an index that links a record of another date",
            CODEQL_INDEX.replace("codeql-alerts-2026-12-15.md", "codeql-alerts-2026-12-14.md"),
            "must link `codeql-alerts-2026-12-15.md`",
        ),
        (
            "an index that links the record in a table other than `Question | Where`",
            swap(CODEQL_INDEX, "| Question | Where |", "| Topic | Where |"),
            "must link `codeql-alerts-2026-12-15.md`",
        ),
    ];
    assert_each_reported(
        "LIB-QA-043",
        |index| codeql_record_problems(&good, index),
        CODEQL_INDEX,
        &index_mutations,
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-045: CodeQL does not scan the test folders (slice 0130)
// ---------------------------------------------------------------------------

/// The folders code scanning skips, and the only ones: the integration tests of the
/// crates and of xtask.
const TEST_FOLDERS: [&str; 2] = ["crates/*/tests/**", "xtask/tests/**"];

/// What the threat model's `| Static analysis |` row says of the test folders.
const TEST_FOLDERS_SENTENCE: &str = "CodeQL does not scan the test folders, `crates/*/tests` \
    and `xtask/tests`: they are not shipped, and they run in CI with a read-only token.";

/// The `config:` of `codeql.yml`'s init step as designed (slice 0130), after
/// `queries: security-extended`.
const TEST_FOLDERS_CONFIG: &str = "          \
    # LIB-QA-041: command-line arguments and the files read are taint sources too.\n          \
    # LIB-QA-045: the test folders are not scanned: they are not shipped.\n          \
    config: |\n            \
    threat-models: local\n            \
    paths-ignore:\n              \
    - crates/*/tests/**\n              \
    - xtask/tests/**\n";

/// The items of the analysis configuration's top-level list `key`: a block
/// list (`- item`) or a flow list (`[a, b]`), quotes removed; `None` without
/// the key. A commented-out item is no item.
fn config_list(config: &str, key: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = config.lines().collect();
    let (value, body) = section(&lines, key)?;
    let items: Vec<String> = if value.is_empty() {
        entries(&body)
            .iter()
            .map(|entry| entry.strip_prefix('-').unwrap_or(entry).to_owned())
            .collect()
    } else {
        value
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split(',')
            .map(str::to_owned)
            .collect()
    };
    Some(
        items
            .iter()
            .map(|item| item.trim().trim_matches('"').trim_matches('\'').to_owned())
            .filter(|item| !item.is_empty())
            .collect(),
    )
}

/// LIB-QA-045: what keeps `codeql.yml`'s init step from skipping the test
/// folders, and only them, while it still models local sources (LIB-QA-041).
fn codeql_paths_problems(codeql: &str) -> Vec<String> {
    let jobs = workflow_jobs(codeql);
    let steps = job_steps(job(&jobs, "analyze"));
    let Some(init) = steps
        .iter()
        .find(|step| step_action(step) == "github/codeql-action/init")
    else {
        return vec!["`analyze` has no `github/codeql-action/init` step".to_owned()];
    };
    let Some(config) = step_with_text(init, "config") else {
        return vec!["the init step has no `config:`, so CodeQL scans the test folders".to_owned()];
    };
    let mut problems = Vec::new();
    require(
        &mut problems,
        threat_models(&config).iter().any(|model| model == "local"),
        "the configuration's `threat-models:` must still name `local` (LIB-QA-041)",
    );
    require(
        &mut problems,
        config_list(&config, "paths").is_none(),
        "the configuration must have no `paths:`: everything but the test folders is scanned",
    );
    match config_list(&config, "paths-ignore") {
        None => problems.push(
            "the configuration has no `paths-ignore:`, so CodeQL scans the test folders".to_owned(),
        ),
        Some(paths) => {
            for folder in TEST_FOLDERS {
                require(
                    &mut problems,
                    paths.iter().any(|path| path == folder),
                    format!("`paths-ignore:` lacks `{folder}`"),
                );
            }
            for path in &paths {
                require(
                    &mut problems,
                    TEST_FOLDERS.contains(&path.as_str()),
                    format!("`paths-ignore:` names `{path}`, which is not a test folder"),
                );
            }
        }
    }
    problems
}

/// LIB-QA-045: what the threat model's `| Static analysis |` row lacks: the
/// row, the name LIB-QA-045, or [`TEST_FOLDERS_SENTENCE`].
fn test_folders_row_problems(threat_model: &str) -> Vec<String> {
    let mut problems = static_analysis_row_problems(threat_model, "LIB-QA-045");
    let rows: Vec<&str> = threat_model
        .lines()
        .filter(|line| line.trim().starts_with(STATIC_ANALYSIS_ROW))
        .collect();
    require(
        &mut problems,
        rows.is_empty() || rows.iter().any(|row| row.contains(TEST_FOLDERS_SENTENCE)),
        format!(
            "{THREAT_MODEL}: the `{STATIC_ANALYSIS_ROW}` row must say: {TEST_FOLDERS_SENTENCE}"
        ),
    );
    problems
}

/// LIB-QA-045: the problems of `codeql.yml` and of the threat model's row.
fn test_folder_problems(codeql: &str, threat_model: &str) -> Vec<String> {
    let mut problems = codeql_paths_problems(codeql);
    problems.extend(test_folders_row_problems(threat_model));
    problems
}

#[test]
fn lib_qa_045_codeql_skips_only_the_test_folders() {
    let codeql = read_for("LIB-QA-045", CODEQL, "it runs CodeQL");
    let threat_model = read_for("LIB-QA-045", THREAT_MODEL, "it says what is not scanned");
    let problems = test_folder_problems(&codeql, &threat_model);
    assert!(
        problems.is_empty(),
        "LIB-QA-045: {CODEQL}'s init step must set `paths-ignore:` to {TEST_FOLDERS:?} and \
         nothing else, keeping `threat-models: local`; {THREAT_MODEL}'s `{STATIC_ANALYSIS_ROW}` \
         row must name LIB-QA-045 and say: {TEST_FOLDERS_SENTENCE} Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_045_the_check_reports_a_wrong_paths_ignore() {
    let queries = "          queries: security-extended\n";
    let good = swap(
        CODEQL_GOLDEN,
        queries,
        &format!("{queries}{TEST_FOLDERS_CONFIG}"),
    );
    let row = format!(
        "| Link | Control | Row |\n|---|---|---|\n\
         | Static analysis | CodeQL and zizmor on every pull request. {TEST_FOLDERS_SENTENCE} | \
         LIB-QA-028, LIB-QA-029, LIB-QA-041, LIB-QA-045 |\n"
    );
    let nothing = |_: &str| None;
    assert_eq!(
        test_folder_problems(&good, &row),
        Vec::<String>::new(),
        "LIB-QA-045: a config that ignores exactly the test folders, and a row that says so, \
         have no problem"
    );
    assert_eq!(
        codeql_problems(&good),
        Vec::<String>::new(),
        "LIB-QA-045: the designed codeql.yml still passes the LIB-QA-028 check"
    );
    assert_eq!(
        local_threat_model_problems(&good, &nothing),
        Vec::<String>::new(),
        "LIB-QA-045: the designed codeql.yml still models local sources (LIB-QA-041)"
    );
    assert_designed_workflow_is_clean("LIB-QA-045", "codeql.yml", &good);
    assert_eq!(
        static_analysis_row_problems(&row, "LIB-QA-041"),
        Vec::<String>::new(),
        "LIB-QA-045: the designed row still names LIB-QA-041"
    );

    let globs = "              - crates/*/tests/**\n              - xtask/tests/**\n";
    for (what, text) in [
        (
            "a flow list",
            swap(
                &good,
                &format!("            paths-ignore:\n{globs}"),
                "            paths-ignore: [crates/*/tests/**, xtask/tests/**]\n",
            ),
        ),
        (
            "quoted globs in the other order",
            swap(
                &good,
                globs,
                "              - \"xtask/tests/**\"\n              - 'crates/*/tests/**'\n",
            ),
        ),
        (
            "`paths-ignore:` before `threat-models:`",
            swap(
                &swap(&good, "            threat-models: local\n", ""),
                globs,
                &format!("{globs}            threat-models: local\n"),
            ),
        ),
    ] {
        assert_eq!(
            test_folder_problems(&text, &row),
            Vec::<String>::new(),
            "LIB-QA-045: {what} names the test folders"
        );
    }

    let crates_glob = "              - crates/*/tests/**\n";
    let xtask_glob = "              - xtask/tests/**\n";
    let local = "            threat-models: local\n";
    let with_extra = |path: &str| {
        swap(
            &good,
            xtask_glob,
            &format!("{xtask_glob}              - {path}\n"),
        )
    };
    let mutations = [
        (
            "no `paths-ignore:`",
            swap(&good, &format!("            paths-ignore:\n{globs}"), ""),
            "no `paths-ignore:`",
        ),
        (
            "no `config:`",
            swap(&good, TEST_FOLDERS_CONFIG, ""),
            "no `config:`",
        ),
        (
            "`crates/*/tests/**` missing",
            swap(&good, crates_glob, ""),
            "lacks `crates/*/tests/**`",
        ),
        (
            "`xtask/tests/**` missing",
            swap(&good, xtask_glob, ""),
            "lacks `xtask/tests/**`",
        ),
        (
            "`xtask/tests/**` commented out",
            swap(&good, xtask_glob, "              # - xtask/tests/**\n"),
            "lacks `xtask/tests/**`",
        ),
        (
            "the library's sources ignored too",
            with_extra("crates/sacm/src/**"),
            "names `crates/sacm/src/**`",
        ),
        (
            "xtask's sources ignored too",
            with_extra("xtask/src/**"),
            "names `xtask/src/**`",
        ),
        (
            "the hooks ignored too",
            with_extra(".claude/hooks/**"),
            "names `.claude/hooks/**`",
        ),
        (
            "a flow list with an extra path",
            swap(
                &good,
                &format!("            paths-ignore:\n{globs}"),
                "            paths-ignore: [crates/*/tests/**, xtask/tests/**, docs/**]\n",
            ),
            "names `docs/**`",
        ),
        (
            "a `paths:` that limits the scan",
            swap(
                &good,
                local,
                &format!("{local}            paths:\n              - crates\n"),
            ),
            "no `paths:`",
        ),
        (
            "`threat-models: local` removed",
            swap(&good, local, ""),
            "must still name `local` (LIB-QA-041)",
        ),
        (
            "`threat-models: remote`",
            swap(&good, local, "            threat-models: remote\n"),
            "must still name `local` (LIB-QA-041)",
        ),
    ];
    assert_each_reported(
        "LIB-QA-045",
        |codeql| test_folder_problems(codeql, &row),
        &good,
        &mutations,
    );

    // The threat model's row.
    let sentence = format!(" {TEST_FOLDERS_SENTENCE}");
    let row_mutations = [
        (
            "a row without the sentence",
            swap(&row, &sentence, ""),
            "row must say",
        ),
        (
            "a row whose sentence gives no reason",
            swap(
                &row,
                ": they are not shipped, and they run in CI with a read-only token",
                "",
            ),
            "row must say",
        ),
        (
            "the sentence in another row only",
            format!(
                "{}| CI | {TEST_FOLDERS_SENTENCE} | LIB-QA-045 |\n",
                swap(&row, &sentence, "")
            ),
            "row must say",
        ),
        (
            "a row that does not name LIB-QA-045",
            swap(&row, ", LIB-QA-045", ""),
            "does not name LIB-QA-045",
        ),
        (
            "a row that names a longer id",
            swap(&row, "LIB-QA-045", "LIB-QA-0450"),
            "does not name LIB-QA-045",
        ),
        (
            "a page without the row",
            swap(&row, STATIC_ANALYSIS_ROW, "| SAST |"),
            "no table row starting",
        ),
    ];
    assert_each_reported(
        "LIB-QA-045",
        |threat_model| test_folder_problems(&good, threat_model),
        &row,
        &row_mutations,
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-029: zizmor on every pull request
// ---------------------------------------------------------------------------

/// A `ci.yml` with the `zizmor` job as designed (slice 0112), after a job
/// that has what `zizmor` must not have.
const ZIZMOR_GOLDEN: &str = r"name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  changes:
    name: changed paths
    runs-on: ubuntu-latest
    permissions:
      contents: read
      actions: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false

  msrv:
    name: MSRV
    needs: changes
    if: ${{ !cancelled() }}
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false

  # LIB-QA-029: zizmor audits the workflows and dependabot.yml. Without Advanced Security
  # the action prints the findings and fails on any; with it, it would only upload them.
  # A required check, so it has no `changes` gate. The action pins zizmor by hash.
  zizmor:
    name: zizmor
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: zizmorcore/zizmor-action@1b4550e929643b8b26a62303c6bd64814271a4f1 # v0.9.2
        with:
          advanced-security: false
";

/// The zizmor configuration files; none may exist, so that a finding is
/// ignored only inline, with its reason.
const ZIZMOR_CONFIGS: [&str; 4] = [
    "zizmor.yml",
    "zizmor.yaml",
    ".github/zizmor.yml",
    ".github/zizmor.yaml",
];

/// The problems of `ci.yml`'s `zizmor` job: it must always run, and fail on
/// any finding.
fn zizmor_job_problems(ci: &str) -> Vec<String> {
    let jobs = workflow_jobs(ci);
    if !jobs.iter().any(|(name, _)| name == "zizmor") {
        return vec!["ci.yml has no `zizmor` job".to_owned()];
    }
    let zizmor = job(&jobs, "zizmor");
    let mut problems = Vec::new();
    for (key, value) in [("name", "zizmor"), ("runs-on", "ubuntu-latest")] {
        require(
            &mut problems,
            section(zizmor, key).is_some_and(|(v, _)| v == value),
            format!("the `zizmor` job must have `{key}: {value}`"),
        );
    }
    for key in ["needs", "if", "continue-on-error", "permissions"] {
        require(
            &mut problems,
            !job_has_key(zizmor, key),
            format!(
                "the `zizmor` job must have no `{key}:`, on the job or on a step: it is a \
                 required check that fails on any finding"
            ),
        );
    }
    let steps = job_steps(zizmor);
    let actions: Vec<String> = steps.iter().map(|step| step_action(step)).collect();
    require(
        &mut problems,
        actions == ["actions/checkout", "zizmorcore/zizmor-action"],
        format!(
            "the `zizmor` job must have exactly two steps, `actions/checkout` then \
             `zizmorcore/zizmor-action`; found {actions:?}"
        ),
    );
    let with: Vec<Vec<String>> = steps
        .iter()
        .filter(|step| step_action(step) == "zizmorcore/zizmor-action")
        .map(|step| step_with(step))
        .collect();
    require(
        &mut problems,
        with.len() == 1 && with[0] == ["advanced-security: false"],
        format!(
            "the `with:` of the zizmor step must hold exactly `advanced-security: false`, so \
             that a finding fails the job; found {with:?}"
        ),
    );
    problems
}

/// Every `zizmor: ignore[` of `text` that is not
/// `# zizmor: ignore[<names>] <reason>`, as `<file>:<line>: …`.
fn zizmor_ignore_problems(file: &str, text: &str) -> Vec<String> {
    const IGNORE: &str = "zizmor: ignore[";
    let mut problems = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for (at, _) in line.match_indices(IGNORE) {
            let well_formed = line[..at].ends_with("# ")
                && line[at + IGNORE.len()..]
                    .split_once(']')
                    .is_some_and(|(names, reason)| {
                        !names.is_empty()
                            && names
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ','))
                            && reason.starts_with(' ')
                            && reason.chars().any(char::is_alphabetic)
                    });
            require(
                &mut problems,
                well_formed,
                format!(
                    "{file}:{}: a zizmor ignore must be `# zizmor: ignore[<audit>] <reason>`: \
                     `{}`",
                    i + 1,
                    line.trim()
                ),
            );
        }
    }
    problems
}

/// The zizmor configuration files that `exists` finds.
fn zizmor_config_problems(exists: impl Fn(&str) -> bool) -> Vec<String> {
    ZIZMOR_CONFIGS
        .iter()
        .filter(|path| exists(path))
        .map(|path| format!("{path} exists: a finding is fixed, or ignored inline with its reason"))
        .collect()
}

#[test]
fn lib_qa_029_ci_runs_zizmor_so_that_a_finding_fails() {
    let ci = read_for("LIB-QA-029", CI, "its `zizmor` job audits the workflows");
    let mut problems = zizmor_job_problems(&ci);
    let threat_model = read_for("LIB-QA-029", THREAT_MODEL, "it names the control");
    problems.extend(static_analysis_row_problems(&threat_model, "LIB-QA-029"));
    assert!(
        problems.is_empty(),
        "LIB-QA-029: {CI} must have a `zizmor` job that always runs `zizmorcore/zizmor-action` \
         with `advanced-security: false`, so that any finding fails it; {THREAT_MODEL} names \
         it. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_029_every_zizmor_ignore_gives_its_reason() {
    let mut files = workflows();
    files.push((
        DEPENDABOT.to_owned(),
        read_for("LIB-QA-029", DEPENDABOT, "zizmor audits it too"),
    ));
    let mut problems: Vec<String> = files
        .iter()
        .flat_map(|(file, text)| zizmor_ignore_problems(file, text))
        .collect();
    problems.extend(zizmor_config_problems(|path| {
        repository_root().join(path).exists()
    }));
    assert!(
        problems.is_empty(),
        "LIB-QA-029: every zizmor ignore is inline, `# zizmor: ignore[<audit>] <reason>`, and \
         there is no zizmor configuration file. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_029_the_checks_report_each_weakened_form() {
    let good = ZIZMOR_GOLDEN;
    assert_eq!(
        zizmor_job_problems(good),
        Vec::<String>::new(),
        "LIB-QA-029: the designed `zizmor` job has no problem"
    );
    assert_designed_workflow_is_clean("LIB-QA-029", "ci.yml", good);

    let advanced = "          advanced-security: false\n";
    let name = "    name: zizmor\n";
    let with = "`advanced-security: false`";
    let added = |input: &str| swap(good, advanced, &format!("{advanced}          {input}\n"));
    let on_job = |line: &str| swap(good, name, &format!("{name}    {line}\n"));
    let mutations = [
        (
            "a removed `advanced-security: false`",
            swap(good, advanced, ""),
            with,
        ),
        (
            "a removed `with:`",
            swap(good, &format!("        with:\n{advanced}"), ""),
            with,
        ),
        (
            "a commented-out `advanced-security: false`",
            swap(good, advanced, "          # advanced-security: false\n"),
            with,
        ),
        (
            "`advanced-security: true`",
            swap(good, "advanced-security: false", "advanced-security: true"),
            with,
        ),
        (
            "an added `min-severity:`",
            added("min-severity: high"),
            with,
        ),
        ("an added `persona:`", added("persona: auditor"), with),
        (
            "an added `online-audits: false`",
            added("online-audits: false"),
            with,
        ),
        ("an added `config:`", added("config: zizmor.yml"), with),
        (
            "`continue-on-error: true` on the job",
            on_job("continue-on-error: true"),
            "`continue-on-error:`",
        ),
        (
            "`continue-on-error: true` on the zizmor step",
            swap(
                good,
                &format!("        with:\n{advanced}"),
                &format!("        continue-on-error: true\n        with:\n{advanced}"),
            ),
            "`continue-on-error:`",
        ),
        (
            "an `if:` on the job",
            on_job("if: github.event_name == 'pull_request'"),
            "`if:`",
        ),
        ("`needs: changes`", on_job("needs: changes"), "`needs:`"),
        (
            "`permissions:` on the job",
            on_job("permissions: write-all"),
            "`permissions:`",
        ),
        (
            "a third step",
            format!("{good}      - uses: actions/upload-artifact@{SHA} # v7.0.2\n"),
            "exactly two steps",
        ),
        (
            "another runner",
            swap(
                good,
                "    name: zizmor\n    runs-on: ubuntu-latest\n",
                "    name: zizmor\n    runs-on: windows-latest\n",
            ),
            "`runs-on: ubuntu-latest`",
        ),
        (
            "a job of another name",
            swap(good, "  zizmor:\n", "  audit:\n"),
            "no `zizmor` job",
        ),
        (
            "a commented-out job",
            swap(good, "  zizmor:\n", "  # zizmor:\n"),
            "no `zizmor` job",
        ),
    ];
    assert_each_reported("LIB-QA-029", zizmor_job_problems, good, &mutations);

    assert_zizmor_ignore_controls();
}

/// An ignore with no reason is reported at its line; one with a reason is
/// not, commented out or not. A configuration file is reported.
fn assert_zizmor_ignore_controls() {
    let checkout = format!("      - uses: actions/checkout@{SHA}");
    let reported = [
        format!("{checkout} # zizmor: ignore[artipacked]"),
        format!("{checkout} # zizmor: ignore[artipacked] "),
        format!("{checkout} # zizmor: ignore[artipacked] --"),
        format!("{checkout} # zizmor: ignore[] the job pushes"),
        format!("{checkout} # zizmor: ignore[artipacked the job pushes"),
        format!("{checkout} #zizmor: ignore[artipacked] the job pushes"),
        "      # - run: x # zizmor: ignore[template-injection]".to_owned(),
    ];
    for step in &reported {
        let text = synthetic_workflow("permissions:\n  contents: read", step);
        let line = text.lines().count();
        let problems = zizmor_ignore_problems("w.yml", &text);
        assert!(
            problems.len() == 1 && problems[0].starts_with(&format!("w.yml:{line}: ")),
            "LIB-QA-029: `{step}` gives no reason and must be reported once, at w.yml:{line}; \
             found {problems:#?}"
        );
    }
    let accepted = [
        format!("{checkout} # zizmor: ignore[artipacked] the job pushes the tag"),
        format!("{checkout} # zizmor: ignore[artipacked,unpinned-uses] the job pushes the tag"),
        "      # zizmor: ignore[artipacked] the job pushes the tag".to_owned(),
        "      # - uses: a/b@v1 # zizmor: ignore[unpinned-uses] the vendor publishes no tag"
            .to_owned(),
        "      - run: zizmor . # the local run".to_owned(),
    ];
    for step in &accepted {
        let text = synthetic_workflow("permissions:\n  contents: read", step);
        assert_eq!(
            zizmor_ignore_problems("w.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-029: `{step}` has no ignore without a reason, but was reported"
        );
    }

    assert_eq!(
        zizmor_config_problems(|_| false),
        Vec::<String>::new(),
        "LIB-QA-029: no configuration file, no problem"
    );
    for config in ZIZMOR_CONFIGS {
        let problems = zizmor_config_problems(|path| path == config);
        assert!(
            problems.len() == 1 && problems[0].starts_with(&format!("{config} exists")),
            "LIB-QA-029: the configuration file {config} must be reported once; found \
             {problems:#?}"
        );
    }
    for config in ["zizmor.yml", ".github/zizmor.yml"] {
        assert!(
            ZIZMOR_CONFIGS.contains(&config),
            "LIB-QA-029: {config} must be one of the files the check looks for"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-031: no kept token, no expression in a script
// ---------------------------------------------------------------------------

/// The number of `uses: actions/checkout` lines of a workflow.
fn checkout_count(text: &str) -> usize {
    uses_lines(text)
        .iter()
        .filter(|(_, _, value)| {
            let value = value.trim_start();
            value == "actions/checkout" || value.starts_with("actions/checkout@")
        })
        .count()
}

/// Every `actions/checkout` step of the workflow `file` that lacks
/// `persist-credentials: false` under `with:`, as `<file>: job `<job>`: …`;
/// and a checkout line that is not read as a step of a job.
fn checkout_problems(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut found = 0;
    for (name, body) in &workflow_jobs(text) {
        for step in job_steps(body) {
            if step_action(&step) != "actions/checkout" {
                continue;
            }
            found += 1;
            let kept = step_nested(&step, "with", "persist-credentials");
            let has = kept.as_ref().map_or_else(
                || "no `persist-credentials` under `with:`".to_owned(),
                |value| format!("`persist-credentials: {value}`"),
            );
            require(
                &mut problems,
                kept.as_deref() == Some("false"),
                format!(
                    "{file}: job `{name}`: the checkout has {has}; it needs \
                     `persist-credentials: false` under `with:`, or it keeps the token"
                ),
            );
        }
    }
    let written = checkout_count(text);
    require(
        &mut problems,
        found == written,
        format!(
            "{file}: {written} `uses: actions/checkout` line(s), but {found} read as steps of \
             a job (six spaces deep under `steps:`); the check cannot see the others"
        ),
    );
    problems
}

/// The `run:` scripts of a workflow, at any depth: the line number of the
/// key, the job, and the script with its shell comments. A commented-out
/// `run:` is not a script.
fn run_scripts(text: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut runs = Vec::new();
    let mut job = String::new();
    let mut in_jobs = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        i += 1;
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indent(line) == 0 {
            in_jobs = without_comment(trimmed) == "jobs:";
            continue;
        }
        if in_jobs && indent(line) == 2 {
            if let Some(name) = without_comment(trimmed).strip_suffix(':') {
                name.clone_into(&mut job);
            }
            continue;
        }
        let item = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some(value) = item.strip_prefix("run:") else {
            continue;
        };
        let number = i;
        let depth = indent(line) + (trimmed.len() - item.len());
        let mut script = value.trim().to_owned();
        // The lines of a block, or the continuation of a plain value.
        while i < lines.len() && (lines[i].trim().is_empty() || indent(lines[i]) > depth) {
            script.push('\n');
            script.push_str(lines[i]);
            i += 1;
        }
        runs.push((number, job.clone(), script));
    }
    runs
}

/// Every `run:` script of the workflow `file` that holds `${{`, as
/// `<file>:<line>: job `<job>`: …`.
fn run_expression_problems(file: &str, text: &str) -> Vec<String> {
    run_scripts(text)
        .into_iter()
        .filter(|(_, _, script)| script.contains("${{"))
        .map(|(line, job, _)| {
            format!(
                "{file}:{line}: job `{job}`: the `run:` script holds `${{{{`; pass the value \
                 through `env:`, or use a variable the runner sets"
            )
        })
        .collect()
}

#[test]
fn lib_qa_031_no_checkout_keeps_the_token() {
    let workflows = workflows();
    let found: usize = workflows.iter().map(|(_, text)| checkout_count(text)).sum();
    assert!(
        found > 0,
        "LIB-QA-031: no `uses: actions/checkout` found in {WORKFLOWS}/*.yml; the check would \
         be vacuous"
    );
    let mut problems: Vec<String> = workflows
        .iter()
        .flat_map(|(file, text)| checkout_problems(file, text))
        .collect();
    let threat_model = read_for("LIB-QA-031", THREAT_MODEL, "it names the control");
    require(
        &mut problems,
        names_id(&threat_model, "LIB-QA-031"),
        format!("{THREAT_MODEL} does not name LIB-QA-031"),
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-031: every `actions/checkout` step needs `persist-credentials: false` under \
         `with:`, and {THREAT_MODEL} names the row. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_031_no_run_script_expands_a_workflow_expression() {
    let workflows = workflows();
    let found: usize = workflows
        .iter()
        .map(|(_, text)| run_scripts(text).len())
        .sum();
    assert!(
        found > 0,
        "LIB-QA-031: no `run:` found in {WORKFLOWS}/*.yml; the check would be vacuous"
    );
    let problems: Vec<String> = workflows
        .iter()
        .flat_map(|(file, text)| run_expression_problems(file, text))
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-QA-031: no `run:` script may hold `${{{{`: a value comes through `env:`, or from \
         a variable the runner sets (`$GITHUB_WORKSPACE`). Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_031_the_checks_report_each_kept_token_or_expanded_expression() {
    assert_checkout_controls();
    assert_run_expression_controls();
}

/// Each checkout that keeps the token is reported once, with its job; one
/// with `persist-credentials: false` under `with:` is not.
fn assert_checkout_controls() {
    let read_only = "permissions:\n  contents: read";
    let checkout = format!("      - uses: actions/checkout@{SHA} # v7.0.1");
    let reported = [
        ("a checkout with no `with:`", checkout.clone()),
        (
            "`fetch-depth: 0` only",
            format!("{checkout}\n        with:\n          fetch-depth: 0"),
        ),
        (
            "`persist-credentials: true`",
            format!("{checkout}\n        with:\n          persist-credentials: true"),
        ),
        (
            "a quoted `\"false\"`",
            format!("{checkout}\n        with:\n          persist-credentials: \"false\""),
        ),
        (
            "a commented-out `persist-credentials: false`",
            format!(
                "{checkout}\n        with:\n          fetch-depth: 0\n          \
                 # persist-credentials: false"
            ),
        ),
        (
            "`persist-credentials: false` beside `with:`, not under it",
            format!(
                "{checkout}\n        persist-credentials: false\n        with:\n          \
                 fetch-depth: 0"
            ),
        ),
        (
            "a checkout under `- name:` with no `with:`",
            format!("      - name: x\n        uses: actions/checkout@{SHA} # v7.0.1"),
        ),
        (
            "a checkout whose `if:` follows, with no `with:`",
            format!("{checkout}\n        if: always()"),
        ),
    ];
    for (what, step) in &reported {
        let text = synthetic_workflow(read_only, step);
        let problems = checkout_problems("w.yml", &text);
        assert!(
            problems.len() == 1 && problems[0].starts_with("w.yml: job `a`: "),
            "LIB-QA-031: {what} must be reported once, as `w.yml: job `a`: …`; found \
             {problems:#?}"
        );
    }
    // Two jobs: each is named.
    let two = format!(
        "{checkout}\n        with:\n          persist-credentials: false\n  b:\n    runs-on: \
         ubuntu-latest\n    steps:\n{checkout}"
    );
    let problems = checkout_problems("w.yml", &synthetic_workflow(read_only, &two));
    assert!(
        problems.len() == 1 && problems[0].starts_with("w.yml: job `b`: "),
        "LIB-QA-031: the second job's checkout must be reported once, as `w.yml: job `b`: …`; \
         found {problems:#?}"
    );
    // A checkout the line-by-line reader does not see as a step is reported,
    // not passed over.
    let shallow = format!(
        "name: t\non: push\n{read_only}\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n    \
         - uses: actions/checkout@{SHA} # v7.0.1\n      with:\n        persist-credentials: \
         false\n"
    );
    let problems = checkout_problems("w.yml", &shallow);
    assert!(
        problems.len() == 1 && problems[0].contains("the check cannot see"),
        "LIB-QA-031: a checkout that is not six spaces deep must be reported, not skipped; \
         found {problems:#?}"
    );

    let accepted = [
        format!("{checkout}\n        with:\n          persist-credentials: false"),
        format!(
            "{checkout}\n        with:\n          fetch-depth: 0\n          \
             persist-credentials: false"
        ),
        format!(
            "{checkout}\n        if: always()\n        with:\n          persist-credentials: \
             false # no push"
        ),
        format!(
            "      - name: x\n        uses: actions/checkout@{SHA} # v7.0.1\n        with:\n          \
             persist-credentials: false"
        ),
        format!("      - uses: actions/cache@{SHA} # v6.1.0\n        with:\n          path: x"),
        "      # - uses: actions/checkout@v7".to_owned(),
    ];
    for step in &accepted {
        let text = synthetic_workflow(read_only, step);
        assert_eq!(
            checkout_problems("w.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-031: this step keeps no token, but was reported:\n{step}"
        );
    }
}

/// Each `run:` that holds `${{` is reported once, at its line and with its
/// job; an expression in `env:`, `with:`, `if:` or `name:` is not.
fn assert_run_expression_controls() {
    let read_only = "permissions:\n  contents: read";
    let reported = [
        (
            "an inline `run:`",
            "      - run: echo ${{ github.ref }}".to_owned(),
        ),
        (
            "a block `run: |`",
            "      - run: |\n          echo a\n          echo ${{ matrix.x }}".to_owned(),
        ),
        (
            "a block after a blank line",
            "      - run: |\n          echo a\n\n          echo ${{ matrix.x }}".to_owned(),
        ),
        (
            "a folded `run: >`",
            "      - run: >\n          echo a\n          ${{ matrix.x }}".to_owned(),
        ),
        (
            "a shell comment in a block",
            "      - run: |\n          # ${{ github.event.pull_request.title }}\n          echo a"
                .to_owned(),
        ),
        (
            "a `run:` under `- name:`",
            "      - name: x\n        run: echo ${{ github.ref }}".to_owned(),
        ),
        (
            "a `run:` after `env:`",
            "      - env:\n          X: ${{ matrix.x }}\n        run: echo \"$X\" ${{ matrix.x }}"
                .to_owned(),
        ),
        (
            "a quoted expression",
            "      - run: echo \"${{ github.workspace }}/fuzz\"".to_owned(),
        ),
    ];
    for (what, step) in &reported {
        let text = synthetic_workflow(read_only, step);
        let before = text.lines().count() - step.lines().count();
        let at = step
            .lines()
            .position(|line| line.contains("run:"))
            .expect("the control step has a `run:`");
        let prefix = format!("w.yml:{}: job `a`: ", before + at + 1);
        let problems = run_expression_problems("w.yml", &text);
        assert!(
            problems.len() == 1 && problems[0].starts_with(&prefix),
            "LIB-QA-031: {what} holding `${{{{` must be reported once, as `{prefix}…`; found \
             {problems:#?}"
        );
    }
    assert_run_expression_accepted();
}

/// An expression in `env:`, `with:`, `if:` or `name:`, and a `run:` of shell
/// variables only, are not reported.
fn assert_run_expression_accepted() {
    let read_only = "permissions:\n  contents: read";
    let accepted = [
        (
            "`${{ }}` in `env:`",
            "      - env:\n          X: ${{ matrix.x }}\n        run: echo \"$X\"".to_owned(),
            1,
        ),
        (
            "`${{ }}` in an `env:` after the `run:`",
            "      - run: echo \"$X\"\n        env:\n          X: ${{ matrix.x }}".to_owned(),
            1,
        ),
        (
            "`${{ }}` in `with:`",
            format!(
                "      - uses: actions/cache@{SHA} # v6.1.0\n        with:\n          key: \
                 k-${{{{ github.run_id }}}}"
            ),
            0,
        ),
        (
            "`${{ }}` in `if:`",
            "      - run: echo a\n        if: ${{ !cancelled() }}".to_owned(),
            1,
        ),
        (
            "`${{ }}` in `name:`",
            "      - name: shard ${{ matrix.shard }}\n        run: echo a".to_owned(),
            1,
        ),
        (
            "a `run:` that names `$GITHUB_WORKSPACE`",
            "      - run: cargo fuzz run xmi_read \"$GITHUB_WORKSPACE/fuzz/corpus/xmi_read\" -- \
             \"-dict=$GITHUB_WORKSPACE/fuzz/xmi.dict\""
                .to_owned(),
            1,
        ),
        (
            "a block of shell variables",
            "      - run: |\n          set -u\n          echo \"${X:-}\" \"${Y}\"".to_owned(),
            1,
        ),
        (
            "a commented-out `run:`",
            "      # - run: echo ${{ github.ref }}\n      - run: echo a".to_owned(),
            1,
        ),
    ];
    for (what, step, runs) in &accepted {
        let text = synthetic_workflow(read_only, step);
        assert_eq!(
            run_scripts(&text).len(),
            *runs,
            "LIB-QA-031: {what}: the control has {runs} `run:` script(s)"
        );
        assert_eq!(
            run_expression_problems("w.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-031: {what} expands nothing in a script, but was reported"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-032: a daily advisory check of both lockfiles; Dependabot's cooldown
// ---------------------------------------------------------------------------

/// `.github/workflows/advisories.yml` as designed (slice 0112): the baseline
/// of the control.
const ADVISORIES_GOLDEN: &str = r#"name: advisories

# LIB-QA-032: daily, and on demand, cargo-deny checks the workspace's lockfile and the
# fuzz crate's against the RustSec advisories (and for yanked crates), so an advisory
# published between pull requests is seen within a day. A failed run notifies the
# maintainer; the fix, through a pull request, is a dependency update or, when libSACM is
# not affected, an ignore of the advisory in `deny.toml` with the reason (SECURITY.md).
on:
  schedule:
    - cron: "30 5 * * *"
  workflow_dispatch:

permissions:
  contents: read

jobs:
  advisories:
    name: advisories (${{ matrix.manifest }})
    runs-on: ubuntu-latest
    timeout-minutes: 10
    strategy:
      fail-fast: false
      matrix:
        manifest: [Cargo.toml, fuzz/Cargo.toml]
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: EmbarkStudios/cargo-deny-action@bb119f768ea239e765aeaef5769558d4f21213aa # v2.1.5
        with:
          manifest-path: ${{ matrix.manifest }}
          command: check advisories
"#;

/// The updates Dependabot must make: `(package-ecosystem, directory)`.
const DEPENDABOT_UPDATES: [(&str, &str); 3] =
    [("cargo", "/"), ("cargo", "/fuzz"), ("github-actions", "/")];

/// The commit `advisories.yml` pins `EmbarkStudios/cargo-deny-action` to.
const DENY_COMMIT: &str = "bb119f768ea239e765aeaef5769558d4f21213aa";

/// The cooldown of an update, as designed.
const COOLDOWN: &str = "    cooldown:\n      default-days: 7\n";

/// `.github/dependabot.yml` as designed, with `cooldowns` as the text after
/// the `schedule:` of each of the three updates, in the order of
/// [`DEPENDABOT_UPDATES`].
fn dependabot_with(cooldowns: [&str; 3]) -> String {
    let [root, fuzz, actions] = cooldowns;
    format!(
        "version: 2\nupdates:\n  - package-ecosystem: cargo\n    directory: /\n    schedule:\n      \
         interval: weekly\n{root}    groups:\n      cargo-minor:\n        update-types: [minor, \
         patch]\n    ignore:\n      # proptest 1.12 needs Rust 1.88; the MSRV is 1.85.\n      \
         - dependency-name: proptest\n        versions: [\">= 1.12\"]\n  \
         # The fuzz crate has its own workspace and Cargo.lock.\n  \
         - package-ecosystem: cargo\n    directory: /fuzz\n    schedule:\n      interval: \
         weekly\n{fuzz}    groups:\n      fuzz-cargo-minor:\n        update-types: [minor, \
         patch]\n  - package-ecosystem: github-actions\n    directory: /\n    schedule:\n      \
         interval: weekly\n{actions}    groups:\n      github-actions:\n        patterns: \
         [\"*\"]\n"
    )
}

/// The problems of `advisories.yml`: it runs daily and on demand, and its
/// one job checks both lockfiles for advisories.
fn advisories_problems(advisories: &str) -> Vec<String> {
    let top: Vec<&str> = advisories.lines().collect();
    let mut problems = Vec::new();

    match on_block(&top) {
        Some(on) => {
            let mut triggers = keys(&on);
            triggers.sort();
            require(
                &mut problems,
                triggers == ["schedule", "workflow_dispatch"],
                format!(
                    "`on:` must hold exactly `schedule:` and `workflow_dispatch:`, not \
                     {triggers:?}"
                ),
            );
            // A missing `schedule:` is reported once, with the triggers above.
            if section(&on, "schedule").is_some() {
                let cron = single_cron(&on);
                require(
                    &mut problems,
                    cron.as_ref().is_some_and(|cron| {
                        let fields: Vec<&str> = cron.split_whitespace().collect();
                        fields.len() == 5 && fields[2..] == ["*", "*", "*"]
                    }),
                    format!(
                        "`schedule:` must hold exactly one `- cron:` whose last three fields \
                         are `* * *` (daily); found {cron:?}"
                    ),
                );
            }
        }
        None => problems.push("no top-level `on:` block".to_owned()),
    }
    require(
        &mut problems,
        permission_entries(&top).is_some_and(|e| e == ["contents: read"]),
        "the top-level `permissions:` must be the block `contents: read`",
    );

    let jobs = workflow_jobs(advisories);
    let names: Vec<&str> = jobs.iter().map(|(name, _)| name.as_str()).collect();
    require(
        &mut problems,
        names.len() == 1,
        format!("there must be one job, not {names:?}"),
    );
    let Some((_, body)) = jobs.first() else {
        return problems;
    };
    require(
        &mut problems,
        matrix_value(body, "manifest").as_deref() == Some("[Cargo.toml, fuzz/Cargo.toml]"),
        "the matrix of the job must have `manifest: [Cargo.toml, fuzz/Cargo.toml]`",
    );
    for key in ["if", "needs", "continue-on-error"] {
        require(
            &mut problems,
            !job_has_key(body, key),
            format!("the job must have no `{key}:`, on the job or on a step"),
        );
    }
    let deny: Vec<Vec<&str>> = job_steps(body)
        .into_iter()
        .filter(|step| step_action(step) == "EmbarkStudios/cargo-deny-action")
        .collect();
    require(
        &mut problems,
        deny.len() == 1,
        format!(
            "the job must have one step using `EmbarkStudios/cargo-deny-action`, not {}",
            deny.len()
        ),
    );
    for (key, value) in [
        ("manifest-path", "${{ matrix.manifest }}"),
        ("command", "check advisories"),
    ] {
        require(
            &mut problems,
            deny.iter()
                .all(|step| step_nested(step, "with", key).as_deref() == Some(value)),
            format!("the cargo-deny step must have `{key}: {value}`"),
        );
    }
    problems
}

/// The updates of a Dependabot configuration, each with its lines.
fn dependabot_updates(text: &str) -> Vec<Vec<&str>> {
    let lines: Vec<&str> = text.lines().collect();
    let Some((_, body)) = section(&lines, "updates") else {
        return Vec::new();
    };
    let Some(depth) = body.iter().map(|line| indent(line)).min() else {
        return Vec::new();
    };
    let mut updates: Vec<Vec<&str>> = Vec::new();
    for line in body {
        if indent(line) == depth && line.trim_start().starts_with("- ") {
            updates.push(vec![line]);
        } else if let Some(update) = updates.last_mut() {
            update.push(line);
        }
    }
    updates
}

/// The problems of `dependabot.yml`'s cooldowns: each update of
/// [`DEPENDABOT_UPDATES`] must exist, and every update must wait seven days
/// or more.
fn dependabot_cooldown_problems(text: &str) -> Vec<String> {
    let unquoted = |value: String| value.trim_matches('"').trim_matches('\'').to_owned();
    let updates: Vec<(String, String, Option<String>)> = dependabot_updates(text)
        .iter()
        .map(|update| {
            (
                unquoted(step_value(update, "package-ecosystem").unwrap_or_default()),
                unquoted(step_value(update, "directory").unwrap_or_default()),
                step_nested(update, "cooldown", "default-days"),
            )
        })
        .collect();
    let mut problems = Vec::new();
    for (ecosystem, directory) in DEPENDABOT_UPDATES {
        require(
            &mut problems,
            updates
                .iter()
                .any(|(e, d, _)| e == ecosystem && d == directory),
            format!("{DEPENDABOT}: no update for (`{ecosystem}`, `{directory}`)"),
        );
    }
    for (ecosystem, directory, days) in &updates {
        let waits = days.as_ref().is_some_and(|days| {
            !days.is_empty()
                && days.bytes().all(|b| b.is_ascii_digit())
                && days.parse::<u32>().is_ok_and(|days| days >= 7)
        });
        let has = days.as_ref().map_or_else(
            || "no `cooldown:` with `default-days:`".to_owned(),
            |days| format!("`default-days: {days}`"),
        );
        require(
            &mut problems,
            waits,
            format!(
                "{DEPENDABOT}: update (`{ecosystem}`, `{directory}`) has {has}; it needs \
                 `cooldown:` with `default-days:` of 7 or more"
            ),
        );
    }
    problems
}

#[test]
fn lib_qa_032_a_daily_workflow_checks_both_lockfiles_for_advisories() {
    let mut problems = match read_optional(ADVISORIES) {
        Some(advisories) => advisories_problems(&advisories),
        None => vec![format!("{ADVISORIES} is missing")],
    };
    let threat_model = read_for("LIB-QA-032", THREAT_MODEL, "it names the control");
    require(
        &mut problems,
        names_id(&threat_model, "LIB-QA-032"),
        format!("{THREAT_MODEL} does not name LIB-QA-032"),
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-032: {ADVISORIES} must run `cargo deny check advisories` daily, and on \
         demand, on `Cargo.toml` and on `fuzz/Cargo.toml`; {THREAT_MODEL} names the row. \
         Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_032_every_dependabot_update_waits_seven_days() {
    let dependabot = read_for("LIB-QA-032", DEPENDABOT, "it sets each update's cooldown");
    let problems = dependabot_cooldown_problems(&dependabot);
    assert!(
        problems.is_empty(),
        "LIB-QA-032: {DEPENDABOT} must update (`cargo`, `/`), (`cargo`, `/fuzz`) and \
         (`github-actions`, `/`), each with `cooldown:` and `default-days:` of 7 or more. \
         Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_032_the_checks_report_a_missing_lockfile_or_cooldown() {
    assert_advisories_controls();
    assert_cooldown_controls();
}

/// Each weakened `advisories.yml` is reported once.
fn assert_advisories_controls() {
    let good = ADVISORIES_GOLDEN;
    assert_eq!(
        advisories_problems(good),
        Vec::<String>::new(),
        "LIB-QA-032: the designed advisories.yml has no problem"
    );
    assert_designed_workflow_is_clean("LIB-QA-032", "advisories.yml", good);

    let mut mutations = advisories_mutations(good);
    mutations.extend(advisories_condition_mutations(good));
    assert_each_reported("LIB-QA-032", advisories_problems, good, &mutations);
}

/// The designed `advisories.yml` with a condition or a dependency on its
/// job or on its cargo-deny step, which could skip the check: what each is,
/// its text, and what its one problem names.
fn advisories_condition_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let timeout = "    timeout-minutes: 10\n";
    let with = "        with:\n          manifest-path: ${{ matrix.manifest }}\n";
    vec![
        (
            "an `if:` on the job",
            swap(
                good,
                timeout,
                &format!("{timeout}    if: github.event_name == 'schedule'\n"),
            ),
            "`if:`",
        ),
        (
            "an `if:` on the cargo-deny step",
            swap(
                good,
                with,
                &format!("        if: matrix.manifest == 'Cargo.toml'\n{with}"),
            ),
            "`if:`",
        ),
        (
            "`needs:` on the job",
            swap(good, timeout, &format!("{timeout}    needs: changes\n")),
            "`needs:`",
        ),
    ]
}

/// The weakened forms of the designed `advisories.yml`: what each is, its
/// text, and what its one problem names.
fn advisories_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let command = "          command: check advisories\n";
    let manifest_path = "          manifest-path: ${{ matrix.manifest }}\n";
    vec![
        (
            "a matrix without `fuzz/Cargo.toml`",
            swap(good, "[Cargo.toml, fuzz/Cargo.toml]", "[Cargo.toml]"),
            "`manifest: [Cargo.toml, fuzz/Cargo.toml]`",
        ),
        (
            "a matrix without `Cargo.toml`",
            swap(good, "[Cargo.toml, fuzz/Cargo.toml]", "[fuzz/Cargo.toml]"),
            "`manifest: [Cargo.toml, fuzz/Cargo.toml]`",
        ),
        (
            "`command: check licenses`",
            swap(good, "command: check advisories", "command: check licenses"),
            "`command: check advisories`",
        ),
        (
            "a removed `command:`",
            swap(good, command, ""),
            "`command: check advisories`",
        ),
        (
            "a removed `manifest-path:`",
            swap(good, manifest_path, ""),
            "`manifest-path: ${{ matrix.manifest }}`",
        ),
        (
            "a fixed `manifest-path:`",
            swap(
                good,
                "manifest-path: ${{ matrix.manifest }}",
                "manifest-path: Cargo.toml",
            ),
            "`manifest-path: ${{ matrix.manifest }}`",
        ),
        (
            "`continue-on-error: true` on the job",
            swap(
                good,
                "    timeout-minutes: 10\n",
                "    timeout-minutes: 10\n    continue-on-error: true\n",
            ),
            "`continue-on-error:`",
        ),
        (
            "`continue-on-error: true` on the cargo-deny step",
            swap(
                good,
                &format!("        with:\n{manifest_path}"),
                &format!("        continue-on-error: true\n        with:\n{manifest_path}"),
            ),
            "`continue-on-error:`",
        ),
        (
            "a weekly cron",
            swap(good, "\"30 5 * * *\"", "\"30 5 * * 1\""),
            "`* * *`",
        ),
        (
            "a monthly cron",
            swap(good, "\"30 5 * * *\"", "\"30 5 1 * *\""),
            "`* * *`",
        ),
        (
            "a removed `schedule:`",
            swap(good, "  schedule:\n    - cron: \"30 5 * * *\"\n", ""),
            "`on:` must hold exactly",
        ),
        (
            "a removed `workflow_dispatch:`",
            swap(good, "  workflow_dispatch:\n", ""),
            "`on:` must hold exactly",
        ),
        (
            "a removed cargo-deny step",
            swap(
                good,
                &format!(
                    "      - uses: EmbarkStudios/cargo-deny-action@{DENY_COMMIT} # v2.1.5\n        \
                     with:\n{manifest_path}{command}"
                ),
                "",
            ),
            "one step using `EmbarkStudios/cargo-deny-action`",
        ),
        (
            "a writable top-level token",
            swap(
                good,
                "permissions:\n  contents: read\n",
                "permissions:\n  contents: write\n",
            ),
            "top-level `permissions:`",
        ),
    ]
}

/// Each update without a cooldown of seven days or more is reported once,
/// by its ecosystem and directory.
fn assert_cooldown_controls() {
    let good = dependabot_with([COOLDOWN; 3]);
    assert_eq!(
        dependabot_cooldown_problems(&good),
        Vec::<String>::new(),
        "LIB-QA-032: the designed dependabot.yml has no problem"
    );
    assert!(
        dependabot_updates_actions(&good),
        "LIB-QA-032: the designed dependabot.yml still updates the actions (LIB-QA-020)"
    );
    let longer = "    cooldown:\n      default-days: 14\n      semver-major-days: 30\n";
    assert_eq!(
        dependabot_cooldown_problems(&dependabot_with([longer, COOLDOWN, COOLDOWN])),
        Vec::<String>::new(),
        "LIB-QA-032: a cooldown of more than seven days has no problem"
    );

    let names = [
        "(`cargo`, `/`)",
        "(`cargo`, `/fuzz`)",
        "(`github-actions`, `/`)",
    ];
    let weakened = [
        ("no `cooldown`", ""),
        (
            "`default-days: 3`",
            "    cooldown:\n      default-days: 3\n",
        ),
        (
            "`default-days: 0`",
            "    cooldown:\n      default-days: 0\n",
        ),
        (
            "`default-days: 6`",
            "    cooldown:\n      default-days: 6\n",
        ),
        (
            "`default-days: -7`",
            "    cooldown:\n      default-days: -7\n",
        ),
        (
            "`default-days: 7.5`",
            "    cooldown:\n      default-days: 7.5\n",
        ),
        (
            "a cooldown without `default-days`",
            "    cooldown:\n      semver-major-days: 30\n",
        ),
        (
            "a commented-out `default-days`",
            "    cooldown:\n      # default-days: 7\n",
        ),
        (
            "a commented-out cooldown",
            "    # cooldown:\n    #   default-days: 7\n",
        ),
        ("an empty `cooldown:`", "    cooldown:\n"),
    ];
    for (what, cooldown) in weakened {
        for (at, name) in names.iter().enumerate() {
            let mut cooldowns = [COOLDOWN; 3];
            cooldowns[at] = cooldown;
            let problems = dependabot_cooldown_problems(&dependabot_with(cooldowns));
            assert!(
                problems.len() == 1 && problems[0].contains(name),
                "LIB-QA-032: {what} on the update {name} must be reported once, naming it; \
                 found {problems:#?}"
            );
        }
    }

    // A cooldown on another update only: the two without are reported.
    for (at, name) in names.iter().enumerate() {
        let mut cooldowns = [""; 3];
        cooldowns[at] = COOLDOWN;
        let problems = dependabot_cooldown_problems(&dependabot_with(cooldowns));
        assert!(
            problems.len() == 2 && !problems.iter().any(|problem| problem.contains(name)),
            "LIB-QA-032: a cooldown on {name} only must give one problem for each of the two \
             other updates; found {problems:#?}"
        );
    }

    // A missing update is reported, cooldown or not.
    let fuzz_update = "  - package-ecosystem: cargo\n    directory: /fuzz\n";
    let moved = swap(
        &good,
        fuzz_update,
        "  - package-ecosystem: cargo\n    directory: /xtask\n",
    );
    let problems = dependabot_cooldown_problems(&moved);
    assert!(
        problems.len() == 1 && problems[0].contains("no update for (`cargo`, `/fuzz`)"),
        "LIB-QA-032: a configuration without the update of `/fuzz` must be reported once; \
         found {problems:#?}"
    );
    let problems = dependabot_cooldown_problems("version: 2\nupdates: []\n");
    assert_eq!(
        problems.len(),
        DEPENDABOT_UPDATES.len(),
        "LIB-QA-032: a configuration with no update must report each of the three; found \
         {problems:#?}"
    );
}

// ===========================================================================
// Slice 0113: release and tooling (LIB-QA-033, LIB-QA-034, LIB-SEC-018)
// ===========================================================================

/// `.github/workflows/release.yml` as designed (slice 0113): the baseline of
/// the controls.
const RELEASE_GOLDEN: &str = r###"name: release

# LIB-QA-021 to LIB-QA-023, LIB-QA-033, LIB-QA-034: publish sacm and sacm-cli to crates.io
# by trusted publishing, from a signed release tag on main, and create the GitHub release
# with SBOMs and signed attestations. Steps 5 to 7 of docs/releasing.md. `check` holds no
# secret and no write permission, and says by SHA-256 what it made; `publish` waits for
# the maintainer's approval in the `release` environment, which the trusted publisher on
# crates.io names; `github-release` cannot get a crates.io token, because it is not in
# that environment. Nothing is published, attested or released that `check` did not make.
on:
  push:
    tags: ["v*"]
  # A retry: run it from the tag (`gh workflow run release.yml --ref vX.Y.Z`).
  workflow_dispatch:

permissions:
  contents: read

# No job restores or saves a cache (cache poisoning).
cache-mode: none

env:
  # LIB-QA-034: the toolchain that packages and publishes, as an exact version, so that
  # `check` and `publish` package the same bytes. It overrides rust-toolchain.toml.
  RUSTUP_TOOLCHAIN: "1.101.0"

concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false

jobs:
  check:
    name: release checks
    runs-on: ubuntu-latest
    timeout-minutes: 30
    permissions:
      contents: read
      checks: read # the tagged commit's check runs (LIB-QA-042)
      actions: read # and the workflow runs they belong to (LIB-QA-046)
    outputs:
      version: ${{ steps.tag.outputs.version }}
      commit: ${{ steps.tag.outputs.commit }}
      sacm_sha256: ${{ steps.files.outputs.sacm_sha256 }}
      sacm_cli_sha256: ${{ steps.files.outputs.sacm_cli_sha256 }}
      files_sha256: ${{ steps.files.outputs.files_sha256 }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install the pinned toolchain (LIB-QA-048)
        run: rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update
      - id: tag
        name: The tag is a signed release tag on main (LIB-QA-022)
        env:
          GH_TOKEN: ${{ github.token }}
          REPO: ${{ github.repository }}
          REF_TYPE: ${{ github.ref_type }}
          TAG: ${{ github.ref_name }}
        run: |
          set -euo pipefail
          fail() { echo "::error::$1"; exit 1; }
          [ "$REF_TYPE" = tag ] || fail "run release.yml from a release tag, not from the $REF_TYPE $TAG"
          version=$(cargo metadata --no-deps --format-version 1 --locked | jq -r '.packages[] | select(.name == "sacm") | .version')
          [ "$TAG" = "v$version" ] || fail "the tag $TAG is not v$version, the workspace version"
          ref=$(gh api "repos/$REPO/git/ref/tags/$TAG")
          [ "$(jq -r .object.type <<< "$ref")" = tag ] || fail "$TAG is a lightweight tag; a release tag is annotated and signed (git tag -s)"
          tag=$(gh api "repos/$REPO/git/tags/$(jq -r .object.sha <<< "$ref")")
          [ "$(jq -r .verification.verified <<< "$tag")" = true ] || fail "$TAG is not signed with a key GitHub verifies (reason: $(jq -r .verification.reason <<< "$tag"))"
          commit=$(jq -r .object.sha <<< "$tag")
          head=$(git rev-parse HEAD)
          [ "$(jq -r .object.type <<< "$tag")" = commit ] && [ "$commit" = "$head" ] || fail "$TAG points at $commit, not at the checked-out commit $head"
          status=$(gh api "repos/$REPO/compare/main...$commit" --jq .status)
          case "$status" in identical | behind) ;; *) fail "$TAG is not on main (compare status: $status)" ;; esac
          echo "version=$version" >> "$GITHUB_OUTPUT"
          echo "commit=$commit" >> "$GITHUB_OUTPUT"
      # The token cannot read branch protection, so the list is kept here; it is main's
      # required checks, as GOVERNANCE.md names them. Only the runs of GitHub Actions (app
      # 15368), the app branch protection binds, count, and only those of a push to main:
      # a pull request's CI tested what it proposed, not what main holds. Every such run of
      # a check counts, so a failed one stops the release. Only MSRV, which a docs-only
      # change skips, and fuzz (smoke), which runs only on pull requests, may be skipped.
      - name: Each required check passed on the tagged commit (LIB-QA-042, LIB-QA-046)
        env:
          GH_TOKEN: ${{ github.token }}
          REPO: ${{ github.repository }}
          COMMIT: ${{ steps.tag.outputs.commit }}
          REQUIRED_CHECKS: |
            rustfmt
            clippy
            test (ubuntu-latest)
            test (windows-latest)
            test (macos-latest)
            MSRV
            rustdoc
            functionality matrix
            cargo-deny
            agent hook tests
            SACM XML Schema
            semver checks
            Analyze (actions)
            Analyze (python)
            Analyze (rust)
            zizmor
            fuzz (smoke)
        run: |
          set -euo pipefail
          suites=$(gh api --paginate "repos/$REPO/actions/runs?head_sha=$COMMIT&event=push&branch=main&per_page=100" --jq '.workflow_runs[].check_suite_id')
          runs=$(gh api --paginate "repos/$REPO/commits/$COMMIT/check-runs?per_page=100" --jq '.check_runs[] | select(.app.id == 15368) | [.check_suite.id, .name, .status, .conclusion // "none"] | @tsv')
          runs=$(awk -F '\t' 'NR == FNR { pushed[$1]; next } $1 in pushed' <(echo "$suites") <(echo "$runs"))
          failed=0
          while IFS= read -r name; do
            [ -n "$name" ] || continue
            found=$(awk -F '\t' -v n="$name" '$2 == n { print $3 "/" $4 }' <<< "$runs" | sort -u)
            if [ -z "$found" ]; then
              echo "::error::the required check \"$name\" has no check run on $COMMIT from a push to main"
              failed=1
              continue
            fi
            while IFS= read -r state; do
              case "$name: $state" in
                *": completed/success" | "MSRV: completed/skipped" | "fuzz (smoke): completed/skipped") ;;
                *) echo "::error::the required check \"$name\" is $state on $COMMIT, not completed/success"; failed=1 ;;
              esac
            done <<< "$found"
          done <<< "$REQUIRED_CHECKS"
          [ "$failed" = 0 ]
      - name: Package and build each crate from its packaged sources (LIB-QA-005)
        run: cargo publish --dry-run --workspace --locked
      - name: The release notes, the CHANGELOG's section of this version (LIB-QA-023)
        env:
          VERSION: ${{ steps.tag.outputs.version }}
        run: |
          set -euo pipefail
          mkdir -p target/release-files
          awk -v head="## [$VERSION] - " 'index($0, head) == 1 { on = 1; next } on && /^## \[/ { exit } on' CHANGELOG.md > target/release-files/notes.md
          grep -q '[^[:space:]]' target/release-files/notes.md || { echo "::error::CHANGELOG.md has no ## [$VERSION] section with notes"; exit 1; }
      - uses: taiki-e/install-action@8ec25d6ca4de8cb6c8261af8377a9b9bab4fa112 # v2.91.5
        with:
          tool: cargo-cyclonedx@0.5.10
      - name: A CycloneDX SBOM of each crate (LIB-QA-023)
        env:
          VERSION: ${{ steps.tag.outputs.version }}
        run: |
          set -euo pipefail
          cargo cyclonedx --format json --spec-version 1.5 --all-features --target all
          mv crates/sacm/sacm.cdx.json "target/release-files/sacm-$VERSION.cdx.json"
          mv crates/sacm-cli/sacm-cli.cdx.json "target/release-files/sacm-cli-$VERSION.cdx.json"
      # osv-scanner exits 1 when it finds a vulnerability, 128 when an SBOM lists no
      # package, 129 when its query fails, 130 on a bad config and 127 on another error:
      # each fails the step. One run per SBOM, so that an
      # empty SBOM fails on its own. An advisory is ignored only as deny.toml ignores it.
      - name: Scan each SBOM for known vulnerabilities (LIB-QA-036)
        env:
          VERSION: ${{ steps.tag.outputs.version }}
        run: |
          set -euo pipefail
          scanner="$RUNNER_TEMP/osv-scanner"
          curl --proto '=https' --tlsv1.2 -sSfL -o "$scanner" https://github.com/google/osv-scanner/releases/download/v2.7.1/osv-scanner_linux_amd64
          echo "fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8  $scanner" | sha256sum --check --strict
          chmod +x "$scanner"
          "$scanner" scan source --lockfile "target/release-files/sacm-$VERSION.cdx.json"
          "$scanner" scan source --lockfile "target/release-files/sacm-cli-$VERSION.cdx.json"
      - id: files
        name: What this job made, by SHA-256 (LIB-QA-033)
        env:
          VERSION: ${{ steps.tag.outputs.version }}
        run: |
          set -euo pipefail
          cargo package -p sacm -p sacm-cli --locked --no-verify
          digest() { sha256sum "$1" | cut -d ' ' -f 1; }
          sacm=$(digest "target/package/sacm-$VERSION.crate")
          sacm_cli=$(digest "target/package/sacm-cli-$VERSION.crate")
          cd target/release-files
          sha256sum notes.md "sacm-$VERSION.cdx.json" "sacm-cli-$VERSION.cdx.json" > SHA256SUMS
          files=$(digest SHA256SUMS)
          { echo "sacm_sha256=$sacm"; echo "sacm_cli_sha256=$sacm_cli"; echo "files_sha256=$files"; } >> "$GITHUB_OUTPUT"
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: release-files
          path: target/release-files
          if-no-files-found: error
          retention-days: 7

  publish:
    name: publish to crates.io
    needs: check
    runs-on: ubuntu-latest
    timeout-minutes: 20
    # The trusted publisher on crates.io names this environment; it waits for approval.
    environment: release
    permissions:
      contents: read
      id-token: write # exchanged for a 30-minute crates.io token
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          ref: ${{ needs.check.outputs.commit }}
          persist-credentials: false
      - name: Install the pinned toolchain (LIB-QA-048)
        run: rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update
      - uses: rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6
        id: auth
      # A version already on crates.io is skipped only if it is, byte for byte, what
      # `check` packaged, so re-running the job finishes a half-done release and nothing
      # else. Before an upload, this job's own packaging must equal `check`'s too.
      # Both names start with "sacm", so both are under sa/cm/ in the sparse index.
      - name: Publish sacm, then sacm-cli (LIB-QA-021, LIB-QA-033)
        env:
          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}
          VERSION: ${{ needs.check.outputs.version }}
          SACM_SHA256: ${{ needs.check.outputs.sacm_sha256 }}
          SACM_CLI_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}
        run: |
          set -euo pipefail
          fail() { echo "::error::$1"; exit 1; }
          for crate in sacm sacm-cli; do
            case "$crate" in sacm) made=$SACM_SHA256 ;; *) made=$SACM_CLI_SHA256 ;; esac
            [ "${#made}" = 64 ] || fail "the release checks job gave no SHA-256 for $crate"
            there=$(curl -sSf "https://index.crates.io/sa/cm/$crate" | jq -r --arg v "$VERSION" 'select(.vers == $v) | .cksum') || fail "the crates.io index of $crate cannot be read: nothing is published"
            if [ -z "$there" ]; then
              cargo package -p "$crate" --locked --no-verify
              here=$(sha256sum "target/package/$crate-$VERSION.crate" | cut -d ' ' -f 1)
              [ "$here" = "$made" ] || fail "this job packages $crate $VERSION as $here, the release checks job as $made: not published"
              cargo publish -p "$crate" --locked --no-verify
            elif [ "$there" = "$made" ]; then
              echo "$crate $VERSION is already on crates.io, as this workflow packages it: not published again"
            else
              fail "$crate $VERSION is on crates.io with SHA-256 $there, but this workflow packages $made: it was not published from this commit"
            fi
          done

  github-release:
    name: GitHub release
    needs: [check, publish]
    runs-on: ubuntu-latest
    timeout-minutes: 15
    permissions:
      contents: write # create the release and upload its assets
      id-token: write # sign the attestations with Sigstore
      attestations: write # store the attestations
      artifact-metadata: write # listed as required by actions/attest v4
    steps:
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: release-files
          path: release-files
      - name: Every file is what `release checks` made (LIB-QA-023, LIB-QA-033)
        env:
          VERSION: ${{ needs.check.outputs.version }}
          SACM_SHA256: ${{ needs.check.outputs.sacm_sha256 }}
          SACM_CLI_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}
          FILES_SHA256: ${{ needs.check.outputs.files_sha256 }}
        run: |
          set -euo pipefail
          echo "$FILES_SHA256  release-files/SHA256SUMS" | sha256sum --check --strict
          (cd release-files && sha256sum --check --strict SHA256SUMS)
          mkdir -p assets
          for crate in sacm sacm-cli; do
            case "$crate" in sacm) made=$SACM_SHA256 ;; *) made=$SACM_CLI_SHA256 ;; esac
            file="assets/$crate-$VERSION.crate"
            curl -sSfL --retry 5 --retry-all-errors -o "$file" "https://static.crates.io/crates/$crate/$crate-$VERSION.crate"
            sum=$(curl -sSf --retry 5 --retry-all-errors "https://index.crates.io/sa/cm/$crate" | jq -r --arg v "$VERSION" 'select(.vers == $v) | .cksum')
            echo "$sum  $file" | sha256sum --check --strict
            echo "$made  $file" | sha256sum --check --strict
          done
      - id: attest
        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2
        with:
          subject-path: assets/*.crate
      - name: Attest the sacm SBOM to its crate (LIB-QA-034)
        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2
        with:
          subject-path: assets/sacm-${{ needs.check.outputs.version }}.crate
          sbom-path: release-files/sacm-${{ needs.check.outputs.version }}.cdx.json
      - name: Attest the sacm-cli SBOM to its crate (LIB-QA-034)
        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2
        with:
          subject-path: assets/sacm-cli-${{ needs.check.outputs.version }}.crate
          sbom-path: release-files/sacm-cli-${{ needs.check.outputs.version }}.cdx.json
      # A draft first, so an immutable release is published only with every asset.
      - name: Create the release with its notes and assets (LIB-QA-023)
        env:
          GH_TOKEN: ${{ github.token }}
          GH_REPO: ${{ github.repository }}
          VERSION: ${{ needs.check.outputs.version }}
          BUNDLE: ${{ steps.attest.outputs.bundle-path }}
        run: |
          set -euo pipefail
          cp "$BUNDLE" "assets/sacm-$VERSION.sigstore.json"
          mv "release-files/sacm-$VERSION.cdx.json" "release-files/sacm-cli-$VERSION.cdx.json" assets/
          gh release create "v$VERSION" --verify-tag --draft --title "sacm $VERSION" --notes-file release-files/notes.md assets/*
          gh release edit "v$VERSION" --draft=false
"###;

/// The real `release.yml` is [`RELEASE_GOLDEN`], line for line, so that the
/// controls of `row`, which weaken the golden text, weaken the real file.
fn assert_release_is_the_golden(row: &str) {
    let release = read_for(row, RELEASE, "the controls weaken its text").replace("\r\n", "\n");
    let differing = release
        .lines()
        .zip(RELEASE_GOLDEN.lines())
        .position(|(real, golden)| real != golden)
        .map(|index| {
            (
                index + 1,
                release.lines().nth(index),
                RELEASE_GOLDEN.lines().nth(index),
            )
        });
    assert_eq!(
        differing, None,
        "{row}: {RELEASE} must be the golden text of this file; the first differing line, as \
         (line number, real, golden)"
    );
    assert_eq!(
        (release.lines().count(), release.ends_with('\n')),
        (RELEASE_GOLDEN.lines().count(), true),
        "{row}: {RELEASE} must have the golden text's lines, no more and no fewer, and end \
         with a newline"
    );
}

/// `text` with its one `block` moved to just before its one `before`.
fn move_block(text: &str, block: &str, before: &str) -> String {
    swap(&swap(text, block, ""), before, &format!("{block}{before}"))
}

/// What `text`, the file `file`, lacks of `names`: a name followed by a
/// letter or a digit is another name.
fn lacking(file: &str, text: &str, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !names_id(text, name))
        .map(|name| format!("{file} does not hold `{name}`"))
        .collect()
}

/// The problems of the script `run`: each of `lines` must be in a line of
/// it, and those lines in the given order. A missing line is reported by
/// itself; the order is judged on the lines that are there.
fn ordered_line_problems(what: &str, run: &str, lines: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut found = Vec::new();
    for needle in lines {
        match run.lines().position(|line| line.contains(needle)) {
            Some(index) => found.push(index),
            None => problems.push(format!("{what} lacks `{needle}`")),
        }
    }
    require(
        &mut problems,
        found.windows(2).all(|pair| pair[0] < pair[1]),
        format!("{what} must hold, in this order: {lines:#?}"),
    );
    problems
}

/// The indexes of the steps of `steps` that `matches`.
fn step_indexes(steps: &[Vec<&str>], matches: impl Fn(&[&str]) -> bool) -> Vec<usize> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, step)| matches(step))
        .map(|(index, _)| index)
        .collect()
}

/// The steps of `github-release` whose script compares a file with a SHA-256.
fn comparing_steps(steps: &[Vec<&str>]) -> Vec<usize> {
    step_indexes(steps, |step| step_run(step).contains("sha256sum --check"))
}

/// `${{ needs.check.outputs.<name> }}`.
fn check_output(name: &str) -> String {
    format!("${{{{ needs.check.outputs.{name} }}}}")
}

// ---------------------------------------------------------------------------
// LIB-QA-033: only what `release checks` packaged
// ---------------------------------------------------------------------------

/// The digests `check` gives as job outputs.
const DIGEST_OUTPUTS: [&str; 3] = ["sacm_sha256", "sacm_cli_sha256", "files_sha256"];

/// How `check` packages both crates.
const CHECK_PACKAGING: &str = "cargo package -p sacm -p sacm-cli --locked --no-verify";

/// How `check` lists the release notes and the two SBOMs.
const FILES_LISTING: &str =
    r#"sha256sum notes.md "sacm-$VERSION.cdx.json" "sacm-cli-$VERSION.cdx.json" > SHA256SUMS"#;

/// The end of a line that writes job outputs.
const TO_GITHUB_OUTPUT: &str = r#">> "$GITHUB_OUTPUT""#;

/// The eight lines of the publish step, in order: a version on crates.io is
/// skipped only with `check`'s digest, and a crate is uploaded only when this
/// job packages it as `check` did.
const PUBLISH_LINES: [&str; 8] = [
    "for crate in sacm sacm-cli; do",
    r#"there=$(curl -sSf "https://index.crates.io/sa/cm/$crate""#,
    r#"if [ -z "$there" ]; then"#,
    r#"cargo package -p "$crate" --locked --no-verify"#,
    r#"[ "$here" = "$made" ] || fail"#,
    r#"cargo publish -p "$crate" --locked --no-verify"#,
    r#"elif [ "$there" = "$made" ]; then"#,
    r#"fail "$crate $VERSION is on crates.io with SHA-256"#,
];

/// The four comparisons of `github-release`, in order: the listing against
/// `check`'s output, the three files against the listing, and each `.crate`
/// against the index and against `check`'s digest.
const COMPARISONS: [&str; 4] = [
    r#"echo "$FILES_SHA256  release-files/SHA256SUMS" | sha256sum --check --strict"#,
    "sha256sum --check --strict SHA256SUMS",
    r#"echo "$sum  $file" | sha256sum --check --strict"#,
    r#"echo "$made  $file" | sha256sum --check --strict"#,
];

/// The problems of `release.yml` against LIB-QA-033: what `check` gives by
/// SHA-256, and what `publish` and `github-release` compare with it.
fn release_digest_problems(release: &str) -> Vec<String> {
    let jobs = workflow_jobs(release);
    let mut problems = packaging_step_problems(job(&jobs, "check"));
    problems.extend(publish_digest_problems(job(&jobs, "publish")));
    problems.extend(comparison_problems(job(&jobs, "github-release")));
    problems
}

/// The problems of the `check` job's `files` step and of the job's outputs.
fn packaging_step_problems(check: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let steps = job_steps(check);
    let files = step_index(&steps, |step| {
        step_value(step, "id").as_deref() == Some("files")
    });
    match files {
        None => problems.push("`check` needs a step `id: files`".to_owned()),
        Some(files) => {
            let run = step_run(&steps[files]);
            let lines: Vec<&str> = run.lines().collect();
            for line in [CHECK_PACKAGING, FILES_LISTING] {
                require(
                    &mut problems,
                    lines.contains(&line),
                    format!("the `files` step does not run `{line}`"),
                );
            }
            for name in DIGEST_OUTPUTS {
                let echo = format!("echo \"{name}=");
                require(
                    &mut problems,
                    lines
                        .iter()
                        .any(|line| line.contains(&echo) && line.ends_with(TO_GITHUB_OUTPUT)),
                    format!("the `files` step does not write `{name}=` to `$GITHUB_OUTPUT`"),
                );
            }
            let upload = step_index(&steps, |step| {
                step_action(step) == "actions/upload-artifact"
            });
            require(
                &mut problems,
                upload.is_some_and(|upload| files < upload),
                "the `files` step must come before `actions/upload-artifact`, so that \
                 `SHA256SUMS` is in the artifact",
            );
        }
    }
    let outputs = section(check, "outputs")
        .map(|(_, body)| entries(&body))
        .unwrap_or_default();
    for name in DIGEST_OUTPUTS {
        let output = format!("{name}: ${{{{ steps.files.outputs.{name} }}}}");
        require(
            &mut problems,
            outputs.contains(&output),
            format!("`check.outputs` lacks `{output}`"),
        );
    }
    problems
}

/// The problems of the publish step: `check`'s digests and the eight lines.
fn publish_digest_problems(publish: &[&str]) -> Vec<String> {
    let steps = job_steps(publish);
    let Some(index) = step_index(&steps, |step| {
        step_nested(step, "env", "CARGO_REGISTRY_TOKEN").is_some()
    }) else {
        return vec!["`publish` has no step with `CARGO_REGISTRY_TOKEN`".to_owned()];
    };
    let mut problems = Vec::new();
    for (name, output) in [
        ("SACM_SHA256", "sacm_sha256"),
        ("SACM_CLI_SHA256", "sacm_cli_sha256"),
    ] {
        let value = check_output(output);
        require(
            &mut problems,
            step_nested(&steps[index], "env", name).as_deref() == Some(value.as_str()),
            format!("the publish step must take `{name}: {value}`"),
        );
    }
    problems.extend(ordered_line_problems(
        "the publish step",
        &step_run(&steps[index]),
        &PUBLISH_LINES,
    ));
    problems
}

/// The problems of `github-release`'s comparisons: the artifact first, then
/// one step with the four comparisons, before anything is attested.
fn comparison_problems(github_release: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let steps = job_steps(github_release);
    require(
        &mut problems,
        steps.first().is_some_and(|step| {
            step_action(step) == "actions/download-artifact"
                && step_nested(step, "with", "name").as_deref() == Some("release-files")
                && step_nested(step, "with", "path").as_deref() == Some("release-files")
        }),
        "the first step of `github-release` must download the artifact `release-files` to \
         `path: release-files`",
    );
    let comparing = comparing_steps(&steps);
    let [index] = comparing.as_slice() else {
        problems.push(format!(
            "`github-release` must compare the files in one step; {} steps run \
             `sha256sum --check`",
            comparing.len()
        ));
        return problems;
    };
    for (name, output) in [
        ("SACM_SHA256", "sacm_sha256"),
        ("SACM_CLI_SHA256", "sacm_cli_sha256"),
        ("FILES_SHA256", "files_sha256"),
    ] {
        let value = check_output(output);
        require(
            &mut problems,
            step_nested(&steps[*index], "env", name).as_deref() == Some(value.as_str()),
            format!("the comparing step must take `{name}: {value}`"),
        );
    }
    problems.extend(ordered_line_problems(
        "the comparing step",
        &step_run(&steps[*index]),
        &COMPARISONS,
    ));
    require(
        &mut problems,
        step_indexes(&steps, |step| step_action(step) == "actions/attest")
            .iter()
            .all(|attest| index < attest),
        "every `actions/attest` step must come after the comparing step",
    );
    problems
}

#[test]
fn lib_qa_033_the_release_compares_every_file_with_what_the_check_job_made() {
    let release = read_for(
        "LIB-QA-033",
        RELEASE,
        "it publishes, attests and releases only what `release checks` packaged",
    );
    let mut problems = release_digest_problems(&release);
    for doc in [RELEASING, THREAT_MODEL] {
        let text = read_for("LIB-QA-033", doc, "it names the control");
        problems.extend(lacking(doc, &text, &["LIB-QA-033"]));
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-033: {RELEASE}'s `check` must package both crates and give the SHA-256 of each \
         `.crate` and of `SHA256SUMS`; `publish` must skip a version on crates.io only with \
         that SHA-256 and upload only what it packages the same; `github-release` must \
         compare the artifact and each `.crate` with them before it attests. {RELEASING} and \
         {THREAT_MODEL} name the row. Found: {problems:#?}"
    );
}

/// One step of the designed `release.yml`: its lines, as they are in
/// [`RELEASE_GOLDEN`].
const DOWNLOAD_STEP: &str = "      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2\n        with:\n          name: release-files\n          path: release-files\n";
const PROVENANCE_STEP: &str = "      - id: attest\n        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2\n        with:\n          subject-path: assets/*.crate\n";
const SACM_SBOM_STEP: &str = "      - name: Attest the sacm SBOM to its crate (LIB-QA-034)\n        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2\n        with:\n          subject-path: assets/sacm-${{ needs.check.outputs.version }}.crate\n          sbom-path: release-files/sacm-${{ needs.check.outputs.version }}.cdx.json\n";
const SACM_CLI_SBOM_STEP: &str = "      - name: Attest the sacm-cli SBOM to its crate (LIB-QA-034)\n        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2\n        with:\n          subject-path: assets/sacm-cli-${{ needs.check.outputs.version }}.crate\n          sbom-path: release-files/sacm-cli-${{ needs.check.outputs.version }}.cdx.json\n";
const UPLOAD_STEP: &str = "      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2\n        with:\n          name: release-files\n          path: target/release-files\n          if-no-files-found: error\n          retention-days: 7\n";

/// The first line of the designed comparing step.
const COMPARING_STEP_HEAD: &str =
    "      - name: Every file is what `release checks` made (LIB-QA-023, LIB-QA-033)\n";

/// The weakened forms of the `check` job (LIB-QA-033): `(what, text, marker)`.
fn packaging_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "a removed `cargo package` in `check`",
            swap(good, &format!("          {CHECK_PACKAGING}\n"), ""),
            "the `files` step does not run `cargo package",
        ),
        (
            "a listing without one SBOM",
            swap(
                good,
                r#" "sacm-cli-$VERSION.cdx.json" > SHA256SUMS"#,
                " > SHA256SUMS",
            ),
            "the `files` step does not run `sha256sum notes.md",
        ),
        (
            "a removed output of `check`",
            swap(
                good,
                "      sacm_cli_sha256: ${{ steps.files.outputs.sacm_cli_sha256 }}\n",
                "",
            ),
            "`check.outputs` lacks `sacm_cli_sha256:",
        ),
        (
            "an output of `check` taken from another step",
            swap(
                good,
                "files_sha256: ${{ steps.files.outputs.files_sha256 }}",
                "files_sha256: ${{ steps.tag.outputs.files_sha256 }}",
            ),
            "`check.outputs` lacks `files_sha256:",
        ),
        (
            "a digest not written to `$GITHUB_OUTPUT`",
            swap(good, r#" echo "sacm_sha256=$sacm";"#, ""),
            "does not write `sacm_sha256=`",
        ),
        (
            "the listing's digest not written to `$GITHUB_OUTPUT`",
            swap(good, r#" echo "files_sha256=$files";"#, ""),
            "does not write `files_sha256=`",
        ),
        (
            "the `files` step without its id",
            swap(good, "      - id: files\n        name:", "      - name:"),
            "`check` needs a step `id: files`",
        ),
        (
            "the artifact uploaded before the listing is written",
            move_block(good, UPLOAD_STEP, "      - id: files\n"),
            "must come before `actions/upload-artifact`",
        ),
    ]
}

/// The weakened forms of the publish step (LIB-QA-033).
fn publish_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let compare = r#"              [ "$here" = "$made" ] || fail"#;
    let upload = "              cargo publish -p \"$crate\" --locked --no-verify\n";
    vec![
        (
            "the `elif` branch replaced by an unconditional skip",
            swap(good, r#"elif [ "$there" = "$made" ]; then"#, "else"),
            r#"the publish step lacks `elif [ "$there" = "$made" ]; then`"#,
        ),
        (
            "an `elif` that is always true",
            swap(
                good,
                r#"elif [ "$there" = "$made" ]; then"#,
                "elif true; then",
            ),
            r#"the publish step lacks `elif [ "$there" = "$made" ]; then`"#,
        ),
        (
            "an upload without the comparison of this job's packaging",
            swap(good, compare, "              true || fail"),
            r#"the publish step lacks `[ "$here" = "$made" ] || fail`"#,
        ),
        (
            "an upload before the comparison of this job's packaging",
            move_block(good, upload, compare),
            "the publish step must hold, in this order",
        ),
        (
            "an upload of a package this job did not make",
            swap(
                good,
                "              cargo package -p \"$crate\" --locked --no-verify\n",
                "",
            ),
            r#"the publish step lacks `cargo package -p "$crate" --locked --no-verify`"#,
        ),
        (
            "a version on crates.io with other bytes that is not refused",
            swap(
                good,
                r#"fail "$crate $VERSION is on crates.io with SHA-256"#,
                r#"echo "$crate $VERSION is on crates.io with SHA-256"#,
            ),
            "the publish step lacks `fail \"$crate $VERSION is on crates.io with SHA-256`",
        ),
        (
            "the publish step without `check`'s digest of sacm-cli",
            swap(
                good,
                "          SACM_CLI_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}\n        run:",
                "        run:",
            ),
            "the publish step must take `SACM_CLI_SHA256:",
        ),
        (
            "the publish step with sacm-cli's digest for sacm",
            swap(
                good,
                "          SACM_SHA256: ${{ needs.check.outputs.sacm_sha256 }}\n          SACM_CLI_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}\n        run:",
                "          SACM_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}\n          SACM_CLI_SHA256: ${{ needs.check.outputs.sacm_cli_sha256 }}\n        run:",
            ),
            "the publish step must take `SACM_SHA256:",
        ),
    ]
}

/// The weakened forms of `github-release`'s comparisons (LIB-QA-033).
fn comparison_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let mut mutations: Vec<(&'static str, String, &'static str)> = vec![
        (
            "the listing not compared with `check`'s output",
            swap(good, &format!("          {}\n", COMPARISONS[0]), ""),
            "the comparing step lacks `echo \"$FILES_SHA256",
        ),
        (
            "the three files not compared with the listing",
            swap(
                good,
                "          (cd release-files && sha256sum --check --strict SHA256SUMS)\n",
                "",
            ),
            "the comparing step lacks `sha256sum --check --strict SHA256SUMS`",
        ),
        (
            "a `.crate` not compared with the index",
            swap(good, &format!("            {}\n", COMPARISONS[2]), ""),
            "the comparing step lacks `echo \"$sum",
        ),
        (
            "a `.crate` not compared with `check`'s digest",
            swap(good, &format!("            {}\n", COMPARISONS[3]), ""),
            "the comparing step lacks `echo \"$made",
        ),
        (
            "the download step moved after the first attest step",
            swap(
                &swap(good, DOWNLOAD_STEP, ""),
                PROVENANCE_STEP,
                &format!("{PROVENANCE_STEP}{DOWNLOAD_STEP}"),
            ),
            "the first step of `github-release` must download",
        ),
        (
            "the artifact downloaded to another directory",
            swap(
                good,
                "          path: release-files\n",
                "          path: files\n",
            ),
            "the first step of `github-release` must download",
        ),
        (
            "the provenance attested before the comparisons",
            move_block(good, PROVENANCE_STEP, COMPARING_STEP_HEAD),
            "every `actions/attest` step must come after",
        ),
        (
            "an SBOM attested before the comparisons",
            move_block(good, SACM_CLI_SBOM_STEP, COMPARING_STEP_HEAD),
            "every `actions/attest` step must come after",
        ),
        (
            "the comparing step without `check`'s digest of the listing",
            swap(
                good,
                "          FILES_SHA256: ${{ needs.check.outputs.files_sha256 }}\n",
                "",
            ),
            "the comparing step must take `FILES_SHA256:",
        ),
        (
            "no comparing step",
            good.replace("sha256sum --check --strict", "sha256sum --tag"),
            "must compare the files in one step; 0 steps",
        ),
    ];
    let second = format!(
        "      - name: The crates again\n        run: echo \"$sum  $file\" | sha256sum --check\n\
         {PROVENANCE_STEP}"
    );
    mutations.push((
        "the comparisons spread over two steps",
        swap(good, PROVENANCE_STEP, &second),
        "must compare the files in one step; 2 steps",
    ));
    mutations
}

#[test]
fn lib_qa_033_the_check_reports_each_skipped_comparison() {
    let good = RELEASE_GOLDEN;
    assert_eq!(
        release_digest_problems(good),
        Vec::<String>::new(),
        "LIB-QA-033: the designed release.yml has no problem"
    );
    assert_designed_workflow_is_clean("LIB-QA-033", "release.yml", good);
    assert_release_is_the_golden("LIB-QA-033");

    let mut mutations = packaging_mutations(good);
    mutations.extend(publish_mutations(good));
    mutations.extend(comparison_mutations(good));
    assert_each_reported("LIB-QA-033", release_digest_problems, good, &mutations);

    // The three digests written to a file that is not `$GITHUB_OUTPUT`.
    let elsewhere = swap(
        good,
        r#"echo "files_sha256=$files"; } >> "$GITHUB_OUTPUT""#,
        r#"echo "files_sha256=$files"; } >> digests.txt"#,
    );
    let problems = release_digest_problems(&elsewhere);
    assert!(
        problems.len() == DIGEST_OUTPUTS.len()
            && problems
                .iter()
                .all(|problem| problem.contains("to `$GITHUB_OUTPUT`")),
        "LIB-QA-033: digests written to another file must be reported once each; found \
         {problems:#?}"
    );

    // The row's name in the two pages.
    let page = "The release compares each file with `release checks` (LIB-QA-033).\n";
    assert_eq!(
        lacking(RELEASING, page, &["LIB-QA-033"]),
        Vec::<String>::new(),
        "LIB-QA-033: a page that names the row has no problem"
    );
    for (what, text) in [
        ("another row", swap(page, "LIB-QA-033", "LIB-QA-023")),
        ("a longer id", swap(page, "LIB-QA-033", "LIB-QA-0330")),
    ] {
        let problems = lacking(RELEASING, &text, &["LIB-QA-033"]);
        assert!(
            problems.len() == 1 && problems[0].contains("does not hold `LIB-QA-033`"),
            "LIB-QA-033: a page with {what} must be reported once; found {problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-034: one pinned toolchain, and each SBOM attested to its crate
// ---------------------------------------------------------------------------

/// How `check` and `publish` install the toolchain: with the runner's
/// `rustup`, at the pinned version (LIB-QA-048).
const TOOLCHAIN_INSTALL: &str =
    r#"rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update"#;

/// How a user asks `gh attestation verify` for an SBOM attestation.
const SBOM_PREDICATE: &str = "--predicate-type https://cyclonedx.org/bom";

/// The problems of `release.yml`'s toolchain: the top-level
/// `RUSTUP_TOOLCHAIN`, an exact version, is the one `check` and `publish`
/// install, and nothing names another.
fn release_toolchain_problems(release: &str) -> Vec<String> {
    let top: Vec<&str> = release.lines().collect();
    let mut problems = Vec::new();
    let pinned = section(&top, "env")
        .and_then(|(_, body)| section(&body, "RUSTUP_TOOLCHAIN"))
        .map(|(value, _)| value);
    match pinned {
        None => problems.push("no top-level `env:` with `RUSTUP_TOOLCHAIN`".to_owned()),
        Some(value) => require(
            &mut problems,
            value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .is_some_and(is_exact_version),
            format!(
                "the top-level `RUSTUP_TOOLCHAIN` must be an exact version in quotes, \
                 `\"X.Y.Z\"`, not `{value}`"
            ),
        ),
    }
    let jobs = workflow_jobs(release);
    for name in ["check", "publish"] {
        let steps = job_steps(job(&jobs, name));
        let installs = step_indexes(&steps, |step| step_run(step) == TOOLCHAIN_INSTALL);
        let cargo = step_index(&steps, |step| step_run(step).contains("cargo "));
        require(
            &mut problems,
            matches!(installs.as_slice(), [install] if cargo.is_none_or(|cargo| *install < cargo)),
            format!(
                "`{name}` must install the toolchain in one step, `run: {TOOLCHAIN_INSTALL}`, \
                 before it runs cargo; found it at {installs:?}, cargo at {cargo:?}"
            ),
        );
    }
    for (name, body) in &jobs {
        require(
            &mut problems,
            !body
                .iter()
                .any(|line| without_comment(step_line(line)).starts_with("RUSTUP_TOOLCHAIN:")),
            format!("`{name}` sets `RUSTUP_TOOLCHAIN:`; only the top-level `env:` may"),
        );
        let runs = job_runs(body);
        for needle in ["cargo +", "rustup default", "RUSTUP_TOOLCHAIN="] {
            require(
                &mut problems,
                !runs.contains(needle),
                format!("a script of `{name}` holds `{needle}`: it names another toolchain"),
            );
        }
    }
    problems
}

/// The problems of `github-release`'s SBOM attestations: one `actions/attest`
/// step for each crate, with its SBOM and its `.crate`, at the provenance
/// step's commit, after the comparisons and before the release is created.
fn sbom_attestation_problems(release: &str) -> Vec<String> {
    let jobs = workflow_jobs(release);
    let steps = job_steps(job(&jobs, "github-release"));
    let mut problems = Vec::new();
    let compared = comparing_steps(&steps).last().copied();
    let created = step_index(&steps, |step| step_run(step).contains("gh release create"));
    let provenance = step_index(&steps, |step| {
        step_action(step) == "actions/attest" && step_nested(step, "with", "sbom-path").is_none()
    });
    require(
        &mut problems,
        compared.is_some(),
        "`github-release` has no step that runs `sha256sum --check` (LIB-QA-033)",
    );
    require(
        &mut problems,
        created.is_some(),
        "`github-release` has no step that runs `gh release create`",
    );
    require(
        &mut problems,
        provenance.is_some(),
        "`github-release` has no provenance step: `actions/attest` without `sbom-path`",
    );
    let commit = provenance.and_then(|index| step_commit(&steps[index]));
    for name in ["sacm", "sacm-cli"] {
        let subject = format!("assets/{name}-{}.crate", check_output("version"));
        let sbom = format!("release-files/{name}-{}.cdx.json", check_output("version"));
        let attesting = step_indexes(&steps, |step| {
            step_action(step) == "actions/attest"
                && step_nested(step, "with", "sbom-path").as_deref() == Some(sbom.as_str())
        });
        let [index] = attesting.as_slice() else {
            problems.push(format!(
                "`github-release` must attest `sbom-path: {sbom}` in one `actions/attest` \
                 step; found {}",
                attesting.len()
            ));
            continue;
        };
        let step = &steps[*index];
        require(
            &mut problems,
            step_nested(step, "with", "subject-path").as_deref() == Some(subject.as_str()),
            format!("the {name} SBOM must be attested to its crate, `subject-path: {subject}`"),
        );
        require(
            &mut problems,
            commit.is_some() && step_commit(step) == commit,
            format!(
                "the {name} SBOM step must use `actions/attest` at the provenance step's commit"
            ),
        );
        require(
            &mut problems,
            compared
                .zip(created)
                .is_some_and(|(compared, created)| compared < *index && *index < created),
            format!(
                "the {name} SBOM step must come after the comparisons (LIB-QA-033) and before \
                 the release is created"
            ),
        );
    }
    problems
}

#[test]
fn lib_qa_034_the_release_jobs_use_one_pinned_toolchain() {
    let release = read_for(
        "LIB-QA-034",
        RELEASE,
        "its jobs package and publish with one pinned toolchain",
    );
    let releasing = read_for(
        "LIB-QA-034",
        RELEASING,
        "it says when the toolchain is bumped",
    );
    let mut problems = release_toolchain_problems(&release);
    problems.extend(lacking(RELEASING, &releasing, &["RUSTUP_TOOLCHAIN"]));
    assert!(
        problems.is_empty(),
        "LIB-QA-034: {RELEASE} must set the top-level `RUSTUP_TOOLCHAIN: \"X.Y.Z\"`, install \
         it with `{TOOLCHAIN_INSTALL}` in `check` and in `publish`, and name no other; \
         {RELEASING} names `RUSTUP_TOOLCHAIN`. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_034_each_sbom_is_attested_to_its_crate() {
    let release = read_for("LIB-QA-034", RELEASE, "it attests each SBOM to its crate");
    let mut problems = sbom_attestation_problems(&release);
    for doc in [RELEASING, THREAT_MODEL] {
        let text = read_for("LIB-QA-034", doc, "it gives the SBOM attestation command");
        problems.extend(lacking(doc, &text, &[SBOM_PREDICATE]));
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-034: {RELEASE}'s `github-release` must attest each crate's SBOM to its \
         `.crate` with `actions/attest` and `sbom-path`, at the provenance step's commit, \
         after the comparisons and before the release is created; {RELEASING} and \
         {THREAT_MODEL} hold `{SBOM_PREDICATE}`. Found: {problems:#?}"
    );
}

/// The designed `release.yml` also passes the checks of the rows before it:
/// LIB-QA-021, LIB-QA-022 and LIB-QA-023, whose tests do not change, and
/// LIB-QA-020 and LIB-QA-031.
fn assert_designed_release_keeps_the_earlier_rows(good: &str) {
    let jobs = workflow_jobs(good);
    let mut problems = release_top_level_problems(good);
    problems.extend(publish_job_problems(&jobs));
    problems.extend(tag_step_problems(job(&jobs, "check")));
    problems.extend(later_job_problems(&jobs));
    problems.extend(sbom_problems(job(&jobs, "check")));
    problems.extend(github_release_problems(job(&jobs, "github-release")));
    assert_eq!(
        problems,
        Vec::<String>::new(),
        "LIB-QA-034: the designed release.yml must pass the LIB-QA-021, LIB-QA-022 and \
         LIB-QA-023 checks unchanged"
    );
    assert_designed_workflow_is_clean("LIB-QA-034", "release.yml", good);
}

/// The unpinned forms of the release toolchain: `(what, text, marker)`.
fn toolchain_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let pin = r#"RUSTUP_TOOLCHAIN: "1.101.0""#;
    let after_check = "      - id: tag\n";
    let after_publish = "      - uses: rust-lang/crates-io-auth-action";
    let in_check = format!("        run: {TOOLCHAIN_INSTALL}\n{after_check}");
    let in_publish = format!("        run: {TOOLCHAIN_INSTALL}\n{after_publish}");
    let stable = |text: &str| swap(text, r#""$RUSTUP_TOOLCHAIN""#, "stable");
    // The whole block, from `env:` to the next top-level key.
    let env_block = good
        .split_once("env:\n")
        .and_then(|(_, rest)| rest.split_once("concurrency:"))
        .map_or_else(String::new, |(block, _)| {
            format!("env:\n{block}concurrency:")
        });
    vec![
        (
            "`RUSTUP_TOOLCHAIN: stable`",
            swap(good, pin, "RUSTUP_TOOLCHAIN: stable"),
            "must be an exact version in quotes, `\"X.Y.Z\"`, not `stable`",
        ),
        (
            "`RUSTUP_TOOLCHAIN: \"1.100\"`",
            swap(good, pin, r#"RUSTUP_TOOLCHAIN: "1.100""#),
            "must be an exact version in quotes, `\"X.Y.Z\"`, not `\"1.100\"`",
        ),
        (
            "an unquoted version",
            swap(good, pin, "RUSTUP_TOOLCHAIN: 1.101.0"),
            "must be an exact version in quotes, `\"X.Y.Z\"`, not `1.101.0`",
        ),
        (
            "a dated nightly",
            swap(good, pin, r#"RUSTUP_TOOLCHAIN: "nightly-2026-11-25""#),
            "must be an exact version in quotes",
        ),
        (
            "a missing `env:`",
            swap(good, &env_block, "concurrency:"),
            "no top-level `env:` with `RUSTUP_TOOLCHAIN`",
        ),
        (
            "a commented-out `RUSTUP_TOOLCHAIN`",
            swap(
                good,
                &format!("  {pin}\n"),
                &format!("  # {pin}\n  CARGO_TERM_COLOR: always\n"),
            ),
            "no top-level `env:` with `RUSTUP_TOOLCHAIN`",
        ),
        (
            "`stable` installed in `check`",
            swap(good, &in_check, &stable(&in_check)),
            "`check` must install the toolchain",
        ),
        (
            "`stable` installed in `publish`",
            swap(good, &in_publish, &stable(&in_publish)),
            "`publish` must install the toolchain",
        ),
        (
            "no install step in `publish`",
            swap(
                good,
                &format!("      - name: Install the pinned toolchain (LIB-QA-048)\n{in_publish}"),
                after_publish,
            ),
            "`publish` must install the toolchain",
        ),
    ]
}

/// The forms of the release that name another toolchain than the pinned one.
fn toolchain_override_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let packaging = format!("          {CHECK_PACKAGING}\n");
    vec![
        (
            "a job-level override",
            swap(
                good,
                "    environment: release\n",
                "    environment: release\n    env:\n      RUSTUP_TOOLCHAIN: stable\n",
            ),
            "`publish` sets `RUSTUP_TOOLCHAIN:`",
        ),
        (
            "a step-level override",
            swap(
                good,
                "        run: |\n          set -euo pipefail\n          cargo package -p sacm -p sacm-cli",
                "          RUSTUP_TOOLCHAIN: \"1.99.0\"\n        run: |\n          set -euo pipefail\n          cargo package -p sacm -p sacm-cli",
            ),
            "`check` sets `RUSTUP_TOOLCHAIN:`",
        ),
        (
            "`cargo +stable` in a script",
            swap(
                good,
                r#"cargo publish -p "$crate""#,
                r#"cargo +stable publish -p "$crate""#,
            ),
            "a script of `publish` holds `cargo +`",
        ),
        (
            "`rustup default` in a script",
            swap(
                good,
                &packaging,
                &format!("          rustup default stable\n{packaging}"),
            ),
            "a script of `check` holds `rustup default`",
        ),
        (
            "`RUSTUP_TOOLCHAIN` exported in a script",
            swap(
                good,
                &packaging,
                &format!("          export RUSTUP_TOOLCHAIN=stable\n{packaging}"),
            ),
            "a script of `check` holds `RUSTUP_TOOLCHAIN=`",
        ),
    ]
}

/// The missing or misplaced forms of the SBOM attestations.
fn sbom_attestation_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let sacm_subject =
        "          subject-path: assets/sacm-${{ needs.check.outputs.version }}.crate\n";
    let sacm_cli_subject =
        "          subject-path: assets/sacm-cli-${{ needs.check.outputs.version }}.crate\n";
    let sacm_sbom = "sbom-path: release-files/sacm-${{ needs.check.outputs.version }}.cdx.json";
    vec![
        (
            "the sacm SBOM step removed",
            swap(good, SACM_SBOM_STEP, ""),
            "must attest `sbom-path: release-files/sacm-${{",
        ),
        (
            "the sacm-cli SBOM step removed",
            swap(good, SACM_CLI_SBOM_STEP, ""),
            "must attest `sbom-path: release-files/sacm-cli-${{",
        ),
        (
            "the sacm SBOM paired with the other crate",
            swap(good, sacm_subject, sacm_cli_subject),
            "the sacm SBOM must be attested to its crate",
        ),
        (
            "the sacm-cli SBOM paired with the other crate",
            swap(good, sacm_cli_subject, sacm_subject),
            "the sacm-cli SBOM must be attested to its crate",
        ),
        (
            "the sacm SBOM attested to every crate",
            swap(
                good,
                sacm_subject,
                "          subject-path: assets/*.crate\n",
            ),
            "the sacm SBOM must be attested to its crate",
        ),
        (
            "the release notes attested as the sacm SBOM",
            swap(good, sacm_sbom, "sbom-path: release-files/notes.md"),
            "must attest `sbom-path: release-files/sacm-${{",
        ),
        (
            "an SBOM step before the comparisons",
            move_block(good, SACM_SBOM_STEP, COMPARING_STEP_HEAD),
            "the sacm SBOM step must come after the comparisons",
        ),
        (
            "an SBOM step after the release is created",
            format!("{}{SACM_CLI_SBOM_STEP}", swap(good, SACM_CLI_SBOM_STEP, "")),
            "the sacm-cli SBOM step must come after the comparisons",
        ),
        (
            "an SBOM step at another commit of `actions/attest`",
            swap(
                good,
                "(LIB-QA-034)\n        uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2\n        with:\n          subject-path: assets/sacm-cli-",
                &format!(
                    "(LIB-QA-034)\n        uses: actions/attest@{} # v4.2.2\n        with:\n          subject-path: assets/sacm-cli-",
                    "0".repeat(40)
                ),
            ),
            "the sacm-cli SBOM step must use `actions/attest` at the provenance step's commit",
        ),
    ]
}

#[test]
fn lib_qa_034_the_checks_report_an_unpinned_toolchain_or_a_missing_attestation() {
    let good = RELEASE_GOLDEN;
    assert_eq!(
        release_toolchain_problems(good),
        Vec::<String>::new(),
        "LIB-QA-034: the designed release.yml pins its toolchain"
    );
    assert_eq!(
        sbom_attestation_problems(good),
        Vec::<String>::new(),
        "LIB-QA-034: the designed release.yml attests each SBOM to its crate"
    );
    assert_designed_release_keeps_the_earlier_rows(good);
    assert_release_is_the_golden("LIB-QA-034");

    let mut mutations = toolchain_mutations(good);
    mutations.extend(toolchain_override_mutations(good));
    assert_each_reported("LIB-QA-034", release_toolchain_problems, good, &mutations);
    assert_each_reported(
        "LIB-QA-034",
        sbom_attestation_problems,
        good,
        &sbom_attestation_mutations(good),
    );

    // The sacm-cli SBOM attested twice and the sacm SBOM not at all: both
    // are reported.
    let twice = swap(
        good,
        "sbom-path: release-files/sacm-${{ needs.check.outputs.version }}.cdx.json",
        "sbom-path: release-files/sacm-cli-${{ needs.check.outputs.version }}.cdx.json",
    );
    let problems = sbom_attestation_problems(&twice);
    assert!(
        problems.len() == 2 && problems.iter().all(|problem| problem.contains("found")),
        "LIB-QA-034: one SBOM attested twice and the other not at all must give one problem \
         each; found {problems:#?}"
    );

    // The names in the pages.
    let page = format!(
        "Set `RUSTUP_TOOLCHAIN` in the release pull request.\n\n```sh\ngh attestation verify \
         sacm-X.Y.Z.crate --repo lasrod/libSACM {SBOM_PREDICATE}\n```\n"
    );
    let names = ["RUSTUP_TOOLCHAIN", SBOM_PREDICATE];
    assert_eq!(
        lacking(RELEASING, &page, &names),
        Vec::<String>::new(),
        "LIB-QA-034: a page with both names has no problem"
    );
    for (what, text, marker) in [
        (
            "another variable",
            swap(&page, "RUSTUP_TOOLCHAIN", "RUSTUP_HOME"),
            "RUSTUP_TOOLCHAIN",
        ),
        (
            "no predicate type",
            swap(&page, &format!(" {SBOM_PREDICATE}"), ""),
            SBOM_PREDICATE,
        ),
        (
            "another predicate type",
            swap(&page, "cyclonedx.org/bom", "spdx.dev/Document"),
            SBOM_PREDICATE,
        ),
    ] {
        let problems = lacking(RELEASING, &text, &names);
        assert!(
            problems.len() == 1 && problems[0].contains(marker),
            "LIB-QA-034: a page with {what} must be reported once, naming `{marker}`; found \
             {problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-048: the runner's rustup, no toolchain action (slice 0134)
// ---------------------------------------------------------------------------

/// The problems of how `release.yml` installs Rust: a step with a toolchain
/// action, and a script line that runs `rustup` in any other form than
/// [`TOOLCHAIN_INSTALL`]. That `check` and `publish` each install it is
/// checked by [`release_toolchain_problems`].
fn toolchain_action_problems(release: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, body) in &workflow_jobs(release) {
        for step in job_steps(body) {
            let action = step_action(&step).to_lowercase();
            require(
                &mut problems,
                !["toolchain", "setup-rust", "rustup"]
                    .iter()
                    .any(|part| action.contains(part)),
                format!("`{name}` uses the toolchain action `{action}`"),
            );
            for line in step_run(&step).lines() {
                require(
                    &mut problems,
                    !line.contains("rustup") || line == TOOLCHAIN_INSTALL,
                    format!("`{name}` runs `{line}`, not `{TOOLCHAIN_INSTALL}`"),
                );
            }
        }
    }
    problems
}

#[test]
fn lib_qa_048_the_release_installs_rust_with_the_runners_rustup() {
    let good = RELEASE_GOLDEN;
    assert_eq!(
        toolchain_action_problems(good),
        Vec::<String>::new(),
        "LIB-QA-048: the designed release.yml uses no toolchain action"
    );
    let before = "      - uses: rust-lang/crates-io-auth-action";
    let with_step = |step: &str| swap(good, before, &format!("{step}\n{before}"));
    let mut mutations = vec![
        (
            "a named step with the action",
            with_step(&format!(
                "      - name: Rust\n        uses: dtolnay/rust-toolchain@{SHA} # v1"
            )),
            "`publish` uses the toolchain action `dtolnay/rust-toolchain`",
        ),
        (
            "another version installed",
            with_step("      - run: rustup toolchain install 1.99.0 --profile minimal"),
            "`publish` runs `rustup toolchain install 1.99.0",
        ),
        (
            "another version installed in a script",
            with_step("      - run: |\n          set -e\n          rustup update stable"),
            "`publish` runs `rustup update stable`",
        ),
    ];
    for name in [
        "dtolnay/rust-toolchain",
        "actions-rs/toolchain",
        "actions-rust-lang/setup-rust-toolchain",
        "moonrepo/setup-rust",
    ] {
        mutations.push((
            name,
            with_step(&format!("      - uses: {name}@{SHA} # v1")),
            "`publish` uses the toolchain action",
        ));
    }
    assert_each_reported("LIB-QA-048", toolchain_action_problems, good, &mutations);

    let release = read_for("LIB-QA-048", RELEASE, "it installs the pinned toolchain");
    let mut problems = toolchain_action_problems(&release);
    problems.extend(release_toolchain_problems(&release));
    assert!(
        problems.is_empty(),
        "LIB-QA-048: {RELEASE} must install Rust with `{TOOLCHAIN_INSTALL}` in `check` and in \
         `publish`, and with no toolchain action. Found: {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-018: the threat model on the repository tooling
// ---------------------------------------------------------------------------

/// The start of the "Out of scope" item on the repository tooling.
const TOOLING_ITEM: &str = "- **Repository tooling.**";

/// What the tooling item names: the rows of the fetch limits and of the
/// agent write guard, and what the guard leaves open.
const TOOLING_NAMES: [&str; 5] = [
    "LIB-TOOL-002",
    "LIB-TOOL-025",
    "LIB-TOOL-003",
    "Bash",
    "agent types it does not list",
];

/// The list item of the section `heading` that starts with `start`, as one
/// line: its lines joined by single spaces.
fn list_item(text: &str, heading: &str, start: &str) -> Option<String> {
    let section = markdown_section(text, heading)?;
    let mut lines = section.lines().skip_while(|line| !line.starts_with(start));
    let mut item = lines.next()?.trim().to_owned();
    for line in lines.take_while(|line| line.starts_with(' ') && !line.trim().is_empty()) {
        item.push(' ');
        item.push_str(line.trim());
    }
    Some(item)
}

/// What the threat model's `text` lacks on the repository tooling and the
/// release checks: the tooling item of "Out of scope" with its five names,
/// LIB-QA-033 and LIB-QA-034 in the supply-chain table, and the SBOM
/// attestation command under "Verifying a release".
fn tooling_threat_model_problems(text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    match list_item(text, "## Out of scope", TOOLING_ITEM) {
        None => problems.push(format!(
            "{THREAT_MODEL}: `## Out of scope` has no item starting `{TOOLING_ITEM}`"
        )),
        Some(item) => {
            for name in TOOLING_NAMES {
                require(
                    &mut problems,
                    names_id(&item, name),
                    format!("{THREAT_MODEL}: the `{TOOLING_ITEM}` item does not name `{name}`"),
                );
            }
        }
    }
    let table: Vec<String> = markdown_section(text, "## Supply chain")
        .unwrap_or_default()
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .map(str::to_owned)
        .collect();
    for id in ["LIB-QA-033", "LIB-QA-034"] {
        require(
            &mut problems,
            table.iter().any(|row| names_id(row, id)),
            format!("{THREAT_MODEL}: the table of `## Supply chain` does not name {id}"),
        );
    }
    require(
        &mut problems,
        markdown_section(text, "## Verifying a release")
            .is_some_and(|section| names_id(&section, SBOM_PREDICATE)),
        format!("{THREAT_MODEL}: `## Verifying a release` does not hold `{SBOM_PREDICATE}`"),
    );
    problems
}

#[test]
fn lib_sec_018_the_threat_model_names_the_tooling_limits_and_the_release_checks() {
    let threat_model = read_for(
        "LIB-SEC-018",
        THREAT_MODEL,
        "it says what the repository tooling checks and what the agent write guard leaves open",
    );
    let problems = tooling_threat_model_problems(&threat_model);
    assert!(
        problems.is_empty(),
        "LIB-SEC-018: {THREAT_MODEL}'s `{TOOLING_ITEM}` item must name LIB-TOOL-002, \
         LIB-TOOL-025, LIB-TOOL-003, `Bash` and `agent types it does not list`; its \
         supply-chain table LIB-QA-033 and LIB-QA-034; and `## Verifying a release` \
         `{SBOM_PREDICATE}`. Found: {problems:#?}"
    );
}

/// A threat model with what LIB-SEC-018 asks for, and nothing else.
const TOOLING_PAGE: &str = "# Threat model

## Supply chain

| Link | Control | Row |
|---|---|---|
| Publishing | Trusted publishing, with one pinned toolchain | LIB-QA-021, LIB-QA-034 |
| Release contents | SBOMs, provenance and SBOM attestations | LIB-QA-023, LIB-QA-033 |

## Verifying a release

```sh
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM
gh attestation verify sacm-X.Y.Z.crate --repo lasrod/libSACM --predicate-type https://cyclonedx.org/bom
```

## Out of scope

- **Your application.** Storage, access control, and how untrusted text is shown.
- **Repository tooling.** xtask, the fuzz crate and the agent hooks are not shipped. What
  xtask fetches is hash-pinned, over HTTPS, within a size and a time limit (LIB-TOOL-002,
  LIB-TOOL-025). The agent write guard confines the Write and Edit calls of the four
  project agents: not Bash, and not agent types it does not list (LIB-TOOL-003; accepted).
- **Timing and other side channels.**
";

/// The tooling item's text after its first sentence.
const TOOLING_LIMITS: &str = " What
  xtask fetches is hash-pinned, over HTTPS, within a size and a time limit (LIB-TOOL-002,
  LIB-TOOL-025). The agent write guard confines the Write and Edit calls of the four
  project agents: not Bash, and not agent types it does not list (LIB-TOOL-003; accepted).
";

/// The pages that lack one name, or hold it in the wrong place.
fn tooling_page_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let predicate = " --predicate-type https://cyclonedx.org/bom";
    vec![
        (
            "a longer id for LIB-TOOL-002",
            swap(good, "LIB-TOOL-002", "LIB-TOOL-0020"),
            "item does not name `LIB-TOOL-002`",
        ),
        (
            "no LIB-TOOL-025",
            swap(good, "\n  LIB-TOOL-025)", ")"),
            "item does not name `LIB-TOOL-025`",
        ),
        (
            "another row for LIB-TOOL-003",
            swap(good, "LIB-TOOL-003", "LIB-TOOL-013"),
            "item does not name `LIB-TOOL-003`",
        ),
        (
            "no `Bash`",
            swap(good, "not Bash, and ", ""),
            "item does not name `Bash`",
        ),
        (
            "no unlisted agent types",
            swap(good, ", and not agent types it does not list", ""),
            "item does not name `agent types it does not list`",
        ),
        (
            "no LIB-QA-033",
            swap(good, ", LIB-QA-033 |", " |"),
            "`## Supply chain` does not name LIB-QA-033",
        ),
        (
            "a longer id for LIB-QA-034",
            swap(good, "LIB-QA-034", "LIB-QA-0340"),
            "`## Supply chain` does not name LIB-QA-034",
        ),
        (
            "no SBOM attestation command",
            swap(good, predicate, ""),
            "`## Verifying a release` does not hold",
        ),
        (
            "LIB-QA-033 outside the table",
            swap(good, ", LIB-QA-033 |", " |").replace(
                "- **Timing and other side channels.**",
                "- **Release contents.** Only what was packaged (LIB-QA-033).",
            ),
            "`## Supply chain` does not name LIB-QA-033",
        ),
        (
            "the SBOM attestation command under another heading",
            format!(
                "{}\n```sh\ngh attestation verify{predicate}\n```\n",
                swap(good, predicate, "")
            ),
            "`## Verifying a release` does not hold",
        ),
        (
            "no tooling item",
            swap(good, TOOLING_ITEM, "- **Tooling.**"),
            "has no item starting",
        ),
        (
            "the tooling item under another heading",
            swap(good, "## Out of scope\n", "## What it does not trust\n"),
            "has no item starting",
        ),
    ]
}

#[test]
fn lib_sec_018_the_check_reports_a_missing_limit() {
    let good = TOOLING_PAGE;
    assert_eq!(
        tooling_threat_model_problems(good),
        Vec::<String>::new(),
        "LIB-SEC-018: a page with the tooling item, the two rows and the command has no problem"
    );
    // The same item wrapped at another word.
    let rewrapped = swap(good, "it does not list (", "it does not\n  list (");
    assert_eq!(
        tooling_threat_model_problems(&rewrapped),
        Vec::<String>::new(),
        "LIB-SEC-018: a name wrapped over two lines of the item is still named"
    );
    assert_each_reported(
        "LIB-SEC-018",
        tooling_threat_model_problems,
        good,
        &tooling_page_mutations(good),
    );

    // The tooling text outside the item: each of its five names is missing.
    for (what, outside) in [
        (
            "in an item of its own",
            swap(
                good,
                TOOLING_LIMITS,
                &format!("\n- **Fetching and agents.**{TOOLING_LIMITS}"),
            ),
        ),
        (
            "in a paragraph after the list",
            format!(
                "{}\n{}",
                swap(good, TOOLING_LIMITS, "\n"),
                TOOLING_LIMITS.trim_start()
            ),
        ),
    ] {
        let problems = tooling_threat_model_problems(&outside);
        assert!(
            problems.len() == TOOLING_NAMES.len()
                && TOOLING_NAMES.iter().all(|name| {
                    problems
                        .iter()
                        .any(|problem| problem.contains(&format!("does not name `{name}`")))
                }),
            "LIB-SEC-018: the tooling text {what}, outside the `{TOOLING_ITEM}` item, must be \
             reported once for each of its five names; found {problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-SEC-019: the OWASP mapping (slice 0114)
// ---------------------------------------------------------------------------

/// The OWASP mapping.
const OWASP_PAGE: &str = "docs/security/owasp.md";

/// The `OpenSSF` Best Practices answers.
const OPENSSF_PAGE: &str = "docs/security/openssf-best-practices.md";

/// The references the OWASP mapping covers: its section names, in order.
const OWASP_REFERENCES: [&str; 5] = [
    "XML Security Cheat Sheet",
    "XML External Entity Prevention Cheat Sheet",
    "Top 10 CI/CD Security Risks",
    "SCVS 1.0, level 1",
    "ASVS 5.0",
];

/// The `#` and `##` headings of the OWASP mapping, in order.
const OWASP_HEADINGS: [&str; 9] = [
    "# OWASP mapping",
    "## How to read this page",
    "## XML Security Cheat Sheet",
    "## XML External Entity Prevention Cheat Sheet",
    "## Top 10 CI/CD Security Risks",
    "## SCVS 1.0, level 1",
    "## ASVS 5.0",
    "## Gaps",
    "## Sources",
];

/// The header of a table of items.
const MAPPING_HEADER: [&str; 4] = [
    "Item",
    "Disposition",
    "What libSACM does, or why not",
    "Evidence",
];

/// The header of the summary table.
const SUMMARY_HEADER: [&str; 5] = ["Reference", "Items", "Met", "Not applicable", "Gap"];

/// The header of the table of gaps.
const GAPS_HEADER: [&str; 4] = ["Item", "Severity", "What is missing", "Plan"];

/// The dispositions of an item, in the order the summary counts them.
const DISPOSITIONS: [&str; 3] = ["Met", "Not applicable", "Gap"];

/// The severities of a gap.
const GAP_SEVERITIES: [&str; 3] = ["Low", "Medium", "High"];

/// How the plan of a gap starts.
const GAP_PLANS: [&str; 3] = ["Later:", "Accepted:", "Planned:"];

/// What follows a cited row that is not `verified`.
const NOT_YET_VERIFIED: &str = " (not yet verified)";

/// The words of the lead's counts, after each number.
const MAPPING_COUNT_WORDS: [&str; 4] = ["items", "met", "not applicable", "gaps"];

/// The level 1 controls of SCVS 1.0, in the order of its CSV.
const SCVS_LEVEL_1: [&str; 36] = [
    "1.1", "1.2", "1.3", "1.4", "1.7", "2.1", "2.3", "2.7", "2.8", "2.9", "2.12", "2.14", "3.1",
    "3.2", "3.3", "3.7", "3.17", "3.18", "4.1", "4.2", "4.11", "4.13", "4.14", "4.15", "4.16",
    "4.18", "4.19", "5.1", "5.4", "5.6", "5.7", "5.11", "5.12", "6.3", "6.6", "6.7",
];

/// The number of risks of the Top 10 CI/CD Security Risks.
const CICD_RISKS: u32 = 10;

/// The number of chapters of ASVS 5.0.
const ASVS_CHAPTERS: u32 = 17;

/// The status of each matrix row in the matrix's TOML `text`, by row id.
fn matrix_row_statuses(text: &str) -> BTreeMap<String, String> {
    let matrix: toml::Table = text
        .parse()
        .unwrap_or_else(|e| panic!("parse {MATRIX}: {e}"));
    matrix
        .get("row")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let id = row.get("id").and_then(toml::Value::as_str)?;
            let status = row.get("status").and_then(toml::Value::as_str)?;
            Some((id.to_owned(), status.to_owned()))
        })
        .collect()
}

/// The header and the lines below it of the first table of the section
/// `heading` of `page`, if the section exists and has a table.
fn section_table(page: &str, heading: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    let rows = table_rows(&markdown_section(page, heading)?);
    let (header, rows) = rows.split_first()?;
    Some((header.clone(), rows.to_vec()))
}

/// The cell `at` of a table line, or nothing.
fn cell(row: &[String], at: usize) -> &str {
    row.get(at).map_or("", String::as_str)
}

/// The text of `page` before its first `##` heading.
fn lead(page: &str) -> &str {
    page.find("\n## ").map_or(page, |at| &page[..at])
}

/// The matrix row id `rest` starts with: `SACM23-` or `LIB-`, capital
/// letters, `-` and exactly three digits.
fn row_id_at(rest: &str) -> Option<&str> {
    let prefix = ["SACM23-", "LIB-"]
        .into_iter()
        .find(|prefix| rest.starts_with(prefix))?;
    let after = &rest[prefix.len()..];
    let area = after.bytes().take_while(u8::is_ascii_uppercase).count();
    let number = after[area..].strip_prefix('-')?;
    let digits = number.bytes().take_while(u8::is_ascii_digit).count();
    (area > 0 && digits == 3).then(|| &rest[..prefix.len() + area + 1 + digits])
}

/// The matrix row ids `text` cites, in order, each with whether
/// ` (not yet verified)` follows it. An id inside a longer word is not one.
fn cited_rows(text: &str) -> Vec<(String, bool)> {
    text.char_indices()
        .filter(|&(at, _)| {
            !text[..at].ends_with(|before: char| before.is_ascii_alphanumeric() || before == '-')
        })
        .filter_map(|(at, _)| {
            let id = row_id_at(&text[at..])?;
            let marked = text[at + id.len()..].starts_with(NOT_YET_VERIFIED);
            Some((id.to_owned(), marked))
        })
        .collect()
}

/// The numbers of the phrase `N <words[0]>, N <words[1]>, ...` that `rest`
/// starts with, if it does and the phrase ends at a word's end.
fn phrase_at(mut rest: &str, words: &[&str]) -> Option<Vec<usize>> {
    let mut numbers = Vec::new();
    for (n, word) in words.iter().enumerate() {
        if n > 0 {
            rest = rest.strip_prefix(", ")?;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        numbers.push(rest[..digits].parse().ok()?);
        rest = rest[digits..].strip_prefix(' ')?.strip_prefix(word)?;
    }
    (!rest.starts_with(|after: char| after.is_alphanumeric())).then_some(numbers)
}

/// The numbers of the first phrase `N <words[0]>, N <words[1]>, ...` in
/// `text`, read with its white space normalised.
fn counted_phrase(text: &str, words: &[&str]) -> Option<Vec<usize>> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.char_indices()
        .filter(|&(at, c)| {
            c.is_ascii_digit() && !text[..at].ends_with(|before: char| before.is_ascii_digit())
        })
        .find_map(|(at, _)| phrase_at(&text[at..], words))
}

/// The items of the section `reference` of a mapping, each with its
/// disposition, in order; empty without the section or its table.
fn mapping_items(page: &str, reference: &str) -> Vec<(String, String)> {
    section_table(page, &format!("## {reference}"))
        .map(|(_, rows)| rows)
        .unwrap_or_default()
        .iter()
        .map(|row| (cell(row, 0).to_owned(), cell(row, 1).to_owned()))
        .collect()
}

/// LIB-SEC-019: what is wrong with the items of a mapping `page` whose
/// sections are `references`.
///
/// - Each section has a table with the header of `MAPPING_HEADER` and at
///   least one line.
/// - Each line has four cells, none empty, and a known disposition.
/// - The evidence of a `Met` line names a matrix row id or starts with
///   `By review:`.
fn mapping_item_problems(page: &str, references: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    for reference in references {
        let Some((header, rows)) = section_table(page, &format!("## {reference}")) else {
            problems.push(format!("`## {reference}` is missing or has no table"));
            continue;
        };
        if header != MAPPING_HEADER {
            problems.push(format!(
                "the table of `## {reference}` must have the header {MAPPING_HEADER:?}; found \
                 {header:?}"
            ));
            continue;
        }
        require(
            &mut problems,
            !rows.is_empty(),
            format!("the table of `## {reference}` has no item"),
        );
        for row in &rows {
            let (item, disposition, evidence) = (cell(row, 0), cell(row, 1), cell(row, 3));
            if row.len() != MAPPING_HEADER.len() {
                problems.push(format!(
                    "{reference}: the line of `{item}` has {} cells, not {}",
                    row.len(),
                    MAPPING_HEADER.len()
                ));
            } else if !DISPOSITIONS.contains(&disposition) {
                problems.push(format!(
                    "{reference}: `{item}` has the unknown disposition `{disposition}`; one of \
                     {DISPOSITIONS:?}"
                ));
            } else if row.iter().any(String::is_empty) {
                problems.push(format!(
                    "{reference}: the line of `{item}` has an empty cell"
                ));
            } else if disposition == "Met"
                && !evidence.starts_with("By review:")
                && cited_rows(evidence).is_empty()
            {
                problems.push(format!(
                    "{reference}: `{item}` is Met with no evidence: `{evidence}` names no matrix \
                     row and does not start with `By review:`"
                ));
            }
        }
    }
    problems
}

/// The counts of the section `reference` of a mapping, as the cells of its
/// summary line: the items, then one count for each disposition.
fn mapping_counts(page: &str, reference: &str) -> Vec<usize> {
    let items = mapping_items(page, reference);
    std::iter::once(items.len())
        .chain(DISPOSITIONS.map(|disposition| {
            items
                .iter()
                .filter(|(_, found)| found == disposition)
                .count()
        }))
        .collect()
}

/// LIB-SEC-019: what is wrong with the counts of a mapping `page` whose
/// sections are `references`.
///
/// - The table before the first section has the header of `SUMMARY_HEADER`,
///   then one line for each section, in order, with the counts of its table,
///   then `Total` with their sums, and no other line.
/// - The text before the first section says `N items, N met, N not
///   applicable, N gaps`, with the totals.
fn mapping_count_problems(page: &str, references: &[&str]) -> Vec<String> {
    let lead = lead(page);
    let summary = table_rows(lead);
    let Some((header, lines)) = summary.split_first() else {
        return vec!["the page has no summary table before its first section".to_owned()];
    };
    if header != &SUMMARY_HEADER {
        return vec![format!(
            "the summary table must have the header {SUMMARY_HEADER:?}; found {header:?}"
        )];
    }
    let mut total = vec![0usize; SUMMARY_HEADER.len() - 1];
    let mut expected: Vec<Vec<String>> = Vec::new();
    for reference in references {
        let counts = mapping_counts(page, reference);
        for (sum, count) in total.iter_mut().zip(&counts) {
            *sum += count;
        }
        expected.push(summary_line(reference, &counts));
    }
    expected.push(summary_line("Total", &total));

    let mut problems = Vec::new();
    for (at, line) in expected.iter().enumerate() {
        let found = lines.get(at);
        require(
            &mut problems,
            found == Some(line),
            format!(
                "line {} of the summary table must be `{}`, as the tables below count; found {}",
                at + 1,
                line.join(" | "),
                found.map_or_else(
                    || "none".to_owned(),
                    |found| format!("`{}`", found.join(" | "))
                )
            ),
        );
    }
    for extra in lines.iter().skip(expected.len()) {
        problems.push(format!(
            "the summary table has the line `{}`, which is no section and not `Total`",
            extra.join(" | ")
        ));
    }
    let said = counted_phrase(lead, &MAPPING_COUNT_WORDS);
    require(
        &mut problems,
        said.as_ref() == Some(&total),
        format!(
            "the lead paragraph must say `{} items, {} met, {} not applicable, {} gaps`, as \
             `Total` does; found {said:?}",
            total[0], total[1], total[2], total[3]
        ),
    );
    problems
}

/// A line of the summary table: its name, then `counts`.
fn summary_line(name: &str, counts: &[usize]) -> Vec<String> {
    std::iter::once(name.to_owned())
        .chain(counts.iter().map(usize::to_string))
        .collect()
}

/// LIB-SEC-019: what is wrong with the `## Gaps` table of a mapping `page`
/// whose sections are `references`.
///
/// - Its header is that of `GAPS_HEADER`.
/// - Its first cells are exactly the items whose disposition is `Gap`, each
///   once.
/// - Each line has a severity of `GAP_SEVERITIES`, says what is missing, and
///   has a plan that starts as one of `GAP_PLANS`.
fn mapping_gap_problems(page: &str, references: &[&str]) -> Vec<String> {
    let Some((header, rows)) = section_table(page, "## Gaps") else {
        return vec!["`## Gaps` is missing or has no table".to_owned()];
    };
    if header != GAPS_HEADER {
        return vec![format!(
            "the table of `## Gaps` must have the header {GAPS_HEADER:?}; found {header:?}"
        )];
    }
    let gaps: Vec<String> = references
        .iter()
        .flat_map(|reference| mapping_items(page, reference))
        .filter(|(_, disposition)| disposition == "Gap")
        .map(|(item, _)| item)
        .collect();
    let mut problems = Vec::new();
    for gap in &gaps {
        let listed = rows.iter().filter(|row| cell(row, 0) == gap).count();
        require(
            &mut problems,
            listed == 1,
            format!("the gap `{gap}` must be listed once under `## Gaps`; found {listed} times"),
        );
    }
    for row in &rows {
        let (item, severity, missing, plan) =
            (cell(row, 0), cell(row, 1), cell(row, 2), cell(row, 3));
        if !gaps.iter().any(|gap| gap == item) {
            problems.push(format!(
                "`{item}` is listed under `## Gaps`, but no item of that name has the \
                 disposition `Gap`"
            ));
            continue;
        }
        require(
            &mut problems,
            GAP_SEVERITIES.contains(&severity),
            format!("the gap `{item}` has the severity `{severity}`; one of {GAP_SEVERITIES:?}"),
        );
        require(
            &mut problems,
            !missing.is_empty(),
            format!("the gap `{item}` does not say what is missing"),
        );
        require(
            &mut problems,
            GAP_PLANS.iter().any(|start| plan.starts_with(start)),
            format!("the plan of the gap `{item}` must start with one of {GAP_PLANS:?}: `{plan}`"),
        );
    }
    problems
}

/// LIB-SEC-019: the rows the page `name`, its text `text`, cites wrongly,
/// given each matrix row's status: a row that does not exist, and a row that
/// is not `verified` and is not followed by ` (not yet verified)`. A mark on
/// a `verified` row is not a problem, so a row can be verified before the
/// page is brought up to date.
fn cited_row_problems(name: &str, text: &str, statuses: &BTreeMap<String, String>) -> Vec<String> {
    let problems: BTreeSet<String> = cited_rows(text)
        .into_iter()
        .filter_map(|(id, marked)| match statuses.get(&id) {
            None => Some(format!("{name} cites `{id}`, which is not a matrix row")),
            Some(status) if status != "verified" && !marked => Some(format!(
                "{name} cites `{id}`, whose status is `{status}`, without \
                 `{}`",
                NOT_YET_VERIFIED.trim_start()
            )),
            Some(_) => None,
        })
        .collect();
    problems.into_iter().collect()
}

/// The ASVS chapters an item names: the number after each `V` that starts a
/// word (`V1.2.3`, `V15`, `Rest of V2: ...`).
fn asvs_chapters(item: &str) -> Vec<u32> {
    item.match_indices('V')
        .filter(|&(at, _)| !item[..at].ends_with(|before: char| before.is_alphanumeric()))
        .filter_map(|(at, _)| {
            let rest = &item[at + 1..];
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            rest[..digits].parse().ok()
        })
        .collect()
}

/// An ASVS requirement id `V<chapter>.<section>.<requirement>`, parsed from
/// the word `word`.
fn asvs_id(word: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = word.strip_prefix('V')?.split('.').collect();
    let [chapter, section, requirement] = parts.as_slice() else {
        return None;
    };
    let number = |part: &str| {
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    Some((number(chapter)?, number(section)?, number(requirement)?))
}

/// The ASVS requirement ids an item names, ranges `Va.b.c to Va.b.d`
/// expanded, with what is wrong with them. Each comma-separated part of an
/// item starts with an id or a range; a part that does not (`V3 Web Frontend
/// Security`) names a chapter, no requirement. A `Rest of V<n>:` item names
/// only ids and ranges, each in chapter `n`. A range stays in one section and
/// goes up.
fn asvs_ids(item: &str) -> (Vec<(u32, u32, u32)>, Vec<String>) {
    let mut ids = Vec::new();
    let mut problems = Vec::new();
    let (rest_of, list) = match item.strip_prefix("Rest of V") {
        Some(rest) => match rest.split_once(": ") {
            Some((chapter, list)) => (chapter.parse::<u32>().ok(), list),
            None => (None, rest),
        },
        None => (None, item),
    };
    if item.starts_with("Rest of ") && rest_of.is_none() {
        problems.push(format!(
            "the ASVS item `{item}` does not start `Rest of V<n>: `"
        ));
    }
    for part in list.split(", ") {
        let range = part
            .split_once(" to ")
            .and_then(|(from, to)| Some((asvs_id(from)?, asvs_id(to)?)));
        // In a `Rest of` item the part is exactly an id or a range; elsewhere
        // an id may be followed by a note, such as `(level 3)`.
        let single = if rest_of.is_some() {
            asvs_id(part)
        } else {
            part.split_whitespace().next().and_then(asvs_id)
        };
        let named: Vec<(u32, u32, u32)> = match (range, single) {
            (Some(((c1, s1, r1), (c2, s2, r2))), _) => {
                if (c1, s1) != (c2, s2) || r1 >= r2 {
                    problems.push(format!(
                        "the ASVS range `{part}` must go up within one section"
                    ));
                }
                (r1..=r2).map(|r| (c1, s1, r)).collect()
            }
            (None, Some(id)) => vec![id],
            (None, None) => {
                if rest_of.is_some() {
                    problems.push(format!(
                        "`{part}` in the ASVS item `{item}` is no requirement id or range"
                    ));
                }
                Vec::new()
            }
        };
        if let Some(chapter) = rest_of {
            for (c, s, r) in named.iter().filter(|(c, _, _)| *c != chapter) {
                problems.push(format!(
                    "the ASVS item `Rest of V{chapter}` names `V{c}.{s}.{r}`, which is not in \
                     chapter `V{chapter}`"
                ));
            }
        }
        ids.extend(named);
    }
    (ids, problems)
}

/// LIB-SEC-019: what is wrong with the items of the three numbered
/// references of the mapping `page`.
///
/// - Top 10 CI/CD Security Risks: each of `CICD-SEC-1` to `CICD-SEC-10`
///   starts exactly one item, and every item starts with one of them.
/// - SCVS 1.0, level 1: the first words of the items are exactly the 36
///   level 1 control ids, each once.
/// - ASVS 5.0: each chapter `V1` to `V17` is named by an item, and no item
///   names another chapter.
fn published_item_problems(page: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let items = |reference: &str| -> Vec<String> {
        mapping_items(page, reference)
            .into_iter()
            .map(|(item, _)| item)
            .collect()
    };

    let risks = items("Top 10 CI/CD Security Risks");
    let risk_ids: Vec<String> = (1..=CICD_RISKS).map(|n| format!("CICD-SEC-{n}")).collect();
    let risk_of = |item: &str| {
        risk_ids
            .iter()
            .find(|id| item.starts_with(&format!("{id}:")))
    };
    for id in &risk_ids {
        let found = risks
            .iter()
            .filter(|item| risk_of(item) == Some(id))
            .count();
        require(
            &mut problems,
            found == 1,
            format!("`{id}:` must start exactly one item of the CI/CD risks; found {found}"),
        );
    }
    for item in risks.iter().filter(|item| risk_of(item).is_none()) {
        problems.push(format!(
            "the CI/CD item `{item}` does not start with `CICD-SEC-1:` to `CICD-SEC-{CICD_RISKS}:`"
        ));
    }

    let controls: Vec<String> = items("SCVS 1.0, level 1")
        .iter()
        .map(|item| item.split_whitespace().next().unwrap_or("").to_owned())
        .collect();
    for id in SCVS_LEVEL_1 {
        let found = controls.iter().filter(|control| *control == id).count();
        require(
            &mut problems,
            found == 1,
            format!("the SCVS level 1 control `{id}` must start exactly one item; found {found}"),
        );
    }
    for control in controls
        .iter()
        .filter(|control| !SCVS_LEVEL_1.contains(&control.as_str()))
    {
        problems.push(format!(
            "the SCVS item starting `{control}` is no level 1 control of SCVS 1.0"
        ));
    }

    let asvs = items("ASVS 5.0");
    let chapters: BTreeSet<u32> = asvs.iter().flat_map(|item| asvs_chapters(item)).collect();
    // Each requirement id is named once, by one item: a `Rest of` line that
    // names an id another line gives is a disposition given twice.
    let mut named: BTreeMap<(u32, u32, u32), usize> = BTreeMap::new();
    for item in &asvs {
        let (ids, id_problems) = asvs_ids(item);
        problems.extend(id_problems);
        for id in ids {
            *named.entry(id).or_insert(0) += 1;
        }
    }
    for ((c, s, r), count) in named.iter().filter(|(_, count)| **count > 1) {
        problems.push(format!(
            "the ASVS requirement `V{c}.{s}.{r}` is named {count} times"
        ));
    }
    for chapter in 1..=ASVS_CHAPTERS {
        require(
            &mut problems,
            chapters.contains(&chapter),
            format!("no ASVS item names chapter `V{chapter}`"),
        );
    }
    for chapter in chapters
        .iter()
        .filter(|chapter| !(1..=ASVS_CHAPTERS).contains(chapter))
    {
        problems.push(format!(
            "an ASVS item names `V{chapter}`, which is no chapter of ASVS 5.0"
        ));
    }
    problems
}

/// The OWASP mapping; a missing page fails the test with LIB-SEC-019's
/// message.
fn owasp_page() -> String {
    read_for(
        "LIB-SEC-019",
        OWASP_PAGE,
        "it maps libSACM to the OWASP references",
    )
}

/// The status of each matrix row; fails `row`'s test if they were not read.
fn real_row_statuses(row: &str) -> BTreeMap<String, String> {
    let statuses = matrix_row_statuses(&read_for(
        row,
        MATRIX,
        "a page cites the rows that hold its evidence",
    ));
    assert!(
        statuses.contains_key("LIB-SEC-016") && statuses.contains_key(row),
        "{row}: setup: the matrix's rows were not read: {} found",
        statuses.len()
    );
    statuses
}

#[test]
fn lib_sec_019_the_owasp_page_has_its_sections_in_order() {
    let page = owasp_page();
    assert_eq!(
        top_headings(&page),
        OWASP_HEADINGS,
        "LIB-SEC-019: the `#` and `##` headings of {OWASP_PAGE} must be exactly these, in order"
    );
}

#[test]
fn lib_sec_019_every_item_has_a_disposition_and_its_evidence() {
    let problems = mapping_item_problems(&owasp_page(), &OWASP_REFERENCES);
    assert!(
        problems.is_empty(),
        "LIB-SEC-019: each of the five tables of {OWASP_PAGE} must have the header \
         {MAPPING_HEADER:?}, and each line a disposition of {DISPOSITIONS:?}, no empty cell, \
         and, if `Met`, evidence that names a matrix row or starts with `By review:`. Found: \
         {problems:#?}"
    );
}

#[test]
fn lib_sec_019_the_page_lists_the_published_items() {
    let problems = published_item_problems(&owasp_page());
    assert!(
        problems.is_empty(),
        "LIB-SEC-019: {OWASP_PAGE} must list `CICD-SEC-1` to `CICD-SEC-10` once each, exactly \
         the 36 level 1 controls of SCVS 1.0, and each ASVS chapter `V1` to `V17`. Found: \
         {problems:#?}"
    );
}

#[test]
fn lib_sec_019_the_counts_and_the_gaps_match_the_tables() {
    let page = owasp_page();
    let counts = mapping_count_problems(&page, &OWASP_REFERENCES);
    assert!(
        counts.is_empty(),
        "LIB-SEC-019: each line of the summary table of {OWASP_PAGE} must equal the counts of \
         its section, `Total` their sum, and the lead paragraph `Total`. Found: {counts:#?}"
    );
    let gaps = mapping_gap_problems(&page, &OWASP_REFERENCES);
    assert!(
        gaps.is_empty(),
        "LIB-SEC-019: `## Gaps` of {OWASP_PAGE} must list exactly the items whose disposition \
         is `Gap`, each once, with a severity of {GAP_SEVERITIES:?} and a plan starting with \
         one of {GAP_PLANS:?}. Found: {gaps:#?}"
    );
}

#[test]
fn lib_sec_019_cited_rows_exist_and_are_verified_unless_marked() {
    let statuses = real_row_statuses("LIB-SEC-019");
    let owasp = owasp_page();
    assert!(
        cited_rows(&owasp).len() >= 100,
        "LIB-SEC-019: setup: the rows {OWASP_PAGE} cites were not read: {} found",
        cited_rows(&owasp).len()
    );
    let openssf = read_for(
        "LIB-SEC-019",
        OPENSSF_PAGE,
        "the rows it cites are checked as the OWASP mapping's are (LIB-SEC-020)",
    );
    let problems: Vec<String> = [(OWASP_PAGE, owasp), (OPENSSF_PAGE, openssf)]
        .iter()
        .flat_map(|(name, text)| cited_row_problems(name, text, &statuses))
        .collect();
    assert!(
        problems.is_empty(),
        "LIB-SEC-019: every row a security evidence page cites must be a matrix row, and \
         `verified` unless followed by `{}`. Found: {problems:#?}",
        NOT_YET_VERIFIED.trim_start()
    );
}

#[test]
fn lib_sec_019_the_security_index_and_the_docs_map_link_the_page() {
    let index = read_for(
        "LIB-SEC-019",
        SECURITY_INDEX,
        "it is the index of security evidence",
    );
    assert!(
        link_destinations(&index)
            .iter()
            .any(|dest| dest == "owasp.md"),
        "LIB-SEC-019: {SECURITY_INDEX} must link `owasp.md`"
    );
    let docs = read_for(
        "LIB-SEC-019",
        "docs/README.md",
        "it is the documentation map",
    );
    assert!(
        link_destinations(&docs)
            .iter()
            .any(|dest| dest == "security/owasp.md"),
        "LIB-SEC-019: docs/README.md must link `security/owasp.md`"
    );
}

/// The two sections of the synthetic mapping.
const MAPPING_REFERENCES: [&str; 2] = ["First reference", "Second reference"];

/// A synthetic mapping: two sections, one line of each disposition in each.
const MAPPING: &str = "# A mapping

What a reference asks, and what is done. On 2026-01-02: 6 items, 2 met,
2 not applicable, 2 gaps.

| Reference | Items | Met | Not applicable | Gap |
|---|---|---|---|---|
| First reference | 3 | 1 | 1 | 1 |
| Second reference | 3 | 1 | 1 | 1 |
| Total | 6 | 2 | 2 | 2 |

## First reference

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| A1: parse | Met | Malformed input is refused | LIB-SEC-001 |
| A2: sign | Not applicable | Nothing is signed | - |
| A3: limit | Gap | No limit of its own | LIB-SEC-003 (not yet verified) |

## Second reference

| Item | Disposition | What libSACM does, or why not | Evidence |
|---|---|---|---|
| B1 | Met | One account can write | By review: settings read on 2026-01-02 |
| B2 | Not applicable | No network access | LIB-QA-027 |
| B3 | Gap | Missing: a second person | LIB-QA-021 |

## Gaps

| Item | Severity | What is missing | Plan |
|---|---|---|---|
| A3: limit | Low | A limit on one value | Later: decide |
| B3 | Medium | A second person | Accepted: one maintainer |

## Sources

- The references.
";

/// The statuses of the rows the synthetic mapping cites.
fn mapping_statuses() -> BTreeMap<String, String> {
    [
        ("LIB-SEC-001", "verified"),
        ("LIB-SEC-003", "implemented"),
        ("LIB-QA-021", "verified"),
        ("LIB-QA-027", "verified"),
    ]
    .map(|(id, status)| (id.to_owned(), status.to_owned()))
    .into()
}

#[test]
fn lib_sec_019_the_checks_report_each_defect_of_a_mapping() {
    let good = MAPPING;
    let statuses = mapping_statuses();
    let all = |page: &str| -> Vec<String> {
        [
            mapping_item_problems(page, &MAPPING_REFERENCES),
            mapping_count_problems(page, &MAPPING_REFERENCES),
            mapping_gap_problems(page, &MAPPING_REFERENCES),
            cited_row_problems("page.md", page, &statuses),
        ]
        .concat()
    };
    assert_eq!(
        all(good),
        Vec::<String>::new(),
        "LIB-SEC-019: a mapping whose items each have a disposition and evidence, whose counts \
         match and whose gaps are listed has no problem"
    );
    // A mark on a verified row is never a problem.
    let stale = swap(
        good,
        "| LIB-SEC-001 |",
        "| LIB-SEC-001 (not yet verified) |",
    );
    assert_eq!(
        all(&stale),
        Vec::<String>::new(),
        "LIB-SEC-019: `(not yet verified)` on a row that is verified by now is not a problem"
    );
    assert_each_reported(
        "LIB-SEC-019",
        |page| mapping_item_problems(page, &MAPPING_REFERENCES),
        good,
        &mapping_item_mutations(good),
    );
    assert_each_reported(
        "LIB-SEC-019",
        |page| mapping_count_problems(page, &MAPPING_REFERENCES),
        good,
        &mapping_count_mutations(good),
    );
    assert_each_reported(
        "LIB-SEC-019",
        |page| mapping_gap_problems(page, &MAPPING_REFERENCES),
        good,
        &mapping_gap_mutations(good),
    );
    assert_each_reported(
        "LIB-SEC-019",
        |page| cited_row_problems("page.md", page, &statuses),
        good,
        &[
            (
                "an unknown row id",
                swap(good, "LIB-QA-027", "LIB-QA-999"),
                "cites `LIB-QA-999`, which is not a matrix row",
            ),
            (
                "an unverified row cited bare",
                swap(good, "LIB-SEC-003 (not yet verified)", "LIB-SEC-003"),
                "cites `LIB-SEC-003`, whose status is `implemented`, without",
            ),
            (
                "an unverified row cited bare in the prose",
                swap(good, "what is done.", "what is done (LIB-SEC-003)."),
                "cites `LIB-SEC-003`, whose status is `implemented`, without",
            ),
            (
                "a row of the standard that does not exist",
                swap(good, "| - |", "| SACM23-XMI-999 |"),
                "cites `SACM23-XMI-999`, which is not a matrix row",
            ),
        ],
    );
    assert_failing_row_control(good);
    // An item added to a table and not to the counts: its section's line,
    // `Total` and the lead paragraph are each out of date.
    let added = swap(
        good,
        "| B2 | Not applicable | No network access | LIB-QA-027 |\n",
        "| B2 | Not applicable | No network access | LIB-QA-027 |\n\
         | B4 | Not applicable | No storage | - |\n",
    );
    let problems = mapping_count_problems(&added, &MAPPING_REFERENCES);
    let markers = [
        "line 2 of the summary table must be `Second reference | 4 | 1 | 2 | 1`",
        "line 3 of the summary table must be `Total | 7 | 2 | 3 | 2`",
        "the lead paragraph must say `7 items, 2 met, 3 not applicable, 2 gaps`",
    ];
    assert!(
        problems.len() == markers.len()
            && markers
                .iter()
                .zip(&problems)
                .all(|(marker, problem)| problem.contains(marker)),
        "LIB-SEC-019: an item added to a table and not to the counts must be reported for its \
         section, for `Total` and for the lead paragraph; found {problems:#?}"
    );
    assert_reader_controls();
    assert_published_item_controls();
}

/// LIB-SEC-019: every status but `verified` needs the mark, not
/// `implemented` alone: a row whose status is `tests-failing`, cited bare in
/// the synthetic mapping `good`, is reported.
fn assert_failing_row_control(good: &str) {
    let mut failing = mapping_statuses();
    failing.insert("LIB-QA-030".to_owned(), "tests-failing".to_owned());
    assert_each_reported(
        "LIB-SEC-019",
        |page| cited_row_problems("page.md", page, &failing),
        good,
        &[(
            "a row whose tests fail cited bare",
            swap(good, "| - |", "| LIB-QA-030 |"),
            "cites `LIB-QA-030`, whose status is `tests-failing`, without",
        )],
    );
}

/// LIB-SEC-019: the readers the checks stand on read what they must and no
/// more: row ids, the counts of a lead paragraph, ASVS chapters, a table
/// without a line.
fn assert_reader_controls() {
    let cited: Vec<(String, bool)> = [("LIB-SEC-001", false), ("SACM23-XMI-019", true)]
        .map(|(id, marked)| (id.to_owned(), marked))
        .into();
    assert_eq!(
        cited_rows(
            "LIB-SEC-001, LIB-SEC-0011, LIB--002, XLIB-SEC-003, X-LIB-SEC-004, lib-sec-005 and \
             SACM23-XMI-019 (not yet verified)"
        ),
        cited,
        "LIB-SEC-019: a row id has capital letters and exactly three digits, and starts a word"
    );
    assert_eq!(
        counted_phrase(
            "Of 7 items: 6 items, 3 met, 2 not applicable, 1 gaps.",
            &MAPPING_COUNT_WORDS
        ),
        Some(vec![6, 3, 2, 1]),
        "LIB-SEC-019: the counts are those of the first whole phrase"
    );
    assert_eq!(
        counted_phrase(
            "6 items, 3 met, 2 not applicable, 1 gapsize",
            &MAPPING_COUNT_WORDS
        ),
        None,
        "LIB-SEC-019: a phrase that ends inside a word gives no counts"
    );
    assert_eq!(
        asvs_chapters("Rest of V15: V15.3.1, CV2, V7 Session Management"),
        [15, 15, 7],
        "LIB-SEC-019: a chapter is the number after a `V` that starts a word"
    );
    let empty = "# A mapping\n\n## First reference\n\n\
                 | Item | Disposition | What libSACM does, or why not | Evidence |\n\
                 |---|---|---|---|\n";
    let problems = mapping_item_problems(empty, &["First reference"]);
    assert!(
        problems.len() == 1
            && problems[0].contains("the table of `## First reference` has no item"),
        "LIB-SEC-019: a table without a line must be reported once; found {problems:#?}"
    );
}

/// Each defect of the items of the synthetic mapping `good`, and the marker
/// of the one problem it must give.
fn mapping_item_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "an unknown disposition",
            swap(good, "| A1: parse | Met |", "| A1: parse | Done |"),
            "`A1: parse` has the unknown disposition `Done`",
        ),
        (
            "a disposition in another case",
            swap(good, "| B2 | Not applicable |", "| B2 | Not Applicable |"),
            "`B2` has the unknown disposition `Not Applicable`",
        ),
        (
            "an empty third cell",
            swap(good, "| Nothing is signed |", "| |"),
            "the line of `A2: sign` has an empty cell",
        ),
        (
            "an empty evidence cell",
            swap(good, "| LIB-QA-021 |", "| |"),
            "the line of `B3` has an empty cell",
        ),
        (
            "a `Met` line whose evidence names no row",
            swap(good, "| LIB-SEC-001 |", "| The tests |"),
            "`A1: parse` is Met with no evidence",
        ),
        (
            "a `Met` line whose evidence is a dash",
            swap(good, "| By review: settings read on 2026-01-02 |", "| - |"),
            "`B1` is Met with no evidence",
        ),
        (
            "a line with a cell too few",
            swap(
                good,
                "| B2 | Not applicable | No network access |",
                "| B2 | Not applicable |",
            ),
            "the line of `B2` has 3 cells",
        ),
        (
            "a section without its table",
            swap(
                good,
                "## Second reference\n\n| Item | Disposition | What libSACM does, or why not | \
                 Evidence |\n|---|---|---|---|\n| B1 |",
                "## Second reference\n\nB1 |",
            )
            .replace("\n| B2 |", "\nB2 |")
            .replace("\n| B3 | Gap", "\nB3 | Gap"),
            "`## Second reference` is missing or has no table",
        ),
        (
            "a table with another header",
            swap(
                good,
                "## First reference\n\n| Item | Disposition |",
                "## First reference\n\n| Item | Status |",
            ),
            "the table of `## First reference` must have the header",
        ),
    ]
}

/// Each defect of the counts of the synthetic mapping `good`, and the marker
/// of the one problem it must give.
fn mapping_count_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "a wrong count in one section",
            swap(
                good,
                "| First reference | 3 | 1 | 1 | 1 |",
                "| First reference | 3 | 2 | 1 | 1 |",
            ),
            "line 1 of the summary table must be `First reference | 3 | 1 | 1 | 1`",
        ),
        (
            "a wrong number of items in one section",
            swap(good, "| Second reference | 3 |", "| Second reference | 4 |"),
            "line 2 of the summary table must be `Second reference | 3 | 1 | 1 | 1`",
        ),
        (
            "a wrong total",
            swap(
                good,
                "| Total | 6 | 2 | 2 | 2 |",
                "| Total | 6 | 2 | 2 | 3 |",
            ),
            "line 3 of the summary table must be `Total | 6 | 2 | 2 | 2`",
        ),
        (
            "a wrong count in the lead paragraph",
            swap(good, "2 met,", "3 met,"),
            "the lead paragraph must say `6 items, 2 met, 2 not applicable, 2 gaps`",
        ),
        (
            "no counts in the lead paragraph",
            swap(
                good,
                " On 2026-01-02: 6 items, 2 met,\n2 not applicable, 2 gaps.",
                "",
            ),
            "the lead paragraph must say",
        ),
        (
            "a summary line for no section",
            swap(
                good,
                "| Total | 6 | 2 | 2 | 2 |\n",
                "| Total | 6 | 2 | 2 | 2 |\n| Other | 1 | 1 | 0 | 0 |\n",
            ),
            "the summary table has the line `Other | 1 | 1 | 0 | 0`",
        ),
        (
            "a summary table with another header",
            swap(good, "| Reference | Items |", "| Source | Items |"),
            "the summary table must have the header",
        ),
        (
            "no summary table",
            swap(
                good,
                "| Reference | Items | Met | Not applicable | Gap |\n|---|---|---|---|---|\n\
                 | First reference | 3 | 1 | 1 | 1 |\n| Second reference | 3 | 1 | 1 | 1 |\n\
                 | Total | 6 | 2 | 2 | 2 |\n",
                "",
            ),
            "the page has no summary table",
        ),
    ]
}

/// Each defect of the gaps of the synthetic mapping `good`, and the marker
/// of the one problem it must give.
fn mapping_gap_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "a gap missing from `Gaps`",
            swap(
                good,
                "| B3 | Medium | A second person | Accepted: one maintainer |\n",
                "",
            ),
            "the gap `B3` must be listed once under `## Gaps`; found 0 times",
        ),
        (
            "a gap listed twice",
            swap(
                good,
                "| A3: limit | Low | A limit on one value | Later: decide |\n",
                "| A3: limit | Low | A limit on one value | Later: decide |\n\
                 | A3: limit | Low | A limit on one value | Later: decide |\n",
            ),
            "the gap `A3: limit` must be listed once under `## Gaps`; found 2 times",
        ),
        (
            "a `Gaps` line that is no gap",
            swap(
                good,
                "| B3 | Medium |",
                "| B1 | Low | Nothing | Later: nothing |\n| B3 | Medium |",
            ),
            "`B1` is listed under `## Gaps`",
        ),
        (
            "a `Gaps` line that is no item",
            swap(
                good,
                "| B3 | Medium |",
                "| C9 | Low | Nothing | Later: nothing |\n| B3 | Medium |",
            ),
            "`C9` is listed under `## Gaps`",
        ),
        (
            "an unknown severity",
            swap(good, "| A3: limit | Low |", "| A3: limit | Minor |"),
            "the gap `A3: limit` has the severity `Minor`",
        ),
        (
            "nothing said to be missing",
            swap(good, "| A second person |", "| |"),
            "the gap `B3` does not say what is missing",
        ),
        (
            "a plan that is none of the three",
            swap(good, "| Later: decide |", "| Decide some day |"),
            "the plan of the gap `A3: limit` must start with one of",
        ),
        (
            "no plan",
            swap(good, "| Accepted: one maintainer |", "| |"),
            "the plan of the gap `B3` must start with one of",
        ),
        (
            "a `Gaps` table with another header",
            swap(good, "| Item | Severity |", "| Item | Risk |"),
            "the table of `## Gaps` must have the header",
        ),
        (
            "no `Gaps` section",
            swap(good, "## Gaps\n", "## Open\n"),
            "`## Gaps` is missing or has no table",
        ),
    ]
}

/// A synthetic mapping with every published item of the three numbered
/// references, one line each.
fn published_items_page() -> String {
    let table = |reference: &str, items: Vec<String>| {
        let lines: String = items.iter().map(|item| published_line(item)).collect();
        format!(
            "## {reference}\n\n| Item | Disposition | What libSACM does, or why not | Evidence \
             |\n|---|---|---|---|\n{lines}\n"
        )
    };
    let risks = (1..=CICD_RISKS)
        .map(|n| format!("CICD-SEC-{n}: A risk"))
        .collect();
    let controls = SCVS_LEVEL_1
        .iter()
        .map(|id| format!("{id} A control"))
        .collect();
    // Chapters named as a requirement, as a list, as a rest and by a title.
    let chapters = (1..=ASVS_CHAPTERS)
        .map(|n| match n % 4 {
            0 => format!("V{n} A chapter"),
            1 => format!("V{n}.1.1"),
            2 => format!("V{n}.1.1, V{n}.2.3 (level 3)"),
            _ => format!("Rest of V{n}: V{n}.2.1 to V{n}.2.4"),
        })
        .collect();
    format!(
        "# A mapping\n\n{}{}{}",
        table("Top 10 CI/CD Security Risks", risks),
        table("SCVS 1.0, level 1", controls),
        table("ASVS 5.0", chapters)
    )
}

/// The line of the item `item` in `published_items_page`.
fn published_line(item: &str) -> String {
    format!("| {item} | Met | It is done | LIB-QA-001 |\n")
}

/// LIB-SEC-019: in the mapping `good`, an ASVS requirement id named twice,
/// a `Rest of` id in another chapter, a range that does not go up within one
/// section, and a `Rest of` part that is no id are each reported.
fn assert_asvs_id_controls(good: &str) {
    let with = |after: &str, item: &str| {
        let line = published_line(after);
        swap(good, &line, &format!("{line}{}", published_line(item)))
    };
    let rest = |n: u32, ids: &str| published_line(&format!("Rest of V{n}: {ids}"));
    let rest_with = |n: u32, ids: &str| {
        swap(
            good,
            &rest(n, &format!("V{n}.2.1 to V{n}.2.4")),
            &rest(n, ids),
        )
    };
    let mutations: [(&str, String, &str); 6] = [
        (
            "a `Rest of` id in another chapter",
            rest_with(3, "V3.2.1 to V3.2.4, V4.1.1"),
            "the ASVS item `Rest of V3` names `V4.1.1`, which is not in chapter `V3`",
        ),
        (
            "an id named by a `Rest of` line and by its own line",
            with("V6.1.1, V6.2.3 (level 3)", "Rest of V6: V6.1.1, V6.2.1"),
            "the ASVS requirement `V6.1.1` is named 2 times",
        ),
        (
            "an id inside a `Rest of` range named by its own line",
            with("Rest of V11: V11.2.1 to V11.2.4", "V11.2.2"),
            "the ASVS requirement `V11.2.2` is named 2 times",
        ),
        (
            "a range that goes down",
            rest_with(7, "V7.2.4 to V7.2.1"),
            "the ASVS range `V7.2.4 to V7.2.1` must go up within one section",
        ),
        (
            "a range across two sections",
            rest_with(15, "V15.2.1 to V15.3.4"),
            "the ASVS range `V15.2.1 to V15.3.4` must go up within one section",
        ),
        (
            "a `Rest of` part that is no id",
            rest_with(3, "V3.2.1 to V3.2.4, and the rest"),
            "`and the rest` in the ASVS item `Rest of V3: V3.2.1 to V3.2.4, and the rest` is no \
             requirement id or range",
        ),
    ];
    assert_each_reported("LIB-SEC-019", published_item_problems, good, &mutations);
}

/// LIB-SEC-019: each missing, repeated or unpublished item is reported.
fn assert_published_item_controls() {
    let good = published_items_page();
    assert_eq!(
        published_item_problems(&good),
        Vec::<String>::new(),
        "LIB-SEC-019: a mapping with each CI/CD risk, each SCVS level 1 control and each ASVS \
         chapter has no problem"
    );
    let without = |item: &str| swap(&good, &published_line(item), "");
    let twice = |item: &str| {
        let line = published_line(item);
        swap(&good, &line, &format!("{line}{line}"))
    };
    let with = |after: &str, item: &str| {
        let line = published_line(after);
        swap(&good, &line, &format!("{line}{}", published_line(item)))
    };
    let mutations: [(&str, String, &str); 11] = [
        (
            "a missing `CICD-SEC-7`",
            without("CICD-SEC-7: A risk"),
            "`CICD-SEC-7:` must start exactly one item of the CI/CD risks; found 0",
        ),
        (
            "a missing `CICD-SEC-1`, which `CICD-SEC-10` does not stand for",
            without("CICD-SEC-1: A risk"),
            "`CICD-SEC-1:` must start exactly one item of the CI/CD risks; found 0",
        ),
        (
            "a CI/CD risk given twice",
            twice("CICD-SEC-3: A risk"),
            "`CICD-SEC-3:` must start exactly one item of the CI/CD risks; found 2",
        ),
        (
            "a CI/CD item that is no risk",
            with("CICD-SEC-10: A risk", "CICD-SEC-11: A risk"),
            "the CI/CD item `CICD-SEC-11: A risk` does not start with",
        ),
        (
            "a missing SCVS control",
            without("4.11 A control"),
            "the SCVS level 1 control `4.11` must start exactly one item; found 0",
        ),
        (
            "a missing SCVS control whose id starts another",
            without("1.1 A control"),
            "the SCVS level 1 control `1.1` must start exactly one item; found 0",
        ),
        (
            "an SCVS control given twice",
            twice("2.8 A control"),
            "the SCVS level 1 control `2.8` must start exactly one item; found 2",
        ),
        (
            "an SCVS control that is not level 1",
            with("1.4 A control", "1.5 A control"),
            "the SCVS item starting `1.5` is no level 1 control",
        ),
        (
            "a missing ASVS chapter named by a title",
            without("V8 A chapter"),
            "no ASVS item names chapter `V8`",
        ),
        (
            "a missing ASVS chapter named by a requirement, which `V17` does not stand for",
            without("V1.1.1"),
            "no ASVS item names chapter `V1`",
        ),
        (
            "an ASVS chapter that does not exist",
            with("V17.1.1", "V18.1.1"),
            "an ASVS item names `V18`",
        ),
    ];
    assert_each_reported("LIB-SEC-019", published_item_problems, &good, &mutations);
    assert_asvs_id_controls(&good);
    let none = swap(&good, "## SCVS 1.0, level 1\n", "## SCVS 1.0\n");
    assert_eq!(
        published_item_problems(&none).len(),
        SCVS_LEVEL_1.len(),
        "LIB-SEC-019: without the SCVS section each of its controls is reported missing"
    );
}

// ---------------------------------------------------------------------------
// LIB-SEC-020: the OpenSSF Best Practices answers (slice 0114)
// ---------------------------------------------------------------------------

/// The `#` and `##` headings of the `OpenSSF` answers, in order.
const OPENSSF_HEADINGS: [&str; 10] = [
    "# OpenSSF Best Practices: answers for the passing badge",
    "## Unmet",
    "## By hand",
    "## Basics",
    "## Change Control",
    "## Reporting",
    "## Quality",
    "## Security",
    "## Analysis",
    "## Sources",
];

/// The 67 passing criteria, `(group, id, level)`, in the published order:
/// `criteria/criteria.yml`, level 0, of `coreinfrastructure/best-practices-badge`,
/// as fetched on 2026-12-08.
const OPENSSF_CRITERIA: [(&str, &str, &str); 67] = [
    ("Basics", "description_good", "MUST"),
    ("Basics", "interact", "MUST"),
    ("Basics", "contribution", "MUST"),
    ("Basics", "contribution_requirements", "SHOULD"),
    ("Basics", "floss_license", "MUST"),
    ("Basics", "floss_license_osi", "SUGGESTED"),
    ("Basics", "license_location", "MUST"),
    ("Basics", "documentation_basics", "MUST"),
    ("Basics", "documentation_interface", "MUST"),
    ("Basics", "sites_https", "MUST"),
    ("Basics", "discussion", "MUST"),
    ("Basics", "english", "SHOULD"),
    ("Basics", "maintained", "MUST"),
    ("Change Control", "repo_public", "MUST"),
    ("Change Control", "repo_track", "MUST"),
    ("Change Control", "repo_interim", "MUST"),
    ("Change Control", "repo_distributed", "SUGGESTED"),
    ("Change Control", "version_unique", "MUST"),
    ("Change Control", "version_semver", "SUGGESTED"),
    ("Change Control", "version_tags", "SUGGESTED"),
    ("Change Control", "release_notes", "MUST"),
    ("Change Control", "release_notes_vulns", "MUST"),
    ("Reporting", "report_process", "MUST"),
    ("Reporting", "report_tracker", "SHOULD"),
    ("Reporting", "report_responses", "MUST"),
    ("Reporting", "enhancement_responses", "SHOULD"),
    ("Reporting", "report_archive", "MUST"),
    ("Reporting", "vulnerability_report_process", "MUST"),
    ("Reporting", "vulnerability_report_private", "MUST"),
    ("Reporting", "vulnerability_report_response", "MUST"),
    ("Quality", "build", "MUST"),
    ("Quality", "build_common_tools", "SUGGESTED"),
    ("Quality", "build_floss_tools", "SHOULD"),
    ("Quality", "test", "MUST"),
    ("Quality", "test_invocation", "SHOULD"),
    ("Quality", "test_most", "SUGGESTED"),
    ("Quality", "test_continuous_integration", "SUGGESTED"),
    ("Quality", "test_policy", "MUST"),
    ("Quality", "tests_are_added", "MUST"),
    ("Quality", "tests_documented_added", "SUGGESTED"),
    ("Quality", "warnings", "MUST"),
    ("Quality", "warnings_fixed", "MUST"),
    ("Quality", "warnings_strict", "SUGGESTED"),
    ("Security", "know_secure_design", "MUST"),
    ("Security", "know_common_errors", "MUST"),
    ("Security", "crypto_published", "MUST"),
    ("Security", "crypto_call", "SHOULD"),
    ("Security", "crypto_floss", "MUST"),
    ("Security", "crypto_keylength", "MUST"),
    ("Security", "crypto_working", "MUST"),
    ("Security", "crypto_weaknesses", "SHOULD"),
    ("Security", "crypto_pfs", "SHOULD"),
    ("Security", "crypto_password_storage", "MUST"),
    ("Security", "crypto_random", "MUST"),
    ("Security", "delivery_mitm", "MUST"),
    ("Security", "delivery_unsigned", "MUST"),
    ("Security", "vulnerabilities_fixed_60_days", "MUST"),
    ("Security", "vulnerabilities_critical_fixed", "SHOULD"),
    ("Security", "no_leaked_credentials", "MUST"),
    ("Analysis", "static_analysis", "MUST"),
    (
        "Analysis",
        "static_analysis_common_vulnerabilities",
        "SUGGESTED",
    ),
    ("Analysis", "static_analysis_fixed", "MUST"),
    ("Analysis", "static_analysis_often", "SUGGESTED"),
    ("Analysis", "dynamic_analysis", "SUGGESTED"),
    ("Analysis", "dynamic_analysis_unsafe", "SUGGESTED"),
    (
        "Analysis",
        "dynamic_analysis_enable_assertions",
        "SUGGESTED",
    ),
    ("Analysis", "dynamic_analysis_fixed", "MUST"),
];

/// The 27 passing criteria that may be answered `N/A`.
const OPENSSF_NA_ALLOWED: [&str; 27] = [
    "documentation_basics",
    "documentation_interface",
    "release_notes",
    "release_notes_vulns",
    "vulnerability_report_private",
    "vulnerability_report_response",
    "build",
    "build_common_tools",
    "build_floss_tools",
    "warnings",
    "warnings_fixed",
    "warnings_strict",
    "crypto_published",
    "crypto_call",
    "crypto_floss",
    "crypto_keylength",
    "crypto_working",
    "crypto_weaknesses",
    "crypto_pfs",
    "crypto_password_storage",
    "crypto_random",
    "static_analysis",
    "static_analysis_common_vulnerabilities",
    "static_analysis_fixed",
    "static_analysis_often",
    "dynamic_analysis_unsafe",
    "dynamic_analysis_fixed",
];

/// The header of a table of answers.
const ANSWERS_HEADER: [&str; 4] = ["Criterion", "Level", "Answer", "Justification to paste"];

/// The answers to a criterion, in the order the lead counts them.
const ANSWERS: [&str; 3] = ["Met", "N/A", "Unmet"];

/// The start of a URL of a file or directory of the repository on `main`.
const REPOSITORY_MAIN: [&str; 2] = [
    "https://github.com/lasrod/libSACM/blob/main/",
    "https://github.com/lasrod/libSACM/tree/main/",
];

/// Where the repository's issues are.
const ISSUES_URL: &str = "https://github.com/lasrod/libSACM/issues";

/// An answer of the page: the group it is under, and the cells of its line.
struct Answer {
    group: String,
    /// The first cell, as written.
    criterion: String,
    level: String,
    /// The answer given: the third cell.
    given: String,
    justification: String,
}

impl Answer {
    /// The criterion's id: the first cell without its backticks, if it is
    /// one code span.
    fn id(&self) -> Option<&str> {
        self.criterion
            .strip_prefix('`')
            .and_then(|rest| rest.strip_suffix('`'))
            .filter(|id| !id.is_empty() && !id.contains('`'))
    }

    /// The first cell without backticks around it: the criterion the line
    /// is counted under, in backticks or not.
    fn name(&self) -> &str {
        self.criterion.trim_matches('`')
    }
}

/// The groups of `criteria`, in order, each once.
fn criteria_groups<'a>(criteria: &[(&'a str, &str, &str)]) -> Vec<&'a str> {
    let mut groups: Vec<&str> = Vec::new();
    for &(group, _, _) in criteria {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    groups
}

/// The answers of `page`, in order: the lines of the table of each group of
/// `criteria`. A group without a section or a table has none.
fn answers(page: &str, criteria: &[(&str, &str, &str)]) -> Vec<Answer> {
    criteria_groups(criteria)
        .into_iter()
        .flat_map(|group| {
            section_table(page, &format!("## {group}"))
                .map(|(_, rows)| rows)
                .unwrap_or_default()
                .into_iter()
                .map(move |row| Answer {
                    group: group.to_owned(),
                    criterion: cell(&row, 0).to_owned(),
                    level: cell(&row, 1).to_owned(),
                    given: cell(&row, 2).to_owned(),
                    justification: cell(&row, 3).to_owned(),
                })
        })
        .collect()
}

/// LIB-SEC-020: what is wrong with the criteria `page` answers, against the
/// pinned `criteria`.
///
/// - Each group has a table with the header of `ANSWERS_HEADER`.
/// - Each first cell is a pinned id in backticks; each pinned id is answered
///   once, under its group, with its level.
/// - The ids are in the pinned order.
fn criteria_problems(page: &str, criteria: &[(&str, &str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    for group in criteria_groups(criteria) {
        match section_table(page, &format!("## {group}")) {
            None => problems.push(format!("`## {group}` is missing or has no table")),
            Some((header, _)) => require(
                &mut problems,
                header == ANSWERS_HEADER,
                format!(
                    "the table of `## {group}` must have the header {ANSWERS_HEADER:?}; found \
                     {header:?}"
                ),
            ),
        }
    }
    let answers = answers(page, criteria);
    for answer in &answers {
        let pinned = answer
            .id()
            .and_then(|id| criteria.iter().find(|(_, pinned, _)| *pinned == id));
        let Some((group, id, level)) = pinned else {
            problems.push(format!(
                "{}: the first cell `{}` is not a passing criterion's id in backticks",
                answer.group, answer.criterion
            ));
            continue;
        };
        require(
            &mut problems,
            answer.group == *group,
            format!(
                "`{id}` is under `## {}`; its group is `{group}`",
                answer.group
            ),
        );
        require(
            &mut problems,
            answer.level == *level,
            format!("`{id}` has the level `{}`; it is a {level}", answer.level),
        );
    }
    let mut given: Vec<&str> = Vec::new();
    for id in answers.iter().filter_map(Answer::id) {
        if !given.contains(&id) {
            given.push(id);
        }
    }
    for &(_, id, _) in criteria {
        let found = answers.iter().filter(|answer| answer.name() == id).count();
        require(
            &mut problems,
            found == 1,
            format!("the criterion `{id}` must be answered once; found {found} times"),
        );
    }
    let pinned_order: Vec<&str> = criteria
        .iter()
        .map(|(_, id, _)| *id)
        .filter(|id| given.contains(id))
        .collect();
    let page_order: Vec<&str> = given
        .into_iter()
        .filter(|id| pinned_order.contains(id))
        .collect();
    if let Some((found, pinned)) = page_order
        .iter()
        .zip(&pinned_order)
        .find(|(found, pinned)| found != pinned)
    {
        problems.push(format!(
            "the criteria are out of order: `{found}` stands where `{pinned}` belongs"
        ));
    }
    problems
}

/// LIB-SEC-020: what is wrong with the answers of `page`: an answer that is
/// none of `ANSWERS`, `N/A` on a criterion that is not in `na_allowed`, an
/// empty justification, and a `Met` justification without an `https://` URL.
fn answer_problems(
    page: &str,
    criteria: &[(&str, &str, &str)],
    na_allowed: &[&str],
) -> Vec<String> {
    let mut problems = Vec::new();
    for answer in answers(page, criteria) {
        let name = &answer.criterion;
        if !ANSWERS.contains(&answer.given.as_str()) {
            problems.push(format!(
                "{name} has the unknown answer `{}`; one of {ANSWERS:?}",
                answer.given
            ));
        } else if answer.given == "N/A" && !answer.id().is_some_and(|id| na_allowed.contains(&id)) {
            problems.push(format!(
                "{name} is answered `N/A`, which the criterion does not allow"
            ));
        } else if answer.justification.is_empty() {
            problems.push(format!("{name} has no justification"));
        } else if answer.given == "Met" && !answer.justification.contains("https://") {
            problems.push(format!(
                "{name} is answered `Met` without a URL (`https://`) in its justification"
            ));
        }
    }
    problems
}

/// The repository paths the URLs of `text` name on `main`: what follows
/// `/blob/main/` or `/tree/main/`, up to the URL's end, without its query,
/// its fragment and a sentence's punctuation. In order, each once.
fn repository_paths(text: &str) -> Vec<String> {
    let mut paths: Vec<(usize, String)> = REPOSITORY_MAIN
        .iter()
        .flat_map(|start| {
            text.match_indices(start).map(|(at, _)| {
                let rest = &text[at + start.len()..];
                let end = rest
                    .find(|c: char| c.is_whitespace() || "|)>]`\"'".contains(c))
                    .unwrap_or(rest.len());
                let url = &rest[..end];
                let path = url.find(['#', '?']).map_or(url, |cut| &url[..cut]);
                (
                    at,
                    path.trim_end_matches(['.', ',', ';', ':', '/']).to_owned(),
                )
            })
        })
        .collect();
    paths.sort();
    let mut seen = BTreeSet::new();
    paths
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

/// LIB-SEC-020: the repository URLs of `text` that name no path, or a path
/// for which `exists` is false; and each URL that names a path of the
/// repository in a form [`repository_paths`] does not read, so that its path
/// would go unchecked ([`unchecked_repository_urls`]).
fn repository_url_problems(text: &str, exists: impl Fn(&str) -> bool) -> Vec<String> {
    repository_paths(text)
        .into_iter()
        .filter(|path| path.is_empty() || !exists(path))
        .map(|path| {
            format!(
                "a URL names `{path}` on `main`, which is no file or directory of the repository"
            )
        })
        .chain(unchecked_repository_urls(text))
        .collect()
}

/// The kinds of `github.com` URL of the repository that name a path on a
/// ref: `<repository>/<kind>/<ref>/<path>`.
const PATH_URL_KINDS: [&str; 5] = ["blob", "tree", "raw", "blame", "edit"];

/// LIB-SEC-020: each URL of `text` that names a path of the repository other
/// than as `blob/main/` or `tree/main/` under [`REPOSITORY_MAIN`]'s spelling:
/// on another ref (`blob/v0.6.0/`), as another kind (`raw/main/`), with the
/// owner or the name in other letters (GitHub reads them without case), or on
/// `raw.githubusercontent.com`. Its path would not be checked.
fn unchecked_repository_urls(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    for host in [
        "://github.com/lasrod/libsacm/",
        "://raw.githubusercontent.com/lasrod/libsacm/",
    ] {
        for (at, _) in lower.match_indices(host) {
            let start = lower[..at]
                .rfind(|c: char| !c.is_ascii_alphabetic())
                .map_or(0, |before| before + 1);
            let rest = &text[start..];
            let end = rest
                .find(|c: char| c.is_whitespace() || "|)>]`\"'".contains(c))
                .unwrap_or(rest.len());
            let url = rest[..end].trim_end_matches(['.', ',', ';', ':']);
            let kind = lower[at + host.len()..]
                .split(['/', '#', '?'])
                .next()
                .unwrap_or("");
            let names_path = host.starts_with("://raw.") || PATH_URL_KINDS.contains(&kind);
            if names_path && !REPOSITORY_MAIN.iter().any(|main| url.starts_with(main)) {
                found.push((
                    start,
                    format!(
                        "the URL `{url}` names a path of the repository that is not checked: \
                         write it under `{}` or `{}`",
                        REPOSITORY_MAIN[0], REPOSITORY_MAIN[1]
                    ),
                ));
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, problem)| problem).collect()
}

/// The criterion each list item of the Markdown `section` lists: its first
/// code span. An item without a code span lists none.
fn listed_criteria(section: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut in_item = false;
    for line in section.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            items.push(trimmed.to_owned());
            in_item = true;
        } else if trimmed.is_empty() || !line.starts_with(' ') {
            in_item = false;
        } else if in_item {
            if let Some(item) = items.last_mut() {
                item.push(' ');
                item.push_str(trimmed);
            }
        }
    }
    items
        .iter()
        .filter_map(|item| item.split('`').nth(1))
        .map(str::to_owned)
        .collect()
}

/// LIB-SEC-020: what is wrong with the `## Unmet` section of `page`: a
/// criterion answered `Unmet` that no list item of the section lists, a
/// listed criterion that is not answered `Unmet`, and, with none unmet, a
/// section that does not start with `None.`.
fn unmet_problems(page: &str, criteria: &[(&str, &str, &str)]) -> Vec<String> {
    let Some(section) = markdown_section(page, "## Unmet") else {
        return vec!["`## Unmet` is missing".to_owned()];
    };
    let listed = listed_criteria(&section);
    let unmet: Vec<String> = answers(page, criteria)
        .iter()
        .filter(|answer| answer.given == "Unmet")
        .map(|answer| answer.id().unwrap_or(&answer.criterion).to_owned())
        .collect();
    let mut problems = Vec::new();
    for id in &unmet {
        let found = listed.iter().filter(|listed| *listed == id).count();
        require(
            &mut problems,
            found == 1,
            format!(
                "`{id}` is answered `Unmet` and must be listed once under `## Unmet`, with its \
                 fix; found {found} times"
            ),
        );
    }
    for id in listed.iter().filter(|id| !unmet.contains(id)) {
        problems.push(format!(
            "`{id}` is listed under `## Unmet` but is not answered `Unmet`"
        ));
    }
    require(
        &mut problems,
        !unmet.is_empty() || section.trim_start().starts_with("None."),
        "no criterion is answered `Unmet`, so `## Unmet` must start with `None.`",
    );
    require(
        &mut problems,
        unmet.is_empty() || !section.trim_start().starts_with("None."),
        "`## Unmet` starts with `None.`, but a criterion is answered `Unmet`",
    );
    problems
}

/// LIB-SEC-020: whether the text of `page` before its first section says
/// `N Met, N N/A, N Unmet` with the counts of its tables.
fn answer_count_problems(page: &str, criteria: &[(&str, &str, &str)]) -> Vec<String> {
    let answers = answers(page, criteria);
    let counts: Vec<usize> = ANSWERS
        .iter()
        .map(|kind| {
            answers
                .iter()
                .filter(|answer| answer.given == *kind)
                .count()
        })
        .collect();
    let said = counted_phrase(lead(page), &ANSWERS);
    let mut problems = Vec::new();
    require(
        &mut problems,
        said.as_ref() == Some(&counts),
        format!(
            "the lead paragraph must say `{} Met, {} N/A, {} Unmet`, as the tables count; found \
             {said:?}",
            counts[0], counts[1], counts[2]
        ),
    );
    problems
}

/// The `OpenSSF` answers; a missing page fails the test with LIB-SEC-020's
/// message.
fn openssf_page() -> String {
    read_for(
        "LIB-SEC-020",
        OPENSSF_PAGE,
        "it holds the answers to the OpenSSF Best Practices criteria",
    )
}

#[test]
fn lib_sec_020_the_page_answers_every_passing_criterion_once_in_order() {
    let page = openssf_page();
    assert_eq!(
        top_headings(&page),
        OPENSSF_HEADINGS,
        "LIB-SEC-020: the `#` and `##` headings of {OPENSSF_PAGE} must be exactly these, in order"
    );
    let found = answers(&page, &OPENSSF_CRITERIA).len();
    let problems = criteria_problems(&page, &OPENSSF_CRITERIA);
    assert!(
        problems.is_empty() && found == OPENSSF_CRITERIA.len(),
        "LIB-SEC-020: {OPENSSF_PAGE} must answer each of the {} passing criteria once, in the \
         published order, under its group, with its level and its id in backticks; it has \
         {found} answers. Found: {problems:#?}",
        OPENSSF_CRITERIA.len()
    );
}

#[test]
fn lib_sec_020_each_answer_is_allowed_and_a_met_answer_has_a_url() {
    let unpinned: Vec<&str> = OPENSSF_NA_ALLOWED
        .into_iter()
        .filter(|id| !OPENSSF_CRITERIA.iter().any(|(_, pinned, _)| pinned == id))
        .collect();
    assert!(
        unpinned.is_empty(),
        "LIB-SEC-020: setup: each criterion that allows `N/A` is a passing criterion; not one: \
         {unpinned:?}"
    );
    let page = openssf_page();
    assert_eq!(
        answers(&page, &OPENSSF_CRITERIA).len(),
        OPENSSF_CRITERIA.len(),
        "LIB-SEC-020: setup: the answers of {OPENSSF_PAGE} were not read"
    );
    let problems = answer_problems(&page, &OPENSSF_CRITERIA, &OPENSSF_NA_ALLOWED);
    assert!(
        problems.is_empty(),
        "LIB-SEC-020: each answer of {OPENSSF_PAGE} must be one of {ANSWERS:?}, `N/A` only \
         where the criterion allows it, with a justification, and a `Met` justification must \
         hold a URL. Found: {problems:#?}"
    );
}

#[test]
fn lib_sec_020_every_repository_url_names_a_path_that_exists() {
    let page = openssf_page();
    let paths = repository_paths(&page);
    assert!(
        paths.len() >= 10,
        "LIB-SEC-020: setup: the repository URLs of {OPENSSF_PAGE} were not read: {paths:?}"
    );
    let problems = repository_url_problems(&page, |path| repository_root().join(path).exists());
    assert!(
        problems.is_empty(),
        "LIB-SEC-020: each URL of {OPENSSF_PAGE} into the repository's `main` must name a file \
         or directory that exists. Found: {problems:#?}"
    );
}

#[test]
fn lib_sec_020_unmet_criteria_are_listed_under_unmet_and_the_counts_agree() {
    let page = openssf_page();
    assert_eq!(
        answers(&page, &OPENSSF_CRITERIA).len(),
        OPENSSF_CRITERIA.len(),
        "LIB-SEC-020: setup: the answers of {OPENSSF_PAGE} were not read"
    );
    let unmet = unmet_problems(&page, &OPENSSF_CRITERIA);
    assert!(
        unmet.is_empty(),
        "LIB-SEC-020: `## Unmet` of {OPENSSF_PAGE} must list, in list items, exactly the \
         criteria answered `Unmet`, or start with `None.`. Found: {unmet:#?}"
    );
    let counts = answer_count_problems(&page, &OPENSSF_CRITERIA);
    assert!(
        counts.is_empty(),
        "LIB-SEC-020: the lead paragraph of {OPENSSF_PAGE} must give the counts of its tables. \
         Found: {counts:#?}"
    );
}

#[test]
fn lib_sec_020_the_readme_and_contributing_say_how_to_report_and_contribute() {
    let readme = read_for("LIB-SEC-020", "README.md", "it says where to report a bug");
    assert!(
        link_destinations(&readme)
            .iter()
            .any(|dest| dest == ISSUES_URL),
        "LIB-SEC-020: README.md must link {ISSUES_URL}, where bugs are reported (OpenSSF \
         `interact`)"
    );
    let contributing = read_for(
        "LIB-SEC-020",
        "CONTRIBUTING.md",
        "it says how to contribute",
    );
    let Some(section) = markdown_section(&contributing, "## How to contribute") else {
        panic!("LIB-SEC-020: CONTRIBUTING.md must have a `## How to contribute` section");
    };
    let links = link_destinations(&section);
    let missing: Vec<&str> = [
        ("the words `pull request`", section.contains("pull request")),
        (
            "a link to the issues",
            links.iter().any(|dest| dest == ISSUES_URL),
        ),
        (
            "a link to SECURITY.md",
            links.iter().any(|dest| dest == "SECURITY.md"),
        ),
    ]
    .into_iter()
    .filter(|(_, found)| !found)
    .map(|(what, _)| what)
    .collect();
    assert!(
        missing.is_empty(),
        "LIB-SEC-020: `## How to contribute` of CONTRIBUTING.md must say how to contribute \
         (OpenSSF `contribution`); missing {missing:?}"
    );
}

#[test]
fn lib_sec_020_the_security_index_and_the_docs_map_link_the_page() {
    let index = read_for(
        "LIB-SEC-020",
        SECURITY_INDEX,
        "it is the index of security evidence",
    );
    assert!(
        link_destinations(&index)
            .iter()
            .any(|dest| dest == "openssf-best-practices.md"),
        "LIB-SEC-020: {SECURITY_INDEX} must link `openssf-best-practices.md`"
    );
    let docs = read_for(
        "LIB-SEC-020",
        "docs/README.md",
        "it is the documentation map",
    );
    assert!(
        link_destinations(&docs)
            .iter()
            .any(|dest| dest == "security/openssf-best-practices.md"),
        "LIB-SEC-020: docs/README.md must link `security/openssf-best-practices.md`"
    );
}

/// Three made-up criteria in two groups.
const ANSWER_CRITERIA: [(&str, &str, &str); 3] = [
    ("First", "alpha", "MUST"),
    ("First", "beta", "SHOULD"),
    ("Second", "gamma", "SUGGESTED"),
];

/// The made-up criterion that may be answered `N/A`.
const ANSWER_NA_ALLOWED: [&str; 1] = ["beta"];

/// Synthetic answers to the three made-up criteria.
const ANSWER_PAGE: &str = "# Answers

The answer for each of the 3 criteria. On 2026-01-02: 2 Met, 1 N/A,
0 Unmet.

## Unmet

None. One answer is the maintainer's own: `alpha`.

## First

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `alpha` | MUST | Met | The README says so: https://github.com/lasrod/libSACM/blob/main/README.md |
| `beta` | SHOULD | N/A | Nothing is encrypted. |

## Second

| Criterion | Level | Answer | Justification to paste |
|---|---|---|---|
| `gamma` | SUGGESTED | Met | See \"Tests\" in https://github.com/lasrod/libSACM/tree/main/docs#tests |

## Sources

- The criteria, from <https://example.org/criteria>.
";

/// Whether `path` is a path of the synthetic repository. The empty path is
/// its root, which exists, as the real repository's does.
fn answer_path_exists(path: &str) -> bool {
    ["", "README.md", "docs", "docs/a.md"].contains(&path)
}

#[test]
fn lib_sec_020_the_checks_report_each_defect_of_the_answers() {
    let good = ANSWER_PAGE;
    let all = |page: &str| -> Vec<String> {
        [
            criteria_problems(page, &ANSWER_CRITERIA),
            answer_problems(page, &ANSWER_CRITERIA, &ANSWER_NA_ALLOWED),
            repository_url_problems(page, answer_path_exists),
            unmet_problems(page, &ANSWER_CRITERIA),
            answer_count_problems(page, &ANSWER_CRITERIA),
        ]
        .concat()
    };
    assert_eq!(
        all(good),
        Vec::<String>::new(),
        "LIB-SEC-020: answers to each criterion once, in order, allowed, with URLs to paths \
         that exist and the right counts have no problem"
    );
    assert_eq!(
        repository_paths(good),
        ["README.md", "docs"],
        "LIB-SEC-020: the repository paths are read without a fragment"
    );
    assert_each_reported(
        "LIB-SEC-020",
        |page| criteria_problems(page, &ANSWER_CRITERIA),
        good,
        &criteria_mutations(good),
    );
    assert_each_reported(
        "LIB-SEC-020",
        |page| answer_problems(page, &ANSWER_CRITERIA, &ANSWER_NA_ALLOWED),
        good,
        &answer_mutations(good),
    );
    assert_repository_url_controls(good);
    assert_unmet_controls(good);
}

/// Each defect of the criteria of the synthetic answers `good`, and the
/// marker of the one problem it must give.
fn criteria_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    let beta = "| `beta` | SHOULD | N/A | Nothing is encrypted. |\n";
    let alpha = "| `alpha` | MUST | Met | The README says so: \
                 https://github.com/lasrod/libSACM/blob/main/README.md |\n";
    vec![
        (
            "a missing criterion",
            swap(good, beta, ""),
            "the criterion `beta` must be answered once; found 0 times",
        ),
        (
            "a criterion given twice",
            swap(good, beta, &format!("{beta}{beta}")),
            "the criterion `beta` must be answered once; found 2 times",
        ),
        (
            "a criterion out of order",
            swap(good, &format!("{alpha}{beta}"), &format!("{beta}{alpha}")),
            "the criteria are out of order: `beta` stands where `alpha` belongs",
        ),
        (
            "a wrong level",
            swap(good, "| `gamma` | SUGGESTED |", "| `gamma` | MUST |"),
            "`gamma` has the level `MUST`; it is a SUGGESTED",
        ),
        (
            "a criterion under another group",
            swap(good, beta, "").replace(
                "| `gamma` | SUGGESTED |",
                "| `beta` | SHOULD | N/A | Nothing is encrypted. |\n| `gamma` | SUGGESTED |",
            ),
            "`beta` is under `## Second`; its group is `First`",
        ),
        (
            "an id without backticks",
            swap(good, "| `gamma` |", "| gamma |"),
            "the first cell `gamma` is not a passing criterion's id in backticks",
        ),
        (
            "a table with another header",
            swap(
                good,
                "## Second\n\n| Criterion | Level | Answer | Justification to paste |",
                "## Second\n\n| Criterion | Level | Answer | Why |",
            ),
            "the table of `## Second` must have the header",
        ),
    ]
}

/// Each defect of an answer of the synthetic answers `good`, and the marker
/// of the one problem it must give.
fn answer_mutations(good: &str) -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "`N/A` where the criterion does not allow it",
            swap(
                good,
                "| `gamma` | SUGGESTED | Met |",
                "| `gamma` | SUGGESTED | N/A |",
            ),
            "`gamma` is answered `N/A`, which the criterion does not allow",
        ),
        (
            "a `Met` without a URL",
            swap(
                good,
                "The README says so: https://github.com/lasrod/libSACM/blob/main/README.md",
                "The README says so",
            ),
            "`alpha` is answered `Met` without a URL",
        ),
        (
            "a `Met` with an `http://` URL",
            swap(
                good,
                "https://github.com/lasrod/libSACM/tree",
                "http://github.com/lasrod/libSACM/tree",
            ),
            "`gamma` is answered `Met` without a URL",
        ),
        (
            "an unknown answer",
            swap(
                good,
                "| `beta` | SHOULD | N/A |",
                "| `beta` | SHOULD | Partly |",
            ),
            "`beta` has the unknown answer `Partly`",
        ),
        (
            "an empty justification",
            swap(good, "| Nothing is encrypted. |", "| |"),
            "`beta` has no justification",
        ),
    ]
}

/// LIB-SEC-020: a repository URL to a path that does not exist is reported.
fn assert_repository_url_controls(good: &str) {
    assert_each_reported(
        "LIB-SEC-020",
        |page| repository_url_problems(page, answer_path_exists),
        good,
        &[
            (
                "a URL to a file that does not exist",
                swap(good, "blob/main/README.md", "blob/main/READYOU.md"),
                "a URL names `READYOU.md` on `main`",
            ),
            (
                "a URL to a directory that does not exist",
                swap(good, "tree/main/docs#tests", "tree/main/doc#tests"),
                "a URL names `doc` on `main`",
            ),
            (
                "a URL to no path",
                swap(good, "tree/main/docs#tests", "tree/main/#tests"),
                "a URL names `` on `main`",
            ),
            (
                "a URL to a missing file, in a link of the prose",
                swap(
                    good,
                    "<https://example.org/criteria>",
                    "[the list](https://github.com/lasrod/libSACM/blob/main/docs/b.md).",
                ),
                "a URL names `docs/b.md` on `main`",
            ),
            (
                "a URL on another ref",
                swap(good, "blob/main/README.md", "blob/v0.6.0/READYOU.md"),
                "the URL `https://github.com/lasrod/libSACM/blob/v0.6.0/READYOU.md` names a path \
                 of the repository that is not checked",
            ),
            (
                "a URL with the repository's name in other letters",
                swap(
                    good,
                    "libSACM/blob/main/README.md",
                    "LibSacm/blob/main/READYOU.md",
                ),
                "the URL `https://github.com/lasrod/LibSacm/blob/main/READYOU.md` names a path",
            ),
            (
                "a `raw/main` URL",
                swap(good, "blob/main/README.md", "raw/main/READYOU.md"),
                "the URL `https://github.com/lasrod/libSACM/raw/main/READYOU.md` names a path",
            ),
            (
                "a URL on raw.githubusercontent.com",
                swap(
                    good,
                    "https://github.com/lasrod/libSACM/blob/main/README.md",
                    "https://raw.githubusercontent.com/lasrod/libSACM/main/READYOU.md",
                ),
                "the URL `https://raw.githubusercontent.com/lasrod/libSACM/main/READYOU.md` names \
                 a path",
            ),
        ],
    );
    assert_repository_url_reading();
}

/// LIB-SEC-020: a repository URL that names no path gives no problem, and
/// what ends a URL is not part of its path.
fn assert_repository_url_reading() {
    for text in [
        "https://github.com/lasrod/libSACM",
        "https://github.com/lasrod/libSACM/issues?q=is%3Aissue",
        "https://github.com/lasrod/libSACM/commits/main",
        "<https://github.com/lasrod/libSACM/releases>, https://github.com/lasrod/libSACM/tags.",
    ] {
        assert_eq!(
            repository_url_problems(text, |_| false),
            Vec::<String>::new(),
            "LIB-SEC-020: `{text}` names no path of the repository"
        );
    }
    // What ends a URL is not part of its path.
    for (what, text) in [
        (
            "a query",
            "https://github.com/lasrod/libSACM/blob/main/docs/a.md?plain=1",
        ),
        (
            "a full stop",
            "See https://github.com/lasrod/libSACM/blob/main/docs/a.md.",
        ),
        (
            "a link's end",
            "[a](https://github.com/lasrod/libSACM/blob/main/docs/a.md)",
        ),
        (
            "a cell's end",
            "| https://github.com/lasrod/libSACM/blob/main/docs/a.md|",
        ),
        (
            "a directory's slash",
            "https://github.com/lasrod/libSACM/tree/main/docs/a.md/",
        ),
    ] {
        assert_eq!(
            repository_paths(text),
            ["docs/a.md"],
            "LIB-SEC-020: the path of a repository URL ends before {what}"
        );
    }
    assert_eq!(
        repository_paths("https://github.com/lasrod/libSACM/issues and /commits/main"),
        Vec::<String>::new(),
        "LIB-SEC-020: a URL that is not under `blob/main` or `tree/main` names no path"
    );
}

/// LIB-SEC-020: an unmet criterion that is not listed, a listed one that is
/// not unmet, and a wrong count are reported.
fn assert_unmet_controls(good: &str) {
    let unmet = swap(
        good,
        "| `gamma` | SUGGESTED | Met |",
        "| `gamma` | SUGGESTED | Unmet |",
    );
    let listed = swap(
        &unmet,
        "None. One answer is the maintainer's own: `alpha`.",
        "- `gamma`: add the tests, in\n  `docs/a.md`.",
    );
    assert_eq!(
        unmet_problems(&listed, &ANSWER_CRITERIA),
        Vec::<String>::new(),
        "LIB-SEC-020: an unmet criterion listed with its fix under `## Unmet` is no problem"
    );
    assert_each_reported(
        "LIB-SEC-020",
        |page| unmet_problems(page, &ANSWER_CRITERIA),
        good,
        &[
            (
                "an `Unmet` listed twice under `Unmet`",
                swap(
                    &unmet,
                    "None. One answer is the maintainer's own: `alpha`.",
                    "- `gamma`: add the tests.\n- `gamma`: add them again.",
                ),
                "`gamma` is answered `Unmet` and must be listed once under `## Unmet`, with its \
                 fix; found 2 times",
            ),
            (
                "an `Unmet` not listed under `Unmet`",
                swap(
                    &unmet,
                    "None. One answer is the maintainer's own: `alpha`.",
                    "One answer is open: `gamma`.",
                ),
                "`gamma` is answered `Unmet` and must be listed once under `## Unmet`",
            ),
            (
                "an `Unmet` under a section that starts `None.`",
                swap(
                    &unmet,
                    "None. One answer is the maintainer's own: `alpha`.",
                    "None.\n\n- `gamma`: add the tests.",
                ),
                "`## Unmet` starts with `None.`, but a criterion is answered `Unmet`",
            ),
            (
                "a criterion listed under `Unmet` that is met",
                swap(
                    good,
                    "None. One answer is the maintainer's own: `alpha`.",
                    "None.\n\n- `alpha`: write the README.",
                ),
                "`alpha` is listed under `## Unmet` but is not answered `Unmet`",
            ),
            (
                "no `None.` with nothing unmet",
                swap(good, "None. One answer", "One answer"),
                "`## Unmet` must start with `None.`",
            ),
            (
                "no `Unmet` section",
                swap(good, "## Unmet\n", "## Open\n"),
                "`## Unmet` is missing",
            ),
        ],
    );
    assert_each_reported(
        "LIB-SEC-020",
        |page| answer_count_problems(page, &ANSWER_CRITERIA),
        good,
        &[
            (
                "a wrong count of `Met`",
                swap(good, "2 Met,", "3 Met,"),
                "the lead paragraph must say `2 Met, 1 N/A, 0 Unmet`",
            ),
            (
                "a count not brought up to date",
                unmet.clone(),
                "the lead paragraph must say `1 Met, 1 N/A, 1 Unmet`",
            ),
            (
                "no counts",
                swap(good, " On 2026-01-02: 2 Met, 1 N/A,\n0 Unmet.", ""),
                "the lead paragraph must say",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-044: every test and fuzz build checks integer overflow
// ---------------------------------------------------------------------------

/// The variable that turns overflow checks on in Cargo's release profile.
const OVERFLOW_CHECKS: &str = "CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS";

/// The cargo-fuzz flag that builds a target with debug assertions, overflow
/// checks among them.
const DEBUG_ASSERTIONS: &str = "--debug-assertions";

/// The fuzzing guide, whose `cargo fuzz run` commands are checked too.
const FUZZ_README: &str = "fuzz/README.md";

/// The logical lines of a script: each line, a line that ends in `\` joined
/// to the next.
fn logical_lines(script: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for line in script.lines() {
        let trimmed = line.trim_end();
        if let Some(head) = trimmed.strip_suffix('\\') {
            current.push_str(head);
            current.push(' ');
        } else {
            current.push_str(trimmed);
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// A word of a command as written in Markdown or a script: without a
/// leading backtick, cut at a closing one, and whether a backtick closed it.
fn code_word(word: &str) -> (&str, bool) {
    let word = word.strip_prefix('`').unwrap_or(word);
    match word.find('`') {
        Some(at) => (&word[..at], true),
        None => (word, false),
    }
}

/// The invocations `cargo [+toolchain] <subcommand...>` in `line`: each as
/// written, with its arguments after the subcommand up to `--`, a shell
/// separator or the end of an inline code span.
fn cargo_invocations(line: &str, subcommand: &[&str]) -> Vec<(String, Vec<String>)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut found = Vec::new();
    for start in 0..words.len() {
        if code_word(words[start]) != ("cargo", false) {
            continue;
        }
        let mut at = start + 1;
        if words.get(at).is_some_and(|word| word.starts_with('+')) {
            at += 1;
        }
        let matches = subcommand.iter().enumerate().all(|(k, part)| {
            words
                .get(at + k)
                .is_some_and(|word| code_word(word).0 == *part)
        });
        if !matches {
            continue;
        }
        let mut end = at + subcommand.len();
        let mut args = Vec::new();
        let mut span_ended = code_word(words[end - 1]).1;
        while !span_ended {
            let Some(word) = words.get(end) else {
                break;
            };
            let (arg, closes) = code_word(word);
            if matches!(arg, "--" | "&&" | "||" | ";" | "|") {
                break;
            }
            end += 1;
            span_ended = closes || arg.ends_with(';');
            args.push(arg.trim_end_matches(';').to_owned());
        }
        let command: Vec<&str> = words[start..end]
            .iter()
            .map(|word| code_word(word).0)
            .collect();
        found.push((command.join(" "), args));
    }
    found
}

/// Whether the cargo arguments `args` build with the release profile.
fn builds_release(args: &[String]) -> bool {
    args.iter().enumerate().any(|(k, arg)| {
        matches!(arg.as_str(), "--release" | "-r" | "--profile=release")
            || (arg == "--profile" && args.get(k + 1).is_some_and(|next| next == "release"))
    })
}

/// The problems of the `cargo fuzz run` commands of `script`, at `place`:
/// one per command without [`DEBUG_ASSERTIONS`] before its `--`.
fn fuzz_run_problems(place: &str, script: &str) -> Vec<String> {
    fuzz_runs(script)
        .into_iter()
        .filter(|(_, args)| !args.iter().any(|arg| arg == DEBUG_ASSERTIONS))
        .map(|(command, _)| {
            format!("{place}: `{command}` runs cargo fuzz without `{DEBUG_ASSERTIONS}`")
        })
        .collect()
}

/// The `cargo fuzz run` commands of `script`, with their arguments.
fn fuzz_runs(script: &str) -> Vec<(String, Vec<String>)> {
    logical_lines(script)
        .iter()
        .flat_map(|line| cargo_invocations(line, &["fuzz", "run"]))
        .collect()
}

/// Whether an `env:` value `value` sets the variable to `true`.
fn is_true(value: Option<String>) -> bool {
    value.is_some_and(|value| value.trim_matches(|c| c == '"' || c == '\'') == "true")
}

/// The problems of the workflow `text`, the file `file`: one per step that
/// runs `cargo test` in release mode while neither the step nor its job sets
/// [`OVERFLOW_CHECKS`] to `true`, and one per `cargo fuzz run` without
/// [`DEBUG_ASSERTIONS`].
fn overflow_check_problems(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, body) in workflow_jobs(text) {
        let place = format!("{file}: job `{name}`");
        let job_env = section(&body, "env")
            .and_then(|(_, env)| section(&env, OVERFLOW_CHECKS))
            .map(|(value, _)| value);
        let job_checks = is_true(job_env);
        for step in job_steps(&body) {
            let run = step_run(&step);
            let step_checks = is_true(step_nested(&step, "env", OVERFLOW_CHECKS));
            for line in logical_lines(&run) {
                for (command, args) in cargo_invocations(&line, &["test"]) {
                    if builds_release(&args) && !job_checks && !step_checks {
                        problems.push(format!(
                            "{place}: `{command}` tests in release mode without \
                             `{OVERFLOW_CHECKS}: \"true\"` on its job or step"
                        ));
                    }
                }
            }
            problems.extend(fuzz_run_problems(&place, &run));
        }
    }
    problems
}

#[test]
fn lib_qa_044_every_test_and_fuzz_build_checks_overflow() {
    let mut problems = Vec::new();
    let mut workflow_fuzz_runs = 0;
    for (file, text) in workflows() {
        workflow_fuzz_runs += workflow_jobs(&text)
            .iter()
            .flat_map(|(_, body)| job_steps(body))
            .map(|step| fuzz_runs(&step_run(&step)).len())
            .sum::<usize>();
        problems.extend(overflow_check_problems(&file, &text));
    }
    let readme = read_for("LIB-QA-044", FUZZ_README, "it gives the fuzzing commands");
    let readme_fuzz_runs = fuzz_runs(&readme).len();
    problems.extend(fuzz_run_problems(FUZZ_README, &readme));
    require(
        &mut problems,
        workflow_fuzz_runs > 0,
        format!("no workflow in {WORKFLOWS} runs `cargo fuzz run`: the check found nothing"),
    );
    require(
        &mut problems,
        readme_fuzz_runs > 0,
        format!("{FUZZ_README} gives no `cargo fuzz run`: the check found nothing"),
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-044: every workflow step that runs `cargo test` in release mode must have \
         `{OVERFLOW_CHECKS}: \"true\"` on its job or step, and every `cargo fuzz run` in the \
         workflows and in {FUZZ_README} must pass `{DEBUG_ASSERTIONS}`. Found: {problems:#?}"
    );
}

/// LIB-QA-044: a workflow with each kind of build the check reads, each with
/// overflow checks on.
const OVERFLOW_GOLDEN: &str = r#"name: checks
on: push
jobs:
  properties:
    runs-on: ubuntu-latest
    env:
      PROPTEST_CASES: "4096"
      CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: "true"
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: cargo test -p sacm --all-features --release --test properties
  test:
    runs-on: ubuntu-latest
    steps:
      - run: cargo test --workspace --all-features
      - run: cargo test -p sacm -- --release
  fuzz:
    runs-on: ubuntu-latest
    steps:
      # cargo fuzz run in a comment is not a command
      - run: cargo +nightly fuzz run xmi_read --debug-assertions corpus -- -max_total_time=60
      - name: Fuzz serde_records
        run: |
          mkdir -p corpus
          cargo +nightly fuzz run serde_records corpus \
            --debug-assertions -- -max_total_time=30
"#;

/// LIB-QA-044: a fuzzing guide whose commands pass the flag.
const OVERFLOW_README: &str = "# Fuzzing\n\n```sh\ncd fuzz\n\
cargo +nightly fuzz run xmi_read corpus/xmi_read \\\n  --debug-assertions -- -max_total_time=60\n```\n\n\
1. Reproduce it: `cargo +nightly fuzz run --debug-assertions <target> artifacts/<target>/<file>`.\n";

#[test]
#[allow(clippy::too_many_lines)] // one table of cases, read top to bottom
fn lib_qa_044_the_check_reports_each_build_without_overflow_checks() {
    assert_eq!(
        overflow_check_problems("checks.yml", OVERFLOW_GOLDEN),
        Vec::<String>::new(),
        "LIB-QA-044: a workflow whose builds all check overflow has no problem"
    );
    let job_env = "      CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: \"true\"\n";
    let release_step =
        "      - run: cargo test -p sacm --all-features --release --test properties\n";
    for (what, text) in [
        (
            "the variable on the step",
            swap(
                &swap(OVERFLOW_GOLDEN, job_env, ""),
                release_step,
                "      - env:\n          CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: \"true\"\n        \
                 run: cargo test -p sacm --all-features --release --test properties\n",
            ),
        ),
        (
            "the variable unquoted",
            swap(
                OVERFLOW_GOLDEN,
                job_env,
                "      CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: true\n",
            ),
        ),
    ] {
        assert_eq!(
            overflow_check_problems("checks.yml", &text),
            Vec::<String>::new(),
            "LIB-QA-044: {what} has no problem"
        );
    }
    assert_each_reported(
        "LIB-QA-044",
        |text| overflow_check_problems("checks.yml", text),
        OVERFLOW_GOLDEN,
        &[
            (
                "a release test without the variable",
                swap(OVERFLOW_GOLDEN, job_env, ""),
                "job `properties`",
            ),
            (
                "the variable set to false",
                swap(
                    OVERFLOW_GOLDEN,
                    job_env,
                    "      CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: \"false\"\n",
                ),
                OVERFLOW_CHECKS,
            ),
            (
                "the variable on another job only",
                swap(
                    &swap(OVERFLOW_GOLDEN, job_env, ""),
                    "  fuzz:\n    runs-on: ubuntu-latest\n",
                    "  fuzz:\n    runs-on: ubuntu-latest\n    env:\n      \
                     CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: \"true\"\n",
                ),
                "job `properties`",
            ),
            (
                "a release test given by -r",
                swap(
                    OVERFLOW_GOLDEN,
                    "cargo test --workspace --all-features",
                    "cargo test --workspace --all-features -r",
                ),
                "job `test`",
            ),
            (
                "a release test given by --profile release",
                swap(
                    OVERFLOW_GOLDEN,
                    "cargo test --workspace --all-features",
                    "cargo test --profile release --workspace",
                ),
                "job `test`",
            ),
            (
                "a fuzz run without the flag",
                swap(
                    OVERFLOW_GOLDEN,
                    "xmi_read --debug-assertions corpus",
                    "xmi_read corpus",
                ),
                "fuzz run xmi_read",
            ),
            (
                "the flag after `--`, where libFuzzer reads it",
                swap(
                    OVERFLOW_GOLDEN,
                    "xmi_read --debug-assertions corpus -- -max_total_time=60",
                    "xmi_read corpus -- --debug-assertions -max_total_time=60",
                ),
                "fuzz run xmi_read",
            ),
            (
                "a continued fuzz run without the flag",
                swap(
                    OVERFLOW_GOLDEN,
                    "            --debug-assertions -- -max_total_time=30",
                    "            -- -max_total_time=30",
                ),
                "fuzz run serde_records",
            ),
        ],
    );
    assert_eq!(
        fuzz_run_problems(FUZZ_README, OVERFLOW_README),
        Vec::<String>::new(),
        "LIB-QA-044: a guide whose fuzz runs pass the flag has no problem"
    );
    assert_each_reported(
        "LIB-QA-044",
        |text| fuzz_run_problems(FUZZ_README, text),
        OVERFLOW_README,
        &[
            (
                "a fenced fuzz run without the flag",
                swap(
                    OVERFLOW_README,
                    "  --debug-assertions -- -max_total_time=60",
                    "  -- -max_total_time=60",
                ),
                "fuzz run xmi_read",
            ),
            (
                "an inline fuzz run without the flag",
                swap(
                    OVERFLOW_README,
                    "run --debug-assertions <target>",
                    "run <target>",
                ),
                "fuzz run <target>",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-049: a new dependency is a reviewed change (slice 0134)
// ---------------------------------------------------------------------------

/// Every package name in `Cargo.lock` and `fuzz/Cargo.lock`, sorted. Before
/// adding a name, look at the package: who publishes it, what it does and
/// which dependency brings it.
const REVIEWED_PACKAGES: [&str; 78] = [
    "anstream",
    "anstyle",
    "anstyle-parse",
    "anstyle-query",
    "anstyle-wincon",
    "arbitrary",
    "autocfg",
    "bitflags",
    "block-buffer",
    "cap",
    "cc",
    "cfg-if",
    "clap",
    "clap_builder",
    "clap_derive",
    "clap_lex",
    "colorchoice",
    "const-oid",
    "cpufeatures",
    "crypto-common",
    "digest",
    "equivalent",
    "find-msvc-tools",
    "getrandom",
    "hashbrown",
    "heck",
    "hybrid-array",
    "indexmap",
    "is_terminal_polyfill",
    "itoa",
    "jobserver",
    "libc",
    "libfuzzer-sys",
    "memchr",
    "num-traits",
    "once_cell_polyfill",
    "ppv-lite86",
    "proc-macro2",
    "proptest",
    "pulldown-cmark",
    "quote",
    "r-efi",
    "rand",
    "rand_chacha",
    "rand_core",
    "rand_xorshift",
    "regex-syntax",
    "roxmltree",
    "sacm",
    "sacm-cli",
    "sacm-fuzz",
    "serde",
    "serde_core",
    "serde_derive",
    "serde_json",
    "serde_spanned",
    "sha2",
    "shlex",
    "strsim",
    "syn",
    "toml",
    "toml_datetime",
    "toml_parser",
    "toml_writer",
    "typenum",
    "unarray",
    "unicase",
    "unicode-ident",
    "utf8parse",
    "wasip2",
    "windows-link",
    "windows-sys",
    "winnow",
    "wit-bindgen",
    "xtask",
    "zerocopy",
    "zerocopy-derive",
    "zmij",
];

/// The packages of this repository, which have no source in a lockfile. A
/// published package with one of these names is not ours.
const OWN_PACKAGES: [&str; 4] = ["sacm", "sacm-cli", "sacm-fuzz", "xtask"];

/// crates.io, as a lockfile writes it.
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The problems of `lockfiles`, `(path, text)`: a package whose name is not
/// in `reviewed`, one of [`OWN_PACKAGES`] that has a source, any other from
/// elsewhere than crates.io, and a name in `reviewed` that no lockfile has.
fn lockfile_problems(lockfiles: &[(&str, &str)], reviewed: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut unused: BTreeSet<&str> = reviewed.iter().copied().collect();
    for (path, text) in lockfiles {
        let lock: toml::Table = text
            .parse()
            .unwrap_or_else(|e| panic!("LIB-QA-049: parse {path}: {e}"));
        let packages = lock.get("package").and_then(toml::Value::as_array);
        require(
            &mut problems,
            packages.is_some_and(|packages| !packages.is_empty()),
            format!("{path} lists no package"),
        );
        for package in packages.into_iter().flatten() {
            let field = |key: &str| package.get(key).and_then(toml::Value::as_str);
            let name = field("name").unwrap_or_default();
            unused.remove(name);
            require(
                &mut problems,
                reviewed.contains(&name),
                format!("{path}: `{name}` is not on the reviewed list"),
            );
            let source = field("source");
            if OWN_PACKAGES.contains(&name) {
                require(
                    &mut problems,
                    source.is_none(),
                    format!(
                        "{path}: `{name}` is this repository's, but comes from {:?}",
                        source.unwrap_or_default()
                    ),
                );
            } else {
                require(
                    &mut problems,
                    source == Some(CRATES_IO),
                    format!("{path}: `{name}` is not from crates.io, but from {source:?}"),
                );
            }
        }
    }
    for name in unused {
        problems.push(format!(
            "`{name}` is on the reviewed list, but in no lockfile"
        ));
    }
    problems
}

#[test]
fn lib_qa_049_every_package_in_a_lockfile_is_on_the_reviewed_list() {
    let what = "it pins the dependencies";
    let root = read_for("LIB-QA-049", "Cargo.lock", what);
    let fuzz = read_for("LIB-QA-049", "fuzz/Cargo.lock", what);
    let problems = lockfile_problems(
        &[("Cargo.lock", &root), ("fuzz/Cargo.lock", &fuzz)],
        &REVIEWED_PACKAGES,
    );
    assert!(
        problems.is_empty(),
        "LIB-QA-049: a new package is a reviewed change: look at it, then add its name to \
         `REVIEWED_PACKAGES` in this file; remove a name no lockfile has. Found: {problems:#?}"
    );
}

#[test]
fn lib_qa_049_the_check_reports_a_new_name_an_unused_name_and_another_source() {
    let package = |name: &str, version: &str| {
        format!(
            "[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"{CRATES_IO}\"\n\n"
        )
    };
    let own = "version = 4\n\n[[package]]\nname = \"sacm\"\nversion = \"0.8.0\"\n\n";
    let root = format!("{own}{}", package("serde", "1.0.0"));
    let fuzz = format!("{own}{}", package("toml", "1.2.0"));
    let check = |root: &str| {
        lockfile_problems(
            &[("a.lock", root), ("b.lock", &fuzz)],
            &["sacm", "serde", "toml"],
        )
    };

    for (what, text) in [
        ("lockfiles whose names are all listed", root.clone()),
        (
            "a version change of a listed package",
            swap(&root, "1.0.0", "2.3.4"),
        ),
        (
            "two versions of a listed package",
            format!("{root}{}", package("serde", "2.0.0")),
        ),
    ] {
        assert_eq!(
            check(&text),
            Vec::<String>::new(),
            "LIB-QA-049: {what} must pass"
        );
    }
    assert_each_reported(
        "LIB-QA-049",
        check,
        &root,
        &[
            (
                "a new name",
                format!("{root}{}", package("serde-json", "1.0.0")),
                "a.lock: `serde-json` is not on the reviewed list",
            ),
            (
                "a name no longer used",
                own.to_owned(),
                "`serde` is on the reviewed list, but in no lockfile",
            ),
            (
                "a git source",
                swap(&root, CRATES_IO, "git+https://example.invalid/serde#0"),
                "a.lock: `serde` is not from crates.io, but from Some(\"git+",
            ),
            (
                "another registry",
                swap(&root, CRATES_IO, "registry+https://example.invalid/index"),
                "a.lock: `serde` is not from crates.io, but from Some(\"registry+",
            ),
            (
                "a dependency taken from a path",
                swap(&root, &format!("source = \"{CRATES_IO}\"\n"), ""),
                "a.lock: `serde` is not from crates.io, but from None",
            ),
        ],
    );
    // A published package with the name of one of this repository's.
    for name in OWN_PACKAGES {
        let problems = lockfile_problems(&[("a.lock", &package(name, "1.0.0"))], &[name]);
        assert_eq!(
            problems,
            [format!(
                "a.lock: `{name}` is this repository's, but comes from {CRATES_IO:?}"
            )],
            "LIB-QA-049: a crates.io package named `{name}` must be reported, and nothing else"
        );
    }
    assert!(
        check("version = 4\n").contains(&"a.lock lists no package".to_owned()),
        "LIB-QA-049: a lockfile without packages must be reported"
    );
}

#[test]
fn lib_qa_049_the_threat_model_names_the_control() {
    let threat_model = read_for("LIB-QA-049", THREAT_MODEL, "it names the control");
    let table = markdown_section(&threat_model, "## Supply chain").unwrap_or_default();
    assert!(
        table
            .lines()
            .any(|line| line.starts_with('|') && names_id(line, "LIB-QA-049")),
        "LIB-QA-049: the table of {THREAT_MODEL}'s `## Supply chain` must name LIB-QA-049: a new \
         package name in a lockfile is a reviewed change"
    );
}
