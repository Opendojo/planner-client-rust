# ADR-0001: A separate client crate, not server-side codegen

- Status: locked
- Date: 2026-12-07

## Context

`planner-server` publishes an OpenAPI 3.1 document but intentionally keeps
generated client code out of its repository. Applications that talk to it
would otherwise each re-implement JSON:API envelopes, the ETag grammar, the
status vocabulary, and problem-detail errors.

## Decision

Publish one library crate, `planner-client`, in this repository. It wraps the
server's `/api/v1` contract with typed Rust model and error types. No server,
CLI, or front-end lives here. The upstream OpenAPI document and
`planner-server/AGENTS.md` §7–§9 remain the authoritative contract.

## Consequences

- Contract drift is detected by review against the upstream document, not by
  generated-code CI; tests pin the wire shapes locally.
- The crate can be used by any Rust program that can run a reqwest-compatible
  async runtime, or that supplies its own `Transport`.
