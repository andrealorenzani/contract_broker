# Open problems

Found while delivering 1.1.0. The [roadmap](roadmap.md) holds the full list of future work.

## The next release will fail its tests
The project page tests require the page to name the newest folder in `releases/`. A release creates that folder before the page is regenerated, so the tests run in between fail (`tests/project_page.rs`).
**To do:** fix before the next release.

## Host names are checked only on MCP by the HTTPS listener
The HTTPS listener accepts any `Host` name on the routes other than `/mcp`, while [REQ-093](business-hardening.md) reads as if every route checked it.
**To do:** the owner decides whether every route must check it, or the requirement is reworded.

## Two TLS crypto providers remain (REQ-179, postponed)
The Cassandra driver brings a second provider into the dependency tree.
**To do:** wait for a change in the driver.
