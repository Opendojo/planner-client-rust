# Changelog

All notable changes to this project are documented here. Sections follow
`### [x.y.z] YYYY-MM-DD - one line synthetic title`, newest first, with dates
taken from git history. Versions follow
[Semantic Versioning](https://semver.org/) 2.0.0. Every user-visible change
is released in the same PR with a plain SemVer version: no pre-release
suffixes. The version in `Cargo.toml`, this file, and the `vX.Y.Z` git tag
always match.

Binding rules: [AGENTS.md §13](AGENTS.md#13-changelog) and
[ADR-0004](docs/adr/0004-changelog-and-license.md).

## Release [0.4.0] - 2026-12-09

### [0.4.0] 2026-12-09 - Add offline text search to task lists

- Added `Filter::contains` on the five text fields
  (`title`, `description`, `assignee`, `reason`, `estimated_duration`) via
  `FilterField::text()` and `FilterOp::Contains` (upstream ADR-0022).
- Added `TextSearch` for the `q` parameter with the server's caps: 256
  characters, at most 10 whitespace tokens of at most 64 characters each;
  `ListOptions::search` emits a percent-encoded `q` value.
- Added `SortField::Score` and local rejection of `sort=score` without `q`;
  an explicit caller sort is left intact (the server appends its own
  relevance tie-break).
- Added eight wire-contract tests for `[contains]`, `q`, relevance sorting
  and every search cap, plus unit coverage of the text whitelist (model
  coverage 93.3%); legacy and 0.3 query strings remain byte-identical.
- Documented search in README and AGENTS.md §9 with ADR-0008; bumped the
  client and the MCP dependency to 0.4.0.

## Release [0.3.0] - 2026-12-08

### [0.3.0] 2026-12-08 - Support planner-server 0.3 generic filters and multi-key sorting

- Added `FilterField` / `FilterOp` / `Filter` and `SortField` / `SortKey` /
      `SortSpec`, mirroring the closed whitelists from upstream ADR-0021:
      exact, `in`, half-open `gte`/`lt` ranges and `[none]` null presence.
- Added ergonomic constructors (`Filter::status`, `status_in`, `substate`,
      `priority_range`, `due_window`, `due_after`, `due_before`) and
      `ListOptions::{filter, filters, sort_by}` while keeping the 0.2
      `status`/`assignee` aliases and `Sort` enum unchanged (ADR-0007).
- Added local validation that rejects the server's `400` cases before any
      request: conflicting aliases, repeated keys, more than 20 filter keys
      or three sort keys, improper operators, inverted bounds, unknown
      tokens and non-`Z` timestamps. Timestamp values keep literal colons;
      bracketed keys stay unencoded for the server's raw-query parser.
- Added 5 wire-contract tests pinning the exact query grammar, including a
      byte-identical legacy regression test, plus unit coverage of every
      filter/sort field and operator (model coverage 90.5%).
- Documented the grammar in README and AGENTS.md §9, with ADR-0007;
      `planner-client-mcp` moves its version requirement to `0.3`.

## Release [0.2.0] - 2026-12-08

### [0.2.0] 2026-12-08 - Add CA trust and typed transport classification for consumers

- Added `ClientBuilder::ca_file` / `ca_pem` (default `reqwest` feature): trust
  an extra PEM certificate authority for a self-signed local planner-server;
  TLS verification stays on and no insecure option exists (ADR-0006).
- Added `TransportErrorKind { Tls, Timeout, Dns, Connect, Other }`,
  `TransportError::kind()`, and reqwest adapter classification via
  `is_timeout` / `is_dns` / `is_connect` plus a conservative TLS check
  (ADR-0006).
- Added non-breaking `Error` predicates: `retry_after()`, `is_server_error()`,
  `is_upstream_unavailable()`, `is_tls_error()`, `is_retryable()` and
  `transport_kind()`. Every 5xx (including 502/503/504) now folds into
  `is_upstream_unavailable`; `ErrorKind` is unchanged, so existing matches
  keep compiling (ADR-0006).
- Documented that the library never retries implicitly; callers own bounded
  retry policy and must reuse the same `ETag` for conditional writes
  (ADR-0006).
- Added a PEM CA test fixture and unit/integration tests for classification,
  CA validation, typed retry delays and the error predicates.

## Release [0.1.0] - 2026-12-07

### [0.1.0] 2026-12-07 - Initial typed Rust client for the planner-server v1 API

- Added the `planner-client` library: `Client` / `ClientBuilder` with health,
  readiness, OpenAPI, and full task CRUD (`list`, `create`, `get`, `update`,
  `delete`) over `/api/v1`.
- Added the pure `model` module: `Task`, `TaskDraft`, `TaskPatch`, `TaskId`,
  `TaskStatus`, `Substate`, `ListOptions`, `TaskPage`, and RFC 3339 `Z`
  timestamp serde helpers; local validation of title, priority and reason
  before sending (ADR-0007-in-upstream; server remains authoritative).
- Added strict JSON:API 1.1 envelopes (`application/vnd.api+json`), the
  `"v{n}"` `ETag` newtype, `If-Match` conditional writes, and `page[number]` /
  `page[size]` query encoding that preserves literal bracket keys.
- Added typed errors: `Error`, `ErrorKind`, and RFC 9457 problem members
  (`type`, `title`, numeric `status`, `detail`, `instance`), with `429`
  `Retry-After` capture and API-key redaction in `Debug`.
- Added the public `Transport` trait with a rustls-only `reqwest` adapter
  behind the default `reqwest` feature; `--no-default-features` leaves a
  transport-agnostic core (ADR-0002).
- Added TDD coverage: unit tests per module and an integration suite using a
  fake transport — no live server or network required.
- Added project documentation: AGENTS.md, README.md, ARCHITECTURE.md,
  TASKS.md, CONTRIBUTING.md, ADRs 0001–0004, CI scripts and the AGPL-3.0-
  or-later LICENSE (ADR-0004), matching planner-server.
- Added GitHub Actions CI: fmt, clippy and tests in both feature
  configurations, dependency audit/policy, docs, per-module coverage floors
  (ADR-0005) and rustdoc deployment to GitHub Pages.
- Added an opt-in `#[ignore]`d live-server compatibility test that walks a
  task through create → GET → PATCH → DELETE with `ETag`, gated by
  `PLANNER_BASE_URL` / `PLANNER_API_KEY` (ADR-0005).
- Tagged the release `v0.1.0`; verified `cargo package` builds the crate.
