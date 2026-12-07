# Architecture

Descriptive companion to [AGENTS.md](AGENTS.md). Division of labour:
**AGENTS.md is prescriptive** (binding rules), **this file is descriptive**
(how the pieces fit together), **README.md is for users** (install & use).
Where this file and AGENTS.md disagree, AGENTS.md wins.

The diagrams are intentionally light — a mental model, not a spec.

## System overview

One Cargo package, one library crate, no binary. An application supplies an
API key and a base URL; the client turns typed calls into JSON:API requests
and typed results. There is no server in this repository.

```mermaid
flowchart LR
    APP["Any Rust program"]
    CLIENT["client module<br/>Client / ClientBuilder"]
    MODEL["model module<br/>Task, status, query (pure)"]
    WIRE["wire module<br/>JSON:API envelopes"]
    TRAIT["transport::Transport<br/>(trait seam)"]
    ADAPTER["reqwest_transport<br/>(rustls, feature)"]
    SERVER["planner-server<br/>/api/v1"]

    APP --> CLIENT
    CLIENT --> MODEL
    CLIENT --> WIRE
    WIRE --> MODEL
    CLIENT --> TRAIT
    TRAIT --> ADAPTER
    ADAPTER -- "HTTPS" --> SERVER
    APP -. "custom Transport" .-> TRAIT
```

## Module dependencies

Strictly one-way, per [AGENTS.md §6](AGENTS.md#6-architecture-rules)
(review-enforced convention inside a single crate — no compiler check):

```mermaid
flowchart TD
    client["client.rs"] --> model["model/ (pure)"]
    client --> wire["wire.rs"]
    client --> transport["transport.rs"]
    client --> etag["etag.rs"]
    client --> error["error.rs"]
    wire --> model
    wire --> error
    adapter["reqwest_transport.rs"] --> transport
```

`model` must not know about HTTP; `transport` must not know about tasks.

## A write request's life

```mermaid
sequenceDiagram
    participant A as Application
    participant C as Client
    participant W as wire
    participant T as Transport (reqwest or custom)
    participant S as planner-server

    A->>C: update_task(id, patch, etag)
    C->>C: validate patch locally
    C->>W: serialize JSON:API patch envelope
    W-->>C: bytes
    C->>T: PATCH + Bearer + If-Match + vendor media type
    T->>S: HTTPS /api/v1/tasks/{id}
    S-->>T: 200 JSON:API + ETag / 4xx errors
    T-->>C: Response
    C->>W: decode data or errors
    W-->>A: Task / typed Error
```

The `ETag` (`"v{n}"`) comes from the task's `version`; the client never
guesses a version. `409` means an illegal status edge, `412` a stale ETag,
`429` a rate limit with `Retry-After`.

## Feature boundary

- Default features: `reqwest` — bundled async adapter with rustls (TLS 1.3),
  no OpenSSL.
- `--no-default-features` — core only; the caller implements `Transport`
  (any runtime, any HTTP stack, synchronous or async).

## Testing shape

`tests/client.rs` injects a fake `Transport` that records `Request` values
and returns canned `Response` values. That pins the wire behavior without a
live server, network, or secret. Unit tests cover the pure model and the
envelope/error conversions.
