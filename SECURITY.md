# Security policy

libSACM parses XML from untrusted sources, so parser and resource-exhaustion issues
are in scope, as are any ways a document could be silently altered on load or save.

What libSACM trusts and defends, and how to verify a release:
[docs/threat-model.md](docs/threat-model.md).

## Reporting a vulnerability

Please **do not** open a public issue. Report privately through GitHub's
[private vulnerability reporting](https://github.com/lasrod/libSACM/security/advisories/new).

Include the version or commit, a minimal input that reproduces the issue, and what
you observed. You will get an acknowledgement within a week and, once confirmed, a
fix timeline. Credit is given in the advisory unless you prefer otherwise.

## Dependency updates

A RustSec advisory for a dependency is handled within 14 days of its publication. Either
the dependency is updated, or, when libSACM is not affected, the advisory is ignored in
`deny.toml` with the reason. A daily scan finds new advisories (LIB-QA-032). Other updates
are merged, or declined with the reason, within 30 days of Dependabot's weekly proposal.

## Supported versions

Before 1.0, only the latest released minor version receives security fixes.
