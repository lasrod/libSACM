# ADR 0043 — The SACM XML Schema this project generates

- Status: accepted (the maintainer, 2026-11-19: M6 decision Q1, claim all four compliance
  points; 2026-11-22: Q-A and Q-B of the slice 0074 design, both as recommended).
- Date: 2026-11-22
- Matrix rows: LIB-TOOL-023; SACM23-CP-001 to SACM23-CP-004.
- Amends: D-STRICT.

## Context

SACM 2.3 clause 2 defines each model compliance point as the ability to "import and export
XMI documents that conform with the SACM XML Schema produced by applying XMI rules to the
normative MOF metamodel" (§2.2 to §2.5). OMG publishes no such schema: the SACM 2.3 page lists
only the model, ptc/22-03-13. XMI 2.5.1 makes it the standards body's job to produce one
(§7.2), and requires any XMI schema to be equivalent to the one its production rules give
(§2.2.1).

Taken literally, the rules give a schema that rejects ordinary SACM files. Rule 4f gives a
composition whose type has subclasses a content model of child elements named after the
classes (`<name><sacm:LangString/></name>`), while document production 2a names a nested object
after its property (`<name lang="en" …/>`). A schema built that way rejected 21 of the
project's 23 strict golden files. That is spec defect D30; D29 records that clause 2 cites a
schema OMG does not publish.

## Decision

- **S1. Generated, never distributed.** `cargo xtask schema` generates `SACM-2.3.xsd` from
  the pinned ptc/22-03-13 by the XMI 2.5.1 clause 8 rules, with the Table 7.1 default tag
  values (the model sets no `org.omg.xmi` tag). The output is deterministic and its SHA-256 is
  pinned. It is never committed, published or uploaded: OMG material is fetched, not
  redistributed. A user runs the command in a checkout.
- **S2. Namespace.** The target namespace is the pinned SACM 2.3 namespace,
  `http://www.omg.org/spec/SACM/20220301` (D-NS-PIN), because the model gives no URI. Role
  elements and attributes are unqualified (D-ROLE-UNQUALIFIED).
- **S3. Model corrections.** Five recorded corrections are applied before generation (D8,
  D19, D17, D5 and the abstract ArgumentationElement of §11.3), so the schema spells what the
  text specifies.
