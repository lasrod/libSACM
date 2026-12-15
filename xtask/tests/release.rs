//! Repository checks for the release process (LIB-QA-005, slice 0059).
//!
//! Four checks keep the published packages and the version bookkeeping fit
//! for a release:
//!
//! - each package that is published (`sacm`, `sacm-cli`) holds its
//!   `Cargo.toml`, `README.md`, `LICENSE` and its `src/`, plus the files
//!   cargo adds, and no tests, benches or examples (`cargo package --list`);
//!   `sacm` alone may also hold its user guide and SACM primer, `GUIDE.md`
//!   and `PRIMER.md` (slice 0091);
//! - each package's `LICENSE` is the repository's, byte for byte, and each
//!   manifest's `license` is `MIT`;
//! - the workspace version, the version of its `sacm` dependency and the
//!   first section of `CHANGELOG.md` agree;
//! - docs.rs builds `sacm` with the `serde` feature only, not `test-support`
//!   (slice 0060).
//!
//! LIB-QA-036 adds the scan of each SBOM in `release.yml`'s `check` job: its
//! place, its pinned scanner, both file names, nothing that ignores its exit
//! status, and the advisories it may ignore, which are exactly those
//! `deny.toml` ignores with a reason (slice 0120).
//!
//! The checks read the real files and run the cargo the tests run under;
//! nothing on disk is changed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The packages `cargo publish` publishes, in publish order.
const PUBLISHED: [&str; 2] = ["sacm", "sacm-cli"];

/// The files every published package must hold, besides its `src/`.
const REQUIRED: [&str; 3] = ["Cargo.toml", "README.md", "LICENSE"];

/// The documents the `sacm` package alone may hold besides: the user guide
/// (LIB-DOC-003) and the SACM primer (LIB-DOC-005), which ship with the crate.
const SACM_DOCUMENTS: [&str; 2] = ["GUIDE.md", "PRIMER.md"];

/// The files `cargo package` adds to a package by itself.
const CARGO_ADDED: [&str; 3] = ["Cargo.toml.orig", "Cargo.lock", ".cargo_vcs_info.json"];

/// The directories no published package may hold anything under.
const FORBIDDEN_DIRS: [&str; 3] = ["tests/", "benches/", "examples/"];

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has the repository root as its parent")
}

/// The directory of the published package `name`.
fn package_dir(name: &str) -> PathBuf {
    repository_root().join("crates").join(name)
}

fn read(rel: &str) -> String {
    fs::read_to_string(repository_root().join(rel))
        .unwrap_or_else(|e| panic!("LIB-QA-005: read {rel}: {e}"))
}

fn toml_table(rel: &str) -> toml::Table {
    read(rel)
        .parse()
        .unwrap_or_else(|e| panic!("LIB-QA-005: parse {rel}: {e}"))
}

/// The value at the dotted `path` of `table`, if every step exists.
fn lookup<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Value> {
    let (first, rest) = path.split_first()?;
    let mut value = table.get(*first)?;
    for key in rest {
        value = value.get(*key)?;
    }
    Some(value)
}

/// The cargo these tests run under, or `cargo` from `PATH`.
fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

