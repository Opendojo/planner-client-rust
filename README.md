# planner-client-rust

[![docs](https://img.shields.io/badge/docs-rustdoc-blue)](https://Opendojo.github.io/planner-client-rust/planner_client/)
[![codecov](https://codecov.io/gh/Opendojo/planner-client-rust/branch/main/graph/badge.svg)](https://codecov.io/gh/Opendojo/planner-client-rust)
[![CI workflow](https://github.com/opendojo/planner-client-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/Opendojo/planner-client-rust/actions)
[![license](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue)](LICENSE)

**`planner-client`** is a Rust library for talking to
[`planner-server`](https://github.com/Opendojo/planner-server) from any Rust
program. It speaks the server's v1 HTTP contract exactly: JSON:API 1.1
envelopes, Bearer API keys, `ETag` / `If-Match` optimistic concurrency, typed
problem-detail errors, and the iCalendar task vocabulary.

This repository contains **no server and no CLI** — only the client library.
The upstream contract is
[`openapi/planner.openapi.yaml`](https://github.com/Opendojo/planner-server/blob/main/openapi/planner.openapi.yaml)
and the server's [AGENTS.md](https://github.com/Opendojo/planner-server/blob/main/AGENTS.md).
Agents working here must read [AGENTS.md](AGENTS.md) first; it carries the
binding rules.

## Why a client crate

The server deliberately exposes a raw HTTP contract. A caller otherwise has
to re-implement JSON:API envelopes, the `"v{n}"` ETag grammar, the status
graph, `Retry-After`, and safe error mapping in every program. This crate
keeps that in one place, with one dependency boundary: swap the HTTP stack
through the public `Transport` trait without changing your domain code.

## Install

**There is no crates.io release** — publication is deliberately deferred. Use
a local path dependency (clone this repository next to your project):

```toml
[dependencies]
planner-client = { path = "../planner-client-rust" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Or pin the pushed git tag:

```toml
planner-client = { git = "https://github.com/Opendojo/planner-client-rust.git", tag = "v0.4.0" }
```

Requires Rust **1.100.1** or newer (edition 2024). The default `reqwest`
feature uses rustls for TLS 1.3 — no OpenSSL system dependency. To bring your
own HTTP stack, disable defaults and implement `Transport`:

```toml
planner-client = { path = "../planner-client-rust", default-features = false }
```

## Quickstart

```rust,no_run
use planner_client::{Client, ListOptions, TaskDraft, TaskPatch, TaskStatus};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Get the key from a secret manager; never bake it into source code.
    let api_key = std::env::var("PLANNER_API_KEY")?;
    let client = Client::builder("https://planner.example", &api_key)?.build()?;

    let task = client
        .create_task(&TaskDraft::new("Write the report").priority(1))
        .await?;
    println!("created {} (version {})", task.id(), task.version());

    let page = client.list_tasks(&ListOptions::default()).await?;
    for item in &page.tasks {
        println!("{}: {}", item.id(), item.title);
    }

    // Writes must carry the ETag of the version being replaced.
    let updated = client
        .update_task(&task.id(), &TaskPatch::new().status(TaskStatus::NeedsAction), &task.etag())
        .await?;
    client.delete_task(&updated.id(), &updated.etag()).await?;
    Ok(())
}
```

The ETag is a response header (`"v1"`, quotes included) in the server's
contract, derived from `Task::version()`. `Task::etag()` reconstructs it, and
`update_task` / `delete_task` send it as `If-Match`. A stale value yields
`ErrorKind::PreconditionFailed` (`412`); an illegal status edge yields
`ErrorKind::Conflict` (`409`).

## API coverage

| Server endpoint | Client method | Scope |
|---|---|---|
| `GET /healthz` | `health()` | none |
| `GET /readyz` | `ready()` | none |
| `GET /api/v1/tasks` | `list_tasks(&ListOptions)` | `read` |
| `POST /api/v1/tasks` | `create_task(&TaskDraft)` | `write` |
| `GET /api/v1/tasks/{id}` | `get_task(&TaskId)` | `read` |
| `PATCH /api/v1/tasks/{id}` | `update_task(&TaskId, &TaskPatch, &ETag)` | `write` |
| `DELETE /api/v1/tasks/{id}` | `delete_task(&TaskId, &ETag)` | `write` |
| `GET /api/v1/openapi.json` | `openapi_document()` | `read` |

Filtering and pagination:

```rust,no_run
# use planner_client::{Client, ListOptions, TaskStatus};
# async fn example(client: &Client<planner_client::ReqwestTransport>) -> Result<(), planner_client::Error> {
use planner_client::TaskId;
let id = TaskId::parse("019963f0-1e4a-7d6b-8c12-2f5b6b7a9c01")
    .map_err(|e| planner_client::Error::InvalidTaskId(e))?;
let options = ListOptions::default()
    .status(TaskStatus::InProcess)
    .assignee("alice")
    .page(1, 25);
let page = client.list_tasks(&options).await?;
let one = client.get_task(&id).await?;
# Ok(())
# }
```

`ListOptions` emits `page[number]` / `page[size]` literally — the server
parses the raw query string and rejects percent-encoded bracket keys.

### Generic filters and sorting (server 0.3.0)

Use the typed filter/sort API for ranges, null presence and multi-key
ordering. Filters are ANDed; `in` is OR within one field:

```rust,no_run
# use planner_client::{Client, Filter, FilterField, ListOptions, SortField, SortKey, SortSpec, TaskStatus};
# use planner_client::model::{DateTime, Utc};
# async fn example(client: &Client<planner_client::ReqwestTransport>) -> Result<(), planner_client::Error> {
let from = DateTime::parse_from_rfc3339("2026-12-08T22:00:00Z").expect("timestamp").with_timezone(&Utc);
let to = DateTime::parse_from_rfc3339("2026-12-15T22:00:00Z").expect("timestamp").with_timezone(&Utc);
let options = ListOptions::default()
    .filter(Filter::status_in([TaskStatus::Pending, TaskStatus::InProcess]))
    .filter(Filter::due_window(from, to))
    .filter(Filter::is_null(FilterField::CompletedAt))
    .sort_by(
        SortSpec::new([
            SortKey::asc(SortField::Due),
            SortKey::desc(SortField::CreatedAt),
        ])
        .expect("sort spec"),
    )
    .page(1, 25);
let page = client.list_tasks(&options).await?;
# Ok(())
# }
```

| Wire key | Builder | Meaning |
|---|---|---|
| `filter[field]=value` | `Filter::eq` / `Filter::status` / `Filter::substate` | exact match |
| `filter[field][in]=a,b` | `Filter::in_values` / `Filter::status_in` | any listed value |
| `filter[field][gte]` / `[lt]` | `Filter::gte` / `lt` / `priority_range` / `due_window` | half-open range |
| `filter[field][none]=true` | `Filter::is_null` | only rows where the column is `NULL` |
| `sort=field,-field` | `SortSpec` / `SortKey`, up to three keys | ordered, `-` = descending |

Ranges are limited to `priority`, `version`, `due`, `created_at`, `updated_at`
and `completed_at`; `[none]` is limited to nullable columns. Text fields
support exact and `in` only — there is no `contains` operator. `status` /
`assignee` and the original `Sort` enum remain supported aliases (mixing an
alias with a generic filter on the same field is rejected). Invalid queries
fail locally as `Error::Validation` before a request is sent (ADR-0007).

### Text search (server 0.4.0)

`Filter::contains` is a case-insensitive substring match on `title`,
`description`, `assignee`, `reason` and `estimated_duration`. `TextSearch`
maps to `q`: whitespace-separated tokens are ANDed across title, description,
assignee and reason; the server can use no extension and no network (ADR-0008).

```rust,no_run
# use planner_client::{Client, Filter, FilterField, ListOptions, SortField, SortKey, SortSpec, TextSearch};
# async fn example(client: &Client<planner_client::ReqwestTransport>) -> Result<(), planner_client::Error> {
let options = ListOptions::default()
    .filter(Filter::contains(FilterField::Title, "TLS cert"))
    .search(TextSearch::new("rotate certificates").expect("search"))
    .sort_by(SortSpec::new([SortKey::desc(SortField::Score)]).expect("sort"));
let matches = client.list_tasks(&options).await?;
# Ok(())
# }
```

`sort=score` requires a `q`; otherwise the client rejects it locally. When
`q` is present without an explicit sort, the server orders by relevance
(`score DESC, id ASC`). `q` is capped at 256 characters, 10 tokens and 64
characters per token — `TextSearch::new` checks the same limits before a
request. Search terms are percent-encoded; the 0.4 server decodes query values
before tokenizing.

## Errors

Every 4xx/5xx response becomes `Error::Api { status, kind, problem }`:

```rust,no_run
# use planner_client::{Error, ErrorKind};
# fn example(err: Error) {
match err {
    Error::Api { kind: ErrorKind::PreconditionFailed, .. } => {
        // Re-fetch the task and retry with its fresh ETag.
    }
    Error::Api { kind: ErrorKind::Conflict, .. } => {
        // Illegal status transition: consult the task status graph.
    }
    _ if err.retry_after().is_some() => {
        // 429: sleep for err.retry_after() before a bounded retry.
    }
    other => eprintln!("planner request failed: {other}"),
}
# }
```

`Error::Transport` covers connection/TLS failures; `Error::Decode` covers
malformed or unexpected bodies; `Error::Validation` covers local input
checks that fail before a request is sent. The API key is redacted in
`Debug` output and never appears in an error message.

For consumer-side error taxonomies (for example an MCP tool mapper), prefer
the predicates over string matching:

| Condition | Predicate |
|---|---|
| Any 5xx, including 502/503/504 | `err.is_server_error()` |
| 5xx or a non-TLS transport failure | `err.is_upstream_unavailable()` |
| Certificate / TLS handshake failure | `err.is_tls_error()` |
| 429, 5xx or transient transport failure | `err.is_retryable()` |
| Retry delay from `Retry-After` | `err.retry_after()` |
| Coarse transport class | `err.transport_kind()` |

`ErrorKind` is unchanged, so existing exhaustive matches keep compiling.

### TLS with a private CA

For a self-signed local planner-server, trust its PEM CA explicitly.
Verification stays enabled — there is no insecure option:

```rust,no_run
# fn example(key: &str) -> Result<(), planner_client::Error> {
use planner_client::Client;
let client = Client::builder("https://planner.local", key)?
    .ca_file("/etc/planner-client/ca.pem")?
    .build()?;
# Ok(())
# }
```

`ca_pem(bytes)` does the same for an in-memory certificate.

### Retries

The library never retries implicitly. A caller-owned policy should:

1. check `err.is_retryable()` and bound attempts (for MCP: at most two);
2. sleep for `err.retry_after()` when present;
3. reuse the same `ETag` when retrying PATCH/DELETE, and treat a resulting
   `412` as a fresh-state signal rather than retrying blindly.

`409` and `412` are deliberately not retryable — they need a different
status transition or a freshly fetched task.

## Bring your own transport

```rust
use planner_client::{Request, Response, Transport, TransportError};

#[derive(Debug)]
struct MyTransport;

impl Transport for MyTransport {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        // Build the HTTP request with your client of choice.
        // `request.url`, `request.headers`, `request.body` are plain data.
        let _ = request;
        Ok(Response {
            status: 204,
            headers: Vec::new(),
            body: Vec::new(),
        })
    }
}
```

Then `Client::new(MyTransport, base_url, api_key)?` works without the
default features. A custom transport is responsible for its own TLS and
timeout policy.

## Standards & compliance

JSON:API 1.1 (wire envelopes and `application/vnd.api+json`) · RFC 9110
(`ETag` / `If-Match`) · RFC 9457 (problem members inside JSON:API `errors`,
with a numeric `status`) · RFC 6750 (Bearer keys) · RFC 8446 (TLS 1.3 via
rustls) · OpenAPI 3.1 (upstream contract) · RFC 9562 (server-generated
UUIDv7 IDs) · RFC 3339 (UTC `Z` timestamps) · RFC 5545 / RFC 10051
(iCalendar status and substate). RFC 6902 / RFC 7386 patch formats are
reference only: `PATCH` uses the JSON:API envelope.

## Development

```bash
./script/ci-local.sh                  # all local gates
./script/ci-local.sh --cargo-only     # gates not needing extra CLI tools
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test                            # also run: cargo test --no-default-features
cargo doc --no-deps
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy and tests in **both** feature
configurations, the dependency audit/policy, per-module coverage floors, and
publishes rustdoc to GitHub Pages from green `main` pushes. Coverage is
enforced by `script/coverage-check.sh` after
`cargo llvm-cov --no-report --all-features` (ADR-0005). The badges above
populate once a green `main` run has completed; the Codecov badge additionally
requires the repository to be activated in Codecov and a `CODECOV_TOKEN`
repository secret.

For a compatibility check against a real planner-server 0.2.x, run the opt-in
test (ignored by default, requires the `reqwest` feature):

```bash
PLANNER_BASE_URL=https://planner.example \
PLANNER_API_KEY=planner_… \
  cargo test --test live_server -- --ignored --nocapture
```

It creates one task, walks it through `GET` / `PATCH` / `DELETE` with `ETag`,
and deletes it again. Use a dedicated test key — the plaintext lives only in
the environment.

Planned work and progress are tracked in [TASKS.md](TASKS.md); release
history in [CHANGELOG.md](CHANGELOG.md); architecture notes in
[ARCHITECTURE.md](ARCHITECTURE.md); decision records in `docs/adr/`.
Contributions: [CONTRIBUTING.md](CONTRIBUTING.md).

## License

AGPL-3.0-or-later — see [LICENSE](LICENSE). This matches the server to keep
the ecosystem under one copyleft license.
