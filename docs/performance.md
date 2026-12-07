# Performance

How fast libSACM is at the sizes Assurance Forge uses (4,440 to 35,520 elements), and how
to measure it. Each performance slice records its figures here against the same benchmark.

## Run it

- **Benchmark.** `cargo bench -p sacm --bench large_cases` measures 4,440, 17,760 and
  35,520 elements in a release build and prints one table. Give other sizes after `--`,
  each a positive whole number of elements: `cargo bench -p sacm --bench large_cases -- 4440`.
  Any other argument that does not start with `--`, and sizes without `--bench` (as
  `cargo test --benches -- 4440` gives them), are refused with a message on stderr and exit
  code 1. It needs no benchmark framework: it times with the standard library and counts memory with the `cap` dev-dependency.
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

Measured 2026-12-05 on an AMD Ryzen 9 8945HS (32 GB, Windows 11, Rust 1.100) with no other
work running. Each version was run three times alternately, and the table gives the best of
each figure. Times under about 0.02 ms are close to the timer's resolution, so their
differences are noise.

| Figure | 0.5.1, 4,440 | 0.5.2, 4,440 | 0.5.1, 17,760 | 0.5.2, 17,760 | 0.5.1, 35,520 | 0.5.2, 35,520 |
|---|--:|--:|--:|--:|--:|--:|
| read (ms) | 25.8 | 21.6 | 128.7 | 96.5 | 271.7 | 199.1 |
| write (ms) | 3.08 | 2.83 | 24.5 | 22.3 | 55.7 | 50.5 |
| validate (ms) | 2.28 | 1.95 | 18.7 | 11.1 | 52.4 | 25.1 |
| == clone (ms) | 1.45 | 1.43 | 11.1 | 10.9 | 27.3 | 28.3 |
| clone (ms) | 0.002 | 0.002 | 0.002 | 0.002 | 0.003 | 0.003 |
| add claim (ms) | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| delete claim (ms) | 1.01 | 0.94 | 9.01 | 9.48 | 32.3 | 33.2 |
| read peak (MB) | 25.9 | 12.1 | 88.8 | 48.2 | 177.9 | 96.6 |
| read total (MB) | 58.8 | 23.0 | 220.9 | 93.0 | 442.5 | 186.8 |
| wide add (ms) | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| wide add, clone kept (ms) | 0.006 | 0.018 | 0.006 | 0.007 | 0.006 | 0.008 |

What changed in 0.5.2:

- **Read** (slice 0099, LIB-PERF-001): the records a read holds are boxed before they are
  added to the document. A read now peaks at about 2.6 times the document it returns,
  down from about 5, and is about a quarter faster.
- **Validate** (slice 0100, LIB-PERF-003): every validation rule runs in one walk of the
  elements, and so does the strict write's schema check. `validate` takes about half the
  time at 35,520 elements; a strict write is about a tenth faster.

Since 0.5.2 (slice 0102, LIB-PERF-004): writing and validation do less work per element, and
what they return is unchanged. An element view looks its record up once, not on each read;
reference checks skip elements that hold no references; values are escaped run by run; and an
ASCII id is checked as an XML name byte by byte. Measured 2026-12-06 on the same machine,
five rounds alternately, best of each figure. The 0.5.2 figures are from this run, not the
table above: times differ between runs, so compare figures within one table only.

| Figure | 0.5.2, 17,760 | 0.5.3, 17,760 | 0.5.2, 35,520 | 0.5.3, 35,520 |
|---|--:|--:|--:|--:|
| write (ms) | 17.4 | 11.2 | 46.3 | 32.0 |
| validate (ms) | 9.20 | 4.53 | 21.6 | 13.2 |
| read (ms) | 93.6 | 88.3 | 192.7 | 182.3 |
| read peak (MB) | 48.2 | 48.2 | 96.6 | 96.6 |

The other figures did not change beyond noise.

Since 0.5.2 (slice 0103, LIB-PERF-005): a delete costs about what it removes, and what it
returns and refuses is unchanged. It looks only at the deleted elements, the references to them
through the index behind `Document::referrers`, their parents and the elements whose XMI
metadata holds a child element; it no longer walks the document. Measured 2026-12-06 in the
slice builder's run, on the same machine, against `main` at 6848f50 (after slice 0102), three
rounds alternately, best of each figure. Times under about 0.02 ms are close to the timer's
resolution.

| Figure | 6848f50, 17,760 | 0.5.3, 17,760 | 6848f50, 35,520 | 0.5.3, 35,520 |
|---|--:|--:|--:|--:|
| delete claim (ms) | 6.46 | 0.005 | 25.9 | 0.004 |

The other figures did not change beyond noise: write and validate, whose code this slice does
not change, moved by up to about 9% either way between builds and runs.

Since 0.6.0 (slice 0109, LIB-API-030): `Document::metadata_named_elements` gives the elements
holding an id XMI metadata names, without walking the document; a document with no such
metadata gets an empty set at no cost. A delete can be refused as `MetadataReference` only if
it removes one of them, so a tool can test membership instead of calling `edit::check` per
element (about 3.5 µs each, lasrod/libSACM#151). Not benchmarked: the cost follows the
metadata, not the document, which `lib_api_030_the_lookup_walks_no_elements` asserts.
