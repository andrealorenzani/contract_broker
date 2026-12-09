# Architecture: external APIs in bulk (1.2.0)

Business rules: [verification](business-verification.md) (REQ-188: undeclared providers are external; one, many or a folder of definition files in the build), [API page](business-map.md) (REQ-193: the `Add external API` button). Decisions ADR-232, ADR-233, ADR-235 to ADR-237 in the private notes. The owner's answers to Q1, Q3 and the Q2 amendment of the 1.2.0 build are built as described below.

## Build side: undeclared providers and folders (REQ-188)

- The verify goal (`contract-runner`, shared by the Maven plugin and the Gradle plugin) classifies each called provider in this order:
  1. a file declared in `externalSwaggers` (provider to file): read, converted and validated, and it wins over the broker (REQ-009, REQ-019, ADR-034);
  2. a definition in the broker (`GET .../endpoints/resolve`): validated as before;
  3. the stored external file of this service and version (REQ-019, as before): validated the same way;
  4. a file in the folder `externalSwaggerDirectory`, named after the provider: validated the same way;
  5. none of these: listed in the build log as external; not validated; no finding; the build does not fail (ADR-232).
- A file in `externalSwaggers` wins over the folder for the same provider. The folder applies only to providers with no broker definition (step 2), so a broker definition is never replaced by a folder file (ADR-232).
- The folder is relative to the project base directory. An absolute path, a `..` element, or a link that leaves the directory fails the goal. Only regular files of at most 10 MiB with the extensions `.json`, `.yaml` and `.yml` are read; the file name without extension must be a valid provider name, otherwise the file is named in the log and skipped with a warning.
- The mode of the undeclared-provider check (REQ-024) is retired: a value in the configuration logs a warning and is ignored (the same rule as `allowInsecureHttp`, ADR-175).
- Output: the build log names each external provider once, with the reason (no definition, no file).

## Browser side: `Add external API` (REQ-193)

- A button in the API menu, shown to every writer (any team) and to administrators (Q2, amended at the 1.2.0 build: accounts belong to no team, so the owning team is not checked). It opens a file chooser that accepts several files, or a folder (the browser's folder selection; only the file names and contents reach the page).
- Each file is one request, sent one after another; the page shows the outcome of each file by its name, with the conversion notes of a Swagger 2.0 file. A file that is refused is named in the message; a refused file never stops the others.
- Request (ADR-233): `PUT /api/v1/admin/services/{service}/versions/{version}/import`, session, CSRF and Origin checks, body `{"format": "json" | "yaml", "document": "<text>"}`, at most 10 MiB per file. The body is JSON, so a cross-site form cannot send it (ADR-044). The publisher recorded is the account (ADR-235); the bearer token of the publish route is not used by the browser.
- The service is the file name without its extension, checked by `model::ServiceName`; the version is the one chosen on the page, checked by `model::Version`.
- Effect (Q1): the document becomes the endpoint definition of that service in that version, as a publication does (`Publication::Endpoints`, the same stored record as `PUT .../endpoints`, written by `Store::import_endpoints`); it replaces the definition the version had. No new stored kind. A service that does not exist yet is created unowned (ADR-105): no team token can publish it until an administrator assigns it (`PUT /api/v1/admin/services/{service}/team`).
- Who may import (Q2, amended): any account with the role writer, of any team, or an administrator. A reader gets 403 with the file named in the outcome. Consequence, accepted by the owner: a writer can replace the definition of any service, of any team, in any version through this route; the audit entry names the account.
- Parsing (ADR-237): JSON with `serde_json`; YAML with `serde_yaml_ng` into the same value tree, with a limit of 1,000,000 values after alias expansion and no YAML tags; both refused by name when over the limit.
- Swagger 2.0 (Q3, ADR-236): converted by the broker with the plugin's rules, the notes of the conversion shown with the file's outcome. A feature the converter does not handle is refused by name; it is never converted in another way.
- Then `definitions::check_openapi` (OpenAPI 3.x) and the store write of `PUT .../endpoints` (`Store::import_endpoints`, ADR-235).
- Folder import: the files are attached one by one; a folder of 500 files at most per import (assumption, the page says so).
- The publish route `PUT .../endpoints` still refuses Swagger 2.0 (REQ-009: the plugin converts it); only the browser import converts.

## Swagger 2.0 converter (ADR-236)

- Module `src/swagger.rs` (pure, no I/O). It ports the rules of the plugin's converter (`OpenApiReader` in `contract-core`, `swagger-parser-v2-converter` version set in `java/pom.xml`), for the features covered by the shared fixtures in `tests/fixtures/swagger2/`.
- Equality: each fixture `NAME.swagger.json` (or `.yaml`) has one expected `NAME.openapi.json` made by the Java converter. A Java test and a Rust test compare the converted document with that file, as canonical JSON (keys sorted). Both languages read the same files, so they cannot drift apart silently.
- Not followed: `$ref` to other files or to URLs; a reference is kept and reported in the notes.
- The plugin's converter is not changed in 1.2.0.

## Security

- The import route sets the service only through the checked name; no path from the file name reaches the file system. The route is not limited to the owning team (owner's decision, ADR-233): every writer can replace a definition of any team, and the audit entry names the account.
- The YAML parser has the limits of ADR-237; a document over a limit or with a tag is refused with its name.
- The converter reads nothing outside the document: no network, no file, no external reference.
- The build side reads only inside the project directory and only regular files; no network access beyond the broker calls the goal already makes.
- The log and the page name providers and file names only, never the document content.

## Limits (1.2.0, assumptions)

- One import request for a file of 10 MiB (JSON or YAML, Swagger 2.0 included): under 2 s on the reference server (to measure).
- The build's classification adds no broker call beyond those of 0.6.1 (the resolve call already tells whether a definition exists).
- Swagger 2.0 files that use a feature outside the converter's rules are refused in the browser although the plugin converts them. The list of such features is in `src/swagger.rs` and in the release notes.
