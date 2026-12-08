# Code: limits, audit history, certificates and clean-up

## Limits on sign-in and registration

`throttle.rs` holds the rule (`SIGN_IN`: 5 attempts in 10 minutes lock for 15; `REGISTRATION`: 10 per hour). Every store applies it to one record per key in one atomic step (`SecurityStore::attempt`): a locked row on the SQL engines, compare-and-set on the others. A sign-in is counted before the password is checked, once for the client address (`signin-address:<ip>`) and once for the account (`login:<name>`). A refused address counts nothing against the account, and an administrator is never locked by name. A success forgets the account's record and takes back only its own attempt from the address (`forgive_attempt`). The client address is the connection's (`transport::Peer`); `X-Forwarded-For` is read only from an address in the trusted proxies of the settings (`transport/proxies.rs`, at most 50, the last entry that is not a proxy).

## Audit history

Table `audit_events` (SQL) or collection `audit` (key-value). Team removal, service reassignment and a republication that changes a definition (`AuditEvent::version_changed`) write their entry in the same transaction as the change; other changes right after it. Passwords, tokens and keys are never given to it. The history page shows it to administrators only (`/history?kind=...`); there is no REST route.

## Certificates and host names

`transport/certificate.rs` serves the certificate through a resolver that can be swapped; a failed reload keeps the current one. Expiry within 30 days is a warning, past expiry an error at each reload and a refusal to start (`check_start`). `api/certificates.rs` (administrators) works on the set in the `tls` folder: `GET /api/v1/admin/certificates` (status, no key content), `POST` (make, only where there is none), `POST .../renew`, `GET .../authority` (download `ca.crt`), `POST .../reload`. The configuration page has the matching form. `transport/hosts.rs` holds the accepted `Host` names (`server.allowed_hosts` in the settings file), applied without a restart.

## Private key files

A server key that other accounts can read stops the start and a reload (`transport/key_check.rs`). Unix: no bit for group and others; inside a container a file owned by another account is only reported. Windows: the access list is read and new keys get one entry, full control for the current user, without inheritance (`transport/windows_acl.rs`, the only `unsafe` code, each block with its justification; its tests run in the CI job `windows-keys`).

## Database TLS

`settings::tls_rule` is the one rule: TLS when a server is on another machine, local only otherwise (a Cassandra node discovered elsewhere is refused), or the operator's opt-out, which is warned about at start-up.

## Clean-up at start-up

`SecurityStore::purge` removes expired attempt records and, on the key-value engines, document parts older than one hour that nothing refers to. The age protects publications that another instance is making.

## Supply chain

`cargo deny check advisories licenses` (`deny.toml`) and, for Java, `scripts/licence-check.sh` (list: `java/licence-allowed.txt`) and `osv-scanner` (on a CycloneDX list of the resolved Maven dependencies, built by cyclonedx-maven-plugin 2.9.1 without test and provided scopes), in the `advisories` job of the workflow.
- A locked yanked crate fails `cargo deny` (`yanked = "deny"`). The job proves it on `tests/fixtures/yanked`, a package that is never built and whose lock file holds a yanked version.
- The jobs that publish (`build`, `java`, and through it `container` and `maven-central`) need `workflow-lint` and `advisories`.
- Two TLS crypto providers are in the dependency tree. The broker uses `ring`; `aws-lc-rs` comes with `scylla` (it depends on `rustls` with its default features) and with the default HTTPS client of the AWS SDK.
