# ADR-0008: Offline text search support

- Status: locked
- Date: 2026-12-09

## Context

`planner-server` 0.4.0 (upstream ADR-0022) added two search levels without a
DuckDB extension or network: case-insensitive `[contains]` on five text
columns and a `q` token search across title/description/assignee/reason with
relevance ordering via `sort=score`. Our 0.3 client had no text search.

## Decision

Mirror the closed whitelist in `FilterField::text()` and add
`FilterOp::Contains` / `Filter::contains`. Add a `TextSearch` newtype for `q`
that validates the upstream caps (256 query chars, 10 tokens, 64 chars per
token) before any request. `ListOptions::search` emits `q=` with percent-
encoded values — the 0.4 server percent-decodes query values before tokenizing.

Add `SortField::Score`. Reject `sort=score` locally when there is no search;
when a search exists and the caller supplies an explicit sort, emit it
unchanged — the server appends its own `score DESC` tie-break.

## Consequences

- Search is substring-based, not linguistic: no stemming, phrases, accents or
  wildcards; `%` and other reserved characters are safely encoded and decoded.
- Adding a searchable column requires a deliberate change here and upstream;
  it is never automatic.
- Version bumped to 0.4.0 to match the server feature release; the MCP crate
  moves its dependency requirement to `0.4` in the same change.
