# Contributing to planner-client-rust

Thanks for helping! This repository publishes the `planner-client` Rust
library for the `planner-server` v1 API. Bug reports, docs, tests, code and
reviews are all welcome.

## Table of contents

- [Ways to contribute](#ways-to-contribute)
- [Key resources](#key-resources)
- [Getting set up](#getting-set-up)
- [How we work: test-driven development](#how-we-work-test-driven-development)
- [Code style](#code-style)
- [Making and submitting a pull request](#making-and-submitting-a-pull-request)
- [License and conduct](#license-and-conduct)

## Ways to contribute

1. **Report bugs and ask questions** — open an
   [issue](https://github.com/Opendojo/planner-client-rust/issues). Include
   what you expected, what happened, and the smallest reproduction. If the
   problem is in the server contract, say so and link the upstream issue.
2. **Improve documentation** — README, AGENTS.md, ADRs and rustdoc are fair
   game; doc fixes need no feature-branch ceremony.
3. **Write code** — pick an open issue, or propose your own in an issue first.
   Code changes follow the TDD process below.
4. **Review** — reading a PR and asking questions is a real contribution.

## Key resources

| Resource | What it is |
|---|---|
| [README.md](README.md) | what the crate is and how to use it |
| [AGENTS.md](AGENTS.md) | **the binding rules** — read before coding |
| [TASKS.md](TASKS.md) | implementation status, the single source of truth |
| [ARCHITECTURE.md](ARCHITECTURE.md) | descriptive layer and request diagrams |
| [docs/adr/](docs/adr/) | architecture decision records, written before code |
| upstream | `../planner-server/openapi/planner.openapi.yaml` — the wire contract |

## Getting set up

Prerequisites: [rustup](https://rustup.rs) only. The toolchain is pinned to
Rust **1.100.1** in `rust-toolchain.toml`; rustup picks it up on the first
`cargo` command. Tests use a fake transport — no server, network, or API key
is needed.

```sh
git clone https://github.com/Opendojo/planner-client-rust
cd planner-client-rust
cargo test                          # default features
cargo test --no-default-features    # transport-agnostic core
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo doc --no-deps
./script/files-checksum.sh          # integrity snapshot (AGENTS.md §7)
./script/ci-local.sh --cargo-only   # local mirror of the Cargo gates
```

## How we work: test-driven development

**Red → green → refactor, in one PR** (AGENTS.md §2 and §11). For every new
behavior or bug fix: write the failing test first, then the minimal code that
passes, then refactor. A PR without the tests pinning the behavior is not
mergeable.

Where tests live:

- **unit** — `#[cfg(test)]` inside each module (tokens, transitions, ID / time
  / ETag round-trips, validation, envelope serde, error mapping)
- **integration** — `tests/client.rs`, a fake `Transport` asserting URLs,
  headers, bodies, ETag/`If-Match`, typed errors and secret redaction
- **doctests** — examples in rustdoc and the README must compile

Both feature configurations (`default` and `--no-default-features`) must
stay green. No test may require a live planner-server.

## Code style

- `rustfmt` defaults; `clippy --all-targets -- -D warnings` — no warnings.
- **No `unwrap()` / `expect()` / `panic!` in library code** — return `Result`
  with a `thiserror` error enum. Tests may use them.
- **Small files**: one primary type per file, aiming ≤ 200 lines.
- **Rustdoc on every `pub` item**; `cargo doc` must build warning-free.
- **Dependencies are one-way** (`client → {model, wire, transport, etag,
  error}`, `model` pure, `transport` std-only, reqwest only in its adapter).
- **Every dependency addition needs a one-paragraph PR justification** (what
  it replaces, maintenance status, size) — AGENTS.md §12.

## Making and submitting a pull request

Branch off `main`, keep the PR single-purpose (one behavior, one contract
change, one fix), and make sure:

- [ ] new/changed behavior is covered by tests **written first**
- [ ] `cargo fmt --check`, `clippy -D warnings`, `cargo test` (both feature
      sets), and `cargo doc` pass locally
- [ ] the PR description says **what** changed, **why**, which issue it
      closes, and which tests pin it
- [ ] `CHANGELOG.md` has a dated `## Release [x.y.z] - YYYY-MM-DD` section
      and `Cargo.toml` matches — or the PR says "no changelog entry (reason)"
- [ ] if the upstream wire contract changed: `model/`, `wire/`, tests, README
      and AGENTS.md are updated in the same PR
- [ ] if a request path changed: the AGENTS.md §10 security checklist is
      applied (Bearer redaction, strict envelopes, media types, `If-Match`)

Every CI gate must be green before merge. Behavior changes without their
first-written tests, or contract changes without docs, are returned with the
reason — that is the project's quality invariant.

## License and conduct

Licensed under **GNU AGPL v3 (or later)** — see [LICENSE](LICENSE) and
ADR-0004, matching planner-server. By contributing you agree to the same
terms; no separate CLA is required.

Be kind: critique the code, not the contributor. Keep disagreements in the
PR/issue thread. The maintainer is **S. Barbieri** (see the repository
commits); the best way to reach them is to open an issue.
