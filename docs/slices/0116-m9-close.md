---
slice: 0116
name: m9-close
state: done
step: closed
rows: [LIB-SEC-010]
mode: pr
---

# Slice 0116 — M9 close

Base: `main` at 0b83a63 (after PR #158).

## Scope

The close of M9: the matrix-steward's audit applied, `docs/follow-ups.md` cleared, the
threat model's Scorecard table brought up to the live result. No library behaviour
changes. F16 is measured in its own slice (LIB-SEC-022) before 0.6.0.

## Basis

Quality row: acceptance by the lead. M9 close audit of 2026-12-08; the maintainer,
2026-12-08: "continue with the M9 close".

## Applied by the lead

- **Matrix.** Wording of LIB-QA-031 (no push: the token is not kept), LIB-QA-032 (who
  GitHub notifies), LIB-SEC-016 (what a review record gains afterwards), LIB-QA-023
  (SBOMs moved by name: requirement, acceptance, note); a by-review acceptance for
  LIB-TOOL-025; `depends_on` of LIB-SEC-020 and LIB-SEC-021; re-check notes on
  LIB-CLI-002, LIB-CLI-003, LIB-CLI-004 and LIB-DIAG-001 for slices 0110 and 0111;
  LIB-SEC-010 gains the dated-line acceptance. Four candidate rows: LIB-SEC-022 (F16),
  LIB-QA-036 (scan the SBOMs), LIB-QA-037 (the first release with the attestations),
  LIB-TOOL-026 (xtask checks the tree it runs in).
- **Threat model.** Scorecard section dated and rewritten against the 2026-12-08 result
  (7.7; SAST, CI-Tests, Packaging and Signed-Releases now 10; CII-Best-Practices 5); F16
  in either mode, with the measured peak; release contents dated; `unsafe` cites
  LIB-QA-035; argument values are returned as written.
- **Security pages.** OWASP V15.2.2 no longer names reads as bounded; F16 in either mode,
  planned under LIB-SEC-022; the security README's rows, dispositions and records; the
  review record's F16 disposition names LIB-SEC-022.
- **CHANGELOG.** The LIB-CLI-008 and LIB-CLI-010 entries move to Breaking (a new `-o`
  refusal, an exit code); the LIB-SEC-014 and LIB-CLI-009 entries name combining marks.

## For the builder

1. **Rustdoc (LIB-SEC-003).** `crates/sacm/src/xmi.rs` ("So the memory a read takes is
   bounded by the limits, not by the input's shape") and `crates/sacm/src/xmi/limits.rs`
   (the limits "bound what a read allocates"): the audit's text, which says a
   diagnostic's fixed size is not counted (F16).
2. **LIB-SEC-010 test.** The Scorecard section must have, before its table, a line that
   starts `On YYYY-MM-DD` with a real date; two control mutations (no such line;
   `On 2026-13-08`).
3. **`docs/style.md` "By test".** Name the four-line checks of `docs/threat-model.md`,
   `docs/qualified-toolchain.md` and the security pages (LIB-SEC-009, LIB-SEC-019,
   LIB-SEC-020), and keep the list within the four-line rule.
4. **Mutants triage.** `docs/quality/mutants-triage.md`: `is_escaped` `>` to `>=`
   (`diagnostic.rs`) and the `Released::add` guard as `false` (`document.rs`), each with
   the reason it is equivalent, or a test that kills it if it is not.
5. **CLI README.** On Windows, `-o file:stream` (an alternate data stream) is refused;
   the escaping covers combining marks too.
6. **`advisories.yml`.** The header comment names both fixes SECURITY.md allows (a
   dependency update, or an ignore with the reason in `deny.toml`); the LIB-QA-032
   golden in `xtask/tests/supply_chain.rs` follows.

## Follow-ups that stay

| Item | Reason |
|---|---|
| LIB-DOC-016 wrapped-phrase control | Test gap only; the page is checked today |
| `remove_unqualified` predicate drift | Latent while no SACM property has a metadata-idref name |
| Property 9's strict half without `xmi:XMI` | Test gap; no defect known |
| `exclude_re` positions not re-checked | Release-gate tooling; review catches drift today |
| `without_line_comments` and `//` in strings | No `expect` reason holds `//` |
| 53 index sites under one `expect` | Meets LIB-QA-026 as written; hardening only |
| Root on Unix passes the write probe | Test environment only; CI does not run as root |
| A failed rename has no automated test | Checked by hand; hard to provoke portably |
| `fill`'s permissions-first order | Small unit test; low risk |
| Weekly fuzz commands pinned by needles | The needles still catch removals |
| Fetch wiring and redirects | One curl call site today; LIB-TOOL-025 gains a by-review acceptance |
| `continue-on-error` on a clippy step | zizmor and review cover it |
| `--cap-lints` and `rustflags` in `.cargo/config.toml` | The file holds only the alias today |
| ASVS ids checked by chapter | Proportionate for a docs page |
| `copilot` environment not in the record | For the next review record |
| Link check: surviving mutants and unchecked forms | Tooling; documented limits of LIB-DOC-017 |

## Log

- 2026-12-08 lead: M9 26/26 verified. Audit applied as above; matrix 324 rows OK. The
  local `cargo xtask` had been built from a worktree sharing the target directory and
  checked that tree; `cargo clean -p xtask` fixed it (LIB-TOOL-026).
- 2026-12-08 builder: items 1-6 done; the lead added the two `exclude_re` entries.
- 2026-12-08 verify round 1: FAIL on one sentence. The lead's LIB-QA-031 wording said no
  later step can push with the job's token; a step given the token through `env:` can
  (`release.yml`). Fixed with the verifier's text, with four non-blocking wording fixes
  (escaping lists, V15.2.2, LIB-SEC-010's source). `main` merged (PR #159, the badge); the
  OpenSSF page's done steps are marked; its "About" step stays open.
- 2026-12-08 verify round 2: PASS ([record](../verification/0116-m9-close.md)). Two
  non-blocking items applied: the CLI keeps quotes and backslashes unescaped, and the site's
  `vulnerability_report_response` answer is a maintainer step.
