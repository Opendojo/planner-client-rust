# AGENTS.md

Binding instructions for AI coding agents working in this repository (humans
welcome too). Precedence: **the cited standards > the upstream contract >
this file > convenience**. `README.md` carries human-oriented context; this
file carries the rules.

## 1. Project

`planner-client-rust` publishes the Rust library crate **`planner-client`**: a
typed client for the v1 HTTP API of [`planner-server`](../planner-server). It
is usable from any Rust program that can run an async runtime; the default
transport is `reqwest` with rustls, and a public `Transport` trait lets a
caller plug in another HTTP stack.

There is **no server, no CLI, and no front-end in this repository**. The
upstream contract is `../planner-server/openapi/planner.openapi.yaml` and
`../planner-server/AGENTS.md` (§7 data model, §8 standards, §9 API rules).
This file states direction and rules only: module layout (§3), one-way
dependencies (§6), binding standards (§8), decisions (§15). Work status lives
in `TASKS.md`; releases in `CHANGELOG.md` and git tags. Do not duplicate
status notes here.

## 2. Non-negotiables

1. **Test-driven development.** For every new behavior and every bug fix:
   write the failing test first, then the minimal code that passes, then
   refactor. Both land in the same PR.
2. **Contract fidelity.** The wire format is the server's, not ours. When the
   upstream contract changes, update `model/`, `wire/`, tests, and the docs in
   the same PR. Never silently accept unknown fields or statuses.
3. **Secrets never leak.** The API key goes only into an `Authorization`
   header. `Debug` for the client must redact it; no key value may enter
   errors, logs, examples, or test fixtures. TLS is the default; plaintext is
   only for a local loopback server the caller explicitly configures.
4. **Documentation lives in the code** (Cargo convention): every `pub` item
   gets a rustdoc comment; `lib.rs` has crate-level `//!` docs and every
   module façade has a module doc; `cargo doc` MUST build without warnings.
5. **No `unsafe`** (none is justified). **No `panic!` / `unwrap` / `expect`
   in library code** — return `Result`; `expect` is allowed only in one-time
   initialization with a message stating the invariant. Tests may use them.
6. **Small files.** One primary type/concern per file; aim for ≤ 200 lines.
   Never produce a 1000-line grab-bag — split it.
7. **Session hygiene.** At session start, run `./script/files-checksum.sh`
   and keep the output as a baseline; prefer it over repeated per-file
   reads/line counts for building a tree inventory. At session end, re-run it
   and diff against the baseline to report exactly which files changed.

## 3. Repository map

```
planner-client-rust/              ← single Cargo package (library only)
├── Cargo.toml                   [package] planner-client (lib)
├── Cargo.lock                   committed
├── rust-toolchain.toml          channel = "1.100.1"; rustfmt, clippy
├── .github/workflows/ci.yml     CI gates + rustdoc deploy
├── AGENTS.md  README.md  ARCHITECTURE.md
├── TASKS.md  CHANGELOG.md  CONTRIBUTING.md  deny.toml  .gitignore
├── LICENSE                      AGPL-3.0-or-later
├── docs/adr/                    one decision per numbered file
├── script/files-checksum.sh     integrity snapshot (session hygiene, §2/§7)
├── script/ci-local.sh           local CI mirror
├── script/coverage-check.sh     per-module coverage floors (ADR-0005)
└── src/
    ├── lib.rs                   crate root: crate docs + pub mod façades
    ├── model.rs                 façade: domain types re-exported
    ├── model/
    │   ├── task.rs              Task, TaskAttributes, TaskDraft, validation
    │   ├── task_patch.rs        TaskPatch
    │   ├── status.rs            TaskStatus, Substate, transition graph
    │   ├── id.rs                TaskId newtype
    │   ├── time.rs              RFC 3339 `Z` serde helpers (crate-private)
    │   ├── filter.rs            FilterField / FilterOp / Filter
    │   ├── search.rs            TextSearch (q) + caps (ADR-0008)
    │   ├── sort.rs              SortField / SortKey / SortSpec, legacy Sort
    │   └── query.rs             ListOptions, TaskPage, PageMeta
    ├── etag.rs                  ETag (`"v{n}"`) parse / from_version
    ├── error.rs                 Error, ErrorKind, Problem
    ├── transport.rs             Method, Request, Response, Transport trait
    ├── reqwest_transport.rs     ReqwestTransport — feature "reqwest"
    ├── wire.rs                  private JSON:API envelopes + conversions
    ├── client_builder.rs        ClientBuilder, secret redaction, URL checks
    └── client.rs                Client<T: Transport>
    └── tests/                   integration tests import the library
        ├── client.rs            fake Transport, wire-level assertions
        ├── query_filters.rs     filter/sort wire grammar + legacy regression
        └── live_server.rs       opt-in, `#[ignore]`d compatibility test