- **S4. Candidate type at rule 4f.** Where a composition's type has subclasses, the element
  takes a generated *candidate type*: one type holding the attributes and children of every
  concrete class that rule 4f's candidate list names, in that list's order. It checks names,
  enumeration values, ids and structure, and accepts the form production 2a writes. There are
  eight candidate types for SACM. See [the comparison below](#two-forms-of-a-package-name).
- **S5. Association ends.** Each of the 46 Associations has one class-owned property and
  one private, unnamed Association-owned end. Of the Associations, 35 also lack a name.
  Rule 7 needs names for both ends. We declare the class-owned properties and omit
  standalone Association elements (D32).
- **S6. Both extension elements.** Every class and candidate type admits `xmi:Extension`
  (§7.8.3) and `xmi:extension` (rule 4c), as XMI.xsd declares both and ADR 0042 keeps both.
- **S7. XMI metadata as read.** XMI.xsd is imported unmodified. A strict save writes XMI
  metadata as read (ADR 0042), so a file whose header is not valid against XMI.xsd keeps that
  header; OMG's own ptc/22-03-13 is one, with `<xmi:exporter>` inside `xmi:documentation`
  (D31). This is stated as a limit of the claim. CI tolerates exactly the two named fixtures
  that show it, and their strict outputs, and only when every error is on an XMI-namespace
  element.
- **S8. Necessary, not sufficient.** Validity against this schema does not make a document
  conformant. The schema ignores multiplicities and checks no IDREF target (XMI defaults and
  libxml2), and it accepts more than a strict read does. `validate()` (LIB-COMPAT-007) and the
  strict reader remain the model checks.
- **CI.** The required Linux job `SACM XML Schema` (LIB-TOOL-023) checks each conversion
  against [its reviewed expectation](../../xtask/schema-expectations.toml). It runs
  `xmllint --schema` on each strict golden file and every required output from this run.
  This job runs separately from the local gate.

### Checking the conversions

With xmllint installed, run the same steps as CI.

```sh
cargo xtask fetch-spec
cargo xtask fetch-corpus
cargo build -p sacm-cli
cargo xtask schema validate
```

Build `sacm` and `xtask` together in a trusted Cargo target directory. Validation runs the
regular `sacm` executable beside `xtask`. Setting `XTASK_ROOT` selects the checkout to
validate. It does not select the executable. Use a trusted `PATH` for xmllint.

Keep the checkout and the selected output directory private to the build. Validation
rejects symbolic links below the checkout root on the manifest and fixture paths, and
in the schema and conversion output paths. The checks assume no concurrent replacement
of files or directories. An explicit `--out` can select an external directory.

When changing fixtures or the corpus, review each affected path in the manifest. Include
every XMI file under `crates/sacm/tests/data/sacm23` and `crates/sacm/tests/data/compat`
and every file under `third_party/corpus`, whatever its extension.

- `valid` requires a successful `sacm roundtrip` and a schema-valid output. Each run writes
  to a new directory under `target/schema/outputs` (or `DIR/outputs` with `--out DIR`).
- `metadata` requires a successful round trip and exactly the exception described in S7.
- `read:SACM-XMI-001` records a tolerant read refusal. `write:SACM-XMI-006` and
  `write:SACM-XMI-016` record strict save refusals. The library must confirm the code,
  the CLI must report that refusal and there must be no output. An I/O error, a reload
  failure or a semantic difference fails the job.

## Alternatives

- **Nested class elements** exclude the direct property form used in existing documents.
- **`xmi:Any`** skips checks on attributes and content at the property (§7.7). Rule 4f
  mentions it both for enabled metamodel extension and, in its final sentence, for disabled
  schema extensions. Table 7.1 sets both tags to false by default.
- **`useSchemaExtensions`:** needs `xsi:type` and ordered content, which SACM 2.3 does not
  set.
- **Strict save refuses invalid metadata:** files from other tools with such headers could
  then be saved only tolerantly, for a header error that says nothing about SACM content.
- **No schema-based claim:** leaves clause 2 unanswered.

## Consequences

- The conformance statement (`docs/sacm/compliance-points.md`) names "the SACM XML Schema"
  as this generated schema, and lists where it departs from the literal rules (S3 to S7).
- D-STRICT: the generated schema spells `ArtifactAssetRelationship` and `date` as the text
  does. XMI metadata is written as read, and is not checked against XMI.xsd beyond its ids and
  IDREFs.
- Spec defects D29 to D32 record the clause 2 and XMI problems found on the way.

## Two forms of a package name

The four model compliance points share `ModelElement.name` (SACM §§8.3–8.6). Its type,
`LangString`, has a concrete subclass, `ExpressionLangString`. That makes a package name
enough to distinguish two readings of [XMI 2.5.1](https://www.omg.org/spec/XMI/2.5.1/PDF).

Rule 2a (§9.5.2) says “the XMI name is the name of the Property”. This example uses
explicit types so the choice of element name is the only difference.

```xml
<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301"
                      xmlns:xmi="http://www.omg.org/spec/XMI/20131001"
                      xmi:id="p" xmi:type="sacm:ArgumentPackage">
  <name xmi:type="sacm:LangString" lang="en" content="P"/>
</sacm:ArgumentPackage>
```

In the choice of class elements illustrated in §7.8.6 and rule 4f (§8.2.1), replace
only the `name` line with

```xml
<name><sacm:LangString xmi:type="sacm:LangString" lang="en" content="P"/></name>
```

For [issue 201](https://github.com/lasrod/libSACM/issues/201), we compared the generated
schema at `b6eeae7` with two experimental variants using libxml2 2.14.6. We changed only
the 89 property declarations using the eight candidate types. We kept the same namespace,
model corrections and XMI.xsd in all three.

| Property declaration | Direct form | Nested form | Strict golden files accepted |
|---|---|---|---|
| Generated candidate type (S4) | Pass | Fail | 23 of 24 |
| Anonymous type with a choice of one global element per concrete candidate | Fail | Pass | 2 of 24 |
| `xmi:Any` | Pass | Pass | 23 of 24 |

The `xmi:Any` variant also accepts an undeclared attribute on `name`. The generated
schema rejects it. The one golden file rejected by the generated schema has the XMI
metadata described in S7.

XMI §2.2.1 requires equivalence for both valid and invalid documents. The examples show
that these three interpretations accept different sets of documents. The tests establish
which form libSACM implements. Which schema OMG intends remains open.

The [package name test](../../xtask/tests/schema.rs) checks the generated declaration
and both inputs on all four roots (LIB-TOOL-023). A strict read reports SACM-XMI-003
on the nested form and preserves it. A strict write then refuses with SACM-XMI-006.
