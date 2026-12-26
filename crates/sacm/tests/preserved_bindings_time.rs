//! Tests that reading preserved content is linear in its namespace bindings
//! (LIB-SEC-027), in the style of LIB-SEC-011's linearity test
//! (`proxy_chain_time.rs`).
//!
//! Each element kept inside preserved content or XMI metadata declares the
//! bindings its start tag declares itself: those in scope at it that its
//! parent does not bind to the same URI. Found by a lookup in the parent's
//! scope for each binding in scope, that costs the square of the bindings for
//! every element kept, so under the binding limit (256) a read of a few
//! hundred thousand kept elements takes seconds instead of milliseconds.
//!
//! The shape is that of the security review of 2026-12-10, R1: a root
//! declaring 252 prefixes, then 130,000 empty `<y/>` children of one
//! `xmi:Extension` (kept in both modes as XMI metadata), or of one element a
//! tolerant read keeps as preserved content. Fuzzing's small inputs cannot
//! show the difference.
//!
//! LIB-SEC-035 (ADR 0041 amendment 7): nor may that lookup, or the search for a
//! free `nsN` prefix of a renamed attribute, read the text of the prefixes and
//! URIs in scope again for each element. Its two shapes have few bindings with
//! very long names, read with the namespace URI limit raised.

// The time test reports how long the reads took, so a passing run shows it too.
#![allow(clippy::print_stdout)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::xmi::{self, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-SEC-027";

const SEC_035: &str = "LIB-SEC-035";

const MIB: usize = 1024 * 1024;

/// The prefixes the root declares besides `sacm` and `xmi`: with them, 254
/// bindings, under the default limit of 256.
const PREFIXES: usize = 252;

/// The empty children kept.
const CHILDREN: usize = 130_000;

/// How long the reads of one test, run at once, may take: a guard against
/// work quadratic in the bindings, not a measure of speed. Measured before
/// the fix (2026-12-10, test profile, the three reads at once): 119 s each.
/// Below the 120 s at which the mutants nextest profile terminates a test.
const DEADLINE: Duration = Duration::from_secs(60);

