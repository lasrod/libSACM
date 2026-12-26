//! Account for every strict conversion in the schema job (LIB-TOOL-023).
//! The inventory comes from review. A failed conversion cannot update it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Output;

use sacm::xmi::{self, Limits, Mode, ReadOptions, WriteOptions};

use super::METADATA_ONLY;
use crate::{fetch::CORPUS_DEST, output_error};

const MANIFEST: &str = "xtask/schema-expectations.toml";
const SACM: &str = "crates/sacm/tests/data/sacm23";
const COMPAT: &str = "crates/sacm/tests/data/compat";

/// Discover the same inputs as the schema job: XMI fixtures and the entire
/// fetched corpus (which includes .model, .sacm and other extensions).
fn inputs(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut dirs = vec![SACM.to_owned(), COMPAT.to_owned(), CORPUS_DEST.to_owned()];
    while let Some(dir) = dirs.pop() {
        let read_error = |e| format!("read {dir}: {e}");
        for entry in fs::read_dir(root.join(&dir)).map_err(read_error)? {
            let entry = entry.map_err(read_error)?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| format!("non-UTF-8 name in {dir}"))?;
            let path = format!("{dir}/{name}");
            let kind = entry.file_type().map_err(read_error)?;
            if kind.is_dir() {
                dirs.push(path);
            } else if !kind.is_file() {
                return Err(format!("expected a regular file: {path}"));
            } else if path.starts_with(CORPUS_DEST)
                || Path::new(&path)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("xmi"))
            {
                found.insert(path);
            }
        }
    }
    Ok(found)
}

/// Load the reviewed expectations, keyed by repository-relative input path.
///
/// # Errors
///
/// Rejects a malformed manifest, missing or unlisted inputs, and any change
/// to the two metadata exceptions without a corresponding change to S7.
pub fn inventory(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let text =
        fs::read_to_string(root.join(MANIFEST)).map_err(|e| format!("read {MANIFEST}: {e}"))?;
    let cases: BTreeMap<String, String> =
        toml::from_str(&text).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut files = inputs(root)?;
    let mut errors = Vec::new();
    for (name, expected) in &cases {
        if !files.remove(name) {
            errors.push(format!("missing input {name}"));
        }
        if !matches!(
            expected.as_str(),
            "valid"
                | "metadata"
                | "read:SACM-XMI-001"
                | "write:SACM-XMI-006"
                | "write:SACM-XMI-016"
        ) {
            errors.push(format!("{name}: unknown expectation {expected:?}"));
        }
        if METADATA_ONLY.contains(&name.as_str()) != (expected == "metadata") {
            errors.push(format!(
                "{name}: metadata expectation disagrees with METADATA_ONLY"
            ));
        }
    }
    for &name in METADATA_ONLY {
        if !cases.contains_key(name) {
            errors.push(format!("missing metadata expectation for {name}"));
        }
    }
    errors.extend(
        files
            .into_iter()
            .map(|name| format!("unlisted input {name}")),
    );
    if errors.is_empty() {
        Ok(cases)
    } else {
        Err(format!("{MANIFEST}: {}", errors.join("\n")))
    }
}

/// Exit 1 also covers reload failures and differences. Exit 2 also covers
/// I/O. Require both the typed refusal and its report from the CLI.
fn check_refusal(root: &Path, name: &str, expected: &str, run: &Output) -> Result<(), String> {
    let mut bytes = Vec::new();
    fs::File::open(root.join(name))
        .and_then(|f| {
            f.take(Limits::default().max_input_bytes() + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| format!("read {name}: {e}"))?;
    let options = ReadOptions::default().with_mode(Mode::Tolerant);
    let matches = match xmi::read(&bytes, &options) {
        Err(error) => {
            let code = error.code().as_str();
            expected == format!("read:{code}")
                && run.status.code() == Some(2)
                && run.stdout.is_empty()
                && run.stderr == format!("sacm: {name}: {code} {error}\n").as_bytes()
        }
        Ok(input) => match xmi::write(input.document(), &WriteOptions::default()) {
            Err(error) => {
                expected == format!("write:{}", error.code().as_str())
                    && run.status.code() == Some(1)
                    && run.stderr.is_empty()
                    && run
                        .stdout
                        .ends_with(format!("{name}: round trip failed: {error}\n").as_bytes())
            }
            Ok(_) => false,
        },
    };
    if matches {
        Ok(())
    } else {
        Err(unexpected(name, expected, run))
    }
}

fn unexpected(name: &str, expected: &str, run: &Output) -> String {
    format!(
        "{name}: expected {expected}, got {}\n{}{}",
        run.status,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    )
}

/// Run each case once in a newly created directory under `parent`. Return
/// that directory and the required output names mapped to their sources.
/// `convert` receives the relative input name and the fresh destination.
///
/// # Errors
///
/// Refuses output name collisions, execution errors and unexpected results.
/// The schema check verifies that every required output was actually written.
pub fn produce_with(
    root: &Path,
    parent: &Path,
    cases: &BTreeMap<String, String>,
    convert: &mut dyn FnMut(&str, &Path) -> io::Result<Output>,
    out: &mut dyn Write,
) -> Result<(PathBuf, BTreeMap<String, String>), String> {
    fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = parent.join(format!("{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let mut required = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (name, expected) in cases {
        let relative = name
            .strip_prefix("crates/sacm/tests/data/sacm23/")
            .or_else(|| name.strip_prefix("third_party/"))
            .unwrap_or(name);
        let file = relative.replace('/', "__");
        if !seen.insert(file.clone()) {
            return Err(format!("{name}: duplicate output name {file}"));
        }
        let path = dir.join(&file);
        let run = convert(name, &path).map_err(|e| format!("run sacm roundtrip on {name}: {e}"))?;
        if matches!(expected.as_str(), "valid" | "metadata") {
            if !run.status.success() {
                return Err(unexpected(name, expected, &run));
            }
            required.insert(file, name.clone());
        } else {
            check_refusal(root, name, expected, &run)?;
            if path.try_exists().map_err(|e| format!("{name}: {e}"))? {
                return Err(format!("{name}: unexpected output after refusal"));
            }
            writeln!(out, "refused {name} ({expected})").map_err(output_error)?;
        }
    }
    Ok((dir, required))
}
