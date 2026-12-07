# Architecture: accounts and sign-in (0.1.0)

Business rules: [accounts and roles](business-access.md). Design of the page that uses them: [configuration page](architecture-config-page.md).

## Components

| Module | Role |
|---|---|
| `model` | `Username` (lowercase, starts with a letter or digit, then letters, digits, `.`, `_`, `-`; 3 to 64 characters) and `Role` (`untrusted`, `reader`, `writer`, `admin`) |
| `account` | password policy, Argon2id hashing and verification, dummy hash for unknown users |
| `rights` | pure function `allows(role, right)`: the only place where roles get rights |
| `session` | sign-in cookie, sessions, CSRF checks, password-change gate |
| `store` | `AccountStore`: users, sessions, the first administrator |

## Users and roles

- A user has one role and an enabled or disabled state. A disabled user cannot sign in, and disabling an account deletes its sessions at once.
- `untrusted` is the role of every new account: it sees only its own account.
- `reader` views the broker data on the web page. `writer` also manages teams and write tokens (0.4.0: no service grants). `admin` also manages users and roles and sees the settings.
- Rights are fixed in code (four roles). Role changes take effect on the next request, because the role is read from the database on every request.

## Passwords

- Stored as an Argon2id hash in PHC format (`argon2` 0.6, default parameters: 19 MiB memory, 2 passes, 1 lane, the OWASP minimum); the salt is 16 random bytes from the operating system. Only the hash is stored.
- New passwords: at least 12 characters, at most 1024 bytes, not equal to the username. A password change must also differ from the current password (422 `invalid`). No other composition rules.
- The hash runs on a blocking thread, with at most 4 hashes at a time, so that sign-ins cannot starve the server.
- Sign-in with an unknown user runs one verification against a dummy hash, so that timing does not reveal usernames.
- The initial administrator signs in with `password` once; the forced change (below) follows at that sign-in.

## Sign-in and sessions

- Sign-in (`POST /api/v1/session`) returns the same 401 for an unknown user, a wrong password and a disabled user.
- Sign-in and registration (`POST /api/v1/session`, `POST /api/v1/accounts`) require `Content-Type: application/json` and, when an `Origin` header is sent, an `Origin` whose host matches `Host`; otherwise 403 `csrf_failed`. Sign-out (`DELETE /api/v1/session`) needs the content type too.
- A session is an opaque random token of 256 bits with prefix `cbs_`, sent in the cookie `cb_session` (`HttpOnly`, `SameSite=Strict`, `Path=/`; `Secure` always, ADR-062). Only its SHA-256 hash is stored in `sessions`.
- Idle timeout 30 minutes (checked on each request, written at most once a minute); absolute lifetime 12 hours.
- Each sign-in creates a new session and deletes the one the cookie carried (no session fixation).
- Sign-out deletes the session. Changing one's own password deletes the other sessions of the user; an administrator's password reset deletes all its sessions; disabling an account deletes all its sessions.
- Expired sessions are deleted at each sign-in.
- Why not a signed token without storage: a disabled user or a changed role must take effect at once (REQ-035), which needs a lookup on each request.

## Forced password change

- The initial administrator has `must_change_password` set. Until the password is changed, every API call except reading the session, changing the password and signing out returns 403 `password_change_required`.
- An administrator's reset sets a temporary password and the same flag: the user chooses a new one at the next sign-in.

## Last administrator

- The broker refuses to demote or disable the last enabled administrator. The check and the change run in one transaction that locks the enabled administrators.
- The command line applies the same rule (`contract_broker admin user ...`), so an operator can always recover an administrator with shell access to the host.

## Initial administrator

- At start-up, after the migrations and before listening, the broker creates `admin` with the password `password` and the role `admin` if no administrator exists, with `must_change_password` set. A transaction-level advisory lock makes this safe with several instances.
- The account is usable from anywhere the broker is reachable: over HTTPS, or on a plain loopback connection (ADR-060, ADR-101; from 0.6.1 only on the loopback listener, ADR-169, ADR-171). Its password `password` is accepted only while the flag is set, and it is exempt from the 12-character policy until it is changed.
- Until the first sign-in changes the password, the account can do nothing else (forced change above). The start-up log says that the account was created and never prints the password (REQ-038).
- Accepted risk (user decision): whoever reaches a new broker first can sign in as `admin` and take it. Operators sign in at once after the first start. Alternatives refused: a setup token printed in the log, creation only by the command line.

## Registration

- `POST /api/v1/accounts` (no sign-in): creates an `untrusted` account. A taken name gives 409. Request body at most 4 KiB.
- Registration gives no rights; an administrator assigns the role.

## Decisions

- Local accounts in PostgreSQL, four fixed roles: no external identity service (single sign-on is future work).
- Argon2id rather than bcrypt (72-byte input limit, not memory-hard) or PBKDF2 (weaker per unit of cost).
- Opaque server-side sessions rather than a signed token, for immediate revocation.
- Sign-in lock: 5 failed attempts within 10 minutes lock the account for 15 minutes (0.4.1); the hash cost and the concurrency limit are the other brakes.

## Known limitations

- Passwords and session cookies cross the network only over HTTPS, or on a loopback address in plain mode (REQ-045; see [transport](architecture-transport.md)). A Safari user may be unable to sign in over the plain loopback HTTP of `serve` (to verify at release); the launcher is HTTPS (0.2.0).
- The initial password is public in the documentation until the first change.
- Registration reveals whether a name is taken (409).
