# Architecture: outages and severity (0.3.0)

A service that goes down declares it to the broker. The broker marks it faulty and answers which other services may be affected, with the severity of each effect. Business rules: [outages and severity](business-map.md) (REQ-065 to REQ-067) and [plugin severity](business-plugin.md) (REQ-068).

## Declaring an outage

- `POST /api/v1/services/{service}/outage` with `Authorization: Bearer <team token>`. The token's team must cover the service (REQ-058). The body is empty or `{}`; any other body is not read beyond the 4 KiB limit.
- The answer is computed from the map before the fault is written, then the fault is set (set by the team) and the outage is written to the history ([history](architecture-history.md)).
- `200 OK` with the JSON below. An unknown service gives 404; a token out of scope gives 403; without a database 503.
- Reading: the faulty mark stays until someone clears it with `DELETE /api/v1/services/{service}/fault` (as in 0.2.0).
- A component can declare only its own outage. A consumer that sees a provider down cannot report it with its own token; the provider's own team declares it. A writer or administrator can set the mark on the map page too, but the page gives no answer.
- Only the REST API declares outages in 0.3.0; the MCP endpoint is not extended.

## The answer

```json
{"affectedComponents": [
  {"name": "BookingEngine", "severity": "CRITICAL",
   "affectedFunctionality": [
     {"type": "consumer", "endpoint": "GET /rooms/{id}"},
     {"type": "consumer", "endpoint": "POST /bookings"}]},
  {"name": "PaymentGateway", "severity": "WARNING",
   "affectedFunctionality": [
     {"type": "producer", "endpoint": "POST /charges"}]}
]}
```

- `name`: the service name (never the alias). Entries are sorted by name.
- Each component appears once.
- `type` is `consumer` when the component calls the down service (its calls to it are listed as `endpoint`); `producer` when the down service calls the component (the calls it makes to it are listed).
- `endpoint` is the method and the path template of the call, as the client definition has them.
- A component that both calls and is called by the down service has both kinds of entries, and one severity: the higher of the two.
- No effect: `{"affectedComponents": []}`.

## Severity

- `WARNING`, `HIGH` (default), `CRITICAL`, in that order. Set on each provider in the plugin with `@ContractProvider(value, severity = ...)`: it is the severity of the calls from that project to that provider when the provider is unavailable.
- Only the calling side sets the severity (the caller's calls). For a caller with several calls to the down service, the severity is the highest one: `CRITICAL` if any call says so, `WARNING` only if all say so, otherwise `HIGH`.
- A service that the down service calls always gets `WARNING`.
- Calls published before 0.3.0 have no severity and count as `HIGH`. The broker rebuilds the call rows of those versions once at start-up from the stored client definitions.
- Client definitions: each call in `calls[]` may carry `"severity": "WARNING" | "HIGH" | "CRITICAL"`; a missing value is `HIGH`; any other value is refused (422). `schemaVersion` stays 1; the field is additive.

## Which calls count

- The map of 0.2.0 is used: the latest version with client definitions of each service, provider matched by name or alias, self-calls ignored, unknown providers ignored ([map](architecture-map.md)).
- The notifications of the map (red and yellow, REQ-057) are unchanged; the outage answer is an additional, detailed view.

## Limits

- The broker does not detect outages by itself; the answer is only as good as the declarations and the published client definitions.
- A faulty mark is a signal only: it does not fail a build, change a verification result or block a deployment.
- Effects are based on the calls published by the teams; calls that a team did not publish are not known.

## Decisions

- New route for the declaration; the existing `PUT` and `DELETE` fault routes keep their 204 answers (ADR-096).
- Severity read on the caller side (the user's answer to the business question); additive client field (ADR-095).
- History of every declaration (ADR-097).