/// The root, an ArgumentPackage `p` declaring `sacm`, `xmi` and
/// [`PREFIXES`] prefixes `p0` to `p251`, holding `holder` with [`CHILDREN`]
/// empty `<y/>` children, `holder` being an element's start tag and `end` its
/// end tag.
fn bound_root(holder: &str, end: &str) -> String {
    let mut input = String::from(
        "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    );
    for n in 0..PREFIXES {
        input.push_str(" xmlns:p");
        input.push_str(&n.to_string());
        input.push_str("=\"urn:p");
        input.push_str(&n.to_string());
        input.push('"');
    }
    input.push_str(" xmi:id=\"p\"><name content=\"p\"/>");
    input.push_str(holder);
    input.push_str(&"<y/>".repeat(CHILDREN));
    input.push_str(end);
    input.push_str("</sacm:ArgumentPackage>");
    input
}

/// One read's name, result, and the time from the start of all reads to its
/// return.
type Timed = (&'static str, Result<ReadOutput, ReadError>, Duration);

/// The reads of `reads`, each an input and a mode under `limits`, run at
/// once, each on a worker thread of a 2 MiB stack, which must all return
/// within [`DEADLINE`] of their start. In the order given. A failure names
/// `row`.
fn read_at_once(
    row: &'static str,
    limits: Limits,
    reads: Vec<(&'static str, Arc<[u8]>, Mode)>,
) -> Vec<Timed> {
    let names: Vec<&'static str> = reads.iter().map(|(name, _, _)| *name).collect();
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    for (name, input, mode) in reads {
        let sender = sender.clone();
        thread::Builder::new()
            .name(format!("{row}_{mode:?}"))
            .stack_size(2 * MIB)
            .spawn(move || {
                let options = ReadOptions::default().with_mode(mode).with_limits(limits);
                let result = xmi::read(&input, &options);
                // The receiver is gone only after the deadline has already failed the test.
                let _ = sender.send((name, result, started.elapsed()));
            })
            .unwrap_or_else(|error| {
                panic!("{row}: {name}: setup: cannot spawn the reader: {error}")
            });
    }
    // Only the workers hold a sender now: a worker that panics disconnects.
    drop(sender);
    let mut results: Vec<Timed> = Vec::new();
    while results.len() < names.len() {
        let pending: Vec<&str> = names
            .iter()
            .copied()
            .filter(|name| !results.iter().any(|(done, _, _)| done == name))
            .collect();
        match receiver.recv_timeout(DEADLINE.saturating_sub(started.elapsed())) {
            Ok(timed) => results.push(timed),
            Err(RecvTimeoutError::Timeout) => {
                panic!("{row}: the reads {pending:?} did not return within {DEADLINE:?}")
            }
            Err(RecvTimeoutError::Disconnected) => {
                panic!("{row}: the reads {pending:?} panicked")
            }
        }
    }
    results.sort_by_key(|(name, _, _)| names.iter().position(|known| known == name));
    results
}

#[test]
fn lib_sec_027_preserved_content_under_252_bindings_reads_in_time() {
    let extension = bound_root("<xmi:Extension extender=\"x\">", "</xmi:Extension>");
    let preserved = bound_root("<x>", "</x>");
    let max = Limits::default().max_input_bytes();
    for (what, input) in [
        ("the Extension", &extension),
        ("the preserved x", &preserved),
    ] {
        let length = u64::try_from(input.len()).unwrap_or(u64::MAX);
        assert!(
            length < max && input.len() > 520_000,
            "{ROW}: setup: {what}: the input of {length} bytes is not about 524,500 bytes, below \
             the default size limit of {max}"
        );
    }
    let extension: Arc<[u8]> = Arc::from(extension.into_bytes());
    let preserved: Arc<[u8]> = Arc::from(preserved.into_bytes());
    let reads = vec![
        (
            "the Extension, strict",
            Arc::clone(&extension),
            Mode::Strict,
        ),
        (
            "the Extension, tolerant",
            Arc::clone(&extension),
            Mode::Tolerant,
        ),
        ("the preserved x, tolerant", preserved, Mode::Tolerant),
    ];
    let modes = [Mode::Strict, Mode::Tolerant, Mode::Tolerant];
    let results = read_at_once(ROW, Limits::default(), reads);
    for ((what, result, elapsed), mode) in results.into_iter().zip(modes) {
        println!("{ROW}: {what}: read in {elapsed:?}");
        let output = result.unwrap_or_else(|error| {
            panic!("{ROW}: {what}: the read refuses it after {elapsed:?}: {error}")
        });
        // Nothing is lost: the write holds every child kept.
        let written = xmi::write(output.document(), &WriteOptions::default().with_mode(mode))
            .unwrap_or_else(|error| {
                panic!("{ROW}: {what}: the {mode:?} write refuses it: {error}")
            });
        assert_eq!(
            written.matches("<y").count(),
            CHILDREN,
            "{ROW}: {what}: the {mode:?} write holds other than the {CHILDREN} children kept"
        );
    }
}

/// The default limits without a bound on a namespace URI's length.
fn any_uri() -> Limits {
    Limits::default().with_max_namespace_uri_bytes(u64::MAX)
}

/// A root ArgumentPackage `p` that declares 250 bindings besides `sacm` and
/// `xmi`, each a prefix and a URI of 16,000 bytes, holding `holder` with
/// `children` empty `<y/>`, `holder` being a start tag and `end` its end tag.
fn long_bindings(holder: &str, end: &str, children: usize) -> String {
    let long = "a".repeat(15_997);
    let mut input = String::from(
        "<sacm:ArgumentPackage xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\"",
    );
    for n in 0..250 {
        let _ = write!(input, " xmlns:{long}{n:03}=\"{long}{n:03}\"");
    }
    input.push_str(" xmi:id=\"p\">");
    input.push_str(holder);
    input.push_str(&"<y/>".repeat(children));
    input.push_str(end);
    input.push_str("</sacm:ArgumentPackage>");
    input
}

#[test]
fn lib_sec_035_kept_elements_under_long_prefixes_and_uris_read_in_time() {
    const KEPT: usize = 45_000;
    let extension = long_bindings("<xmi:Extension extender=\"x\">", "</xmi:Extension>", KEPT);
    let preserved = long_bindings("<x>", "</x>", KEPT);
    let modes = [Mode::Strict, Mode::Tolerant];
    let results = read_at_once(
        SEC_035,
        any_uri(),
        vec![
            (
                "the Extension, strict",
                Arc::from(extension.into_bytes()),
                modes[0],
            ),
            (
                "the preserved x, tolerant",
                Arc::from(preserved.into_bytes()),
                modes[1],
            ),
        ],
    );
    for ((what, result, elapsed), mode) in results.into_iter().zip(modes) {
        println!("{SEC_035}: {what}: read in {elapsed:?}");
        let output = result.unwrap_or_else(|error| {
            // The message of a refusal may hold a long name.
            panic!(
                "{SEC_035}: {what}: the read refuses it after {elapsed:?}: {}",
                error.template()
            )
        });
        let written = xmi::write(output.document(), &WriteOptions::default().with_mode(mode))
            .unwrap_or_else(|error| {
                panic!(
                    "{SEC_035}: {what}: the {mode:?} write refuses it: {}",
                    error.code()
                )
            });
        assert_eq!(
            written.matches("<y").count(),
            KEPT,
            "{SEC_035}: {what}: the {mode:?} write holds other than the {KEPT} children kept"
        );
    }
}

/// The root binds `sacm` to `u`, so each Claim's `sacm:a` is written under a
/// free prefix `nsN`; it also binds one prefix of `ns` and 4,000,001 digits.
#[test]
fn lib_sec_035_renamed_attributes_beside_a_long_ns_prefix_read_in_time() {
    const CLAIMS: usize = 20_000;
    let mut input = format!(
        "<s:ArgumentPackage xmlns:s=\"http://www.omg.org/spec/SACM/20220301\" \
         xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" xmlns:sacm=\"u\" \
         xmlns:ns{}1=\"w\" xmi:id=\"p\">",
        "0".repeat(4_000_000)
    );
    for n in 0..CLAIMS {
        let _ = write!(
            input,
            "<argumentElement xmi:type=\"s:Claim\" xmi:id=\"c{n}\" sacm:a=\"\"/>"
        );
    }
    input.push_str("</s:ArgumentPackage>");
    let what = "20,000 renamed attributes, tolerant";
    let results = read_at_once(
        SEC_035,
        any_uri(),
        vec![(what, Arc::from(input.into_bytes()), Mode::Tolerant)],
    );
    for (what, result, elapsed) in results {
        println!("{SEC_035}: {what}: read in {elapsed:?}");
        let output = result.unwrap_or_else(|error| {
            // The message of a refusal may hold the long prefix.
            panic!(
                "{SEC_035}: {what}: the read refuses it after {elapsed:?}: {}",
                error.template()
            )
        });
        let kept = output
            .document()
            .elements()
            .flat_map(sacm::model::SacmElement::preserved_attributes)
            .filter(|attribute| {
                (attribute.namespace(), attribute.name(), attribute.value()) == (Some("u"), "a", "")
            })
            .count();
        assert_eq!(
            kept, CLAIMS,
            "{SEC_035}: {what}: the document keeps another number of the attributes"
        );
    }
}
