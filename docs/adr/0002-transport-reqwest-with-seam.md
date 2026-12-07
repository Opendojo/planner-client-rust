# ADR-0002: reqwest + rustls by default, public Transport trait

- Status: locked
- Date: 2026-12-07

## Context

The server runs on tokio/axum with TLS 1.3 (rustls). A client needs an async
HTTP stack, but embedding one concrete client in every public type would
prevent use in programs that already chose a different stack or need a
blocking bridge.

## Decision

Define a transport-agnostic `Transport` trait over plain data types
(`Request`, `Response`). Ship one default adapter on `reqwest` 0.13 built
**without** default features and with the `rustls` feature only — TLS 1.3
through rustls (aws-lc-rs provider), no native-tls/OpenSSL — behind the
default `reqwest` feature. `Client<T>` is generic over
`T: Transport`, so `Client::new(custom, …)` works with
`default-features = false`.

## Consequences

- No reqwest type appears in the core API; `model` and `wire` stay pure.
- Callers own their transport's timeout / retry / TLS policy when they bypass
  the bundled adapter.
- The trait uses RPITIT (`async fn` in trait, edition 2024), so it is not
  object-safe; `Arc<T>` delegation is provided for sharing a concrete
  transport.