/// The `/`-separated paths `cargo package --list` gives for `package`.
fn package_list(package: &str) -> Vec<String> {
    let output = Command::new(cargo())
        .current_dir(repository_root())
        .args([
            "package",
            "--list",
            "--allow-dirty",
            "--offline",
            "-p",
            package,
        ])
        .output()
        .unwrap_or_else(|e| panic!("LIB-QA-005: run cargo package --list -p {package}: {e}"));
    assert!(
        output.status.success(),
        "LIB-QA-005: cargo package --list -p {package} failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap_or_else(|e| panic!("LIB-QA-005: cargo package --list -p {package}: {e}"))
        .lines()
        .map(|line| line.trim().replace('\\', "/"))
        .filter(|line| !line.is_empty())
        .collect()
}

/// What is wrong with the package `package`, given the paths it holds: one
/// line per missing required file and per entry that does not belong. The
/// `sacm` package may hold `GUIDE.md` and `PRIMER.md`; no other package may.
fn package_problems(package: &str, paths: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for required in REQUIRED {
        if !paths.iter().any(|path| path == required) {
            problems.push(format!(
                "LIB-QA-005: package `{package}` lacks `{required}`"
            ));
        }
    }
    if !paths.iter().any(|path| path.starts_with("src/")) {
        problems.push(format!(
            "LIB-QA-005: package `{package}` holds nothing under `src/`"
        ));
    }
    for path in paths {
        if let Some(dir) = FORBIDDEN_DIRS.iter().find(|dir| path.starts_with(**dir)) {
            problems.push(format!(
                "LIB-QA-005: package `{package}` holds `{path}`, which is under `{dir}`"
            ));
        } else if package == "sacm" && SACM_DOCUMENTS.contains(&path.as_str()) {
            // The guide and the primer ship with the `sacm` package.
        } else if !path.starts_with("src/")
            && !REQUIRED.contains(&path.as_str())
            && !CARGO_ADDED.contains(&path.as_str())
        {
            problems.push(format!(
                "LIB-QA-005: package `{package}` holds `{path}`, which is neither under \
                 `src/`, nor one of {REQUIRED:?}, nor a file cargo adds ({CARGO_ADDED:?})"
            ));
        }
    }
    problems
}

/// Each published package holds its sources, README and LICENSE only; the
/// `sacm` package may also hold its user guide and SACM primer.
#[test]
fn lib_qa_005_each_package_holds_its_sources_readme_and_license_only() {
    let mut problems = Vec::new();
    for package in PUBLISHED {
        let paths = package_list(package);
        assert!(
            !paths.is_empty(),
            "LIB-QA-005: cargo package --list -p {package} listed no file"
        );
        problems.extend(package_problems(package, &paths));
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-005: the published packages hold the wrong files:\n{}",
        problems.join("\n")
    );
}

#[test]
fn lib_qa_005_each_package_license_is_the_repository_license() {
    let root_license = fs::read(repository_root().join("LICENSE"))
        .unwrap_or_else(|e| panic!("LIB-QA-005: read the repository's LICENSE: {e}"));
    assert!(
        root_license.starts_with(b"MIT License"),
        "LIB-QA-005: the repository's LICENSE is not the MIT License"
    );
    let workspace = toml_table("Cargo.toml");
    let workspace_license =
        lookup(&workspace, &["workspace", "package", "license"]).and_then(toml::Value::as_str);

    let mut problems = Vec::new();
    for package in PUBLISHED {
        let license_path = package_dir(package).join("LICENSE");
        match fs::read(&license_path) {
            Ok(bytes) if bytes == root_license => {}
            Ok(_) => problems.push(format!(
                "LIB-QA-005: `crates/{package}/LICENSE` differs from the repository's LICENSE"
            )),
            Err(e) => problems.push(format!(
                "LIB-QA-005: `crates/{package}/LICENSE` cannot be read: {e}"
            )),
        }

        let manifest = toml_table(&format!("crates/{package}/Cargo.toml"));
        let license = match lookup(&manifest, &["package", "license"]) {
            Some(toml::Value::String(license)) => Some(license.as_str()),
            Some(value) if value.get("workspace").and_then(toml::Value::as_bool) == Some(true) => {
                workspace_license
            }
            _ => None,
        };
        if license != Some("MIT") {
            problems.push(format!(
                "LIB-QA-005: `crates/{package}/Cargo.toml` has license {license:?}, not \"MIT\""
            ));
        }
        if lookup(&manifest, &["package", "license-file"]).is_some() {
            problems.push(format!(
                "LIB-QA-005: `crates/{package}/Cargo.toml` sets `license-file` as well as \
                 `license`"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "LIB-QA-005: the packages' licenses are not the repository's:\n{}",
        problems.join("\n")
    );
}

#[test]
fn lib_qa_005_docs_rs_builds_without_test_support() {
    // docs.rs builds `sacm` with the `serde` feature only, so the unstable
    // `test-support` API does not appear there (the maintainer, 2026-11-17).
    let manifest = toml_table("crates/sacm/Cargo.toml");
    let Some(docs_rs) = lookup(&manifest, &["package", "metadata", "docs", "rs"]) else {
        panic!("LIB-QA-005: `crates/sacm/Cargo.toml` has no `[package.metadata.docs.rs]`");
    };
    let features: Option<Vec<&str>> = docs_rs
        .get("features")
        .and_then(toml::Value::as_array)
        .map(|features| features.iter().filter_map(toml::Value::as_str).collect());
    assert_eq!(
        features,
        Some(vec!["serde"]),
        "LIB-QA-005: `[package.metadata.docs.rs] features` is not [\"serde\"]"
    );
    assert_ne!(
        docs_rs.get("all-features").and_then(toml::Value::as_bool),
        Some(true),
        "LIB-QA-005: `[package.metadata.docs.rs]` sets `all-features = true`, which builds \
         `test-support`"
    );
    let text = docs_rs.to_string();
    assert!(
        !text.contains("test-support"),
        "LIB-QA-005: `[package.metadata.docs.rs]` names `test-support`:\n{text}"
    );
}

/// Whether `date` is an ISO 8601 calendar date `YYYY-MM-DD`, a day that
/// exists in the Gregorian calendar.
fn is_iso_date(date: &str) -> bool {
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
    // The Gregorian calendar of ISO 8601: February has 29 days in a year
    // divisible by 4, except a century not divisible by 400.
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

#[test]
fn lib_qa_005_the_versions_and_the_changelog_agree() {
    let workspace = toml_table("Cargo.toml");
    let version = lookup(&workspace, &["workspace", "package", "version"])
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| {
            panic!("LIB-QA-005: Cargo.toml has no string `[workspace.package] version`")
        });
    let dependency = lookup(
        &workspace,
        &["workspace", "dependencies", "sacm", "version"],
    )
    .and_then(toml::Value::as_str);
    assert_eq!(
        dependency,
        Some(version),
        "LIB-QA-005: `[workspace.dependencies] sacm` has version {dependency:?}, but \
         `[workspace.package] version` is {version:?}"
    );

    for package in PUBLISHED {
        let manifest = toml_table(&format!("crates/{package}/Cargo.toml"));
        let inherits =
            lookup(&manifest, &["package", "version", "workspace"]).and_then(toml::Value::as_bool);
        assert_eq!(
            inherits,
            Some(true),
            "LIB-QA-005: `crates/{package}/Cargo.toml` does not take its version from the \
             workspace (`version.workspace = true`)"
        );
    }

    let changelog = read("CHANGELOG.md");
    let first = changelog
        .lines()
        .find(|line| line.starts_with("## "))
        .unwrap_or_else(|| panic!("LIB-QA-005: CHANGELOG.md has no `## ` section"));
    let released = first
        .strip_prefix(&format!("## [{version}] - "))
        .is_some_and(is_iso_date);
    assert!(
        first == "## [Unreleased]" || released,
        "LIB-QA-005: CHANGELOG.md's first section is {first:?}, neither `## [Unreleased]` \
         nor `## [{version}] - YYYY-MM-DD`"
    );
    let latest = changelog
        .lines()
        .filter(|line| line.starts_with("## "))
        .find(|line| *line != "## [Unreleased]");
    if let Some(latest) = latest {
        assert!(
            latest
                .strip_prefix(&format!("## [{version}] - "))
                .is_some_and(is_iso_date),
            "LIB-QA-005: CHANGELOG.md's latest release section is {latest:?}, not \
             `## [{version}] - YYYY-MM-DD`"
        );
    }
}

#[test]
fn lib_qa_005_the_changelog_date_check_accepts_only_iso_dates() {
    for good in [
        "2026-11-17",
        "2027-01-01",
        "2026-12-31",
        "2028-02-29",
        "2000-02-29",
        "2026-04-30",
    ] {
        assert!(is_iso_date(good), "LIB-QA-005: {good} is an ISO date");
    }
    for bad in [
        "2026-02-31",
        "2026-04-31",
        "2027-02-29",
        "2100-02-29",
        "2026-02-00",
        "",
        "2026-11",
        "2026-13-01",
        "2026-00-10",
        "2026-11-32",
        "26-11-17",
        "2026-1-17",
        "2026-11-17 ",
        "2026/11/17",
        "2026-11-1a",
        "2026-11-17-01",
    ] {
        assert!(!is_iso_date(bad), "LIB-QA-005: {bad:?} is not an ISO date");
    }
}

#[test]
fn lib_qa_005_the_package_check_reports_each_offending_path() {
    let good: Vec<String> = [
        ".cargo_vcs_info.json",
        "Cargo.lock",
        "Cargo.toml",
        "Cargo.toml.orig",
        "LICENSE",
        "README.md",
        "src/lib.rs",
    ]
    .map(str::to_owned)
    .to_vec();
    assert_eq!(
        package_problems("sacm", &good),
        Vec::<String>::new(),
        "LIB-QA-005: a package of its sources, README, LICENSE and cargo's files passes"
    );

    let mut bad = good.clone();
    bad.retain(|path| path != "LICENSE");
    bad.extend(
        [
            "tests/data/a.sacm.xmi",
            "benches/b.rs",
            "examples/c.rs",
            "deny.toml",
        ]
        .map(str::to_owned),
    );
    let problems = package_problems("sacm-cli", &bad);
    for offending in [
        "lacks `LICENSE`",
        "`tests/data/a.sacm.xmi`, which is under `tests/`",
        "`benches/b.rs`, which is under `benches/`",
        "`examples/c.rs`, which is under `examples/`",
        "`deny.toml`, which is neither",
    ] {
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`sacm-cli`") && p.contains(offending)),
            "LIB-QA-005: no problem names `sacm-cli` and {offending}: {problems:#?}"
        );
    }
    assert_eq!(
        problems.len(),
        5,
        "LIB-QA-005: one problem per offending path: {problems:#?}"
    );

    // The guide and the primer belong to the `sacm` package only.
    let mut documented = good.clone();
    documented.extend(["GUIDE.md", "PRIMER.md"].map(str::to_owned));
    assert_eq!(
        package_problems("sacm", &documented),
        Vec::<String>::new(),
        "LIB-QA-005: the `sacm` package may hold its user guide and SACM primer"
    );
    let problems = package_problems("sacm-cli", &documented);
    for offending in [
        "`GUIDE.md`, which is neither",
        "`PRIMER.md`, which is neither",
    ] {
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`sacm-cli`") && p.contains(offending)),
            "LIB-QA-005: no problem names `sacm-cli` and {offending}: {problems:#?}"
        );
    }
    assert_eq!(
        problems.len(),
        2,
        "LIB-QA-005: `sacm-cli` may hold neither the guide nor the primer: {problems:#?}"
    );
}

/// The `major.minor.patch` triple of the version `version`; a pre-release or
/// build suffix after the patch number is ignored.
fn version_triple(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    parts.next().is_none().then_some((major, minor, patch))
}

/// Asserts, for the row `row`, that `CHANGELOG.md` holds the published
/// section line `section` exactly once, after the first `## [Unreleased]`,
/// and that the workspace version is `minimum` or later.
fn assert_dated_section(section: &str, minimum: (u64, u64, u64), row: &str) {
    let changelog = read("CHANGELOG.md");
    let lines: Vec<&str> = changelog.lines().collect();

    let sections: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| **line == section)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        sections.len(),
        1,
        "{row}: CHANGELOG.md must hold the line {section:?} exactly once, as published; \
         it holds it on lines {:?}",
        sections.iter().map(|index| index + 1).collect::<Vec<_>>()
    );

    let unreleased = lines.iter().position(|line| *line == "## [Unreleased]");
    assert!(
        unreleased.is_some_and(|unreleased| unreleased < sections[0]),
        "{row}: {section:?} (line {}) must come after the first `## [Unreleased]` \
         (line {:?})",
        sections[0] + 1,
        unreleased.map(|index| index + 1)
    );

    let workspace = toml_table("Cargo.toml");
    let version = lookup(&workspace, &["workspace", "package", "version"])
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("{row}: Cargo.toml has no string `[workspace.package] version`"));
    let triple = version_triple(version).unwrap_or_else(|| {
        panic!("{row}: `[workspace.package] version` {version:?} is not `major.minor.patch`")
    });
    let (major, minor, patch) = minimum;
    assert!(
        triple >= minimum,
        "{row}: `[workspace.package] version` {version:?} is older than the published \
         {major}.{minor}.{patch}"
    );
}

#[test]
fn lib_qa_019_the_changelog_keeps_the_dated_0_1_0_section() {
    assert_dated_section("## [0.1.0] - 2026-11-17", (0, 1, 0), "LIB-QA-019");
}

