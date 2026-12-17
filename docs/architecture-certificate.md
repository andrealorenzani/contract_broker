# Architecture: local certificate command (0.6.1)

Business rules: [broker, REQ-146 and REQ-147](business-broker.md); the plugin's `caCertificate` is [REQ-105](business-hardening.md). Decisions ADR-172, ADR-173 (superseded in part by ADR-180: the authority and the server certificate are separate) and ADR-174. The launcher keeps its own certificate: [transport](architecture-transport.md).

## What the command makes

Two pairs of files, all in the settings folder:

| File | Content | Used by |
|---|---|---|
| `tls/ca.crt` | certificate authority (CA), PEM | clients: the plugin's `caCertificate`, any tool that trusts it |
| `tls/ca.key` | key of the CA, PEM PKCS#8 | the command only (renewal); never given to `serve` |
| `tls/broker.crt` | server certificate, leaf, PEM | `serve` (`CONTRACTBROKER_TLS_CERT` or the default) |
| `tls/broker.key` | key of the server certificate, PEM PKCS#8 | `serve` (`CONTRACTBROKER_TLS_KEY` or the default) |

The server certificate is signed by the CA. A TLS client that trusts `ca.crt` accepts `broker.crt` for its names. The server does not need `ca.crt`; `serve` loads only the server pair.

**2.1.0 (REQ-212, ADR-266)**: `tls/broker.crt` holds the server certificate followed by the authority, so the handshake sends the whole chain (leaf first; the file is the `fullchain.pem` convention). `serve` reads the file as before. A file written before 2.1.0 holds the leaf only and is shown as incomplete until a renewal.

## The command

`contract_broker certificate [--name <NAME>]... [--days <N>] [--ca <FILE>] [--ca-key <FILE>] [--certificate <FILE>] [--key <FILE>] [--force]`

| Option | Default | Rule |
|---|---|---|
| `--name` | `localhost` and `127.0.0.1` | repeatable, at most 20; a DNS name (letters, digits, `-` and `.`; each label 1 to 63 characters, not starting or ending with `-`; at most 253 characters) or an IP address; names of the server certificate only |
| `--days` | 365 | server certificate validity, 1 to 825 (longer validity of a TLS certificate is refused by the browsers) |
| `--ca` | `tls/ca.crt` in the settings folder | PEM certificate of the authority |
| `--ca-key` | `tls/ca.key` in the settings folder | PEM PKCS#8 key of the authority |
| `--certificate` | `tls/broker.crt` in the settings folder | PEM server certificate |
| `--key` | `tls/broker.key` in the settings folder | PEM PKCS#8 server key |
| `--force` | off | without it, the command stops if any of the four files exists, and names it; with it, see renewal |

- The settings folder is the per-user configuration folder that holds `settings.toml` (ADR-064). The `tls` folder is created when missing (mode `0700` on Unix).
- The report prints the path of `ca.crt` (to give as `caCertificate`), the paths of the server pair, the names, the end date of the server certificate and the end date of the authority. It prints no key content.
- It makes no change to any trust store and starts no server.

## Renewal (`--force`)

- `--force` replaces the server pair. 1.0.1 (REQ-153, ADR-183): an authority that is expired or about to expire is re-issued with the same key (`tls/ca.key`) and name and a new 3650-day validity, and the server pair is re-issued by it; the report says that clients must replace their `ca.crt`. Without `tls/ca.key` the renewal is refused. Before 1.0.1 the authority was reused while valid and replaced otherwise (ADR-180).
- The server pair is renewed with `--force` and a restart of `serve` (no reload from the command line, as before; the configuration page reloads it, below).
- The authority itself is valid 3650 days (assumption, ADR-180), so the usual renewal keeps the file clients trust.

## 1.0.1: the configuration page

- Form (REQ-152, ADR-182): `/api/v1/admin/certificates`, administrator only, same session, CSRF and Origin checks as the other admin routes. `GET` shows the names, the days left of the authority and the server certificate, and whether the key files exist; no key content is returned. `POST` makes the set (authority and server pair) only when no `tls/ca.crt` exists (409 otherwise). `POST .../renew` renews as above. `GET .../authority` downloads `ca.crt`; there is no route for `ca.key`. The first set is still made by the command, because the page needs HTTPS.
- Reload (REQ-091, ADR-184): `POST /api/v1/admin/certificates/reload` re-reads the configured certificate and key files and swaps them for new connections; a failed reload keeps the current pair and returns the reason. Existing connections keep their certificate. No command-line equivalent (the one exception to REQ-050).
- Audit (REQ-090): every make, renewal and reload is recorded with its outcome; no key or token is recorded.
- Key files (REQ-149, REQ-150, ADR-185, ADR-186): the Unix mode rule is unchanged on the host; inside a container the mode bits are not decisive when the file's owner differs from the process (a warning). On Windows, keys are created with a protected access list for the current user, and the check refuses a read entry for any other principal except SYSTEM and the built-in Administrators group.
- Several authority files for clients (REQ-154): see [plugin](architecture-plugin.md) (`caCertificate` as a comma-separated list, ADR-191).

## The certificates

