# Tasks

Implementation checklist for `planner-client-rust`. **This file is the single
source of truth for implementation status**: `AGENTS.md` states the direction
and rules; `README.md` is the user guide. Every step carries a `[ ]` / `[x]`
marker; do not restate progress in the other two documents.

**Working protocol**

- TDD per AGENTS.md §11: failing test first, then minimal code, same PR.
- Each group ends with gates green (`fmt --check`, `clippy -D warnings`,
  `test` for both feature sets, `cargo doc`), `CHANGELOG.md` updated, and
  this file updated.
- Open decisions (AGENTS.md §15) are consulted at the group that needs them.

## G0 — Documentation & scaffold (done)

- [x] `AGENTS.md` — binding rules, repository map, dependency graph, contract
      and standards, security checklist, decision register
- [x] `README.md` — installation, quickstart, API coverage, errors, transport,
      standards, development
- [x] `ARCHITECTURE.md` — descriptive layer and request diagrams
- [x] `TASKS.md` (this file), `CHANGELOG.md`, `CONTRIBUTING.md`
- [x] `LICENSE` (AGPL-3.0-or-later, ADR-0004), `deny.toml`, `.gitignore`
- [x] `rust-toolchain.toml` (1.100.1) and `Cargo.toml` (v0.1.0, edition 2024)
- [x] `script/files-checksum.sh`, `script/ci-local.sh`
- [x] ADRs 0001–0004 (license, transport, layout, changelog)

## G1 — Pure model (done)

- [x] `model/id.rs` — `TaskId` parses a UUID string, serializes as text
- [x] `model/status.rs` — `TaskStatus` / `Substate`, case-insensitive parse,
      canonical uppercase tokens, upstream transition graph
- [x] `model/time.rs` — RFC 3339 `Z` serde helpers, lossless fractions
- [x] `model/task.rs` — `Task` + `TaskAttributes`, `TaskDraft`, validation
      helpers (title, description, priority, reason)
- [x] `model/task_patch.rs` — `TaskPatch` builder setters and validation
- [x] `model/query.rs` — `ListOptions` query encoding, `TaskPage`, `PageMeta`
- [x] unit tests; gates green; CHANGELOG `[0.1.0]`

## G2 — Wire, ETag and errors (done)

- [x] `etag.rs` — `"v{n}"` parse / `from_version`, rejects malformed values
- [x] `error.rs` — `Error`, `ErrorKind`, `Problem`; status → kind mapping;
      `Retry-After` capture; accessors
- [x] `wire.rs` — JSON:API create/patch envelopes, resource and collection
      documents, `errors` document; strict type/id checks and conversions
- [x] unit tests for envelope serde and error mapping

## G3 — Transport seam (done)

- [x] `transport.rs` — `Method`, `Request`, `Response`, `Transport`,
      `TransportError`; `Arc<T>` delegation
- [x] `reqwest_transport.rs` — rustls-only reqwest adapter, feature `reqwest`
- [x] integration tests: fake transport records requests, no live server

## G4 — Client (done)

- [x] `client.rs` — `ClientBuilder`, `Client<T>` with all seven task endpoints
      plus health/readiness/OpenAPI
- [x] vendor media type on requests, Bearer header redacted in `Debug`,
      `If-Match` on PATCH/DELETE, query encoding with literal `page[]` keys
- [x] status checks, problem-detail decoding, `429` `Retry-After`
- [x] integration tests for every method, error variants, validation-before-
      send, and secret redaction
- [x] doctests compile; `cargo doc --no-deps` warning-free

## G5 — Release readiness (done; crates.io publication deferred)

- [x] `.github/workflows/ci.yml`: fmt, clippy and tests in both feature
      configurations, docs, `cargo audit`, `cargo deny`, coverage and rustdoc
      deploy from green `main` pushes
- [x] Coverage measurement with `cargo llvm-cov` and per-module floors in
      `script/coverage-check.sh` (ADR-0005); AGENTS.md §11/§15 updated
- [x] `tests/live_server.rs` — opt-in `#[ignore]`d CRUD + ETag compatibility
      test against a live planner-server 0.3.x (env-gated, never a default CI gate)
