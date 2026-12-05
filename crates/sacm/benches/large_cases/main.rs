//! The large-cases benchmark (LIB-PERF-002): times the operations Assurance
//! Forge uses, and the memory one read takes, at its sizes.
//!
//! ```text
//! cargo bench -p sacm --bench large_cases            # 4440, 17760 and 35520 elements
//! cargo bench -p sacm --bench large_cases -- 4440    # the sizes given
//! ```
//!
//! Without `--bench`, as `cargo test --benches` runs it, it measures only 444
//! elements once, with a wide package of 100 Claims, so it stays fast. See
//! `docs/performance.md` for what each figure is.

// A benchmark reports on stdout, and a bad argument on stderr.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::alloc::System;
use std::process::ExitCode;

use cap::Cap;

mod cases;

use cases::{Figure, Meter, PER_PACKAGE};

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, usize::MAX);

/// The sizes measured when none is given: Assurance Forge's.
const SIZES: &[usize] = &[4_440, 17_760, 35_520];
/// The Claims under the wide package.
const WIDE: usize = 10_000;
/// The runs of each timing, the best of which is reported.
const RUNS: usize = 15;

fn main() -> ExitCode {
    let mut bench = false;
    let mut sizes = Vec::new();
    for argument in std::env::args().skip(1) {
        if argument == "--bench" {
            bench = true;
        } else if argument.starts_with('-') {
            // Other flags cargo or a harness passes are not ours.
        } else if let Ok(size) = argument.parse::<usize>() {
            sizes.push(size.max(PER_PACKAGE) / PER_PACKAGE * PER_PACKAGE);
        } else {
            eprintln!("large_cases: {argument:?} is not a number of elements");
            return ExitCode::FAILURE;
        }
    }
    let (wide, runs) = if bench {
        if sizes.is_empty() {
            sizes.extend_from_slice(SIZES);
        }
        (WIDE, RUNS)
    } else {
        sizes = vec![4 * PER_PACKAGE];
        (100, 1)
    };
    // Smallest first: the read peak includes any earlier peak of the process.
    sizes.sort_unstable();
    sizes.dedup();

    let meter = Meter {
        allocated: || ALLOCATOR.allocated(),
        max_allocated: || ALLOCATOR.max_allocated(),
        total_allocated: || ALLOCATOR.total_allocated(),
    };
    let columns: Vec<Vec<Figure>> = sizes
        .iter()
        .map(|&elements| cases::measure(elements, wide, runs, &meter))
        .collect();

    println!(
        "large_cases: best of {runs} runs; the wide package of {wide} Claims is a separate \
         document"
    );
    print!("{:<22}{:>5}", "elements", "unit");
    for elements in &sizes {
        print!("{elements:>11}");
    }
    println!();
    for (row, operation) in cases::OPERATIONS.iter().enumerate() {
        let unit = columns
            .first()
            .and_then(|figures| figures.get(row))
            .map_or("", |figure| figure.unit);
        print!("{operation:<22}{unit:>5}");
        for figures in &columns {
            match figures.get(row) {
                Some(figure) => print!("{:>11.3}", figure.value),
                None => print!("{:>11}", "-"),
            }
        }
        println!();
    }
    ExitCode::SUCCESS
}
