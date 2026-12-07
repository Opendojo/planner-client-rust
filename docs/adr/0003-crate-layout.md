# ADR-0003: One package, façade + submodule tree

- Status: locked
- Date: 2026-12-07

## Context

The upstream server uses one Cargo package with `foo.rs` façades and `foo/`
submodules (no `mod.rs`). Following the same shape keeps cross-repository
navigation and review habits consistent.

## Decision

Use one library package. `lib.rs` declares façades (`model.rs`) and leaf
modules (`etag.rs`, `error.rs`, `transport.rs`, `reqwest_transport.rs`,
`wire.rs`, `client.rs`); `model/` holds the pure domain types. One primary
type per file, ≤ 200 lines per file. Module dependencies are one-way and
review-enforced as described in AGENTS.md §6.

## Consequences

- No workspace overhead for a single crate.
- Intra-crate dependency direction is a convention, not compiler-checked;
  reviewers must enforce it.
