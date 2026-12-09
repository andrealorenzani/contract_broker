# Business: API versions and re-submission (1.0.1)

Teams publish their service on every build, and some services expose several versions of the same API at once (for example `/v1/orders` and `/v2/orders`). The broker reads the API version of each endpoint from its path, and it handles a repeated publication of the same version in a clear way.

## Users

- **Writers** (the build of each team): they publish the same version again and again.
- **Readers and consumers' teams**: they see on the API page and the map which API version an endpoint belongs to.

## Requirements

- REQ-157 (implemented): The API version of each endpoint and of each outgoing call is inferred from its path: the first path segment that is `v` followed by digits (for example `/v2/orders` or `/api/v1/orders`). A path without such a segment is unversioned. Nobody declares the API version by hand. It is a label inside the service version: one publication of a service version carries all its API versions, and a new publication replaces them all (REQ-008). The API version is part of the endpoint definition (REQ-011) and of the client definition (REQ-013).
- REQ-158 (implemented): The API page (REQ-077) and the map show the API version of each endpoint. The API version has its own `apiVersion` filter; the version filter of REQ-077 is unchanged. `apiVersion` is absent when a path is unversioned.
- REQ-159 (implemented): A team can publish the same service version any number of times. A publication with a changed definition replaces the stored definition of that version (REQ-008); the change is recorded in the audit history only, as "version changed". A publication with the same definition changes nothing and is not written to the history.
- REQ-160 (implemented): The deployments and verification results of a version that was published again are kept. The next verification run compares the new definition (REQ-020 and REQ-022).

## Decisions

- Path rule (MINOR): only the first matching segment counts; dotted numbers such as `v1.2` are not read; the path of a call is compared as before (REQ-025), so a removed path stays breaking whatever its API version.
- Re-submission (user, Q8): the same version can be published any number of times. The changed definition replaces the old one (REQ-008, last publish wins), keeps the time of each publish, and is written to the audit history as a change.
- API version is a label inside one service version (user, Q9).
- Verification and deployments are kept after a changed publication, so that the next run shows what changed (MINOR).
- This resolves the 0.9.0 roadmap item "republished version with a changed definition": it is allowed, and it is recorded.

## Out of scope (1.0.1)

- API versions in headers, media types or query strings.
- A version declared by hand, and version ranges.

## Known limitations (expected)

- An endpoint whose path is built at runtime has no API version it can be checked against; it is reported as unresolved (REQ-028).
