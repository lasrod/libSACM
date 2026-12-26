# 0023. The `sacm` command line

- Status: accepted (the maintainer, 2026-11-13). Amended the same day (the JSON-mode stream
  rule, and `roundtrip --strict`), and the amendment confirmed by the maintainer.
- Date: 2026-11-13
- Matrix rows: LIB-CLI-002, LIB-CLI-003

## Context

`sacm` gives scripts and CI a way to check SACM files. The assurance-forge C++ library has
`sacm_cli` with `validate` and `roundtrip` (`libs/sacm/tools/sacm_cli.cpp`).

## Decision

- **Exit codes.**
  - 0: the check passed.
  - 1: the check ran and failed: an Error diagnostic, a refused strict save, or a round-trip
    difference.
  - 2: the tool could not do the job: a usage error, an I/O error, or input that `read`
    refuses. Amendment 1 narrows this for `validate` to input that neither mode reads.
- **Streams.** stdout carries the result. stderr carries only what stopped the command.
- **`sacm validate <file> [--strict] [--format human|json]`.**
  - It reads the file (tolerant by default; since amendment 1, strictly by default, and
    tolerantly with `--tolerant`) and runs `validation::validate`.
  - It reports the read and validation diagnostics together, sorted.
  - Human format: one `Display` line per diagnostic, then
    `<file>: valid|invalid (E errors, W warnings, I info)`.
- **`--format json`.** One object per run, ending with a newline:
  `{"format":1,"file":…,"mode":…,"result":"valid"|"invalid"|"unreadable","refusal":…,"diagnostics":[…]}`.
  - Each diagnostic is `{code, severity, requirement, clause, location, affected, message}`,
    with every key always present and `null` where a value is absent.
  - Strings are escaped per RFC 8259.
  - `"format": 1` is the version. Keys may be added. A rename, a removal or a change of
    meaning moves it to 2.
  - Codes are stable; message texts and the human format are not.
  - Shapes: a location is `{"line":L,"column":C}` or `null`. The refusal is
    `{"code","location","locations","message"}`, with `message` the `ReadError` `Display`
    and `code` `null` when the refusal has none. `mode` is `"tolerant"` or `"strict"`, and
    `diagnostics` is `[]` when the file is unreadable. The output is compact: one line, then
    a newline. Escapes use the short forms for LF, CR, TAB, BS and FF, and lowercase
    `\u00XX` otherwise.
  - In JSON mode every result, including an unreadable file, is the JSON object on stdout,
    and stderr is empty. Only a usage error (exit 2) goes to stderr, as text, with no JSON.
  - `roundtrip` does not check read diagnostics (that is `validate`'s job), so its `--strict`
    changes only their severity and, in this release, not the result.
- **JSON writer.** It is hand-written in the CLI (about 30 lines). There is no serde
  dependency at run time; `serde_json` is a dev-dependency only, for tests.
- **`sacm roundtrip <file> [--strict] [-o <out>]`.**
  - Steps: it reads the file (tolerant by default), writes it strictly to memory, reads that
    output back strictly, and runs `compare::semantic_compare`.
  - Output: each `Difference` on one line, then `<file>: round trip ok` or
    `<file>: round trip failed: …`.
  - `-o` writes the strict output only when the round trip is faithful, so
    `roundtrip -o` is a safe converter to the strict form.

**Differences from C++, one line each:**
- The flag is `--format json`, not `--json`.
- The JSON is a versioned object, not a bare array, and adds `clause`, `location` and
  `affected`.
- An unreadable file exits 2; C++ exits 1.
- C++'s JSON escaper misses most control characters; this one follows RFC 8259.
- `roundtrip` does not fail on read diagnostics (that is `validate`'s job) and has no
  `--compat`; C++ fails on load Errors.

## Consequences

- Scripts can tell "invalid" (1) from "could not check" (2).
- A later JSON format moves `"format"` to 2.

## Amendment 1 (the maintainer, 2026-11-16; LIB-CLI-002, slice 0054)

`sacm validate` checks the SACM model and reads strictly by default (D-STRICT).
The human summary and JSON format 1 report the read and model diagnostics.
Neither `validate` nor `roundtrip` runs an XSD validator.

Keep XSD validation as a separate opt-in step. The caller can choose the schema
and check the input, the serialized output or both. This keeps the CLI independent
of an external validator and preserves XMI metadata as read, including the
`xmi:exporter` case in [ADR 0043 S7](0043-the-sacm-xml-schema.md).

- **Flags.** `--tolerant` reads in tolerant mode. `--strict` stays and names the default.
  Giving both is a usage error.
- **Pass.** A file passes (exit 0) only when a strict read accepts it and no read or
  validation diagnostic is an Error.
- **A strict refusal of a file that a tolerant read opens** is a failed check:
  - exit 1, result `invalid`;
  - human output, on stdout: the refusal as `<file>: <code|error> <ReadError>`, then
    `<file>: invalid (refused by a strict read; --tolerant opens it)`;
  - JSON: the refusal object, with `result:"invalid"` and `diagnostics:[]`.
- **Exit 2** stays for usage errors, I/O errors, and input that neither mode reads. The CLI
  decides by reading the same bytes tolerantly.
- **With `--tolerant`,** a file with no Error is `readable`, never `valid`.
- **JSON `"format"` stays 1,** because no release has shipped format 1.
- **`roundtrip`** keeps its tolerant default: it converts a file to the strict form and
  does not report conformance.

## Amendment 2 (the maintainer, 2026-11-23; LIB-CLI-004, slice 0075a)

`sacm convert <IN> -o <OUT>` converts a readable SACM file to strict SACM 2.3, and refuses
when that would lose content (ADR 0044).

- **Pipeline.** As `roundtrip`'s: a tolerant read, a strict write to memory, a strict reload
  and `compare::semantic_compare`. `<OUT>` is written only when the strict save succeeds,
  the output reads back with no Error, and there is no difference.
- **Output.** On stdout, every read Warning and Error as its `Display` line (what the
  conversion normalised, or why it refuses), then `<IN>: converted to <OUT>` or
  `<IN>: not converted: …`. No Info line.
- **Exit codes.** 0 converted; 1 refused, reloaded with an Error, or different, with `<OUT>`
  neither created nor changed; 2 for an unreadable or refused input, an unwritable output or
  invalid arguments, on stderr in `roundtrip`'s form.
- **Flags.** `-o` is required. There is no `--strict` and no `--format`. Use
  `validate` for the model diagnostics.
- **Kept content** that SACM 2.3 lacks is refused, not discarded. A later explicit discard
  (LIB-EDIT-016, deferred) can add an opt-in flag without a break (the maintainer,
  2026-11-23).

## Amendment 3 (the maintainer, 2026-12-08; LIB-CLI-007 to LIB-CLI-010, slice 0111)

Hardening, from the security review of 2026-12-07 (F3, F5, F7, F15).

- **Bounded read.** `sacm` reads an input through a reader that stops one byte past the
  default size limit, and refuses a longer file itself as SACM-SEC-003.
- **Output by rename.** `-o` writes a new file beside the output and renames it over it.
  An output that is the input is allowed. An output that is not a regular file is written
  in place.
- **Escaping.** Printed file names and usage errors follow the rule of ADR 0011
  amendment 6. JSON writes the same characters as `\uXXXX`, which leaves `format` at 1.
- **Output over the read limits.** When the strict reload is refused for a read limit, the
  command exits 2: the check was not done.
- **Rejected:** raising the limit for the reload. The tool would then write files that
  `sacm validate` refuses to open.
