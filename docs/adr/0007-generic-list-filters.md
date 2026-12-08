# ADR-0007: Typed generic list filters and sorting

- Status: locked
- Date: 2026-12-08

## Context

`planner-server` 0.3.0 (upstream ADR-0021) replaced the single-purpose list
query with a closed JSON:API-style grammar: `filter[field]=value`,
`filter[field][in]=a,b`, `[gte]` / `[lt]` ranges, `[none]` null presence, and
comma-separated multi-key `sort`. Our 0.2 client only exposed an exact status
filter, an exact assignee filter and two legacy sort tokens.

## Decision

Mirror the upstream closed vocabularies in pure model types: `FilterField`
(13 columns), `FilterOp` (`Eq`, `In`, `Gte`, `Lt`, `Range`, `None`), and
`SortField` (11 columns) with `SortKey` / `SortSpec` capped at three keys.
Keep `ListOptions::status` / `assignee` and the `Sort` enum as compatibility
aliases, matching the server's own aliases.

Validate locally in `ListOptions::validate()` using the server's rules
(conflicting aliases, repeated keys, 20-filter and 3-key caps, operator
capabilities, inverted bounds, unknown tokens, `Z`-suffixed timestamps) and
return `Error::Validation` before any request. Encode bracketed keys literally
and preserve `:` in timestamps because the server parses `RawQuery` without
percent-decoding.

## Consequences

- Legacy 0.2 query strings remain byte-identical; a regression test pins them.
- Callers get typed, discoverable constructors for the common cases while
  text search (`contains`) remains out of scope, as upstream decided.
- Adding a filterable/sortable column requires matching changes in this crate,
  upstream ADR-0021 and the wire-contract tests; it is never automatic.
- Version bumped to 0.3.0 to match the server's feature release.
