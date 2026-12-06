//! Tests that a same-file proxy chain is read in linear time (LIB-SEC-011;
//! XMI 2.5.1 §7.10.1, SACM23-XMI-030), in the style of LIB-SEC-007's
//! linearity test (`attribute_limit.rs`).
//!
//! The chain is root `AssuranceCasePackage`s `p1`, `p2`, … under `xmi:XMI`,
//! each named, each but the last holding a proxy of the next:
//! `<assuranceCasePackage xmi:idref="p<n+1>"/>`. Depth is counted as
//! resolved, so `p<n>` stands at depth `n + 1` and its name at `n + 2`: the
//! longest chain the default depth limit (256) accepts is 254 roots. A longer
//! chain is resolved whole before the depth check refuses it at the name of
//! `p255`, so a long one shows whether resolving is linear in its length,
//! which fuzzing's small inputs cannot.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use sacm::xmi::{self, Limit, Limits, Mode, ReadError, ReadOptions, ReadOutput, WriteOptions};

const ROW: &str = "LIB-SEC-011";

/// Both modes, strict first.
const MODES: [Mode; 2] = [Mode::Strict, Mode::Tolerant];

const MIB: usize = 1024 * 1024;

/// How long the reads of one input, run at once, may take: a guard against
/// quadratic work, not a measure of speed. A debug read of the chain of
/// 100,000 roots takes about 5.5 s alone (2026-12-06); a resolution
/// quadratic in the chain's length takes minutes. Below the 120 s at which
/// the mutants nextest profile terminates a test.
const DEADLINE: Duration = Duration::from_secs(60);

const OPEN: &str = "<xmi:XMI xmlns:xmi=\"http://www.omg.org/spec/XMI/20131001\" \
                    xmlns:sacm=\"http://www.omg.org/spec/SACM/20220301\">";
const CLOSE: &str = "</xmi:XMI>";

/// The default depth limit.
const DEFAULT_DEPTH: u64 = 256;

/// The column of `<name content="p255"/>` on line 1 of every chain of 255
/// roots or more: where the depth limit refuses it.
const P255_NAME_COLUMN: u32 = 33_103;

/// Root `n` of a chain of `count`: `p<n>`, named `p<n>`, holding a proxy of
/// `p<n+1>` but for the last.
fn chain_root(n: usize, count: usize) -> String {
    let proxy = if n < count {
        format!("<assuranceCasePackage xmi:idref=\"p{}\"/>", n + 1)
    } else {
        String::new()
    };
    format!(
        "<sacm:AssuranceCasePackage xmi:id=\"p{n}\"><name content=\"p{n}\"/>{proxy}\
         </sacm:AssuranceCasePackage>"
    )
}

/// [`OPEN`], roots 1 to `count`, [`CLOSE`], on one line.
fn proxy_chain(count: usize) -> String {
    let mut chain = String::from(OPEN);
    for n in 1..=count {
        chain.push_str(&chain_root(n, count));
    }
    chain.push_str(CLOSE);
    chain
}

/// The column of the name of `p255` in `chain`: its byte offset plus one,
/// the chain being ASCII on one line.
fn p255_name_column(chain: &str) -> u32 {
    let Some(offset) = chain.find("<name content=\"p255\"/>") else {
        panic!("{ROW}: setup: the chain has no p255");
    };
    u32::try_from(offset + 1).unwrap_or(u32::MAX)
}

/// One read's mode, result, and the time from the start of all reads to its
/// return.
type Timed = (Mode, Result<ReadOutput, ReadError>, Duration);

/// The reads of `input` in both modes under the default limits, run at once,
/// each on a worker thread of a 2 MiB stack (so a recursive walk of the chain
/// overflows and aborts), which must all return within [`DEADLINE`] of their
/// start. Strict first.
fn read_at_once(what: &str, input: String) -> Vec<Timed> {
    let input: Arc<[u8]> = Arc::from(input.into_bytes());
    let started = Instant::now();
    let (sender, receiver) = mpsc::channel();
    for mode in MODES {
        let input = Arc::clone(&input);
        let sender = sender.clone();
        thread::Builder::new()
            .name(format!("lib_sec_011_{mode:?}"))
            .stack_size(2 * MIB)
            .spawn(move || {
                let result = xmi::read(&input, &ReadOptions::default().with_mode(mode));
                // The receiver is gone only after the deadline has already failed the test.
                let _ = sender.send((mode, result, started.elapsed()));
            })
            .unwrap_or_else(|error| {
                panic!("{ROW}: {what}: setup: cannot spawn the {mode:?} reader: {error}")
            });
    }
    // Only the workers hold a sender now: a worker that panics disconnects.
    drop(sender);
    let mut results: Vec<Timed> = Vec::new();
    while results.len() < MODES.len() {
        let pending: Vec<Mode> = MODES
            .into_iter()
            .filter(|mode| !results.iter().any(|(done, _, _)| done == mode))
            .collect();
        match receiver.recv_timeout(DEADLINE.saturating_sub(started.elapsed())) {
            Ok(timed) => results.push(timed),
            Err(RecvTimeoutError::Timeout) => {
                panic!("{ROW}: {what}: the {pending:?} read did not return within {DEADLINE:?}")
            }
            Err(RecvTimeoutError::Disconnected) => {
                panic!("{ROW}: {what}: the {pending:?} read panicked")
            }
        }
    }
    results.sort_by_key(|(mode, _, _)| MODES.iter().position(|known| known == mode));
    results
}