```

**Dependency rule (strictly one-way, at module level):** `client → {model,
wire, transport, etag, error}` · `wire → {model, error}` · `transport → std`
· `reqwest_transport → {transport, reqwest}` · `model → std, serde,
serde_json, chrono, uuid` · `error → std, thiserror, serde` · `etag → std`.
No HTTP types in `model`, no domain types in `transport`, no cycles. Within
one package this is a **review-enforced convention** (the compiler does not
check intra-crate module dependencies) — flag violations in PR review.

## 4. Toolchain

- Rust **1.100.1**, `edition = "2024"` (pinned in `rust-toolchain.toml`).
- Edition-2024 idioms expected: `let-else`, inline format strings, `async fn`
  in traits, explicit `unsafe` blocks (none currently used).
- Style: `rustfmt` defaults; `clippy --all-targets -- -D warnings`.

## 5. Commands

| Task | Command |
|---|---|
| Build | `cargo build` |
| All tests | `cargo test` (also `cargo test --no-default-features`) |
| One test / module | `cargo test model::status::` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Format | `cargo fmt` |
| Docs | `cargo doc --no-deps` |
| Integrity snapshot | `./script/files-checksum.sh` |
| Local CI mirror | `./script/ci-local.sh` |
| Coverage | `cargo llvm-cov --no-report --all-features && bash script/coverage-check.sh` |
| Live compatibility (opt-in) | `PLANNER_BASE_URL=… PLANNER_API_KEY=… cargo test --test live_server -- --ignored` |
| Dependency audit | `cargo audit && cargo deny check` (CLI tools, not deps) |
| Git diff (agent-safe) | `git --no-pager diff` |

**CI gates — ALL must pass before merge:** fmt check · clippy · tests (with
and without default features) · `cargo doc` build · dependency audit.

## 6. Architecture rules

- **Layout (settled)** ([ADR-0003](docs/adr/0003-crate-layout.md)): one
  package, module tree — `foo.rs` façade + `foo/` submodules (§3); no
  `mod.rs` files.
- **`model` is pure.** No I/O, no HTTP, no runtime, no config; it must not
  `use` `client`, `wire`, `transport`, or `reqwest_transport`. Validation,
  status tokens, and ID/time rules live here and must be unit-testable
  without I/O.
- **Transport is a trait** — `transport::Transport`:

  ```rust
  pub trait Transport: Send + Sync {
      fn send(&self, request: Request)
          -> impl Future<Output = Result<Response, TransportError>> + Send;
  }
  ```

  `Request` / `Response` are plain data (method, URL, headers, bytes).
  `reqwest_transport::ReqwestTransport` is the only bundled implementation;
  callers may supply their own via `Client::new`. No HTTP-client type appears
  in the public client API except behind the `reqwest` feature.
- **Errors:** `thiserror` enums; every HTTP error status maps to a typed
  `ErrorKind` with the problem-detail members preserved. Raw driver messages
  never replace a typed API error.
- **Time:** UTC everywhere; RFC 3339 with a `Z` suffix and lossless minimal
  fractional seconds on the wire (upstream decision §16#16).

## 7. Data model (binding)

Mirrors `planner-server/AGENTS.md` §7:

- `Task` fields: server-generated UUIDv7 `id`, `title` (1–200 chars,
  non-blank), `description` (≤ 20 000), `assignee`, `status`, `substate`,
  `reason`, `priority` (1–9, default 5), `due`, `estimated_duration`,
  `version`, `created_at`, `updated_at`, `completed_at`.
- `status` ∈ { `PENDING`, `NEEDS-ACTION`, `IN-PROCESS`, `COMPLETED`,
  `CANCELLED`, `FAILED`, `CHECKED`, `ACTED` }. Tokens parse
  case-insensitively and serialize canonically in uppercase. Only the edges
  in the upstream graph are legal; `ACTED` is terminal. The client mirrors
  the graph for local checks but the server remains authoritative (`409`).
- `substate` ∈ { `OK` (default), `ERROR`, `SUSPENDED` }; non-`OK` SHOULD carry
  a `reason` — the client rejects a patch that omits it.
- `version` increments on every stored mutation; `ETag` is `"v{version}"`.
  Writes send that value back in `If-Match`.

## 8. Standards (normative)

BCP 14 keywords (RFC 2119 / RFC 8174) apply. Human summary: README §Standards.

| Standard | Reference | Rule in this repo |
|---|---|---|
| JSON | RFC 8259 | all bodies; UTF-8; `serde_json` |
| HTTP | RFC 9110 / RFC 9112 | `ETag` / `If-Match` required on writes; `409` illegal transition; `429` + `Retry-After` |
| JSON:API | v1.1 | media type `application/vnd.api+json` on task payloads; `data` / `errors` envelopes; `page[number]` / `page[size]`; never send unknown fields |
| OpenAPI | 3.1 | upstream `planner.openapi.yaml` is the contract; no generated client code in v1 |
| Problem Details | RFC 9457 | error members inside JSON:API `errors`: `type`, `title`, `status` (**number**), `detail`, `instance` |
| Bearer | RFC 6749 / RFC 6750 | `Authorization: Bearer planner_…`; `401` on bad keys |
| TLS | RFC 8446 | reqwest adapter uses rustls; no plaintext by default |
| UUID | RFC 9562 | task IDs are server-generated v7 strings; the client parses, never invents them |
| Date/Time | RFC 3339 | UTC with `Z` suffix; lossless fractions |
| iCalendar `VTODO` | RFC 5545 / RFC 10051 | status and substate vocabulary (§7) |
| JSON Patch / Merge Patch | RFC 6902 / RFC 7386 | reference only — `PATCH` is the JSON:API envelope |
| Changelog / SemVer | ADR-0004 / 2.0.0 | dated `## Release [x.y.z]` sections; version = `Cargo.toml` |

