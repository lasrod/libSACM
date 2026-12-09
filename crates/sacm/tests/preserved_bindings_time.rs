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

// The time test reports how long the reads took, so a passing run shows it too.
#![allow(clippy::print_stdout)]

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::xmi::{self, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-SEC-027";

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

/// The reads of `reads`, each an input and a mode under the default limits,
/// run at once, each on a worker thread of a 2 MiB stack, which must all
/// return within [`DEADLINE`] of their start. In the order given.
fn read_at_once(reads: Vec<(&'static str, Arc<[u8]>, Mode)>) -> Vec<Timed> {
    let names: Vec<&'static str> = reads.iter().map(|(name, _, _)| *name).collect();
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    for (name, input, mode) in reads {
        let sender = sender.clone();
        thread::Builder::new()
            .name(format!("lib_sec_027_{mode:?}"))
            .stack_size(2 * MIB)
            .spawn(move || {
                let result = xmi::read(&input, &ReadOptions::default().with_mode(mode));
                // The receiver is gone only after the deadline has already failed the test.
                let _ = sender.send((name, result, started.elapsed()));
            })
            .unwrap_or_else(|error| {
                panic!("{ROW}: {name}: setup: cannot spawn the reader: {error}")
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
                panic!("{ROW}: the reads {pending:?} did not return within {DEADLINE:?}")
            }
            Err(RecvTimeoutError::Disconnected) => {
                panic!("{ROW}: the reads {pending:?} panicked")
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
    let results = read_at_once(reads);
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
