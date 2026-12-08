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
//! The checks read the real files and run the cargo the tests run under;
//! nothing on disk is changed.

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

#[test]
fn lib_qa_037_the_docs_date_the_sbom_attestations_from_0_6_0() {
    const THREAT_MODEL: &str = "docs/threat-model.md";
    const OWASP: &str = "docs/security/owasp.md";
    const STALE: &str = "from the release after 0.5.3";
    const DATED: &str = "from 0.6.0";
    let mut problems = Vec::new();

    let threat_model = read(THREAT_MODEL);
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

    let owasp = read(OWASP);
    if owasp.contains(STALE) {
        problems.push(format!("{OWASP} still holds {STALE:?}"));
    }
    if !owasp.contains(DATED) {
        problems.push(format!("{OWASP} does not name {DATED:?}"));
    }

    assert!(
        problems.is_empty(),
        "LIB-QA-037: the docs must date the SBOM attestations from 0.6.0, not from \
         the release after 0.5.3; {} problem(s): {problems:#?}",
        problems.len()
    );
}
