# Architecture: paging of lists (1.2.0)

Business rules: [broker](business-broker.md) (REQ-191, the REST lists), [interface](business-ui.md) (REQ-192, the user and team lists). Decisions ADR-226 and ADR-227 in the private notes.

## REST lists (REQ-191)

- Routes: `GET /api/v1/services`, `GET /api/v1/services/{service}/versions`, `GET /api/v1/services/{service}/deployments`, `GET /api/v1/services/{service}/verifications`. They keep their open read (no token, REQ-006).
- Parameters: `page` (from 1) and `size` (1 to 500).
  - Neither given: the full list, as before. Existing clients do not change.
  - `size` alone: page 1 of that size. `page` alone: page of 100 rows.
  - A page past the end: `[]`.
  - A value that is not a whole number, or zero or negative: 422 with the usual error body. A `size` above 500 is cut to 500, as the history reads are.
- Answer: the body is the same JSON array as before, in the same order. A paged answer carries the header `X-Total-Count` with the number of rows of the whole list.
- Store: only the runs are paged in the store (`Store::runs_page`, ADR-224): SQL engines use `LIMIT`/`OFFSET` with bound parameters and a `COUNT`; key-value engines slice the rows they read. The other three lists are read whole by the store and sliced in the API (as built, ADR-226); their total is the length read.
- Not paged: the endpoint and client documents of one version (one document, not a list), `GET /api/v1/teams`, the endpoint listing of the API page (capped at 1000 rows, [UI](architecture-ui.md)), and the history reads, which keep their cursor (`before`, [history](architecture-history.md)).

## Lists of the configuration page (REQ-192)

- `GET /api/v1/admin/users` and `GET /api/v1/admin/teams` (session, administrator, as today) take `page`; the size is fixed at 100 for these routes; the same `X-Total-Count` header.
- `static/config.js` reads `?page=` from the address of `/config/users` and `/config/teams`, asks for that page, and shows the number of entries, the total, and previous and next links (`?page=N-1`, `?page=N+1`) when they exist.
- The lists are sorted by name, as they are today.

## Limits and NFR (1.2.0, assumptions)

- A page of 100 runs out of 10,000 answers in under 300 ms on PostgreSQL (to measure with `tests/measure.rs`). The other lists read every row on each request (as built): their cost grows with the list (a risk; to measure with 10,000 rows).
- `COUNT` runs once per request on the runs page; the other lists state the length they read.
- Tests: 250 items unpaged give 250; page 3 with size 100 gives 50; page 4 gives none; each paged answer states 250. 101 users give two pages, the second with one user; the same for teams.

## Security

- Paging values are parsed as integers; the runs page binds them as parameters; no SQL text is built from them.
- The admin routes keep their session and rights checks; the paged answers expose nothing beyond the unpaged ones.
