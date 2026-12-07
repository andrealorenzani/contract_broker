# Code: limits, audit history, certificates and clean-up

## Limits on sign-in and registration

`throttle.rs` holds the rule (`SIGN_IN`: 5 attempts in 10 minutes lock for 15; `REGISTRATION`: 10 per hour). Every store applies it to one record per key in one atomic step (`SecurityStore::attempt`): a locked row on the SQL engines, compare-and-set on the others. A sign-in is counted before the password is checked and forgotten on success. The registration key is the address of the connection (`transport::Peer`), never a header.

## Audit history

Table `audit_events` (SQL) or collection `audit` (key-value). Team removal and service reassignment write their entry in the same transaction as the change; other changes right after it. Passwords and tokens are never given to it. The history page shows it to administrators only (`/history?kind=setting|team_removed|service_reassigned`); there is no REST route.

## Certificates and host names

`transport/certificate.rs` serves the certificate through a resolver that can be swapped (`POST /api/v1/admin/tls/reload`); a failed reload keeps the current one. Expiry within 30 days is a warning, past expiry an error at each reload and a refusal to start at start-up (`check_start`). `transport/hosts.rs` holds the accepted `Host` names (`server.allowed_hosts` in the settings file), applied without a restart.

## Database TLS

`settings::tls_rule` is the one rule: TLS when a server is on another machine, local only otherwise (a Cassandra node discovered elsewhere is refused), or the operator's opt-out, which is warned about at start-up.

## Clean-up at start-up

`SecurityStore::purge` removes expired attempt records and, on the key-value engines, document parts older than one hour that nothing refers to. The age protects publications that another instance is making.

## Supply chain

`cargo deny check advisories licenses` (`deny.toml`) and, for Java, `scripts/licence-check.sh` (list: `java/licence-allowed.txt`) and `osv-scanner` (on a CycloneDX list of the resolved Maven dependencies, built by cyclonedx-maven-plugin 2.9.1 without test and provided scopes), in the `advisories` job of the workflow.
