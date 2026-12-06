//! Tests of the large-cases benchmark's arguments and header line
//! (LIB-PERF-007).
//!
//! The benchmark's argument module, `benches/large_cases/arguments.rs`, is
//! compiled into this test. It is a file of its own because
//! `large_cases_smoke.rs` must hold one test for its allocation counts.

#[path = "../benches/large_cases/arguments.rs"]
mod arguments;

use arguments::{Run, SIZES_WITHOUT_BENCH, header, parse};

const ROW: &str = "LIB-PERF-007";

/// The arguments `given`, as the program receives them after its name.
fn parsed(given: &[&str]) -> Result<Run, String> {
    parse(given.iter().map(|argument| (*argument).to_owned()))
}

/// The refusal of the size `argument`.
fn not_a_size(argument: &str) -> String {
    format!("large_cases: {argument:?} is not a positive whole number of elements")
}

#[test]
fn lib_perf_007_a_size_that_is_not_a_positive_whole_number_is_refused() {
    for argument in ["-5", "-0", "0", "abc", "1.5", ""] {
        assert_eq!(
            parsed(&["--bench", argument]),
            Err(not_a_size(argument)),
            "{ROW}: the size {argument:?} with --bench"
        );
    }
    assert_eq!(
        parsed(&["--bench", "4440", "-5"]),
        Err(not_a_size("-5")),
        "{ROW}: a bad size after a good one is named"
    );
}

#[test]
fn lib_perf_007_sizes_without_bench_are_refused() {
    assert_eq!(
        parsed(&["4440"]),
        Err(SIZES_WITHOUT_BENCH.to_owned()),
        "{ROW}: a size without --bench"
    );
    assert_eq!(
        parsed(&["4440", "-5"]),
        Err(not_a_size("-5")),
        "{ROW}: the first bad size is refused before sizes without --bench"
    );
}

#[test]
fn lib_perf_007_flags_and_sizes_read_as_before() {
    assert_eq!(
        parsed(&[]),
        Ok(Run {
            bench: false,
            sizes: Vec::new()
        }),
        "{ROW}: no arguments: the smoke run"
    );
    assert_eq!(
        parsed(&["--bench"]),
        Ok(Run {
            bench: true,
            sizes: Vec::new()
        }),
        "{ROW}: --bench alone"
    );
    assert_eq!(
        parsed(&["4440", "--bench"]),
        Ok(Run {
            bench: true,
            sizes: vec![4440]
        }),
        "{ROW}: a size before --bench"
    );
    assert_eq!(
        parsed(&["--nocapture", "--bench", "17760", "+4440"]),
        Ok(Run {
            bench: true,
            sizes: vec![17_760, 4440]
        }),
        "{ROW}: another flag is ignored, sizes keep their order, and +4440 is a size"
    );
}

#[test]
fn lib_perf_007_the_header_says_run_or_runs() {
    assert_eq!(
        header(1, 100),
        "large_cases: best of 1 run; the wide package of 100 Claims is a separate document",
        "{ROW}: the smoke run's header"
    );
    assert_eq!(
        header(15, 10_000),
        "large_cases: best of 15 runs; the wide package of 10000 Claims is a separate document",
        "{ROW}: the header under --bench"
    );
}