- [x] `cargo package --offline` verification of the publishable crate
- [x] Annotated `v0.1.0` tag after the release gates
- [x] crates.io publication **deferred by maintainer decision** — no registry
      release; consume via path dependency or the pushed `v0.x.y` git tags
      (current version 0.3.0)

## G6 — Consumer-facing hardening (0.2.0, done)

- [x] `ClientBuilder::ca_file` / `ca_pem` with a PEM fixture test; TLS
      verification always on (ADR-0006)
- [x] `TransportErrorKind` and reqwest classification; `TransportError::kind()`
- [x] `Error::{retry_after, is_retryable, is_server_error,
      is_upstream_unavailable, is_tls_error, transport_kind}` — all 5xx folded,
      `ErrorKind` unchanged
- [x] ADR-0006, AGENTS.md §10/§15, README and CHANGELOG updated
- [x] MCP dependency moved to `version = "0.2"` with documented path →
      registry handoff and git-tag fallback
- [x] Gates green in both feature configurations; tagged `v0.2.0`

## G7 — planner-server 0.3.0 filter/sort support (done)

- [x] RED tests first: `tests/query_filters.rs` pins the exact wire grammar
      and a byte-identical legacy regression
- [x] `model/filter.rs`: `FilterField` / `FilterOp` / `Filter` with typed
      constructors and local validation
- [x] `model/sort.rs`: `SortField` / `SortKey` / `SortSpec` (max 3 keys) and
      the legacy `Sort` alias
- [x] `model/query.rs`: `filter` / `filters` / `sort_by`, alias conflict and
      repeated-key checks, literal brackets and literal timestamp colons
- [x] `client.rs`: `Error::Validation` before any request; ADR-0007,
      AGENTS.md §9, README and CHANGELOG updated
- [x] All gates green (41 unit + 15 integration + 5 filter tests); model
      coverage 90.5%; tagged `v0.3.0`

## G8 — planner-server 0.4.0 text search (done)

- [x] RED tests first for `[contains]`, `q`, `sort=score` and every search cap
- [x] `model/filter.rs`: `FilterField::text()`, `FilterOp::Contains`,
      `Filter::contains` and local blank/whitelist checks
- [x] `model/search.rs`: `TextSearch` with 256/10/64 caps and percent-encoded
      `q` emission
- [x] `model/sort.rs`: `SortField::Score`; `score` rejected without `q`
- [x] ADR-0008, AGENTS.md §9, README and CHANGELOG updated; MCP dependency
      moved to `0.4`
- [x] Gates green (44 unit + 15 integration + 8 search tests); model
      coverage 93.3%; tagged `v0.4.0`

## Decisions (mirrors AGENTS.md §15)

| # | Decision | Default | Status |
|---|---|---|---|
| 1 | License | AGPL-3.0-or-later | locked — ADR-0004 |
| 2 | HTTP adapter | reqwest + rustls, `Transport` seam | locked — ADR-0002 |
| 3 | Crate layout | one package, module tree | locked — ADR-0003 |
| 4 | Changelog layout | dated `## Release` sections | locked — ADR-0004 |
| 5 | Sync client | out of scope for v1 | deferred |
| 6 | Generated OpenAPI client | out of scope for v1 | deferred |
| 7 | Local validation | validate before send; server authoritative | locked |
| 8 | API version | `/api/v1`; new major for breaking upstream versions | locked |
| 9 | Coverage thresholds | per-module floors, ADR-0005 | locked — ADR-0005 |
| 10 | Live compatibility test | opt-in, never a default CI gate | locked — ADR-0005 |
| 11 | CA trust | `ca_file` / `ca_pem`, verification always on | locked — ADR-0006 |
| 12 | Transport classification | `TransportErrorKind` + `Error` predicates | locked — ADR-0006 |
| 13 | Retry policy | caller-owned, library exposes `retry_after()` / `is_retryable()` | locked — ADR-0006 |
| 14 | Generic list filters / sorting | typed whitelists, local validation, legacy aliases | locked — ADR-0007 |
| 15 | crates.io publication | deferred; path dependency or pushed git tags | locked |
| 16 | Offline text search | `Filter::contains`, `TextSearch`, `SortField::Score` | locked — ADR-0008 |
