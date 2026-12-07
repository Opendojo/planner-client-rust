# ADR-0005: Per-module coverage targets

- Status: locked
- Date: 2026-12-07

## Context

The client has two very different kinds of code: a pure, heavily unit-tested
model and wire layer, and a thin `reqwest` adapter whose successful network
path is intentionally not exercised in CI. One global coverage percentage
would either hide gaps in the model or demand a live server for the adapter.

## Decision

Measure coverage with `cargo llvm-cov` in CI (all features) and enforce
per-module floors with `script/coverage-check.sh`:

| Module | Minimum |
|---|---|
| `model` | 80% |
| `wire` | 80% |
| `error` | 70% |
| `etag` | 90% |
| `transport` | 60% |
| `client` | 60% |
| `client_builder` | 70% |
| `reqwest_transport` | 20% |

The opt-in live-server test (`tests/live_server.rs`) covers the adapter's
real network path when a maintainer supplies `PLANNER_BASE_URL` and
`PLANNER_API_KEY`; it is `#[ignore]`d in normal runs.

## Consequences

- A drop in model or wire coverage fails CI, which protects the contract
  fidelity rule (AGENTS.md §2).
- The adapter floor is deliberately low because it is exercised by the
  opt-in test and by type checking, not by the offline suite.
- Thresholds may be raised in a PR that also raises the corresponding tests.
