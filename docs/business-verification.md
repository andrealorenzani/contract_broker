# Business: verification

At test time the plugin checks both directions of every contract that involves the project. The check is static: it compares the definitions published in the broker. No application is started and no traffic is replayed.

## Requirements

- REQ-018 (implemented): A call to a provider that has no definition in the broker fails the build, unless the `@ContractProvider` annotation or the POM declares that provider external.
- REQ-019 (implemented): For an external provider declared with a file in the consuming service's POM (`externalSwaggers`), the plugin reads that Swagger or OpenAPI file directly on every build and validates the calls to that provider against it. The POM file wins over a file attached at the broker for that service and version (REQ-009). A declared file that cannot be read or used counts as a broken contract, under the same strictness setting as REQ-024. For a provider without a POM file, the plugin uses the file attached at the broker for that service and version. Without any file, an external provider is not validated.
- REQ-020 (implemented): The plugin downloads from the broker the client definitions of the consumers that target this service, and validates them against the endpoint definition generated for this build: path, method, parameters, headers, request body, and the response fields and types the consumer reads.
- REQ-021 (implemented): The plugin downloads the endpoint definitions of the services it calls, and validates its own client calls against them with the same depth as REQ-020.
- REQ-022 (implemented): For a counterpart service the check uses the version deployed to the configured environment. When no version is recorded for that environment, it uses the latest published version.
- REQ-023 (implemented): When the broker cannot be reached, the build fails. This is configurable (REQ-024).
- REQ-024 (implemented): Each check can be set to `fail` (default), `warn` or `ignore`: broken contract, unannotated call, unresolved call, undeclared provider, unreachable broker.
- REQ-025 (implemented): A change is breaking when a consumer can no longer work with the provider. Breaking: removing or renaming a path, method, parameter or header that a consumer uses; adding a required parameter or header; changing the type of a parameter, or of a request or response field the consumer reads; removing a response field the consumer reads. Not breaking: adding optional parameters, headers or response fields, and adding endpoints.
- REQ-026 (implemented): Each verification run (service, version, environment, each finding, pass or fail) is sent to the broker and shown on its web page (REQ-007).
- REQ-027 (implemented): Verification is static: the plugin never starts the application and never replays traffic.
- REQ-028 (implemented): A call whose target or parameters cannot be determined statically (computed URL, reflection, values known only at runtime) is reported as unresolved. The default mode is `fail` (REQ-024).

## Principles

- Strict by default: a build that breaks a contract, or that cannot be verified, does not pass unless a team lowers a mode on purpose.
- Findings name the call, the consumer, the provider and the version used, so that the team knows what to change and who to tell.

## Known limitations (expected)

- Only what is visible in code and configuration is checked (see REQ-028 for the rest).
- Environment-based checks depend on deployments being recorded (REQ-003); without them the latest published version is used, which may differ from production.
