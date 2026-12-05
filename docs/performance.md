# Performance

How fast libSACM is at the sizes Assurance Forge uses (4,440 to 35,520 elements), and how
to measure it. Each performance slice records its figures here against the same benchmark.

## Run it

- **Benchmark.** `cargo bench -p sacm --bench large_cases` measures 4,440, 17,760 and
  35,520 elements in a release build and prints one table. Give other sizes after `--`:
  `cargo bench -p sacm --bench large_cases -- 4440`. It needs no benchmark framework: it times with the standard library and counts memory with the `cap` dev-dependency.
- **Smoke test.** `cargo test -p sacm --test large_cases_smoke` runs the smallest case
  (444 elements, once) in the normal gate; `cargo test -p sacm --benches` runs the same.

## What it measures

The document has root `ArgumentPackage`s of 100 Claims and 10 `AssertedInference`s each
(111 elements). Timings are the best of 15 runs, in ms; memory is in MB (10^6 bytes).

| Figure | What it is |
|---|---|
| read | `xmi::read`, strict, default options, of the document's strict `xmi::write` output |
| write | `xmi::write`, default options |
| validate | `validation::validate` |
| == clone | `==` of the document and a clone of it |
| clone | `Document::clone` |
| add claim | one `CreateClaim` with `edit::apply` |
| delete claim | one `DeleteElement` of an added Claim |
| read peak | the most bytes live at once up to the end of one read, less those live before it: an upper bound on the read's own peak, since it includes any earlier peak of the process (it is measured first, and sizes run smallest first) |
| read total | the bytes one read allocates, freed or not |
| wide add | one `CreateClaim` under a package of 10,000 Claims (a separate document) |
| wide add, clone kept | the same, with a clone of that document kept from before each run |

- **Timings vary** by machine and load; compare figures from one machine only.
- **Memory is exact**: the bytes the global allocator counts, the same on every run.

## Figures

Measured 2026-12-05 on an AMD Ryzen 9 8945HS (32 GB, Windows 11, Rust 1.100), each
version run three times alternately, best of each figure. **Provisional:** the machine was
busy with other work; the figures will be re-measured on a quiet machine.

| Figure | 0.5.1, 4,440 | 0099, 4,440 | 0.5.1, 17,760 | 0099, 17,760 | 0.5.1, 35,520 | 0099, 35,520 |
|---|--:|--:|--:|--:|--:|--:|
| read (ms) | 24.0 | 20.0 | 123.2 | 91.8 | 259.9 | 192.8 |
| write (ms) | 2.76 | 2.77 | 19.8 | 19.1 | 52.3 | 52.1 |
| validate (ms) | 2.24 | 2.23 | 12.4 | 13.7 | 46.6 | 48.3 |
| == clone (ms) | 1.50 | 1.37 | 8.03 | 7.24 | 23.5 | 24.8 |
| clone (ms) | 0.002 | 0.001 | 0.002 | 0.002 | 0.003 | 0.003 |
| add claim (ms) | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| delete claim (ms) | 0.98 | 0.95 | 5.53 | 5.71 | 25.7 | 27.3 |
| read peak (MB) | 25.9 | 12.1 | 88.8 | 48.2 | 177.9 | 96.6 |
| read total (MB) | 58.8 | 23.0 | 220.9 | 93.0 | 442.5 | 186.8 |
| wide add (ms) | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| wide add, clone kept (ms) | 0.022 | 0.010 | 0.006 | 0.006 | 0.006 | 0.008 |

Slice 0099 boxes the records a read holds before adding them to the document
(LIB-PERF-001): a read now peaks at about 2.6 times the document it returns, down from
about 5, and is about a quarter faster.

Slice 0100 runs every validation rule, and the strict write's schema check, in one walk
of the elements (LIB-PERF-003). In one alternating run on the same machine (busy;
provisional), `validate` took 9.6 and 21.7 ms at 17,760 and 35,520 elements, against
12.5 and 42.0 ms for slice 0099.
