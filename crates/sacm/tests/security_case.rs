//! The security assurance case reads in strict mode and validates
//! (LIB-SEC-024).
//!
//! `docs/security/assurance.sacm` is the case, kept as a SACM 2.3 file and
//! made in Assurance Forge. libSACM itself must read it under the default
//! [`ReadOptions`], which read in strict mode, and validation must find no
//! error in it. Warnings are allowed. The test is a regression guard: a
//! change to the case or to the reader that breaks this fails here, with
//! every diagnostic printed.

use std::path::Path;

use sacm::diagnostic::{Diagnostic, Severity};
use sacm::validation;
use sacm::xmi::{self, Mode, ReadOptions};

/// The case, from the repository root.
const CASE: &str = "docs/security/assurance.sacm";

/// The diagnostics of `found`, one per line, for a failure message.
fn listed(found: &[Diagnostic]) -> String {
    found
        .iter()
        .map(|d| format!("  {:?} {}: {d}", d.severity(), d.code().as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn lib_sec_024_the_security_case_reads_strict_and_validates() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(CASE);
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("LIB-SEC-024: cannot read {}: {error}", path.display()));
    let options = ReadOptions::default();
    assert_eq!(
        options.mode(),
        Mode::Strict,
        "LIB-SEC-024: the default read options read in strict mode"
    );
    let output = match xmi::read(&bytes, &options) {
        Ok(output) => output,
        Err(error) => panic!(
            "LIB-SEC-024: a strict read refused {CASE}: {} {error} ({error:?})",
            error.code().as_str()
        ),
    };
    let read_errors: Vec<Diagnostic> = output
        .diagnostics()
        .iter()
        .filter(|d| d.severity() == Severity::Error)
        .cloned()
        .collect();
    assert!(
        read_errors.is_empty(),
        "LIB-SEC-024: the strict read of {CASE} reported errors:\n{}\nAll read diagnostics:\n{}",
        listed(&read_errors),
        listed(output.diagnostics())
    );
    let findings = validation::validate(output.document());
    let errors: Vec<Diagnostic> = findings
        .iter()
        .filter(|d| d.severity() == Severity::Error)
        .cloned()
        .collect();
    assert!(
        errors.is_empty(),
        "LIB-SEC-024: validation of {CASE} found {} error(s):\n{}\nAll findings:\n{}",
        errors.len(),
        listed(&errors),
        listed(&findings)
    );
}