#[test]
fn lib_qa_019_the_version_triple_compares_numerically() {
    assert_eq!(
        version_triple("0.1.0"),
        Some((0, 1, 0)),
        "LIB-QA-019: 0.1.0"
    );
    assert_eq!(
        version_triple("0.10.2"),
        Some((0, 10, 2)),
        "LIB-QA-019: 0.10.2"
    );
    assert_eq!(
        version_triple("1.0.0-rc.1"),
        Some((1, 0, 0)),
        "LIB-QA-019: 1.0.0-rc.1"
    );
    assert!(
        version_triple("0.10.0") > version_triple("0.9.9"),
        "LIB-QA-019: 0.10.0 is later than 0.9.9, which a string comparison gets wrong"
    );
    for bad in ["", "0.1", "0.1.0.0", "0.x.0", "v0.1.0"] {
        assert_eq!(
            version_triple(bad),
            None,
            "LIB-QA-019: {bad:?} is not a version"
        );
    }
}

#[test]
fn lib_qa_025_the_changelog_keeps_the_dated_0_5_3_section() {
    assert_dated_section("## [0.5.3] - 2026-12-06", (0, 5, 3), "LIB-QA-025");
}

/// The list item of `text` whose first line holds `marker`: that line and the
/// lines after it, up to the next line that starts a top-level list item
/// (`- `) or a heading (`#`), or the end of `text`. Indented lines, such as
/// numbered sub-steps, belong to the item. `None` if no line holds `marker`.
fn list_item(text: &str, marker: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|line| !line.contains(marker));
    let first = lines.next()?;
    let rest = lines.take_while(|line| !line.starts_with("- ") && !line.starts_with('#'));
    Some(
        std::iter::once(first)
            .chain(rest)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[test]
fn lib_qa_025_the_docs_describe_publishing_after_the_first_release_from_ci() {
    const THREAT_MODEL: &str = "docs/threat-model.md";
    const RELEASING: &str = "docs/releasing.md";
    const FALLBACK: &str = "**Without the workflow:**";
    let mut problems = Vec::new();

    let threat_model = read(THREAT_MODEL);
    if threat_model.contains("Until the first release from CI") {
        problems.push(format!(
            "{THREAT_MODEL} still holds \"Until the first release from CI\""
        ));
    }
    match threat_model
        .lines()
        .find(|line| line.starts_with("| Publishing |"))
    {
        None => problems.push(format!(
            "{THREAT_MODEL} has no table row that starts `| Publishing |`"
        )),
        Some(row) if !row.contains("Trusted Publishing only") => problems.push(format!(
            "{THREAT_MODEL}'s `| Publishing |` row does not name \"Trusted Publishing only\": \
             {row:?}"
        )),
        Some(_) => {}
    }

    let releasing = read(RELEASING);
    if releasing.contains("After the first release from CI") {
        problems.push(format!(
            "{RELEASING} still holds \"After the first release from CI\""
        ));
    }
    match list_item(&releasing, FALLBACK) {
        None => problems.push(format!("{RELEASING} has no line holding `{FALLBACK}`")),
        Some(item) => {
            for needed in ["Trusted Publishing only", "revoke"] {
                if !item.contains(needed) {
                    problems.push(format!(
                        "{RELEASING}'s `{FALLBACK}` item does not name {needed:?}: {item:?}"
                    ));
                }
            }
        }
    }

    assert!(
        problems.is_empty(),
        "LIB-QA-025: the docs must describe publishing after the first release from CI; \
         {} problem(s): {problems:#?}",
        problems.len()
    );
}

#[test]
fn lib_qa_025_the_fallback_item_ends_at_the_next_item() {
    const MARKER: &str = "**Without the workflow:**";
    let text = "## When something fails\n\
                \n\
                - **Earlier:** revoke nothing here.\n\
                - **Without the workflow:** turn Trusted Publishing only off:\n\
                \x20 1. first sub-step;\n\
                \x20 2. last sub-step.\n\
                - **Next:** revoke the token.\n";
    let item = list_item(text, MARKER);
    assert_eq!(
        item.as_deref(),
        Some(
            "- **Without the workflow:** turn Trusted Publishing only off:\n  \
             1. first sub-step;\n  2. last sub-step."
        ),
        "LIB-QA-025: the item is its line and its sub-steps, up to the next item"
    );
    assert!(
        !item.as_deref().unwrap_or_default().contains("revoke"),
        "LIB-QA-025: a \"revoke\" in the item before or after does not count"
    );

    let before_heading = "- **Without the workflow:** a\n  1. b\n## Then revoke\n";
    assert_eq!(
        list_item(before_heading, MARKER).as_deref(),
        Some("- **Without the workflow:** a\n  1. b"),
        "LIB-QA-025: a heading ends the item"
    );

    let at_the_end = "- **Without the workflow:** a\n  1. b, then revoke";
    assert_eq!(
        list_item(at_the_end, MARKER).as_deref(),
        Some(at_the_end),
        "LIB-QA-025: the end of the text ends the last item"
    );

    assert_eq!(
        list_item("- **With the workflow:** revoke\n", MARKER),
        None,
        "LIB-QA-025: no line holds the marker, so there is no item"
    );
}

/// LIB-QA-037: where the threat model `threat_model` and the OWASP mapping
/// `owasp` do not date the SBOM attestations from 0.6.0: either still says
/// "from the release after 0.5.3", the threat model's `| Release contents |`
/// row, or the mapping's `| CICD-SEC-9:` row, does not say "from 0.6.0".
fn sbom_dating_problems(threat_model: &str, owasp: &str) -> Vec<String> {
    const THREAT_MODEL: &str = "docs/threat-model.md";
    const OWASP: &str = "docs/security/owasp.md";
    const STALE: &str = "from the release after 0.5.3";
    const DATED: &str = "from 0.6.0";
    let mut problems = Vec::new();

    if threat_model.contains(STALE) {
        problems.push(format!("{THREAT_MODEL} still holds {STALE:?}"));
    }
    match threat_model
        .lines()
        .find(|line| line.starts_with("| Release contents |"))
    {
        None => problems.push(format!(
            "{THREAT_MODEL} has no table row that starts `| Release contents |`"
        )),
        Some(row) if !row.contains(DATED) => problems.push(format!(
            "{THREAT_MODEL}'s `| Release contents |` row does not name {DATED:?}: {row:?}"
        )),
        Some(_) => {}
    }

    if owasp.contains(STALE) {
        problems.push(format!("{OWASP} still holds {STALE:?}"));
    }
    if !owasp.contains(DATED) {
        problems.push(format!("{OWASP} does not name {DATED:?}"));
    }
    match owasp.lines().find(|line| line.starts_with("| CICD-SEC-9:")) {
        None => problems.push(format!(
            "{OWASP} has no table row that starts `| CICD-SEC-9:`"
        )),
        Some(row) if !row.contains(DATED) => problems.push(format!(
            "{OWASP}'s `| CICD-SEC-9:` row does not name {DATED:?}: {row:?}"
        )),
        Some(_) => {}
    }
    problems
}

#[test]
fn lib_qa_037_the_docs_date_the_sbom_attestations_from_0_6_0() {
    let threat_model = read("docs/threat-model.md");
    let owasp = read("docs/security/owasp.md");
    let problems = sbom_dating_problems(&threat_model, &owasp);
    assert!(
        problems.is_empty(),
        "LIB-QA-037: the docs must date the SBOM attestations from 0.6.0, not from \
         the release after 0.5.3; {} problem(s): {problems:#?}",
        problems.len()
    );

    // Control: the CICD-SEC-9 cell alone reverted is reported, though the
    // page names "from 0.6.0" elsewhere.
    let dated = "an attested SBOM from 0.6.0";
    assert_eq!(
        owasp.matches(dated).count(),
        1,
        "LIB-QA-037: setup: the mapping says {dated:?} once"
    );
    let reverted = owasp.replacen(dated, "an attested SBOM from the release after it", 1);
    assert!(
        reverted.contains("from 0.6.0"),
        "LIB-QA-037: setup: the mapping names \"from 0.6.0\" outside the CICD-SEC-9 row"
    );
    let problems = sbom_dating_problems(&threat_model, &reverted);
    assert!(
        problems.len() == 1 && problems[0].contains("`| CICD-SEC-9:` row does not name"),
        "LIB-QA-037: the CICD-SEC-9 row without \"from 0.6.0\" must be reported once; found \
         {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// LIB-QA-038: 0.7.0 is the first release with the SBOM scan; the docs date it
// ---------------------------------------------------------------------------

/// LIB-QA-038: the date the SBOM scan runs from, as the docs name it; the
/// first letter may be either case ("From 0.7.0, ..." or "... from 0.7.0").
const SCAN_DATED: [&str; 2] = ["From 0.7.0", "from 0.7.0"];

/// LIB-QA-038: where the threat model `threat_model` and the OWASP mapping
/// `owasp` do not date the SBOM scan from 0.7.0: the threat model's
/// `| Release scan |` row, or the mapping's `| 2.8 SBOM is analyzed for risk |`
/// row, does not name "from 0.7.0"; either page still says "release after
/// 0.6.0"; or the 2.8 row still marks LIB-QA-038 "(not yet verified)".
fn sbom_scan_dating_problems(threat_model: &str, owasp: &str) -> Vec<String> {
    const THREAT_MODEL: &str = "docs/threat-model.md";
    const OWASP: &str = "docs/security/owasp.md";
    const RELEASE_SCAN_ROW: &str = "| Release scan |";
    const ANALYZED_ROW: &str = "| 2.8 SBOM is analyzed for risk |";
    const STALE: &str = "release after 0.6.0";
    const UNVERIFIED: &str = "LIB-QA-038 (not yet verified)";
    let dated = |row: &str| SCAN_DATED.iter().any(|date| row.contains(date));
    let mut problems = Vec::new();

    if threat_model.contains(STALE) {
        problems.push(format!("{THREAT_MODEL} still holds {STALE:?}"));
    }
    match threat_model
        .lines()
        .find(|line| line.starts_with(RELEASE_SCAN_ROW))
    {
        None => problems.push(format!(
            "{THREAT_MODEL} has no table row that starts `{RELEASE_SCAN_ROW}`"
        )),
        Some(row) if !dated(row) => problems.push(format!(
            "{THREAT_MODEL}'s `{RELEASE_SCAN_ROW}` row does not name \"from 0.7.0\": {row:?}"
        )),
        Some(_) => {}
    }

    if owasp.contains(STALE) {
        problems.push(format!("{OWASP} still holds {STALE:?}"));
    }
    match owasp.lines().find(|line| line.starts_with(ANALYZED_ROW)) {
        None => problems.push(format!(
            "{OWASP} has no table row that starts `{ANALYZED_ROW}`"
        )),
        Some(row) => {
            if !dated(row) {
                problems.push(format!(
                    "{OWASP}'s `{ANALYZED_ROW}` row does not name \"from 0.7.0\": {row:?}"
                ));
            }
            if row.contains(UNVERIFIED) {
                problems.push(format!(
                    "{OWASP}'s `{ANALYZED_ROW}` row still marks {UNVERIFIED:?}: {row:?}"
                ));
            }
        }
    }
    problems
}

#[test]
fn lib_qa_038_the_docs_date_the_sbom_scan_from_0_7_0() {
    let threat_model = read("docs/threat-model.md");
    let owasp = read("docs/security/owasp.md");
    let problems = sbom_scan_dating_problems(&threat_model, &owasp);
    assert!(
        problems.is_empty(),
        "LIB-QA-038: the docs must date the SBOM scan from 0.7.0, not from the release \
         after 0.6.0, and mark LIB-QA-038 verified; {} problem(s): {problems:#?}",
        problems.len()
    );

    // Control: the 2.8 row's date alone reverted is reported, once.
    let row = owasp
        .lines()
        .find(|line| line.starts_with("| 2.8 SBOM is analyzed for risk |"))
        .unwrap_or_default();
    let reverted_row = SCAN_DATED.iter().fold(row.to_owned(), |row, date| {
        row.replace(date, "with the next release")
    });
    assert!(
        !row.is_empty() && reverted_row != row,
        "LIB-QA-038: setup: the mapping's 2.8 row names \"from 0.7.0\""
    );
    let reverted = owasp.replacen(row, &reverted_row, 1);
    let problems = sbom_scan_dating_problems(&threat_model, &reverted);
    assert!(
        problems.len() == 1
            && problems[0].contains("`| 2.8 SBOM is analyzed for risk |` row does not name"),
        "LIB-QA-038: the 2.8 row without \"from 0.7.0\" must be reported once; found \
         {problems:#?}"
    );
}

/// LIB-QA-038: the threat model's `| Release scan |` row before slice 0124
/// dated the scan.
const OLD_RELEASE_SCAN_ROW: &str = "| Release scan | From the release after 0.6.0, before anything \
    is recorded or published, the release workflow scans each SBOM with osv-scanner, pinned by \
    version and SHA-256, and stops on any known vulnerability. It may ignore only an advisory \
    `deny.toml` ignores, with a reason | LIB-QA-036 |";

/// LIB-QA-038: the OWASP mapping's 2.8 row before slice 0124 dated the scan.
const OLD_ANALYZED_ROW: &str = "| 2.8 SBOM is analyzed for risk | Met | From the release after \
    0.6.0, the release workflow scans each SBOM with osv-scanner, pinned by version and SHA-256, \
    before anything is recorded or published, and stops on any known vulnerability. cargo-deny \
    also analyses `Cargo.lock`, which the SBOM is made from, on each pull request and daily | \
    LIB-QA-036, LIB-QA-038 (not yet verified), LIB-QA-003 |";

#[test]
fn lib_qa_038_each_reverted_line_is_reported() {
    let threat_model = read("docs/threat-model.md");
    let owasp = read("docs/security/owasp.md");
    let row_of = |text: &str, start: &str| {
        text.lines()
            .find(|line| line.starts_with(start))
            .unwrap_or_else(|| panic!("LIB-QA-038: setup: a row starts `{start}`"))
            .to_owned()
    };
    let scan_row = row_of(&threat_model, "| Release scan |");
    let analyzed_row = row_of(&owasp, "| 2.8 SBOM is analyzed for risk |");
    let undated = |row: &str| {
        let undated = SCAN_DATED.iter().fold(row.to_owned(), |row, date| {
            row.replace(date, "with the next release")
        });
        assert_ne!(
            undated, row,
            "LIB-QA-038: setup: the row names \"from 0.7.0\": {row}"
        );
        undated
    };
    let unverified = analyzed_row.replacen("LIB-QA-038,", "LIB-QA-038 (not yet verified),", 1);
    assert_ne!(
        unverified, analyzed_row,
        "LIB-QA-038: setup: the 2.8 row names `LIB-QA-038,`"
    );

    let threat_stale = "docs/threat-model.md still holds \"release after 0.6.0\"";
    let threat_undated = "docs/threat-model.md's `| Release scan |` row does not name";
    let owasp_stale = "docs/security/owasp.md still holds \"release after 0.6.0\"";
    let owasp_undated = "`| 2.8 SBOM is analyzed for risk |` row does not name";
    let owasp_unverified = "row still marks \"LIB-QA-038 (not yet verified)\"";
    let cases: [(&str, String, String, &[&str]); 4] = [
        (
            "the threat model's Release scan row reverted",
            threat_model.replacen(&scan_row, OLD_RELEASE_SCAN_ROW, 1),
            owasp.clone(),
            &[threat_stale, threat_undated],
        ),
        (
            "the threat model's Release scan row undated",
            threat_model.replacen(&scan_row, &undated(&scan_row), 1),
            owasp.clone(),
            &[threat_undated],
        ),
        (
            "the mapping's 2.8 row reverted",
            threat_model.clone(),
            owasp.replacen(&analyzed_row, OLD_ANALYZED_ROW, 1),
            &[owasp_stale, owasp_undated, owasp_unverified],
        ),
        (
            "the mapping's 2.8 row marking LIB-QA-038 not yet verified",
            threat_model.clone(),
            owasp.replacen(&analyzed_row, &unverified, 1),
            &[owasp_unverified],
        ),
    ];
    for (what, threat_model, owasp, expected) in &cases {
        let problems = sbom_scan_dating_problems(threat_model, owasp);
        assert!(
            problems.len() == expected.len()
                && expected
                    .iter()
                    .zip(&problems)
                    .all(|(needle, problem)| problem.contains(needle)),
            "LIB-QA-038: {what} must be reported as {expected:#?}, in that order; found \
             {problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// LIB-QA-036: each SBOM is scanned for advisories before it is recorded
// ---------------------------------------------------------------------------

/// The release workflow.
const RELEASE_WORKFLOW: &str = ".github/workflows/release.yml";

/// The row the scan step is named for.
const SCAN_ROW: &str = "LIB-QA-036";

/// The forms of the version an SBOM file name may use in the scan step.
const VERSION_FORMS: [&str; 3] = ["$VERSION", "${VERSION}", "${{ steps.tag.outputs.version }}"];

/// What in a step ignores the scanner's exit status.
const IGNORES_EXIT: [&str; 6] = [
    "continue-on-error",
    "|| true",
    "|| :",
    "|| exit 0",
    "set +e",
    "$?",
];

/// The prefixes of the advisory ids a scan step may name.
const ADVISORY_PREFIXES: [&str; 3] = ["RUSTSEC-", "GHSA-", "CVE-"];

/// The problem of a scan step whose scanner is not pinned.
const NOT_PINNED: &str = "the scan step does not install its scanner at a fixed version \
                          verified by a SHA-256 in the workflow (`sha256sum --check`)";

/// `rel` under the repository root, read for the row `row`.
fn read_for(row: &str, rel: &str) -> String {
    fs::read_to_string(repository_root().join(rel))
        .unwrap_or_else(|e| panic!("{row}: read {rel}: {e}"))
}

/// How many spaces `line` starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The lines of the job `name` of the workflow `text`: those after its
/// `  <name>:` line under the top-level `jobs:`, up to the next job or
/// top-level key. Comment lines are dropped.
fn workflow_job<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("{name}:");
    let mut in_jobs = false;
    let mut in_job = false;
    let mut body = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if !trimmed.is_empty() && indent(line) == 0 {
            in_jobs = trimmed == "jobs:";
            in_job = false;
            continue;
        }
        if in_jobs && !trimmed.is_empty() && indent(line) == 2 {
            in_job = trimmed == header;
            continue;
        }
        if in_job {
            body.push(line);
        }
    }
    body
}

/// The steps of a job: each `- ` item six spaces deep under its `steps:`,
/// with its lines.
fn job_steps<'a>(job: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut steps: Vec<Vec<&str>> = Vec::new();
    let mut in_steps = false;
    for &line in job {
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

/// The inline value of the step's own key `key` (on its `- ` line or eight
/// spaces deep), without a trailing comment.
fn step_key(step: &[&str], key: &str) -> Option<String> {
    let head = format!("{key}:");
    step.iter().enumerate().find_map(|(i, line)| {
        let text = if i == 0 {
            line.trim().strip_prefix("- ")?
        } else if indent(line) == 8 {
            line.trim()
        } else {
            return None;
        };
        let value = text.strip_prefix(&head)?;
        let value = value.split(" #").next().unwrap_or_default();
        Some(value.trim().to_owned())
    })
}

/// The lines of the step's `run:` script, trimmed; empty when it has none.
fn step_script(step: &[&str]) -> Vec<String> {
    let Some(at) = step
        .iter()
        .position(|line| indent(line) == 8 && line.trim().starts_with("run:"))
    else {
        return Vec::new();
    };
    let value = step[at].trim().trim_start_matches("run:").trim();
    if !(value.starts_with('|') || value.starts_with('>')) {
        return vec![value.to_owned()];
    }
    step[at + 1..]
        .iter()
        .take_while(|line| indent(line) > 8)
        .map(|line| line.trim().to_owned())
        .collect()
}

/// Whether the step is named for `row`.
fn named_for(step: &[&str], row: &str) -> bool {
    step_key(step, "name").is_some_and(|name| name.contains(row))
}

/// The whitespace- and punctuation-separated words of `text`.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
        .filter(|word| !word.is_empty())
}

/// Whether `text` holds a SHA-256 written out: 64 lowercase hex digits.
fn has_sha256(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word.len() == 64 && word.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
}

/// Whether `text` holds a version `x.y.z` of numbers.
fn has_version(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|word| {
            let parts: Vec<&str> = word.split('.').collect();
            parts.len() == 3
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        })
}

/// Whether an action reference `uses` is pinned to a full commit SHA.
fn pinned_to_commit(uses: &str) -> bool {
    uses.split_once('@').is_some_and(|(_, commit)| {
        commit.len() == 40 && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    })
}

/// What is wrong with the LIB-QA-036 scan step of the `check` job `job`.
fn scan_step_problems(job: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    if job
        .iter()
        .any(|line| indent(line) == 4 && line.trim().starts_with("continue-on-error:"))
    {
        problems.push("the check job has `continue-on-error`".to_owned());
    }
    let steps = job_steps(job);
    let scans: Vec<usize> = (0..steps.len())
        .filter(|&i| named_for(&steps[i], SCAN_ROW))
        .collect();
    let scan = match scans.as_slice() {
        [] => {
            problems.push(format!("the check job has no step named for {SCAN_ROW}"));
            return problems;
        }
        [one] => *one,
        more => {
            problems.push(format!(
                "the check job has {} steps named for {SCAN_ROW}, not one",
                more.len()
            ));
            return problems;
        }
    };
    let step = &steps[scan];
    let text = step.join("\n");

    match steps
        .iter()
        .position(|s| s.join("\n").contains("cargo cyclonedx"))
    {
        None => problems
            .push("the check job has no step that writes the SBOMs (`cargo cyclonedx`)".to_owned()),
        Some(sbom) if sbom >= scan => problems
            .push("the scan step does not come after the step that writes the SBOMs".to_owned()),
        Some(_) => {}
    }
    match steps
        .iter()
        .position(|s| s.join("\n").contains("> SHA256SUMS"))
    {
        None => problems.push("the check job has no step that records `SHA256SUMS`".to_owned()),
        Some(sums) if sums <= scan => problems.push(
            "the scan step does not come before the step that records `SHA256SUMS`".to_owned(),
        ),
        Some(_) => {}
    }

    if let Some(uses) = step_key(step, "uses") {
        if !pinned_to_commit(&uses) {
            problems.push(format!(
                "the scan step's action is not pinned to a commit: {uses}"
            ));
        }
    } else {
        let checked = text.contains("sha256sum --check") || text.contains("sha256sum -c");
        if !(has_sha256(&text) && checked && has_version(&text)) {
            problems.push(NOT_PINNED.to_owned());
        }
        if step_script(step).iter().find(|line| !line.is_empty())
            != Some(&"set -euo pipefail".to_owned())
        {
            problems
                .push("the scan step's script does not start with `set -euo pipefail`".to_owned());
        }
    }

    for prefix in ["sacm-", "sacm-cli-"] {
        if !VERSION_FORMS
            .iter()
            .any(|version| text.contains(&format!("{prefix}{version}.cdx.json")))
        {
            problems.push(format!(
                "the scan step does not scan {prefix}$VERSION.cdx.json"
            ));
        }
    }
    for pattern in IGNORES_EXIT {
        if text.contains(pattern) {
            problems.push(format!(
                "the scan step ignores the scanner's exit status: `{pattern}`"
            ));
        }
    }
    if step_key(step, "if").is_some() {
        problems.push("the scan step has an `if:` condition, so it may not run".to_owned());
    }
    problems
}

/// The advisory ids `text` names: words that start with `RUSTSEC-`, `GHSA-`
/// or `CVE-` followed by a letter or digit.
fn advisory_ids(text: &str) -> BTreeSet<String> {
    words(text)
        .map(|word| word.trim_end_matches(['-', '.']))
        .filter(|word| {
            ADVISORY_PREFIXES.iter().any(|prefix| {
                word.strip_prefix(prefix)
                    .and_then(|rest| rest.chars().next())
                    .is_some_and(|c| c.is_ascii_alphanumeric())
            })
        })
        .map(str::to_owned)
        .collect()
}

/// Where `deny.toml` and the scan step `scan` disagree on the advisories
/// they ignore, and each ignore entry of `deny.toml` without an id or a
/// reason.
fn exception_problems(deny: &str, scan: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let table: toml::Table = match deny.parse() {
        Ok(table) => table,
        Err(e) => return vec![format!("deny.toml does not parse: {e}")],
    };
    let mut ignored = BTreeSet::new();
    let entries = match lookup(&table, &["advisories", "ignore"]) {
        None => Vec::new(),
        Some(toml::Value::Array(entries)) => entries.clone(),
        Some(other) => {
            return vec![format!(
                "deny.toml's `[advisories] ignore` is not an array: {other}"
            )];
        }
    };
    for entry in &entries {
        match entry {
            toml::Value::String(id) => {
                problems.push(format!("deny.toml ignores {id} without a reason"));
                ignored.insert(id.clone());
            }
            toml::Value::Table(fields) => {
                let Some(id) = fields.get("id").and_then(toml::Value::as_str) else {
                    problems.push(format!(
                        "deny.toml has an `[advisories] ignore` entry without an `id`: {entry}"
                    ));
                    continue;
                };
                let reason = fields.get("reason").and_then(toml::Value::as_str);
                if reason.is_none_or(|reason| reason.trim().is_empty()) {
                    problems.push(format!("deny.toml ignores {id} without a reason"));
                }
                ignored.insert(id.to_owned());
            }
            other => problems.push(format!(
                "deny.toml has an `[advisories] ignore` entry that is not an id or a table: {other}"
            )),
        }
    }
    let scanned = advisory_ids(scan);
    for id in ignored.difference(&scanned) {
        problems.push(format!("deny.toml ignores {id}; the scan step does not"));
    }
    for id in scanned.difference(&ignored) {
        problems.push(format!("the scan step ignores {id}; deny.toml does not"));
    }
    problems
}

/// The text of the one step of the `check` job named for LIB-QA-036.
fn real_scan_step(row: &str) -> String {
    let workflow = read_for(row, RELEASE_WORKFLOW);
    let job = workflow_job(&workflow, "check");
    let steps = job_steps(&job);
    let scans: Vec<&Vec<&str>> = steps
        .iter()
        .filter(|step| named_for(step, SCAN_ROW))
        .collect();
    assert_eq!(
        scans.len(),
        1,
        "{row}: {RELEASE_WORKFLOW}'s `check` job has exactly one step named for {SCAN_ROW}"
    );
    scans[0].join("\n")
}

#[test]
fn lib_qa_036_the_check_job_scans_each_sbom_before_recording_it() {
    let workflow = read_for("LIB-QA-036", RELEASE_WORKFLOW);
    let job = workflow_job(&workflow, "check");
    assert!(
        job_steps(&job).len() > 2,
        "LIB-QA-036: precondition: {RELEASE_WORKFLOW} has a `check` job with its steps"
    );
    let problems = scan_step_problems(&job);
    assert!(
        problems.is_empty(),
        "LIB-QA-036: {RELEASE_WORKFLOW}'s `check` job must scan both SBOMs with a pinned scanner, \
         after writing them and before recording SHA256SUMS, and fail on any finding; {} \
         problem(s): {problems:#?}",
        problems.len()
    );
}

#[test]
fn lib_qa_036_deny_toml_and_the_scan_step_ignore_the_same_advisories() {
    let scan = real_scan_step("LIB-QA-036");
    let problems = exception_problems(&read_for("LIB-QA-036", "deny.toml"), &scan);
    assert!(
        problems.is_empty(),
        "LIB-QA-036: the scan step ignores exactly the advisories `deny.toml` ignores, each with \
         a reason; {} problem(s): {problems:#?}",
        problems.len()
    );
}

/// A synthetic `check` job of `steps`, in order.
fn synthetic_job(steps: &[&str]) -> String {
    format!(
        "name: release\njobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n{}\n  publish:\n    \
         steps:\n      - run: cargo publish\n",
        steps.join("\n")
    )
}

/// The step that writes the SBOMs.
const SBOM_STEP: &str = "      - name: A CycloneDX SBOM of each crate (LIB-QA-023)\n        run: |\n          \
                         set -euo pipefail\n          cargo cyclonedx --format json\n";

/// The step that records `SHA256SUMS`.
const SUMS_STEP: &str = "      - id: files\n        name: What this job made, by SHA-256 (LIB-QA-033)\n        \
                         run: |\n          set -euo pipefail\n          sha256sum notes.md > SHA256SUMS\n";

/// A scan step that downloads a scanner by version and checks its SHA-256.
const RUN_SCAN: &str = "      - name: Scan each SBOM for known vulnerabilities (LIB-QA-036)\n        env:\n          \
                        VERSION: ${{ steps.tag.outputs.version }}\n        run: |\n          set -euo pipefail\n          \
                        curl -sSfL -o scanner https://example.invalid/scanner/v1.2.3/scanner_linux_amd64\n          \
                        echo \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  scanner\" | sha256sum --check --strict\n          \
                        chmod +x scanner\n          \
                        ./scanner --sbom \"target/release-files/sacm-$VERSION.cdx.json\" --sbom \"target/release-files/sacm-cli-$VERSION.cdx.json\"\n";

/// A scan step through an action pinned by commit.
const ACTION_SCAN: &str = "      - name: Scan each SBOM for known vulnerabilities (LIB-QA-036)\n        \
                           uses: example/sbom-scan-action@0123456789abcdef0123456789abcdef01234567 # v1.2.3\n        \
                           with:\n          \
                           sboms: target/release-files/sacm-${{ steps.tag.outputs.version }}.cdx.json target/release-files/sacm-cli-${{ steps.tag.outputs.version }}.cdx.json\n";

/// The problems [`scan_step_problems`] finds in the job of `steps`.
fn synthetic_problems(steps: &[&str]) -> Vec<String> {
    let text = synthetic_job(steps);
    scan_step_problems(&workflow_job(&text, "check"))
}

/// `RUN_SCAN` with `from` replaced by `to`; `from` must occur in it.
fn run_scan_with(from: &str, to: &str) -> String {
    assert!(
        RUN_SCAN.contains(from),
        "LIB-QA-036: precondition: the run scan step holds {from:?}"
    );
    RUN_SCAN.replacen(from, to, 1)
}

/// Assert that each scan step of `cases`, between the SBOM step and the
/// `SHA256SUMS` step, has exactly its problems.
fn assert_reported(cases: &[(String, Vec<String>, &str)]) {
    for (scan, expected, what) in cases {
        assert_eq!(
            &synthetic_problems(&[SBOM_STEP, scan, SUMS_STEP]),
            expected,
            "LIB-QA-036: {what} is reported"
        );
    }
}

#[test]
fn lib_qa_036_the_scan_step_check_reports_an_unpinned_scanner_or_a_missing_sbom() {
    for (good, what) in [(RUN_SCAN, "a run step"), (ACTION_SCAN, "a pinned action")] {
        assert_eq!(
            synthetic_problems(&[SBOM_STEP, good, SUMS_STEP]),
            Vec::<String>::new(),
            "LIB-QA-036: a scan through {what}, in its place, has no problem"
        );
    }

    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let cases: Vec<(String, Vec<String>, &str)> = vec![
        (
            run_scan_with(" | sha256sum --check --strict", ""),
            vec![NOT_PINNED.to_owned()],
            "the download is not checked",
        ),
        (
            run_scan_with(digest, "$SCANNER_SHA256"),
            vec![NOT_PINNED.to_owned()],
            "no SHA-256 is written in the workflow",
        ),
        (
            run_scan_with("/v1.2.3/", "/latest/"),
            vec![NOT_PINNED.to_owned()],
            "no fixed version",
        ),
        (
            ACTION_SCAN.replacen("@0123456789abcdef0123456789abcdef01234567", "@v1", 1),
            vec![
                "the scan step's action is not pinned to a commit: example/sbom-scan-action@v1"
                    .to_owned(),
            ],
            "an action pinned by tag",
        ),
        (
            run_scan_with(
                " --sbom \"target/release-files/sacm-cli-$VERSION.cdx.json\"",
                "",
            ),
            vec!["the scan step does not scan sacm-cli-$VERSION.cdx.json".to_owned()],
            "the sacm-cli SBOM is not scanned",
        ),
        (
            run_scan_with(
                " --sbom \"target/release-files/sacm-$VERSION.cdx.json\"",
                "",
            ),
            vec!["the scan step does not scan sacm-$VERSION.cdx.json".to_owned()],
            "the sacm SBOM is not scanned",
        ),
        (
            run_scan_with("set -euo pipefail\n", "set -eu\n"),
            vec!["the scan step's script does not start with `set -euo pipefail`".to_owned()],
            "the script does not stop on a failure in a pipe",
        ),
    ];
    assert_reported(&cases);
}

#[test]
fn lib_qa_036_the_scan_step_check_reports_an_ignored_exit_status() {
    let scan_line = "./scanner --sbom";
    let cases: Vec<(String, Vec<String>, &str)> = vec![
        (
            run_scan_with(
                "        run: |\n",
                "        continue-on-error: true\n        run: |\n",
            ),
            vec!["the scan step ignores the scanner's exit status: `continue-on-error`".to_owned()],
            "the step continues on error",
        ),
        (
            run_scan_with(".cdx.json\"\n", ".cdx.json\" || true\n"),
            vec!["the scan step ignores the scanner's exit status: `|| true`".to_owned()],
            "`|| true`",
        ),
        (
            run_scan_with(".cdx.json\"\n", ".cdx.json\" || :\n"),
            vec!["the scan step ignores the scanner's exit status: `|| :`".to_owned()],
            "`|| :`",
        ),
        (
            run_scan_with(".cdx.json\"\n", ".cdx.json\" || exit 0\n"),
            vec!["the scan step ignores the scanner's exit status: `|| exit 0`".to_owned()],
            "`|| exit 0`",
        ),
        (
            run_scan_with(scan_line, &format!("set +e\n          {scan_line}")),
            vec!["the scan step ignores the scanner's exit status: `set +e`".to_owned()],
            "`set +e`",
        ),
        (
            run_scan_with(
                ".cdx.json\"\n",
                ".cdx.json\"; echo \"scanner exited with $?\"\n",
            ),
            vec!["the scan step ignores the scanner's exit status: `$?`".to_owned()],
            "the exit code read and ignored",
        ),
        (
            run_scan_with("        env:\n", "        if: false\n        env:\n"),
            vec!["the scan step has an `if:` condition, so it may not run".to_owned()],
            "a condition that skips the step",
        ),
    ];
    assert_reported(&cases);

    let job_level = synthetic_job(&[SBOM_STEP, RUN_SCAN, SUMS_STEP]).replacen(
        "    runs-on: ubuntu-latest\n",
        "    runs-on: ubuntu-latest\n    continue-on-error: true\n",
        1,
    );
    assert_eq!(
        scan_step_problems(&workflow_job(&job_level, "check")),
        vec!["the check job has `continue-on-error`".to_owned()],
        "LIB-QA-036: a job that continues on error is reported"
    );
}

#[test]
fn lib_qa_036_the_scan_step_check_reports_a_step_out_of_place() {
    let orders: [(&[&str], Vec<String>, &str); 6] = [
        (
            &[SBOM_STEP, SUMS_STEP],
            vec![format!("the check job has no step named for {SCAN_ROW}")],
            "no scan step",
        ),
        (
            &[SBOM_STEP, RUN_SCAN, ACTION_SCAN, SUMS_STEP],
            vec![format!(
                "the check job has 2 steps named for {SCAN_ROW}, not one"
            )],
            "two scan steps",
        ),
        (
            &[RUN_SCAN, SBOM_STEP, SUMS_STEP],
            vec!["the scan step does not come after the step that writes the SBOMs".to_owned()],
            "a scan before the SBOMs are written",
        ),
        (
            &[SBOM_STEP, SUMS_STEP, RUN_SCAN],
            vec![
                "the scan step does not come before the step that records `SHA256SUMS`".to_owned(),
            ],
            "a scan after SHA256SUMS is recorded",
        ),
        (
            &[RUN_SCAN, SUMS_STEP],
            vec!["the check job has no step that writes the SBOMs (`cargo cyclonedx`)".to_owned()],
            "no SBOM step",
        ),
        (
            &[SBOM_STEP, RUN_SCAN],
            vec!["the check job has no step that records `SHA256SUMS`".to_owned()],
            "no SHA256SUMS step",
        ),
    ];
    for (steps, expected, what) in &orders {
        assert_eq!(
            &synthetic_problems(steps),
            expected,
            "LIB-QA-036: {what} is reported"
        );
    }
}

/// The download of the scanner the scan step's script runs: this, a version
/// `x.y.z`, then [`SCANNER_ASSET`].
const SCANNER_URL: &str = "curl --proto '=https' --tlsv1.2 -sSfL -o \"$scanner\" \
                           https://github.com/google/osv-scanner/releases/download/v";

/// The end of the scanner's download line.
const SCANNER_ASSET: &str = "/osv-scanner_linux_amd64";

/// Whether a line of the scan step's script is the one expected there.
type Fits<'f> = &'f dyn Fn(&str) -> bool;

/// LIB-QA-036: what is wrong with the `run:` script `script` of the scan step,
/// its lines trimmed, against the one script that leaves the scanner's exit
/// status to `set -euo pipefail`: these lines, in order, each exactly, the
/// download's version and the SHA-256 written out in theirs. A denylist of
/// what ignores an exit status misses forms such as `|| echo`, `if ...; then
/// :; fi`, `! "$scanner"`, a `{ ...; } || ...` block, `--allow-no-lockfiles`
/// or `--config <file>`; a line that is not exactly one of these is reported.
/// osv-scanner reads ignores from a configuration file (`[[IgnoredVulns]]`), which this check refuses: an advisory the scan must ignore, as `deny.toml` ignores it, needs this check changed to allow one `--config` file that names exactly `deny.toml`'s ignores.
fn scan_script_problems(script: &[String]) -> Vec<String> {
    let is_download = |line: &str| {
        line.strip_prefix(SCANNER_URL)
            .and_then(|rest| rest.strip_suffix(SCANNER_ASSET))
            .is_some_and(|version| {
                let parts: Vec<&str> = version.split('.').collect();
                parts.len() == 3
                    && parts
                        .iter()
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            })
    };
    let is_check = |line: &str| {
        line.strip_prefix("echo \"")
            .and_then(|rest| rest.strip_suffix("  $scanner\" | sha256sum --check --strict"))
            .is_some_and(|digest| {
                digest.len() == 64
                    && digest
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            })
    };
    let expected: [(&str, Fits<'_>); 7] = [
        ("set -euo pipefail", &|line| line == "set -euo pipefail"),
        ("scanner=\"$RUNNER_TEMP/osv-scanner\"", &|line| {
            line == "scanner=\"$RUNNER_TEMP/osv-scanner\""
        }),
        ("the download of a version x.y.z", &is_download),
        ("the SHA-256 check", &is_check),
        ("chmod +x \"$scanner\"", &|line| {
            line == "chmod +x \"$scanner\""
        }),
        (
            "\"$scanner\" scan source --lockfile \"target/release-files/sacm-$VERSION.cdx.json\"",
            &|line| {
                line == "\"$scanner\" scan source --lockfile \
                         \"target/release-files/sacm-$VERSION.cdx.json\""
            },
        ),
        (
            "\"$scanner\" scan source --lockfile \"target/release-files/sacm-cli-$VERSION.cdx.json\"",
            &|line| {
                line == "\"$scanner\" scan source --lockfile \
                         \"target/release-files/sacm-cli-$VERSION.cdx.json\""
            },
        ),
    ];
    let lines: Vec<&str> = script
        .iter()
        .map(String::as_str)
        .filter(|line| !line.is_empty())
        .collect();
    let mut problems = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        match expected.get(n) {
            Some((_, fits)) if fits(line) => {}
            Some((want, _)) => problems.push(format!(
                "the scan step's script line {} is `{line}`, not {want}",
                n + 1
            )),
            None => problems.push(format!(
                "the scan step's script has the line `{line}` after the scans"
            )),
        }
    }
    for (want, _) in expected.iter().skip(lines.len()) {
        problems.push(format!("the scan step's script lacks {want}"));
    }
    problems
}

/// The trimmed `run:` script of the one step of the `check` job named for
/// LIB-QA-036, and the `check` job's text.
fn real_scan_script(row: &str) -> (Vec<String>, String) {
    let workflow = read_for(row, RELEASE_WORKFLOW).replace("\r\n", "\n");
    let job = workflow_job(&workflow, "check");
    let steps = job_steps(&job);
    let scans: Vec<&Vec<&str>> = steps
        .iter()
        .filter(|step| named_for(step, SCAN_ROW))
        .collect();
    assert_eq!(
        scans.len(),
        1,
        "{row}: setup: {RELEASE_WORKFLOW}'s `check` job has exactly one step named for {SCAN_ROW}"
    );
    (step_script(scans[0]), job.join("\n"))
}

#[test]
fn lib_qa_036_the_scan_step_runs_each_scanner_line_exactly() {
    let (script, job) = real_scan_script("LIB-QA-036");
    assert_eq!(
        scan_script_problems(&script),
        Vec::<String>::new(),
        "LIB-QA-036: the scan step's script must be exactly the download, its check and one \
         `\"$scanner\" scan source --lockfile \"<sbom>\"` line per SBOM"
    );
    // A configuration file is read from where the scanned file is; none may
    // be written or named there (package-level ignores).
    assert!(
        !job.contains("osv-scanner.toml") && !job.contains("--config"),
        "LIB-QA-036: the check job names no osv-scanner configuration"
    );

    // Controls: each way past a denylist is reported, once.
    let sacm =
        "\"$scanner\" scan source --lockfile \"target/release-files/sacm-$VERSION.cdx.json\"";
    let cli =
        "\"$scanner\" scan source --lockfile \"target/release-files/sacm-cli-$VERSION.cdx.json\"";
    let with = |from: &str, to: &[&str]| -> Vec<String> {
        assert!(
            script.iter().any(|line| line == from),
            "LIB-QA-036: setup: the script has the line `{from}`"
        );
        script
            .iter()
            .flat_map(|line| {
                if line == from {
                    to.iter().map(|&line| line.to_owned()).collect()
                } else {
                    vec![line.clone()]
                }
            })
            .collect()
    };
    let cases: [(&str, Vec<String>, usize); 8] = [
        (
            "`|| echo`",
            with(sacm, &[&format!("{sacm} || echo \"scan failed\"")]),
            1,
        ),
        (
            "`if ...; then :; fi`",
            with(sacm, &[&format!("if {sacm}; then :; fi")]),
            1,
        ),
        ("`! \"$scanner\"`", with(cli, &[&format!("! {cli}")]), 1),
        (
            "`--allow-no-lockfiles`",
            with(
                cli,
                &[&cli.replacen(" scan source", " scan source --allow-no-lockfiles", 1)],
            ),
            1,
        ),
        (
            "`--config` with a committed file",
            with(
                sacm,
                &[&sacm.replacen(" --lockfile", " --config osv-scanner.toml --lockfile", 1)],
            ),
            1,
        ),
        (
            "a block whose failure is ignored",
            with(sacm, &["{", sacm])
                .into_iter()
                .flat_map(|line| {
                    if line == cli {
                        vec![line, "} || echo skipped".to_owned()]
                    } else {
                        vec![line]
                    }
                })
                .collect(),
            4,
        ),
        ("the sacm-cli SBOM not scanned", with(cli, &[]), 1),
        ("a line after the scans", with(cli, &[cli, "echo done"]), 1),
    ];
    for (what, mutated, count) in &cases {
        assert_ne!(
            mutated, &script,
            "LIB-QA-036: setup: {what} changes the script"
        );
        let problems = scan_script_problems(mutated);
        assert_eq!(
            problems.len(),
            *count,
            "LIB-QA-036: {what} must be reported {count} time(s): {problems:#?}"
        );
    }
}

#[test]
fn lib_qa_036_the_exception_check_reports_a_mismatch_either_way() {
    let deny_with = |ignore: &str| format!("[advisories]\nversion = 2\nignore = [{ignore}]\n");
    let scan_ignoring =
        |ids: &str| RUN_SCAN.replacen("./scanner --sbom", &format!("./scanner {ids} --sbom"), 1);
    let reasoned =
        "{ id = \"RUSTSEC-2024-0001\", reason = \"not reachable: only the CLI's tests use it\" }";

    let cases: Vec<(String, String, Vec<String>, &str)> = vec![
        (
            "[advisories]\nversion = 2\n".to_owned(),
            RUN_SCAN.to_owned(),
            vec![],
            "neither ignores anything",
        ),
        (
            deny_with(reasoned),
            scan_ignoring("--ignore RUSTSEC-2024-0001"),
            vec![],
            "both ignore the same advisory, with a reason",
        ),
        (
            deny_with(reasoned),
            RUN_SCAN.to_owned(),
            vec!["deny.toml ignores RUSTSEC-2024-0001; the scan step does not".to_owned()],
            "deny.toml ignores an advisory the scan step does not",
        ),
        (
            "[advisories]\nversion = 2\n".to_owned(),
            scan_ignoring("--ignore GHSA-abcd-efgh-ijkl --ignore CVE-2024-12345"),
            vec![
                "the scan step ignores CVE-2024-12345; deny.toml does not".to_owned(),
                "the scan step ignores GHSA-abcd-efgh-ijkl; deny.toml does not".to_owned(),
            ],
            "the scan step ignores advisories deny.toml does not",
        ),
        (
            deny_with("\"RUSTSEC-2024-0001\""),
            scan_ignoring("--ignore RUSTSEC-2024-0001"),
            vec!["deny.toml ignores RUSTSEC-2024-0001 without a reason".to_owned()],
            "an id ignored without a reason",
        ),
        (
            deny_with("{ id = \"RUSTSEC-2024-0001\", reason = \" \" }"),
            scan_ignoring("--ignore RUSTSEC-2024-0001"),
            vec!["deny.toml ignores RUSTSEC-2024-0001 without a reason".to_owned()],
            "an id ignored with a blank reason",
        ),
        (
            deny_with("{ reason = \"why\" }"),
            RUN_SCAN.to_owned(),
            vec![
                "deny.toml has an `[advisories] ignore` entry without an `id`: { reason = \"why\" }"
                    .to_owned(),
            ],
            "an entry without an id",
        ),
    ];
    for (deny, scan, expected, what) in &cases {
        assert_eq!(
            &exception_problems(deny, scan),
            expected,
            "LIB-QA-036: {what}: the exception check reports exactly this"
        );
    }
}

#[test]
fn lib_qa_036_the_docs_say_the_sboms_are_scanned_before_publishing() {
    const OWASP: &str = "docs/security/owasp.md";
    const THREAT_MODEL: &str = "docs/threat-model.md";
    const RELEASING: &str = "docs/releasing.md";
    let mut problems = Vec::new();

    let owasp = read_for("LIB-QA-036", OWASP);
    let section = |heading: &str| -> Vec<&str> {
        owasp
            .lines()
            .skip_while(|line| !line.starts_with(heading))
            .skip(1)
            .take_while(|line| !line.starts_with("## "))
            .collect()
    };
    let scvs = section("## SCVS 1.0");
    match scvs.iter().find(|line| line.starts_with("| 2.8 ")) {
        None => problems.push(format!("{OWASP}'s SCVS table has no `| 2.8 ` row")),
        Some(row) => {
            let cells: Vec<&str> = row.split('|').map(str::trim).collect();
            if cells.get(2) != Some(&"Met") {
                problems.push(format!("{OWASP}'s SCVS 2.8 row is not Met: {row:?}"));
            }
            if !row.contains(SCAN_ROW) {
                problems.push(format!(
                    "{OWASP}'s SCVS 2.8 row does not cite {SCAN_ROW}: {row:?}"
                ));
            }
        }
    }
    if section("## Gaps")
        .iter()
        .any(|line| line.starts_with("| 2.8 "))
    {
        problems.push(format!("{OWASP}'s Gaps table still lists SCVS 2.8"));
    }

    let threat_model = read_for("LIB-QA-036", THREAT_MODEL);
    if !threat_model
        .lines()
        .any(|line| line.starts_with('|') && line.contains(SCAN_ROW) && line.contains("scan"))
    {
        problems.push(format!(
            "{THREAT_MODEL} has no table row that says the SBOMs are scanned and cites {SCAN_ROW}"
        ));
    }

    let releasing = read_for("LIB-QA-036", RELEASING);
    if !releasing.contains(SCAN_ROW) {
        problems.push(format!("{RELEASING} does not name {SCAN_ROW}"));
    }
    let failing: String = releasing
        .lines()
        .skip_while(|line| !line.starts_with("## When something fails"))
        .take_while(|line| !line.starts_with("## ") || line.starts_with("## When something fails"))
        .collect::<Vec<_>>()
        .join("\n");
    if !failing.contains("`deny.toml`") {
        problems.push(format!(
            "{RELEASING}'s \"When something fails\" does not say to ignore an advisory in \
             `deny.toml` when the scan fails"
        ));
    }

    assert!(
        problems.is_empty(),
        "LIB-QA-036: the docs must say the SBOMs are scanned before publishing and what to do \
         when the scan fails; {} problem(s): {problems:#?}",
        problems.len()
    );
}
