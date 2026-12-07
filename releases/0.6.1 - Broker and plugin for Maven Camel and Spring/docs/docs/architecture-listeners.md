# Architecture: listeners (0.6.1: HTTPS everywhere, plain HTTP only on 127.0.0.1)

Business rules: [broker, REQ-043 to REQ-045 and REQ-147](business-broker.md), [usage, REQ-123](business-usage.md), [plugin, REQ-015](business-plugin.md). The 0.4.0 model (a plain main listener on any address, a plain token listener on any address, the peer rule and the route allow-list) is replaced at 0.6.1 by the rules below (ADR-169 to ADR-171); the 0.1.0 rule (ADR-060) is replaced too.

## Listeners

- **Main listener** (`CONTRACTBROKER_LISTEN`, default `127.0.0.1:8080`): HTTPS, TLS 1.3 only, on any address the operator sets. Every route is served over it: pages, sign-in, the REST API, MCP, token calls, reads and health (ADR-170). It needs a certificate and its key (see [transport](architecture-transport.md) and [certificate](architecture-certificate.md)).
- **Loopback plain listener** (optional, `CONTRACTBROKER_HTTP_LISTEN` or `--http-listen`, off unless set): plain HTTP, and its address must be `127.0.0.1` with a port (ADR-169, ADR-176). It serves every route to the connections of this machine; it is for local tools and the browser test (REQ-123).
- **Launcher** (no command, ADR-082): HTTPS on loopback with the settings pair or its own local certificate; unchanged in 0.6.1.
- **Container**: the main listener only, `0.0.0.0:8443`, with the mounted certificate; no loopback plain listener (ADR-179).

## Peer rule for the loopback plain listener (ADR-171)

- A connection to the loopback plain listener from a peer that is not on this machine is closed at once, with no HTTP response (REQ-044). Such a peer can only come through a port forward or a proxy.
- A connection from this machine gets every route, subject to the Host check of ADR-071: `Host` must be the listen address, `localhost:<port>` or `[::1]:<port>`.
- The 0.4.0 allow-list of routes and the removal of the `Cookie` header for other machines (ADR-118) are removed: no plain connection from another machine exists to classify.
- Passwords, session cookies and team tokens therefore never cross plain HTTP from another machine (REQ-045), by construction and not by a route list.
- HSTS is sent on HTTPS responses of the main listener only.

## Start-up checks (ADR-172)

- Main listener without the pair of certificate and key (settings, environment, flags, or the default pair of the settings folder): stop before the database is contacted; the message names the missing files and the command `contract_broker certificate` (REQ-147). A half pair stops as before.
- `CONTRACTBROKER_HTTP_LISTEN` (or its flag, or the settings value): any address other than `127.0.0.1:<port>` stops the start, with a message that plain HTTP is accepted only on `127.0.0.1` (REQ-044, REQ-147). `0.0.0.0`, a LAN address, `::1`, `localhost` and `127.0.0.2` are refused.
- A plain address left in the settings file by 0.4.0 to 0.6.0 that is not `127.0.0.1` stops the start and says to remove it; no silent fallback (REQ-147).
- The memory engine stays refused on any main listener address that is not loopback (ADR-091).

## Decisions

- **ADR-169 Plain HTTP only on 127.0.0.1, opt-in** (REQ-044, REQ-123, REQ-145; user answer option B, 0.6.1). Alternatives: plain HTTP for other machines with a warning (refused by the user's rule); no plain HTTP at all (refused: local tools and the browser test would need a certificate for every call).
- **ADR-170 HTTPS main listener everywhere; no start without a certificate** (REQ-043, REQ-147; user decision "encrypt everything", 0.6.1). Alternatives: plain HTTP without a certificate (refused, it is the 0.4.0 behaviour the rule removes); a reverse proxy in front (refused: REQ-044 has no proxy mode).
- **ADR-171 Peer rule by connection, no route list** (replaces ADR-101 and ADR-118). Alternative: keep the route allow-list for other machines (it would classify routes that no connection can reach).
- **ADR-176 The loopback plain listener is off unless set, with no default port** (TECHNICAL; the business note left the default port to the architect). Alternative: a default port such as 8081 (a second listener that starts unasked).

## Limits

- `localhost` may resolve to `::1` on some systems, while the plain listener is `127.0.0.1` only; use `127.0.0.1` for plain HTTP.
- Two listeners are two origins for the browser: the splash is shown once per origin (see [splash](architecture-splash.md)).
