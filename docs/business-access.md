# Business: accounts and roles

From 0.1.0 the broker has user accounts. People sign in to the configuration page (see [configuration page](business-ui.md)) with a username and a password, and each account has one role that decides what it may see and change. Until 0.1.0 only team write tokens existed, and no person had an account.

## Users and roles

- **Untrusted** (`untrusted`): the role of every new account. It sees nothing except its own account, until an administrator gives it another role.
- **Reader** (`reader`): views the broker data: services, versions, who calls whom, deployments, verification results.
- **Writer** (`writer`): reader, and also creates and revokes teams, write tokens and service grants.
- **Administrator** (`admin`): everything the writer does, and also manages users and roles.

Anyone who can reach the broker can register. Registration gives no rights: an administrator decides the role.

## Requirements

- REQ-033 (implemented): Anyone who can reach the broker can register an account with a unique username and a password. A new account gets the `untrusted` role, and sees nothing until an administrator gives it another role.
- REQ-034 (implemented): Passwords are stored only as salted hashes made with a standard slow password hash, never in clear. A new password has at least 12 characters and differs from the current one. A user can change his or her own password. An administrator can reset any user's password to a temporary one; the user cannot use the configuration page for anything else until that password is changed. Passwords are sent only as REQ-045 allows. The initial password of REQ-038 is exempt from the 12-character rule until it is changed.
- REQ-035 (implemented): Only an administrator assigns roles. The roles are `untrusted`, `reader`, `writer` and `admin`, and any account can be set to any of them. An administrator can disable an account; a disabled account cannot sign in.
- REQ-036 (implemented): The roles give these rights: `untrusted` sees only its own account; `reader` views the broker data on the web page (REQ-007; the REST API needs no account); `writer` also manages teams, write tokens and service grants (REQ-030, REQ-031); `admin` also manages users and roles.
- REQ-037 (implemented): The broker always keeps at least one enabled administrator. The last enabled administrator cannot be demoted or disabled.
- REQ-038 (implemented): While no administrator exists, the broker creates the initial account `admin` with the password `password` and the role `admin`, usable from anywhere the broker is reachable. Its password must be changed at its first sign-in; until then the account can do nothing else. The start-up log says that the initial account was created, without printing the password.

## Decisions

- **Four fixed roles** for 0.1.0 (`untrusted`, `reader`, `writer`, `admin`). Custom roles built from a list of rights are on the roadmap, not in 0.1.0.
- **Only the web page needs a sign-in.** The REST API stays open to reads, so the Maven plugin and pipelines need no account. Consequence: an untrusted account can still read the REST API (REQ-006, REQ-007).
- **Writes keep one write token per team** (REQ-030, REQ-031). The tokens are managed on the configuration page; the Maven plugin keeps using its team token, now only over HTTPS (REQ-015).
- **HTTPS, and the initial administrator kept** (user answer: "The broker should be 100% secure, make it serving https if needed"; then, for the first administrator: "admin/password anywhere", with the risk accepted). The broker serves HTTPS itself when given a certificate (REQ-043). Without one it serves plain HTTP on loopback only (REQ-044). Passwords, tokens and session cookies travel only over HTTPS or on loopback (REQ-045), except the plugin's opt-in (REQ-015). The double-click launcher is the one exception to the no-self-signed rule: it serves HTTPS on loopback with a locally generated certificate (REQ-046), so that Safari keeps the sign-in cookie. The initial `admin` / `password` account is created at start-up and must be changed at first sign-in (REQ-038).

## Known limitations (expected)

- Passwords, tokens and session cookies are never accepted in clear from a non-loopback address (REQ-045). A deployment behind a reverse proxy on another machine is not supported unless the broker itself serves HTTPS (REQ-044). Sign-in through the double-click launcher needs the browser's certificate warning to be accepted once (REQ-046).
- Open registration lets anyone create untrusted accounts. They see nothing, but they stay in the list until an administrator disables them.
- The initial password `password` is public (in this documentation) until the first sign-in changes it. Whoever reaches the broker first can sign in as the initial administrator and take it. Accepted by the user (REQ-038).
- Reads of the REST API need no account, so an untrusted account can read everything the REST API shows.
- Custom roles are not in 0.1.0: the four roles are fixed.
