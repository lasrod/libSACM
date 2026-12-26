# SACM 2.3 schema review

Keep the five model corrections, the pinned namespace and direct property elements.
All four [compliance claims](compliance-points.md) depend on these choices. In particular,
a schema using the nested choice in XMI rule 4f accepts a different set of documents.
Equivalence under XMI §2.2.1 remains open.

## Method

For [issue 201](https://github.com/lasrod/libSACM/issues/201), we took the class and role
facts from [SACM.xml](https://www.omg.org/spec/SACM/20220301/SACM.xml) (ptc/22-03-13).
We used the clauses below to predict the results before comparing them with the
[generator](../../xtask/src/schema.rs). A golden file alone cannot resolve a disagreement.

The [55 examples](schema-review.csv) include the complete input XML and the result at
each stage. The initial comparison at `b6eeae7` used libxml2 2.14.6. At `b779821` the
generated schemas were byte-for-byte identical and the input, read, validation, write
and output schema results matched again.

To repeat a case, run `cargo xtask fetch-spec` and `cargo xtask schema --out target/review`.
Save the decoded **Input XML** field as `case.xml` and run
`xmllint --noout --schema target/review/SACM-2.3.xsd case.xml`.
The two experimental columns refer to the [rule 4f comparison](../adr/0043-the-sacm-xml-schema.md#two-forms-of-a-package-name).

Independently, call `xmi::read` with default options on the same bytes. For a returned
document, record its read diagnostics, call `validation::validate` and try `xmi::write`
with default options. Check any output against the schema. A dash means the preceding
stage supplied no input. A read marked `Error` returned a document with a diagnostic.

## Model corrections

The line numbers below refer to the pinned XML. The [defect register](reference/specification-defects.md)
records the source conflicts. Each example assumes a named package and named members.

| Decision | Independent expectation | Observation and remaining question |
|---|---|---|
| Base roles (D8) | [SACM §§8.2–8.12](https://www.omg.org/spec/SACM/2.3/PDF#page=28) and lines 159 and 222 connect ModelElement to LangString through `name`. Expect `<name lang="en" content="P"/>`. | `Argument` and `note` pass. [XMI §7.8.1](https://www.omg.org/spec/XMI/2.5.1/PDF#page=26) normally uses the property's own name. Taking the association name repairs 11 unnamed roles in this model. |
| ArtifactAssetRelationship (D19) | [SACM §12.14](https://www.omg.org/spec/SACM/2.3/PDF#page=60) makes it an ArtifactAsset with one or more sources and targets. An Artifact `a` and Activity `b` can be linked by `source="a" target="b"`. | `rel` passes. Lines 620–640 give ArtifactAssertedRelationship without a generalization. Figure 12.1 also uses that spelling. `raw-rel` passes XSD but strict read reports XMI-013. |
| Event date (D17) | [SACM §12.9](https://www.omg.org/spec/SACM/2.3/PDF#page=59) supports `date="2020-02-01"`. [XMI rules 4d and 4j](https://www.omg.org/spec/XMI/2.5.1/PDF#page=59) leave the primitive a string without a schema type override. | Only `date` passes XSD. Line 522 uses `occurece` and Figure 12.1 uses `occurence`. Only the former is a tolerant alias. This test establishes no calendar constraint. |
| Resource location (D5) | [SACM §12.10](https://www.omg.org/spec/SACM/2.3/PDF#page=59) gives a MultiLangString composition. Expect `<location><value lang="en" content="A"/></location>`. | Lines 641–646 and Figure 12.1 omit the property. Zero and one pass. Two pass XSD but fail strict read with MULT-001. The text leaves the bounds open. The project chose zero or one. |
| Abstract ArgumentationElement | [SACM §11.3 and Figure 11.1](https://www.omg.org/spec/SACM/2.3/PDF#page=46) give an abstract base. Expect a Claim as an instance and reject the base itself. | Line 928 omits `isAbstract`. `claim` passes. `abstract` passes XSD but strict read reports XMI-003. The schema checks the QName syntax independently of the selected class. |

The 11 roles are `abstractForm`, `citedElement`, `value`, `description`,
`implementationConstraint`, `note`, `taggedValue`, `name`, `content`, `expression` and
`key`. For `expression`, §8.4's composition label conflicts with its description.
The model and Figure 8.1 support a reference.

## XMI production choices

- **Namespace.** [§7.8.1](https://www.omg.org/spec/XMI/2.5.1/PDF#page=26) and
  [rules 1b–1e](https://www.omg.org/spec/XMI/2.5.1/PDF#page=56) need a package URI or
  override. None of the five packages supplies one. The project uses
  `http://www.omg.org/spec/SACM/20220301`. With `http://example.org/sacm` instead,
  `alt-ns` fails XSD and strict read (XMI-002). OMG has yet to confirm the instance URI.
- **Containment.** [§7.8.6](https://www.omg.org/spec/XMI/2.5.1/PDF#page=29) and
  [rule 4f](https://www.omg.org/spec/XMI/2.5.1/PDF#page=59) suggest a nested class choice.
  [Document rule 2a](https://www.omg.org/spec/XMI/2.5.1/PDF#page=73) gives the object its
  property name. The latter predicts `typed-direct` passes and `typed-wrap` fails.
  The nested choice reverses both results. The [discussion of xmi:Any](https://www.omg.org/spec/XMI/2.5.1/PDF#page=61)
  permits a third reading that accepts both. Keep direct output pending clarification.
- **Associations.** [§7.8.9 and rule 7](https://www.omg.org/spec/XMI/2.5.1/PDF#page=63)
  require names to describe standalone links. Each of 46 associations has a class-owned
  property and an unnamed private end. Retain the properties. In `ref-child` a child
  reference works alone. Adding the same attribute in `ref-both` fails strict read,
  consistent with [document rule 2h](https://www.omg.org/spec/XMI/2.5.1/PDF#page=73).

## Which check decides

[XMI §§7.8.2–7.8.5](https://www.omg.org/spec/XMI/2.5.1/PDF#page=27) and
[Table 7.1](https://www.omg.org/spec/XMI/2.5.1/PDF#page=37) explain the optional attributes,
repeated choice and string defaults. A merged content model admits fields from multiple
classes. A strict write can save a draft with outstanding model diagnostics.

| Paired examples | XSD in libxml2 | Strict read | Validation | Strict write |
|---|---|---|---|---|
| `Argument`, `valid-bool`, `enum`, `claim`, `rel` | Pass | Clean | Clean | Pass |
| Omit the name or a required source | Pass | Clean | MULT-001 | Pass |
| Repeat the name | Pass | Refused MULT-001 | — | — |
| Change `isAbstract="true"` to `"yes"` | Pass | Refused ENUM-001 | — | — |
| Change `assertionDeclaration="asserted"` to `"bad"` | Fail | Refused ENUM-001 | — | — |
| Omit the type of an abstract role | Pass | Refused XMI-005 | — | — |
| Put a Resource in `argumentElement` | Pass | Error XMI-003 | Clean | Refused XMI-006 |
| Point the relationship at an absent id | Pass | Clean | REF-001 | Refused XMI-016 |
| Point it at its enclosing package | Pass | Clean | REF-002 | Pass |

Codes omit `SACM-`. Other schema engines may check unresolved IDREFs differently.
Check both read and validation diagnostics before accepting an assurance model.

## Effect on the four claims

For each root in [SACM §§2.2–2.5](https://www.omg.org/spec/SACM/2.3/PDF#page=15),
a direct name passed all four stages. Wrapping the name in `sacm:LangString` failed XSD
and prevented strict export. Keep the existing scope of each claim.

| Point | Further qualification |
|---|---|
| §2.2 Argumentation | The model's `argumentElement` (lines 796 and 916) passes. The prose's `argumentationElement` and diagram's `ArgumentElement` fail. The abstract base correction stands separately. |
| §2.3 Artifact | D5, D17 and D19 affect interchange. A relationship may still have the wrong target class after a successful export. |
| §2.4 Assurance Case | [§9.2](https://www.omg.org/spec/SACM/2.3/PDF#page=34) allows subpackages. An `argumentPackage` typed as ArtifactPackage passes XSD but gets XMI-003 on read. All embedded points share the qualifications above. |
| §2.5 Terminology | Keep the model's `terminologyElement`. The capitalized spelling in [§10.4](https://www.omg.org/spec/SACM/2.3/PDF#page=39) fails XSD and gets XMI-013 on read. |

[SACM 2.4 Beta 1 §§14.6–14.11](https://www.omg.org/spec/SACM/2.4/Beta1/PDF#page=64)
support the relationship name and optional single location. The location type changes
and the [beta model](https://www.omg.org/spec/SACM/20260504/SACM2.4_Metamodel.xml)
uses new Event properties. These are migration clues. SACM 2.3 governs this review.
