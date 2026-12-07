# ADR-0006: CA trust and classified transport errors

- Status: locked
- Date: 2026-12-08

## Context

`planner-client-mcp` must map upstream failures onto stable tool-error codes.
It also needs to trust a self-signed local planner-server via `PLANNER_CA_FILE`
without ever disabling TLS verification. The library captured
`Retry-After` but had no typed way to distinguish a TLS configuration error
from an unavailable upstream, and `ErrorKind` mapped only 500/501.

## Decision

1. Add `ClientBuilder::ca_file(path)` / `ca_pem(bytes)` behind the default
   `reqwest` feature. They install an extra root certificate; verification
   remains on and no "insecure" option exists.
2. Add `TransportErrorKind { Tls, Timeout, Dns, Connect, Other }` and
   `TransportError::kind()`. The reqwest adapter classifies using
   `is_timeout`, `is_dns`, `is_connect` plus a conservative TLS message check.
3. Add non-breaking predicates to `Error`: `retry_after() -> Duration`,
   `is_server_error`, `is_upstream_unavailable`, `is_tls_error`,
   `is_retryable`, `transport_kind`. `ErrorKind` is unchanged, so existing
   exhaustive matches keep compiling.
4. Retries stay in the calling application. The library never retries
   implicitly; `is_retryable` and `retry_after` let callers implement a
   bounded policy (MCP: max 2, honour `Retry-After`) with audit visibility.

## Consequences

- All 5xx statuses, including 502/503/504, fold into
  `is_upstream_unavailable`; TLS failures are separate and actionable.
- Consumers can map errors without parsing messages or matching new enum
  variants; no breaking API change was needed.
- Version bumped to 0.2.0 per AGENTS.md §13 (new features pre-1.0). The MCP
  crate moves its version requirement from `0.1` to `0.2` in the same change.