## 9. API contract (rules)

Paths (full table: README §API):

- `GET /healthz`, `GET /readyz` — unauthenticated probes.
- `GET /api/v1/tasks` — list/filter/paginate; `read` scope.
- `POST /api/v1/tasks` — create → `201` + `Location` + `ETag`; `write` scope.
- `GET /api/v1/tasks/{id}` — fetch one + `ETag`; `read` scope.
- `PATCH /api/v1/tasks/{id}` — partial update, `If-Match` required; `write`.
- `DELETE /api/v1/tasks/{id}` — delete, `If-Match` required → `204`; `write`.
- `GET /api/v1/openapi.json` — OpenAPI document; `read` scope.

Client rules: send the vendor media type on every task request; omit unknown
query keys; keep `If-Match` off GET/POST; treat every 4xx/5xx as a typed
error with the problem members preserved; `Retry-After` is surfaced on `429`.

List queries follow upstream ADR-0021 ([ADR-0007](docs/adr/0007-generic-list-filters.md)):
`filter[field]=value`, `[in]`, `[gte]` / `[lt]`, `[none]=true`, and an ordered
comma-separated `sort` of up to three fields. Fields and operators are closed
whitelists; filters are ANDed; `status` / `assignee` and legacy `sort` tokens
remain aliases. `ListOptions::validate` rejects conflicts, repeated keys,
caps, inverted bounds and malformed values locally as `Error::Validation`.
Bracketed keys stay literal. Timestamps keep `:` (the 0.3 server did not
percent-decode); since 0.4 the server decodes `%HH` in all query values, so
`q` and `[contains]` terms are percent-encoded safely.

0.4 text search adds `filter[text-field][contains]=term` (case-insensitive
substring on `title`, `description`, `assignee`, `reason`,
`estimated_duration`) and `q=term1 term2` across the first four of those
(upstream ADR-0022 / [ADR-0008](docs/adr/0008-offline-text-search.md)).
Tokens are ANDed; relevance is `score DESC` by default and `sort=score` is
rejected locally without `q`. The client enforces the caps: 256 characters,
at most 10 tokens of at most 64 characters each.

## 10. Transport and security rules

Checklist for every new / changed request path:

- [ ] Bearer header sent only where the endpoint needs it; key never in a
      URL, `Debug` output, error text, or log line
- [ ] Request body serialized with the exact JSON:API envelope and strict
      fields; optional `None` fields omitted
- [ ] `Accept` and `Content-Type` set to `application/vnd.api+json`
- [ ] `If-Match` sent on PATCH/DELETE from a real `ETag`, never guessed
- [ ] Response status, media type and body shape checked before decoding
- [ ] TLS via rustls in the bundled adapter; a custom transport must document
      its own TLS posture
- [ ] Extra CA trust only through `ClientBuilder::ca_file` / `ca_pem`; never
      disable verification
- [ ] Transport failures classified (`TransportErrorKind`), and 5xx folded
      via `Error::is_upstream_unavailable` in the consumer's error mapper

## 11. Testing policy (TDD)

**Red → green → refactor, in one PR.**

| Layer | Location | What |
|---|---|---|
| unit | `#[cfg(test)]` in each module | tokens, transitions, ID/time/ETag round-trips, validation, error mapping, envelope serde |
| integration | `tests/client.rs` | fake `Transport`: request URLs, headers, bodies, ETag/`If-Match`, typed errors, redaction |
| live (opt-in) | `tests/live_server.rs` | `#[ignore]`d CRUD + ETag round-trip against a real planner-server 0.2.x |
| doctest | README / rustdoc examples | examples compile (`cargo test` runs them) |

