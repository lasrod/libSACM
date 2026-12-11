//! Tests that pin the auto traits of every iterator the crate returns as
//! `impl Trait` (LIB-API-027; Rust API Guidelines C-SEND-SYNC).
//!
//! - `lib_api_027_every_returned_iterator_is_send_and_sync` calls each such
//!   function and passes what it returns to [`pinned`], whose `Send + Sync`
//!   bound fails to compile when a change drops either auto trait.
//! - `lib_api_027_every_public_function_returning_impl_trait_is_pinned`
//!   scans `crates/sacm/src` for every `pub fn` whose return type holds
//!   `impl`, and fails when that list is not [`RETURNS_IMPL_TRAIT`], so a new
//!   such function must be pinned too. The workspace lint `unreachable_pub`
//!   makes every `pub fn` reachable, so the scan sees exactly the public ones.

use std::path::{Path, PathBuf};

use sacm::edit::{self, CreateArgumentPackage};
use sacm::model::{Document, ElementKind, PreservedChild};
use sacm::xmi::{self, Mode, ReadOptions};

const ROW: &str = "LIB-API-027";

/// Every public function of `sacm` that returns `impl Trait`, as (file under
/// `src`, name), sorted: the 16 of 0.7.1.
const RETURNS_IMPL_TRAIT: [(&str, &str); 16] = [
    ("model/document.rs", "ancestors"),
    ("model/document.rs", "children"),
    ("model/document.rs", "descendants"),
    ("model/document.rs", "descriptions"),
    ("model/document.rs", "elements"),
    ("model/document.rs", "implementation_constraints"),
    ("model/document.rs", "notes"),
    ("model/document.rs", "preserved_attributes"),
    ("model/document.rs", "preserved_children"),
    ("model/document.rs", "preserved_elements"),
    ("model/document.rs", "properties"),
    ("model/document.rs", "roots"),
    ("model/document.rs", "tagged_values"),
    ("model/kind.rs", "child_kinds"),
    ("model/preserved_view.rs", "attributes"),
    ("model/preserved_view.rs", "children"),
];

/// Records `name`; compiles only when what the function returns is `Send`
/// and `Sync`.
fn pinned<T: Send + Sync>(name: &'static str, _returned: &T, seen: &mut Vec<&'static str>) {
    seen.push(name);
}

#[test]
fn lib_api_027_every_returned_iterator_is_send_and_sync() {
    let mut doc = Document::new();
    if let Err(error) = edit::apply(
        &mut doc,
        CreateArgumentPackage::root("Arguments").with_id("p"),
    ) {
        panic!("{ROW}: setup: the package is refused: {error}");
    }
    let Some(p) = doc.get("p") else {
        panic!("{ROW}: setup: the document has no p");
    };
    let mut seen = Vec::new();
    pinned("roots", &doc.roots(), &mut seen);
    pinned("elements", &doc.elements(), &mut seen);
    pinned("descriptions", &p.descriptions(), &mut seen);
    pinned(
        "implementation_constraints",
        &p.implementation_constraints(),
        &mut seen,
    );
    pinned("notes", &p.notes(), &mut seen);
    pinned("tagged_values", &p.tagged_values(), &mut seen);
    pinned("properties", &p.properties(), &mut seen);
    pinned("children", &p.children(), &mut seen);
    pinned("ancestors", &p.ancestors(), &mut seen);
    pinned("descendants", &p.descendants(), &mut seen);
    pinned("child_kinds", &ElementKind::Claim.child_kinds(), &mut seen);
    let kept = kept_document();
    let Some(c) = kept.get("c") else {
        panic!("{ROW}: setup: the tolerant read has no c");
    };
    pinned("preserved_attributes", &c.preserved_attributes(), &mut seen);
    pinned("preserved_children", &c.preserved_children(), &mut seen);
    pinned("preserved_elements", &kept.preserved_elements(), &mut seen);
    let Some(PreservedChild::Element(k)) = c.preserved_children().next() else {
        panic!("{ROW}: setup: c holds no kept element");
    };
    pinned("attributes", &k.attributes(), &mut seen);
    pinned("children", &k.children(), &mut seen);
    seen.sort_unstable();
    let mut expected: Vec<&str> = RETURNS_IMPL_TRAIT.iter().map(|(_, name)| *name).collect();
    expected.sort_unstable();
    assert_eq!(
        seen, expected,
        "{ROW}: the functions pinned here are not those of RETURNS_IMPL_TRAIT"
    );
}

