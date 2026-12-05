//! Tests that the large-cases benchmark runs its smallest case (LIB-PERF-002).
//!
//! The benchmark's measuring code, `benches/large_cases/cases.rs`, is compiled
//! into this test and run once at 444 elements, so the normal gate catches a
//! benchmark that no longer builds or runs. Its read memory figures come from
//! the global allocator, which counts the whole process, every thread
//! included, so this file holds exactly one test: another test running beside
//! it would be counted too.

use std::alloc::System;

use cap::Cap;

#[path = "../benches/large_cases/cases.rs"]
mod cases;

use cases::{Meter, OPERATIONS};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

const ROW: &str = "LIB-PERF-002";

/// The benchmark's smallest case: four packages of 111 elements.
const ELEMENTS: usize = 444;
/// The children under the wide package in the smoke run.
const WIDE: usize = 100;
/// The figures reported in megabytes; every other is a timing.
const MEMORY: &[&str] = &["read peak", "read total"];

#[test]
fn lib_perf_002_the_benchmark_runs_its_smallest_case() {
    let meter = Meter {
        allocated: || ALLOCATOR.allocated(),
        max_allocated: || ALLOCATOR.max_allocated(),
        total_allocated: || ALLOCATOR.total_allocated(),
    };
    let figures = cases::measure(ELEMENTS, WIDE, 1, &meter);

    let reported: Vec<&str> = figures.iter().map(|figure| figure.operation).collect();
    assert_eq!(
        reported, OPERATIONS,
        "{ROW}: the benchmark reports a figure for every operation, in order, at {ELEMENTS} \
         elements"
    );
    for figure in &figures {
        let operation = figure.operation;
        let expected_unit = if MEMORY.contains(&operation) {
            "MB"
        } else {
            "ms"
        };
        assert_eq!(
            figure.unit, expected_unit,
            "{ROW}: the figure for {operation:?} is in {expected_unit}"
        );
        assert!(
            figure.value.is_finite() && figure.value >= 0.0,
            "{ROW}: the figure for {operation:?} is finite and not negative: {} {}",
            figure.value,
            figure.unit
        );
    }
    for operation in MEMORY {
        let value = figures
            .iter()
            .find(|figure| figure.operation == *operation)
            .map(|figure| figure.value);
        assert!(
            value.is_some_and(|value| value > 0.0),
            "{ROW}: the read's {operation:?} figure is above zero at {ELEMENTS} elements: {value:?}"
        );
    }
}