- Algorithm: ECDSA P-256 with SHA-256 for both (as the launcher's, ADR-083).
- Authority: basic constraints certificate authority, critical; key usages certificate signing and CRL signing; no names; common name `contract_broker local CA`.
- Server certificate: basic constraints not a CA (a CA certificate used as a server certificate is refused by rustls and webpki); key usage digital signature; extended key usage server authentication; subject alternative names exactly the names given (DNS or IP address); common name the first name; signed with the authority's key.
- Serial numbers: 16 random bytes, positive. Not before: one hour before creation (clock skew, assumption). Not after: creation plus the validity (server: `--days`; authority: 3650 days).
- Key files are created new with mode `0600` on Unix before any key byte is written, for both keys. On Windows they get a protected access list for the current user (ADR-186; see [security](architecture-security.md)).
- Files are created new: a failure removes what the run wrote.

## Use by `serve`

- The main listener needs the server pair (ADR-172). The settings, environment or flags name it; when none is set, the default pair `tls/broker.crt` and `tls/broker.key` of the settings folder is used if both exist.
- Without a usable pair the broker stops before the database is contacted. The message names the missing files and the command `contract_broker certificate`.
- A server certificate past its end stops the start-up with a message that names the command and `--force`. A server certificate with 30 days or less left is logged. `serve` does not read the authority.
- The key-file mode check of [transport](architecture-transport.md) applies to the server key.

## 2.1.0: form fields, upload, chain status

- Form (REQ-213, ADR-266 and ADR-267): `POST /api/v1/admin/certificates` takes the optional fields organisation, organisational unit, country (two letters), state, city and further names. Mandatory: at least one name (an empty list is refused) and the days (365 by default). The first name is the common name; the optional values go into the subject.
- Upload (REQ-214, ADR-267): `POST /api/v1/admin/certificates/upload` with JSON `certificate` (server certificate, PEM), `key` (PKCS#8 or SEC1 PEM) and optional `chain` (intermediate authorities, PEM); at most 256 KiB per request and 64 KiB per field. Refused with `403` on the loopback plain listener. Validated in memory first (key matches the certificate, not expired, key readable only by the owner, PEM parses), then written atomically to the configured or default `tls/broker.crt` and `tls/broker.key` (temporary file, then rename) and reloaded (REQ-091). When the reload fails, the previous files are restored. The authority download `ca.crt` is offered only for an authority the broker made.
- Chain status (REQ-212): the configuration page shows `complete` when the last certificate of the file is self-issued (the root the broker holds) and `incomplete` otherwise, with its subject. A renewal of a broker-made pair writes the chain again.
- Module: `transport::chain` (pure; splits the PEM chain, tells complete or incomplete, checks key against certificate with the `rustls` check of `load_pair`).

## Components

| Part | Role |
|---|---|
| command `certificate` (`src/config.rs` subcommand, 0.6.1) | parses the options, validates the names and the days, chooses the default paths, refuses an overwrite, reuses or renews the authority, prints the report |
| generator (`transport::local_cert`, shared with the launcher) | makes the authority and the server key and certificate with `rcgen` (the server certificate signed by the authority), with the names, the days and the basic constraints as parameters; writes the files |
| reader (`x509-parser`, existing) | reads the written certificates back for the report and the tests |

## Decisions

- **Authority plus server certificate** (ADR-180): the trust file a client holds is the authority, so a renewed server certificate needs no change on the clients. Alternative: one self-signed certificate marked as CA used as the server certificate (ADR-173, first version): rustls and webpki refuse a CA used as an end-entity certificate, so the server could not use it.
- **`rcgen` for the generation** (ADR-173, existing runtime crate): no extra tool on the user's machine. Alternatives: the `openssl` command (an extra program on each machine), `mkcert` (installs a certificate authority into the trust stores of the account: refused), a native OpenSSL binding (a new native dependency: refused).
- **Validity**: server 365 days by default, at most 825 (ADR-174); authority 3650 days (ADR-180, assumption).
- **No overwrite without `--force`** (ADR-173): an existing key is the only copy of its key; losing it silently would break every client that trusts the file.
- **Default paths in the settings folder** (ADR-172): the broker finds the server pair after the command without a setting; an explicit setting always wins.

## Tests

- Name rules: DNS and IP names accepted; empty label, underscore, leading or trailing hyphen, a label over 63 characters, a name over 253 characters, 21 names and a day count of 0 or 826 refused.
- Default names and default paths; the report names the four files, the reuse or renewal of the authority, and both end dates.
- The written files: PEM; both keys PKCS#8 ECDSA P-256; the authority is a CA with key certificate signing; the server certificate is not a CA, its names equal those given, its validity equals the days, and it is signed by the authority; both key files have mode `0600` on Unix.
- Chain: a TLS 1.3 client whose trust anchor is `ca.crt` connects to `localhost` and to `127.0.0.1` through the server pair; the same client is refused for another name (possible now that the server certificate is a leaf); a client that trusts the server certificate itself as anchor is not the supported way and is not tested.
- An existing file is refused without `--force`; with `--force` the server pair is replaced and the authority is reused while valid, replaced when it is not.
- `serve` with the default pair starts; without a pair it stops and names the files; an expired server certificate stops it.

## Limits

- No revocation; renewal of the authority is a new file for the clients (1.0.1: the same key is kept, so clients replace the file once, at the renewal).
- Windows: the owner-only key rule is enforced from 1.0.1 (ADR-186); its tests run only in CI (job `windows-keys`) and have not been run yet.
- Browsers: the server certificate is not issued by a trusted authority; a browser user accepts it once, as before (to verify on Chrome, Firefox and Safari at build).
