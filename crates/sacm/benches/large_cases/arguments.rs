//! The large-cases benchmark's arguments and header line (LIB-PERF-002, LIB-PERF-007).
//!
//! `main.rs` reads its arguments with [`parse`] and prints [`header`];
//! `tests/large_cases_arguments.rs` compiles this file to test both.

/// What the arguments ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    /// Whether `--bench` was given, as `cargo bench` gives it.
    pub(crate) bench: bool,
    /// The sizes given, in elements, in order.
    pub(crate) sizes: Vec<usize>,
}

/// The refusal of sizes given without `--bench`.
pub(crate) const SIZES_WITHOUT_BENCH: &str = "large_cases: sizes are measured only with --bench, which cargo bench passes; without it the benchmark runs its smoke case once";

/// Reads the arguments after the program name, in order: `--bench` sets `bench`; another
/// argument starting with `--` is cargo's or a harness's and is ignored; every other is a
/// size, which must parse as a `usize` above 0. The first bad size is refused; then sizes
/// without `--bench`.
///
/// # Errors
///
/// The message to print on stderr: for the first argument that is not a positive whole
/// number of elements, or [`SIZES_WITHOUT_BENCH`] when sizes are given without `--bench`.
pub(crate) fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Run, String> {
    let mut run = Run {
        bench: false,
        sizes: Vec::new(),
    };
    for argument in arguments {
        if argument == "--bench" {
            run.bench = true;
        } else if argument.starts_with("--") {
            // Other flags cargo or a harness passes are not ours.
        } else {
            match argument.parse::<usize>() {
                Ok(size) if size > 0 => run.sizes.push(size),
                _ => {
                    return Err(format!(
                        "large_cases: {argument:?} is not a positive whole number of elements"
                    ));
                }
            }
        }
    }
    if !run.bench && !run.sizes.is_empty() {
        return Err(SIZES_WITHOUT_BENCH.to_owned());
    }
    Ok(run)
}

/// The first line of the table: how many runs each timing is the best of, and the size
/// of the wide package.
pub(crate) fn header(runs: usize, wide: usize) -> String {
    format!(
        "large_cases: best of {runs} {}; the wide package of {wide} Claims is a separate document",
        if runs == 1 { "run" } else { "runs" }
    )
}
