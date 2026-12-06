# Architecture: listeners and plain HTTP for token calls (0.4.0)

Business rules: [access](business-access.md) (REQ-043 to REQ-045), [start](business-start.md) (REQ-051), [plugin](business-plugin.md) (REQ-015). The 0.1.0 rule "plain HTTP only on loopback" (ADR-060) is superseded by ADR-100 and ADR-101. Transport details of 0.1.0 remain in [transport](architecture-transport.md).

## Listeners

- **Main listener** (`server.listen`, env `CONTRACTBROKER_LISTEN`):
  - with a certificate and key: HTTPS, TLS 1.3 only, every route (pages, sign-in, API, MCP);
  - without them: plain HTTP on the configured address, which may be any address (ADR-100; user answer Q2, REFINE 1: without a certificate the plain main listener serves any address, and the peer rule below decides the routes). Plain connections are subject to the peer rule below.
- **Token listener** (optional, `server.http_listen`, env `CONTRACTBROKER_HTTP_LISTEN`, ADR-100): plain HTTP on its own address, used next to the HTTPS main listener so that token calls work over HTTP too. Off by default.
- The launcher (no command, ADR-082) is unchanged: HTTPS on loopback only, no plain listener.
- The container keeps requiring the mounted certificate and key; the token listener is off unless set (ADR-054, ADR-061).

## Peer rule for plain connections (ADR-101)

The decision is made per connection, from the peer address (not from a header):

- a plain connection from a **loopback** peer gets every route (sign-in and pages included, REQ-044);
- a plain connection from **any other peer** gets only an allow-list (0.4.0 departure, ADR-118): token writes under `/api/v1/services/**` and the registration route, reads under `/api/v1/**` except the session, account, administration and set-up routes (`/api/v1/setup/*`), and `/mcp`. The `Cookie` header is removed before routing, so no session can be used on such a connection. Reads are open as before (REQ-006); writes need the team token (REQ-004). Any other route answers `403 https_required`.
- Session cookies and passwords therefore never cross plain HTTP from a non-loopback peer (REQ-045). The session cookie stays `Secure` always (ADR-062).
- The Host check (ADR-071, against DNS rebinding) applies to loopback peers on a plain listener; token calls carry no cookie and are not checked for Host.
- HSTS is sent on HTTPS responses only.

## Start-up checks

- A plain listener that accepts non-loopback peers writes one warning line: `plain HTTP on <address>: team tokens travel without encryption`.
- A certificate with a missing key, or the reverse, still stops the start (ADR-061).
- The plugin warns about `http://` to a non-loopback broker in the build log (REQ-015).

## Decisions

- ADR-100 Two listeners and plain token calls (REQ-043, REQ-044, REQ-045; 0.4.0 user decision: "publishing security is only the token; calls accepted over http and https"). Alternative: one plain listener for everything (refused: passwords on the network); HTTPS only for every call (refused by the user).
- ADR-101 Peer rule (REQ-044, REQ-045): decided per connection by peer address; loopback peers keep the full interface. It applies to the plain main listener of a broker without a certificate too (user answer Q2). Alternative: a per-request header or path check (a client sets the header; refused).
- The plugin no longer refuses plain HTTP; the property `contractbroker.allowInsecureHttp` is ignored (ADR-112).
- ADR-118 Allow-list for remote plain connections (REQ-044, REQ-045; amends the form of ADR-101 as built): the routes are one allow-list in `transport`; a test classifies every route of the router as allowed or denied, so a new route is denied until it is listed. Alternative: keep the deny-list (a new route would be open by default, refused).
