# Business: accounts and roles

From 0.1.0 the broker has user accounts. People sign in to the configuration page (see [configuration page](business-ui.md)) with a username and a password, and each account has one role that decides what it may see and change. Until 0.1.0 only team write tokens existed, and no person had an account.

## Users and roles

- **Untrusted** (`untrusted`): the role of every new account. It sees nothing except its own account, until an administrator gives it another role.
- **Reader** (`reader`): views the broker data: services, versions, who calls whom, deployments, verification results, teams and the map.
- **Writer** (`writer`): reader, and also creates teams and issues, revokes and replaces their write tokens.
- **Administrator** (`admin`): everything the writer does, and also manages users and roles and the running, database and start-up settings.

Anyone who can reach the broker can register. Registration gives no rights: an administrator decides the role.

## Requirements

- REQ-033 (implemented): Anyone who can reach the broker can register an account with a unique username and a password. A new account gets the `untrusted` role, and sees nothing until an administrator gives it another role.
- REQ-034 (implemented): Passwords are stored only as salted hashes made with a standard slow password hash, never in clear. A new password has at least 12 characters and differs from the current one. A user can change his or her own password. An administrator can reset any user's password to a temporary one; the user cannot use the configuration page for anything else until that password is changed. Passwords are sent only as REQ-045 allows. The initial password of REQ-038 is exempt from the 12-character rule until it is changed.
- REQ-035 (implemented): Only an administrator assigns roles. The roles are `untrusted`, `reader`, `writer` and `admin`, and any account can be set to any of them. An administrator can disable an account; a disabled account cannot sign in.
- REQ-036 (implemented): The roles give these rights: `untrusted` sees only its own account; `reader` views the broker data on the web page (REQ-007; the REST API needs no account); `writer` also manages teams and their write tokens, and removes a team (REQ-030, REQ-031, REQ-081); `admin` also manages users and roles, the running, database and start-up settings, and assigns a service to another team (REQ-082) (assumption, as in 0.3.0; to be checked against the code).
- REQ-037 (implemented): The broker always keeps at least one enabled administrator. The last enabled administrator cannot be demoted or disabled.
- REQ-038 (implemented): While no administrator exists, the broker creates the initial account `admin` with the password `password` and the role `admin`, usable from anywhere the broker is reachable. Its password must be changed at its first sign-in; until then the account can do nothing else. The start-up log says that the initial account was created, without printing the password.

## Decisions

- **Four fixed roles** for 0.1.0 (`untrusted`, `reader`, `writer`, `admin`). Custom roles built from a list of rights are on the roadmap, not in 0.1.0.
- **Only the web page needs a sign-in.** The REST API stays open to reads, so the Maven plugin and pipelines need no account. Consequence: an untrusted account can still read the REST API (REQ-006, REQ-007).
- **Writes keep one write token per team** (REQ-030, REQ-031). The tokens are managed on the configuration page. From 0.4.0 the token identifies the team and is accepted over HTTPS from any machine, and over plain HTTP only from `127.0.0.1`, when the operator has switched that listener on (REQ-045); a token writes only the services its team owns, and a service is registered to a team only by the registration call (REQ-072), so no service grant exists.
- **HTTPS for the interface and sign-in.** The broker serves HTTPS itself when given a certificate (REQ-043). The broker does not start without one (REQ-147); its only plain HTTP listener is on loopback `127.0.0.1`, and the interface and sign-in are served there in plain HTTP, never to other machines (REQ-044). Passwords and session cookies travel only over HTTPS or on loopback (REQ-045). The double-click launcher serves HTTPS on loopback with a locally generated certificate (REQ-046), and the `certificate` command makes the set on request (REQ-146). The initial `admin` / `password` account is created at start-up and must be changed at first sign-in (REQ-038).

## Known limitations (expected)

- Passwords and session cookies are never accepted in clear from a non-loopback address (REQ-045); the web page is never served in clear to other machines (REQ-044). Write tokens travel over HTTPS from any address; over plain HTTP only on loopback `127.0.0.1`, the accepted exception, off by default (REQ-045, 0.6.1, 1.0.1). Sign-in through the double-click launcher needs the browser's certificate warning to be accepted once (REQ-046).
- Open registration lets anyone create untrusted accounts. They see nothing, but they stay in the list until an administrator disables them.
- The initial password `password` is public (in this documentation) until the first sign-in changes it. Whoever reaches the broker first can sign in as the initial administrator and take it. Accepted by the user (REQ-038).
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows.
- Custom roles are not in 0.1.0: the four roles are fixed.
