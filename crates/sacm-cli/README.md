# sacm-cli

Command-line tool for OMG SACM 2.3 assurance cases, built on the
[`sacm`](https://crates.io/crates/sacm) library.

> **Status: pre-1.0.** What the library reads and checks is tracked in the
> [functionality matrix](https://github.com/lasrod/libSACM/blob/main/docs/matrix/functionality-matrix.md).

```console
$ cargo install sacm-cli --locked
$ sacm version
sacm 0.7.4 (SACM 2.3)
```

## Commands

| Command | What it does |
|---|---|
| `sacm version` | Prints the tool version and the SACM revision. |
| `sacm validate <file> [--strict \| --tolerant] [--format human\|json]` | Checks the SACM 2.3 model and reports read and validation diagnostics. |
| `sacm roundtrip <file> [--strict] [-o <out>]` | Checks that a strict save and reload preserve the SACM content. |
| `sacm convert <in> -o <out>` | Converts a readable file to strict SACM 2.3, or refuses if that would lose content. |

The CLI reads with the default `Limits` and no subclass declarations; use the library to
raise the limits or declare subclasses. It stops reading a file one byte past the size
limit.

File names are printed with every character Rust's `char::escape_debug` escapes, except
`"`, `'` and `\`, written escaped: controls, format characters, separators other than the
space, combining marks and unassigned code points.

## Checking XML Schema separately

The CLI does not run XML Schema validation (XSD). Exit 0 from `validate` or
`roundtrip` can occur even when an XSD validator rejects the file.

For example, the [OMG SACM 2.3 metamodel](https://www.omg.org/spec/SACM/20220301/SACM.xml)
uses `<xmi:exporter>` inside `<xmi:documentation>`. libSACM preserves that spelling.
The pinned XMI.xsd expects an unqualified `<exporter>` there. Both forms pass the
model check and round trip. Only the unqualified form passes this schema check.

To require both checks, use a libSACM source checkout matching your CLI version
and install `xmllint` (Debian package `libxml2-utils`). From the repository root,
run the following with your file in place of `case.sacm.xmi`.

```sh
set -e
cargo xtask fetch-spec
cargo xtask schema
sacm validate --strict case.sacm.xmi
xmllint --nonet --noout --schema target/schema/SACM-2.3.xsd case.sacm.xmi
```

Keep the generated schema and its imported `XMI.xsd` together. To check a saved
file, pass the path written by `roundtrip -o` or `convert -o` to `xmllint`.

The generated XSD reflects
[libSACM's interpretation of the interchange rules](https://github.com/lasrod/libSACM/blob/main/docs/adr/0043-the-sacm-xml-schema.md).

The repository's `cargo xtask schema validate` checks its own fixtures and allows
specific metadata exceptions. Use `xmllint` directly to check your file.

## Exit codes

| Code | Meaning | `validate` | `roundtrip` and `convert` |
|---|---|---|---|
| 0 | Passed | `valid`, or `readable` with `--tolerant` | The round trip is faithful; `convert` wrote `<out>`. |
| 1 | The check ran and failed | An Error diagnostic, or a strict refusal of a file a tolerant read opens | A refused strict save, output that does not read back, or a difference. `convert` neither creates nor changes `<out>`. |
| 2 | The tool could not do the job | A usage error, an I/O error, or input neither mode opens | A usage error, an I/O error such as an output that cannot be written, input the reader refuses, or strict output over the read limits, which is then not checked. |

- **stdout** carries the result.
- **stderr** carries only what stopped the command, such as
  `sacm: case.sacm.xmi: SACM-XML-001 the input is not well-formed XML at …`.

## `sacm validate`

Reads the file, validates it, and reports the read and validation diagnostics together,
sorted.

```console
$ sacm validate case.sacm.xmi
error SACM-MULT-001 [SACM23-VAL-018, clause 8.6]: Claim "c1" has no name (name:LangString[1])
case.sacm.xmi: invalid (1 error, 0 warnings, 0 info)
```

| | Strict (the default; `--strict` names it) | `--tolerant` |
|---|---|---|
| Passes as | `valid`: a strict read accepts the file and no diagnostic is an Error | `readable`, never `valid` |
| Fails as | `invalid` | `invalid`, when a diagnostic is an Error |
| What a strict read refuses | `invalid` (exit 1) if a tolerant read opens the file | Opened, and reported as Warnings |

- **A recognised variation is an Error** in strict mode, such as `xsi:type`.
- **A strict refusal is printed on stdout,** then
  `<file>: invalid (refused by a strict read; --tolerant opens it)`.
- **A limit of this version is `invalid` too.** A refusal whose message ends
  `(a limit of this version)` means the check could not confirm the file, not that the
  file breaks SACM 2.3.
- **`--tolerant` still refuses** (exit 2) a DOCTYPE, malformed XML, a root outside SACM or
  in SACM 2.4 or later, an XMI element in an XMI namespace it does not read, a repeated
  `xmi:id`, an encoding it cannot decode, an attribute named `p:xmlns` and input over the
  read limits.
- **Both flags together** are a usage error.

### JSON output

In format 1, `"result":"valid"` means the strict read succeeded and the read and
model checks reported no errors. Warnings are allowed. The JSON object contains
no XSD verdict, even when `"diagnostics":[]` and `"refusal":null`.

`--format json` prints one object on one line:

```json
{"format":1,"file":"case.sacm.xmi","mode":"strict","result":"invalid","refusal":null,"diagnostics":[{"code":"SACM-MULT-001","severity":"error","requirement":"SACM23-VAL-018","clause":"8.6","location":null,"affected":["c1"],"message":"Claim \"c1\" has no name (name:LangString[1])"}]}
```

| Key | Value |
|---|---|
| `format` | `1`, the version of this shape. |
| `file` | The file, as given on the command line. |
| `mode` | `"strict"` or `"tolerant"`. |
| `result` | `"valid"` or `"invalid"` in strict mode; `"readable"` or `"invalid"` with `--tolerant`; `"unreadable"` for a file neither mode opens. |
| `refusal` | `null`, or a refusal (below). |
| `diagnostics` | An array of diagnostics (below). |

A diagnostic:

| Key | Value |
|---|---|
| `code` | The stable code, such as `"SACM-MULT-001"`. |
| `severity` | `"error"`, `"warning"` or `"info"`. |
| `requirement` | The matrix row. |
| `clause` | A clause number in the standard the row cites: SACM 2.3, or XMI 2.5.1 for SACM-ID-* and SACM-XMI-*. |
| `location` | Where it is in the file. |
| `affected` | The element ids. |
| `message` | The text. |

A refusal is one of two things, each in the mode asked for:

- **The strict refusal of a file only a tolerant read opens,** with `"result":"invalid"`
  and `"diagnostics":[]`.
- **The refusal of an unreadable file.**

| Key | Value |
|---|---|
| `code` | The refusal's code; `null` for an I/O error. |
| `location` | Where the refusal is; for SACM-ID-001, the first repeat. `null` for an I/O error. |
| `locations` | Every place it names. `[]` for an I/O error. |
| `message` | The text. |

The contract (ADR 0023):

- **Every key is always present,** with `null` where a value is absent.
- **A location** is `{"line":L,"column":C}`.
- **Stable:** the keys and the codes. Keys may be added; a rename, a removal or a change
  of meaning moves `format` to 2.
- **Not stable:** message texts and the human format.
- **stdout only.** Every result, an unreadable file included, is the JSON object on
  stdout, and stderr is empty. Only a usage error (exit 2) goes to stderr, as text.
- **Escapes.** Besides the escapes JSON requires, every character `char::escape_debug`
  escapes in a string, except `"`, `'` and `\`, is written as `\uXXXX`; a parser returns the
  same string.

## `sacm roundtrip`

The comparison is semantic. Formatting and XML comments may change. A successful
round trip gives no XSD verdict for either file.

It prints `<file>: round trip ok`, or each problem and then
`<file>: round trip failed: …`.

1. Reads the file, in tolerant mode unless `--strict` is given.
2. Writes it in strict mode to memory.
3. Reads that output back in strict mode.
4. Compares the two documents.

- **Read diagnostics are not reported or checked.** Run `sacm validate` for them.
- **`--strict`** reads the input in strict mode; input a strict read refuses exits 2.
- **`-o <out>`** writes the strict output, only when the round trip is faithful. So
  `sacm roundtrip -o` converts a file to the strict form safely.
- **`-o <out>` replaces `<out>` whole:** it is written to a new file beside `<out>` and
  renamed over it, so a failure leaves the old file. `<out>` may be the input.
  - The directory of `<out>` must allow creating a file.
  - `<out>` keeps its permission bits, without setuid, setgid and the sticky bit. Its
    owner, group and access-control list become those a new file gets in its directory.
  - A read-only `<out>` is refused.
  - A device, or a link to a file that does not exist, is written in place.
  - A killed `sacm` can leave a `.sacm-<process id>-<n>.tmp` file.
  - On Windows, an alternate data stream (`-o file:stream`) is refused (exit 2).
- **Output over the read limits is not checked** (exit 2). The strict form is indented, so
  a file written on few lines can grow past 32 MiB or 1,000,000 XML nodes; use the library
  to raise the limits.

## `sacm convert`

Converts a readable SACM file to strict SACM 2.3, and refuses when that would lose content.

```console
$ sacm convert emf-dialect.sacm.xmi -o brake.sacm.xmi
warning SACM-XMI-008 [LIB-COMPAT-004] at line 3, column 1: the AssuranceCasePackage …
warning SACM-XMI-015 [LIB-COMPAT-002, clause 7.5.3] at line 3, column 37: the name "xmi:version" …
…
warning SACM-XMI-017 [LIB-COMPAT-002, clause 7.10.2] at line 13, column 70: the document names …
emf-dialect.sacm.xmi: converted to brake.sacm.xmi
```

- **Input.** Anything a tolerant read opens, such as a file in an older SACM revision's
  namespace or in the dialect EMF writes.
- **Output.** `<out>` is written only when the strict save succeeds, the output reads back
  with no Error and nothing differs. It replaces `<out>` whole, and `<out>` may be `<in>`.
- **Report.** Every read Warning and Error first, one line each: what the conversion
  normalised, or why it refuses. Then `<in>: converted to <out>`, or each problem and
  `<in>: not converted: …`.
- **Nothing discarded.** Content that SACM 2.3 lacks, which a tolerant read keeps as
  preserved content, is refused.
- **Options.** `-o` is required; there is no `--strict` and no `--format`.
- **No conformance verdict.** That is `validate`'s job.

## License

MIT. See [LICENSE](https://github.com/lasrod/libSACM/blob/main/LICENSE).
