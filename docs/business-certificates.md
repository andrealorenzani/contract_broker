# Business: certificates and sign-in (1.0.1)

The first workstream of 1.0.1, before the analysis work. Administrators manage the broker's certificates and its sign-in without the command line where that is safe, the set-up no longer leaks its token, and a lock can never shut every administrator out.

## Users

- **Administrators** of the broker: they make, renew and reload the certificate, and they set the sign-in limits and the trusted proxies.
- **Teams whose builds trust the broker's authority**: they get one or several authority files for the Maven plugin (`caCertificate`).

## Requirements

- REQ-149 (implemented): The key file check does not refuse a key file on a Docker Desktop bind mount only because the permission bits look wrong there; it refuses a key file that other accounts can read on the system where it runs.
- REQ-150 (implemented): On Windows, a new key file gives the current user full control, and the broker refuses a key file that other accounts can read, as on Unix.
- REQ-152 (implemented): The configuration page has a certificate form: an administrator makes the authority and the server certificate with the rules of REQ-146, sees the days left before each one expires, and downloads the authority file `ca.crt`. The first certificate is still made by the command of REQ-146, because the page itself needs HTTPS.
- REQ-153 (implemented): An administrator renews an authority that has expired or is about to expire, on the page and by the command line. The renewal re-issues the authority with the same key and name and a new validity, and re-issues the server certificate signed by it; the renewal says which clients must replace their authority file.
- REQ-154 (implemented): The Maven plugin's `caCertificate` setting accepts a list of authority files and trusts each of them; without the setting it trusts the JDK trust store, as today (extends REQ-105).
- REQ-155 (implemented): The sign-in lock of REQ-084 never locks an administrator's account. Sign-in attempts from one client address stay limited for every account, administrators included: five failed sign-ins from one address within 10 minutes refuse further sign-ins from that address for 15 minutes (the values of REQ-084, applied per address).
- REQ-156 (implemented): An administrator keeps a list of proxy addresses that the broker trusts. For the registration limit of REQ-094 the client address is the one forwarded by a trusted proxy; a forwarded address from any other sender is ignored. The list is empty by default.
- REQ-212 (implemented): The HTTPS listener sends the full chain: the server certificate, then every intermediate authority it was issued through, up to the root authority the broker holds. A browser or assistant client that trusts only the root authority file builds the path and connects without an error. A chain the broker does not hold (for example an old certificate with only the server certificate) is shown on the configuration page as incomplete. Accepted when a test with a root, an intermediate and a server certificate finds the server presenting the server certificate and the intermediate (and the root), a client trusting only the root connects, and an incomplete chain is shown as such.
- REQ-213 (implemented): The certificate form (REQ-152) takes more data. Mandatory: at least one host name or IP address the certificate is for, and the validity in days (365 by default, REQ-146). Optional: organisation, organisational unit, country, state, city, and further host names and IP addresses. Accepted when a form with only the host names creates a certificate, an empty host list is refused, and the optional fields appear in the issued certificate.
- REQ-214 (implemented): An administrator may upload a certificate instead of making one: the server certificate and its key in PEM, and optionally the chain file of intermediate authorities. The broker refuses an upload whose key does not match the certificate, whose certificate has expired, or whose key other accounts can read (REQ-149, REQ-150), and names the reason. The chain rule of REQ-212 applies; the reload rule of REQ-091 applies to an upload. The authority file `ca.crt` is offered only for an authority the broker made. Accepted when a matching upload is accepted, and a mismatched key, an expired certificate and an unreadable key are each refused with the reason shown.

The set-up token in an owner-only file (REQ-089) and the certificate reload on the configuration page (REQ-091) are in [hardening](business-hardening.md); they are part of 1.0.1 too.

## Decisions

- Order (user): certificates and sign-in first, then analysis.
- Browser acceptance of the authority certificate (Chrome, Firefox, Safari) and the Safari Secure cookie over plain `127.0.0.1` are checked by hand before the release. If one fails, REQ-045 and REQ-123 are rewritten.
- Renewal re-issues the authority with the same key and name (user, Q2); the sign-in lock never locks an administrator's account and keeps the per-address limit (user, Q1); the set-up token is in an owner-only file (user, REQ-089, Q10); the certificate reload is on the configuration page only (user, Q11).
- Loopback plain HTTP is off by default and switched on by the operator (user, Q3); see REQ-044 and REQ-045.

## Out of scope (1.0.1)

- Automatic certificate issuance, Let's Encrypt, OCSP stapling, mutual TLS (external accounts or later versions).
- Single sign-on, two-factor sign-in, password rules beyond length (external services or access model changes).

## Known limitations (expected)

- Browsers warn until the authority is trusted on the machine; a renewal gives a new authority file, so clients replace their copy (REQ-153). The chain (REQ-212) fixes the path a client builds, not the trust: each machine or assistant tool still has to trust the authority file.
- The sign-in lock does not stop an attacker who changes the address (REQ-084).
- Sign-in attempts from a shared address (for example a company network) are limited for all its users, administrators included (REQ-155).

## Decisions (PLAN 2.1.0)

- The chain fix (REQ-212) sends the intermediate authorities the broker holds; it does not change the trust a client places in the authority (MINOR, the cause reported by the owner).
- Upload (REQ-214) is an alternative to the form, not a replacement; the set-up keeps the key rules of REQ-149 and REQ-150 (MINOR).
- Optional certificate fields (REQ-213) are only the ones named above; a free-text subject is not offered (MINOR).
