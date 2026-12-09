# Open problems

Found while delivering 1.1.0. The [roadmap](roadmap.md) holds the full list of future work.

## Host names are checked only on MCP by the HTTPS listener
The HTTPS listener accepts any `Host` name on the routes other than `/mcp`, while [REQ-093](business-hardening.md) reads as if every route checked it.
**To do:** the owner decides whether every route must check it, or the requirement is reworded.

## Two TLS crypto providers remain (REQ-179, postponed)
The Cassandra driver brings a second provider into the dependency tree.
**To do:** wait for a change in the driver.