- No default test needs a running server, network, or clock injection.
- Both feature configurations are tested: default and `--no-default-features`.
- Coverage floors (ADR-0005): model 80 · wire 80 · error 70 · etag 90 ·
  transport 60 · client 60 · client_builder 70 · reqwest_transport 20,
  measured with `cargo llvm-cov` in CI.
- Snapshot / property-test crates are optional; do not add speculatively.

## 12. Code style

- Rustdoc on every `pub` item; `//!` crate docs, module docs in façades; doc
  examples must compile.
- `thiserror` for error enums; no `Box<dyn Error>` across module boundaries.
- `let-else` over match-unwrap patterns; no bare `unwrap()` in library code.
- Directory modules use the modern layout: `foo.rs` façade + `foo/`
  submodules — **never `foo/mod.rs`**; one primary type per file.
- **Dependencies:** every addition needs a one-paragraph PR justification
  (what it replaces, maintenance status, size). Baseline: `serde`,
  `serde_json`, `thiserror`, `chrono`, `uuid`, optional `reqwest`
  (rustls only); dev `tokio` for async tests.
- **Edits:** apply all file changes through the editor tool; never write file
  contents via shell heredocs or `echo` / `printf` command strings.

## 13. Changelog

`CHANGELOG.md` records dated sections, newest first
([ADR-0004](docs/adr/0004-changelog-and-license.md)); versions follow
[SemVer](https://semver.org/) 2.0.0 and MUST match `version` in `Cargo.toml`.

- Every user-visible change is released in the **same PR**: add a
  `## Release [X.Y.Z] - YYYY-MM-DD` section headed by
  `### [X.Y.Z] YYYY-MM-DD - one line synthetic title`, bump `Cargo.toml`,
  create an annotated tag `vX.Y.Z`. No pre-release suffixes.
- Bullets keep one imperative fragment per line. Never rewrite or delete
  dated sections; corrections get a new section.
- Pre-1.0: new features → `0.(Y+1).0`, fixes → `0.Y.(Z+1)`; call out
  breaking changes in the PR description.
- Pure refactors / test-only / doc-internal changes need no entry — say
  "no changelog entry (reason)" in the PR.

## 14. Definition of Done (every PR)

- [ ] New / changed behavior covered by tests **written first**
- [ ] `cargo fmt --check` · `clippy -D warnings` · `test` (both feature sets) ·
      `cargo doc` — all green
- [ ] New `pub` items documented; `cargo doc` warning-free
- [ ] Contract change ⇒ `model/`, `wire/`, tests, README, AGENTS.md updated
- [ ] §10 security checklist applied to new / changed request paths
- [ ] `CHANGELOG.md` dated release section added — or the PR says why not
- [ ] `Cargo.lock` committed; dependency additions justified (§12)

## 15. Decision register

Process: discuss → **ADR** in `docs/adr/` (numbered, short) → update this
file and the README where user-visible → implement test-first.

| # | Decision | Default / outcome | Status |
|---|---|---|---|
| 1 | License | AGPL-3.0-or-later, matching the server | locked — ADR-0004 |
| 2 | HTTP adapter | `reqwest` 0.13 + rustls, behind default feature `reqwest`; public `Transport` seam | locked — ADR-0002 |
| 3 | Crate layout | one package, module tree, façades + submodules | locked — ADR-0003 |
| 4 | Changelog / SemVer | dated `## Release [x.y.z]` sections | locked — ADR-0004 |
| 5 | Sync client | out of scope for v1; implement `Transport` for a blocking stack if needed | deferred |
| 6 | Generated OpenAPI client | out of scope for v1; the hand-written model mirrors `planner.openapi.yaml` | deferred |
| 7 | Local validation | validate title / priority / reason before sending; server remains authoritative | locked |
| 8 | API version | `/api/v1` only; breaking upstream versions get a new client major version | locked |
| 9 | Coverage thresholds | model 80 / wire 80 / error 70 / etag 90 / transport 60 / client 60 / client_builder 70 / reqwest_transport 20 | locked — ADR-0005 |
| 10 | Live compatibility test | opt-in `#[ignore]`d integration test, never a default CI gate | locked — ADR-0005 |
| 11 | CA trust | `ClientBuilder::ca_file` / `ca_pem`; verification always on, no insecure option | locked — ADR-0006 |
| 12 | Transport classification | `TransportErrorKind` + `Error` predicates; `ErrorKind` unchanged | locked — ADR-0006 |
| 13 | Retry policy | caller-owned; library exposes `retry_after()` / `is_retryable()` only | locked — ADR-0006 |
| 14 | Generic list filters / sorting | typed closed whitelists, local validation, legacy aliases kept | locked — ADR-0007 |
| 15 | crates.io publication | deferred by maintainer decision; consume via path or pushed git tags | locked |
| 16 | Offline text search | `Filter::contains` + `TextSearch` for `q`, `SortField::Score`, local caps | locked — ADR-0008 |
