# ADR-0004: AGPL-3.0-or-later and dated changelog sections

- Status: locked
- Date: 2026-12-07

## Context

`planner-server` is licensed AGPL-3.0-or-later and keeps release history in
dated `## Release [x.y.z] - YYYY-MM-DD` changelog sections with versions
matching `Cargo.toml` and an annotated `vX.Y.Z` tag. A client wrapping that
server should not fragment the ecosystem's licensing or release format.

## Decision

Use AGPL-3.0-or-later (verbatim `LICENSE` from the server) and the same
dated-section changelog scheme. Versions are plain SemVer with no
pre-release suffixes; the crate's version and the newest changelog section
must match.

## Consequences

- Contributions are licensed under the same terms; no CLA is required.
- Release ceremony is identical to the server's, so maintainers can apply
  one mental model to both repositories.
