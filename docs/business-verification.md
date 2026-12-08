# Business: verification

At test time the plugin checks both directions of every contract that involves the project. The check is static: it compares the definitions published in the broker. No application is started and no traffic is replayed.

## Requirements

- REQ-018 (implemented): A call to a provider that has no definition in the broker fails the build, unless the `@ContractProvider` annotation or the POM declares that provider external. Superseded by REQ-188: a provider that nobody declares is treated as external and does not fail the build.
- REQ-019 (implemented): For an external provider declared with a file in the consuming service's POM (`externalSwaggers`), the plugin reads that Swagger or OpenAPI file directly on every build and validates the calls to that provider against it. The POM file wins over a file attached at the broker for that service and version (REQ-009). A declared file that cannot be read or used counts as a broken contract, under the same strictness setting as REQ-024. For a provider without a POM file, the plugin uses the file attached at the broker for that service and version. Without any file, an external provider is not validated.
- REQ-020 (implemented): The plugin downloads from the broker the client definitions of the consumers that target this service, and validates them against the endpoint definition generated for this build: path, method, parameters, headers, request body, and the response fields and types the consumer reads.
- REQ-021 (implemented): The plugin downloads the endpoint definitions of the services it calls, and validates its own client calls against them with the same depth as REQ-020.
- REQ-022 (implemented): For a counterpart service the check uses the version deployed to the configured environment. When no version is recorded for that environment, it uses the latest published version.
- REQ-023 (implemented): When the broker cannot be reached, the build fails. This is configurable (REQ-024).
- REQ-024 (implemented): Each check can be set to `fail` (default), `warn` or `ignore`: broken contract, unannotated call, unresolved call, unreachable broker. The undeclared-provider check is superseded by REQ-188.
- REQ-025 (implemented): A change is breaking when a consumer can no longer work with the provider. Breaking: removing or renaming a path, method, parameter or header that a consumer uses; adding a required parameter or header; changing the type of a parameter, or of a request or response field the consumer reads; removing a response field the consumer reads. Not breaking: adding optional parameters, headers or response fields, and adding endpoints.
- REQ-026 (implemented): Each verification run (service, version, environment, each finding, pass or fail) is sent to the broker and shown on its web page (REQ-007).
- REQ-027 (implemented): Verification is static: the plugin never starts the application and never replays traffic.
- REQ-028 (implemented): A call whose target or parameters cannot be determined statically (computed URL, reflection, values known only at runtime) is reported as unresolved. The default mode is `fail` (REQ-024).
- REQ-188 (implemented): A team does not have to declare each external provider. A provider with no definition in the broker and no declaration is treated as external: the build does not fail for it, and the build output lists each such provider (this replaces the undeclared-provider failure of REQ-018 and the undeclared-provider check of REQ-024). In the build configuration the team can give one or many Swagger or OpenAPI files, or select a folder of such files; a file given for a provider is validated as REQ-019, and a provider without a file is not validated. Accepted when a build that calls a provider nobody declared passes and lists it in its output, a build with three files given validates the calls to those three providers, a folder import validates every definition in the folder, and a provider without a file is not validated.
- REQ-189 (implemented): Retention of verification runs. An administrator switches retention on, on the configuration page; it is off after the upgrade and by default, and while it is off nothing is deleted. Two limits are set there, pre-filled with 6 months and 200 runs: the broker deletes a verification run older than the months set, and a run that has 200 newer runs of the same consumer and service. There is no exception for the latest run: when the latest run of a consumer against a service is older than the months, it is deleted too, so that consumer has no result until its next run and drops out of the test badge (REQ-182). A failed run (a broken contract) older than the audit months of REQ-190 is deleted too. Accepted when, with retention on, a run older than the months is gone, a run with 200 newer runs of its pair is gone, the newest 200 remain, a latest run older than the months is gone too, a failed run older than the audit months is gone too, and with retention off nothing is deleted.

## Principles

- Strict by default: a build that breaks a contract, or that cannot be verified, does not pass unless a team lowers a mode on purpose.
- Findings name the call, the consumer, the provider and the version used, so that the team knows what to change and who to tell.

## Known limitations (expected)

- Only what is visible in code and configuration is checked (see REQ-028 for the rest).
- Environment-based checks depend on deployments being recorded (REQ-003); without them the latest published version is used, which may differ from production.
- A misspelled provider name is not caught: an undeclared provider is external (REQ-188, accepted by the owner).
- With retention on (REQ-189, REQ-190), past verification runs and broken-contract evidence are deleted; a consumer whose runs all age out has no test result until its next run.