/// `result` is the default depth limit's refusal at the name of `p255`.
fn assert_refused_at_p255(what: &str, mode: Mode, result: &Result<ReadOutput, ReadError>) {
    let error = match result {
        Ok(output) => panic!(
            "{ROW}: {what}: the {mode:?} read returns a document of {} elements",
            output.document().element_count()
        ),
        Err(error) => error,
    };
    assert!(
        matches!(
            error,
            ReadError::LimitExceeded {
                limit: Limit::Depth,
                max: DEFAULT_DEPTH,
                ..
            }
        ),
        "{ROW}: {what}: the {mode:?} read is not LimitExceeded for the depth of \
         {DEFAULT_DEPTH}: {error:?}"
    );
    assert_eq!(
        (
            error.code().as_str(),
            error.template(),
            error
                .location()
                .map(|location| (location.line(), location.column()))
        ),
        (
            "SACM-SEC-003",
            "SACM-SEC-003/depth",
            Some((1, P255_NAME_COLUMN))
        ),
        "{ROW}: {what}: the {mode:?} read: the code, template and location (the name of p255)"
    );
}

#[test]
fn lib_sec_011_the_longest_chain_the_default_limits_accept_reads_and_reads_back_equal() {
    let what = "a chain of 254 roots";
    for (mode, result, elapsed) in read_at_once(what, proxy_chain(254)) {
        let output = result.unwrap_or_else(|error| {
            panic!("{ROW}: {what}: the {mode:?} read refuses it after {elapsed:?}: {error}")
        });
        assert!(
            output.diagnostics().is_empty(),
            "{ROW}: {what}: the {mode:?} read has diagnostics: {:?}",
            output.diagnostics()
        );
        let doc = output.document();
        let roots: Vec<&str> = doc.roots().map(|root| root.id().as_str()).collect();
        assert_eq!(roots, ["p1"], "{ROW}: {what}: the {mode:?} read's roots");
        assert_eq!(
            doc.element_count(),
            254,
            "{ROW}: {what}: the {mode:?} read's elements"
        );
        for n in 2..=254 {
            let parent = doc
                .get(&format!("p{n}"))
                .and_then(sacm::model::SacmElement::parent)
                .map(|parent| parent.id().as_str().to_owned());
            assert_eq!(
                parent,
                Some(format!("p{}", n - 1)),
                "{ROW}: {what}: the {mode:?} read: the parent of p{n}"
            );
        }
        let ancestors = doc.get("p254").map(|last| last.ancestors().count());
        assert_eq!(
            ancestors,
            Some(253),
            "{ROW}: {what}: the {mode:?} read: the ancestors of p254"
        );
        let write_options = WriteOptions::default().with_mode(mode);
        let written = xmi::write(doc, &write_options).unwrap_or_else(|error| {
            panic!("{ROW}: {what}: the {mode:?} write refuses it: {error}")
        });
        let back = xmi::read(written.as_bytes(), &ReadOptions::default().with_mode(mode))
            .unwrap_or_else(|error| {
                panic!("{ROW}: {what}: the {mode:?} write does not read back: {error}")
            });
        assert!(
            back.document() == doc,
            "{ROW}: {what}: the {mode:?} read back is not == to the read"
        );
        assert_eq!(
            xmi::write(back.document(), &write_options).as_ref(),
            Ok(&written),
            "{ROW}: {what}: the {mode:?} read back writes other bytes"
        );
    }

    let what = "a chain of 255 roots";
    let chain = proxy_chain(255);
    assert_eq!(
        p255_name_column(&chain),
        P255_NAME_COLUMN,
        "{ROW}: setup: the name of p255 is not at column {P255_NAME_COLUMN}"
    );
    for (mode, result, _) in read_at_once(what, chain) {
        assert_refused_at_p255(what, mode, &result);
    }
}

#[test]
fn lib_sec_011_a_chain_of_100_000_roots_is_resolved_in_time() {
    let what = "a chain of 100,000 roots";
    let chain = proxy_chain(100_000);
    let length = u64::try_from(chain.len()).unwrap_or(u64::MAX);
    let max = Limits::default().max_input_bytes();
    assert!(
        length < max,
        "{ROW}: setup: the chain of {length} bytes is not below the default size limit of {max}"
    );
    assert_eq!(
        p255_name_column(&chain),
        P255_NAME_COLUMN,
        "{ROW}: setup: the name of p255 is not at column {P255_NAME_COLUMN}"
    );
    for (mode, result, _) in read_at_once(what, chain) {
        assert_refused_at_p255(what, mode, &result);
        if let Err(error) = &result {
            assert_eq!(
                error.to_string(),
                "an element is nested deeper than the depth limit of 256 at line 1, column 33103",
                "{ROW}: {what}: the {mode:?} read: the English"
            );
        }
    }
}
