# Architecture: contract rules and EXPECTED data (2.1.0)

Business rules: [verification, REQ-207 to REQ-211](business-verification.md). Decisions ADR-261 to ADR-264. The base rules (breaking changes, REQ-025) are in [plugin](architecture-plugin.md).

## Warning for a provider with no definition (REQ-207)

- In the consumer's build, a call to a provider that the broker has no definition of, and that the build does not declare with an API file (REQ-188), gives one finding `PROVIDER_NOT_DEFINED` with status `WARN` per provider and run (ADR-261).
- The build passes under the default mode. The output names the provider. The finding is stored with the run and shown on the service page as a warning; the test badge counts only failures.
- Before 2.1.0 this case was an information line in the log. A declared external provider with an API file is validated against the file as before.

## Mandatory and optional data (REQ-208, REQ-209)

- The consumer must send each input item that the provider marks required (ADR-262). Mandatory means required by the provider's definition, which is set by `required = true` or by a standard not-null annotation (below).
- A consumer may omit optional input (parameters, headers, body fields) and the response data it does not read.
- A provider may remove input that no consumer sends, and response data that no consumer reads or flags as EXPECTED. Removing a field a consumer reads, or a field flagged EXPECTED, stays breaking (REQ-025).
- Code: `SchemaCompatibility` in `contract-core` (`request` checks the provider's required names; `response` checks the fields the consumer reads).

## EXPECTED data (REQ-210, ADR-264)

- `@ContractExpected` (library `contract-annotations`, `CLASS` retention, no effect at run time) goes on a response field or record component.
- Consumer side: the field is in the client definition with `x-contract-expected: true`. The provider's verify fails when the provider no longer delivers it.
- Provider side: the field is in the published definition with `x-contract-expected: true`. A new definition that removes a field its previous definition flags fails the breaking rule.
- The marker is an additive extension: `schemaVersion` stays 1; the broker ignores unknown fields (a test confirms it).
- The Dart library has no marker in 2.1.0 (future work).

## Standard annotations (REQ-210, REQ-211, ADR-263)

Read from the compiled classes by `SchemaBuilder` (`contract-analysis`) as mandatory input when present on an input item; on a response item as EXPECTED. Fixed list:

| Annotation | Package |
|---|---|
| `NotNull`, `NotBlank`, `NotEmpty` | `jakarta.validation.constraints` and `javax.validation.constraints` |
| `NotNull` | `org.jetbrains.annotations` |
| `NonNull` | `org.springframework.lang` |
| `Nonnull` | `javax.annotation` (JSR-305) |

Other annotations are not read. The usage document of the annotations (`docs/usage-decoration.md`) states both rules, the EXPECTED flag on both sides and this list.

## Components

| Part | Module | Role |
|---|---|---|
| `Check.PROVIDER_NOT_DEFINED` | `contract-core` | the WARN finding; the Rust check-name list in the broker gets the same name |
| `VerifyRunner.checkProviders` | `contract-runner` | emits the WARN in place of the information line |
| `SchemaBuilder`, `ClientAnalyzer` | `contract-analysis` | read the standard annotations and `@ContractExpected` |
| `SchemaCompatibility`, breaking rule | `contract-core` | check the EXPECTED marker |
| `ContractExpected` | `contract-annotations` | the annotation |

## Limits

- The list of standard annotations is fixed; a team with another library annotates its fields with `@ContractExpected`.
- The consumer's read fields are the fields of its response type, as before; a field that the consumer ignores is not checked unless flagged.
