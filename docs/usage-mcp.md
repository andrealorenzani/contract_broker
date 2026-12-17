# Usage: the MCP endpoint

The broker offers a Model Context Protocol (MCP) endpoint, so that an assistant or a tool that speaks MCP can read the interaction map and the faults, and can mark a service as faulty. It gives the same operations as the REST API of the map and the faults ([API](usage-api.md)), with the same token rules.

## Connect

- **Address**: `https://<broker>:<port>/mcp`, for example `https://localhost:8443/mcp` with the [local stack](usage-local-stack.md). The endpoint is HTTPS only.
- **Transport**: MCP over Streamable HTTP. Each request is independent: the broker keeps no session.
- **Trust**: the client must trust the certificate authority of the broker (the `ca.crt` of the broker). For a client based on Node.js, set `NODE_EXTRA_CA_CERTS` to the path of that file before it starts.
- **Token**: reads need no token. A write needs a team token in the header `Authorization: Bearer <token>`. The token is read from the header only: it never appears in the arguments or in the results of a tool.
- **Origin**: a request that carries an `Origin` header is accepted only when that origin is the broker itself. Programs and command-line clients send no `Origin` and are accepted.

An example with Claude Code, which takes the address, the header and the trust of the authority:

```sh
NODE_EXTRA_CA_CERTS=/path/to/ca.crt \
claude mcp add --transport http contract-broker https://localhost:8443/mcp \
  --header "Authorization: Bearer <team token>"
```

Use the team token only for the writes; the reads work without the header.

## What it provides

| Tool | Kind | What it does | Token |
|---|---|---|---|
| `broker_map` | read | the services, their aliases, who calls whom, and the faulty services | none |
| `broker_faults` | read | the faulty services and the services notified because of them | none |
| `set_fault` | write | marks a service as faulty. Arguments: `service`; `description`, optional, at most 500 characters; `severity`, optional: `WARNING`, `HIGH` or `CRITICAL` (`HIGH` when left out) | a team token that covers the service |
| `declare_outage` | write | declares that a service is down: marks it as faulty and returns the affected services. Argument: `service` | a team token that covers the service |
| `clear_fault` | write | removes the faulty mark of a service. Argument: `service` | a team token that covers the service |

A team token covers the services of its team (see [Configuration](usage-configuration.md), teams and tokens). A call with no token, a wrong token, or a token of another team gets a refusal: the tool result is marked as an error and gives the same words as the REST API.

Every outage declaration and every change of the faulty state is kept in the audit history (see [Usage: Pages](usage-ui.md)).

## Examples of use

- Ask the assistant which services are faulty and which services they affect: `broker_faults`.
- Declare that a service is down before the deployment of a fix: `declare_outage` with the service name, the team token in the header.
- Clear the mark after the fix: `clear_fault` with the service name.

The MCP endpoint does not publish contracts and does not run checks: those are done by the Maven plugin and the other plugins ([Maven plugin](usage-plugin.md), [Flutter apps](../dart/contract_broker_flutter/README.md)).