/// A small tolerant read whose Claim `c` keeps the attribute `v:colour` and
/// the element `v:k`, which holds text.
fn kept_document() -> Document {
    let input = br#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:v="urn:vendor" xmi:id="p"><name content="P"/><argumentElement xmi:type="sacm:Claim" xmi:id="c" v:colour="red"><name content="C"/><v:k xmi:id="k">text</v:k></argumentElement></sacm:ArgumentPackage>"#;
    match xmi::read(input, &ReadOptions::default().with_mode(Mode::Tolerant)) {
        Ok(output) => output.into_document(),
        Err(error) => panic!("{ROW}: setup: the tolerant read is refused: {error}"),
    }
}

#[test]
fn lib_api_027_every_public_function_returning_impl_trait_is_pinned() {
    let files = source_files();
    assert!(
        files.iter().any(|(path, _)| path == "model/document.rs"),
        "{ROW}: setup: the scan does not see src/model/document.rs"
    );
    let mut found: Vec<(String, String)> = files
        .iter()
        .flat_map(|(path, text)| {
            returning_impl(text)
                .into_iter()
                .map(move |name| (path.clone(), name))
        })
        .collect();
    found.sort();
    let expected: Vec<(String, String)> = RETURNS_IMPL_TRAIT
        .iter()
        .map(|(path, name)| ((*path).to_owned(), (*name).to_owned()))
        .collect();
    assert_eq!(
        found, expected,
        "{ROW}: the public functions of crates/sacm/src that return `impl Trait` (left) are not \
         RETURNS_IMPL_TRAIT (right): add the function to RETURNS_IMPL_TRAIT and pin it in \
         lib_api_027_every_returned_iterator_is_send_and_sync"
    );
}

/// The names of the `pub fn`s and `pub const fn`s of `text` whose return type
/// holds `impl `.
fn returning_impl(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut names = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if !(trimmed.starts_with("pub fn ") || trimmed.starts_with("pub const fn ")) {
            continue;
        }
        let signature = signature_from(&lines[at..]);
        if let Some((name, returned)) = name_and_return_type(&signature) {
            if returned.contains("impl ") {
                names.push(name);
            }
        }
    }
    names
}

/// The signature that starts at the first of `lines`: it and the following
/// lines, trimmed and joined with single spaces, up to and including the
/// first that contains `{` or ends with `;`, cut at the first `{`.
fn signature_from(lines: &[&str]) -> String {
    let mut parts = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        parts.push(trimmed);
        if trimmed.contains('{') || trimmed.ends_with(';') {
            break;
        }
    }
    let joined = parts.join(" ");
    match joined.split_once('{') {
        Some((before, _)) => before.to_owned(),
        None => joined,
    }
}

/// The name of the function `signature` declares and its return type, cut
/// at ` where `; `None` when it returns nothing.
fn name_and_return_type(signature: &str) -> Option<(String, String)> {
    let (_, after_fn) = signature.split_once("fn ")?;
    let name_end = after_fn.find(['(', '<'])?;
    let name = after_fn[..name_end].trim().to_owned();
    let open = after_fn.find('(')?;
    let mut depth = 0_usize;
    let mut close = None;
    for (offset, c) in after_fn[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let rest = after_fn[close? + 1..].trim();
    let returned = rest.strip_prefix("->")?;
    let returned = match returned.split_once(" where ") {
        Some((before, _)) => before,
        None => returned,
    };
    Some((name, returned.trim().to_owned()))
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{ROW}: cannot read {}: {error}", path.display()))
}

/// Every `.rs` file under `crates/sacm/src`, as (path relative to `src` with
/// `/` separators, text), sorted by path. Copied from `diagnostic_catalog.rs`.
fn source_files() -> Vec<(String, String)> {
    let src = manifest_dir().join("src");
    let mut pending = vec![src.clone()];
    let mut files = Vec::new();
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("{ROW}: cannot list {}: {error}", dir.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| panic!("{ROW}: cannot list {}: {error}", dir.display()))
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let relative = path
                    .strip_prefix(&src)
                    .unwrap_or_else(|_| panic!("{ROW}: {} is not under src", path.display()))
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                files.push((relative, read(&path)));
            }
        }
    }
    files.sort();
    files
}
