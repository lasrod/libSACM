# Roadmap

Reviewed: 2026-12-09
Horizon: 2027-12-31

What libSACM intends to do until the horizon, and what it does not. These are aims, not
promises. The [functionality matrix](matrix/functionality-matrix.md) shows what is done.

## Planned

- **SACM 2.4.** OMG's SACM 2.4 is at Beta 1, and it restructures the metamodel. Today a
  SACM 2.4 file is refused, in both read modes, rather than read as 2.3 with loss. The
  aim is to read and write 2.4 once OMG publishes it as formal. SACM 2.3 stays supported.
- **Performance.** Faster reading, writing, validating and editing of the large cases
  Assurance Forge uses (4,440 to 35,520 elements), in less memory. Each change is measured
  against the latest release, with the figures in [performance.md](performance.md).
- **Quality.** More of what is there: mutation testing, fuzzing, property tests and
  coverage. The aim is the OpenSSF Best Practices silver badge; the
  [passing answers](security/openssf-best-practices.md) are the start.
- **1.0.** Once consumers have tried the API. Until then a release may break the API,
  and the [CHANGELOG](../CHANGELOG.md) lists each break.

## Not planned

- **Notation layers,** such as GSN or CAE. They belong in
  [Assurance Forge](https://github.com/lasrod/assurance-forge); the API stays SACM-only.
- **Layout or diagrams.** Coordinates and visual state are not SACM, so the model has no
  place for them. XMI extensions that carry them are kept as read, not interpreted.
- **A GUI.** libSACM is a library and a command-line tool; applications are built on it.
- **Network access.** The library does no I/O of its own; the caller fetches the files.
- **Unsafe code.** `unsafe` is forbidden in `sacm`, `sacm-cli` and `xtask`, so their own
  memory safety does not rest on review.
