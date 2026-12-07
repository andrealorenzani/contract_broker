# Business: start and administration (0.2.0)

The broker starts with a double click (a Terminal or console window opens with its output), and asks for its database when none is set. Every administration action of its user interface is also a command-line command, so the same work can be scripted.

## Requirements

- REQ-046 (implemented): Running the executable without arguments (a double click) starts the broker and opens its user interface in the default browser over HTTPS on the loopback address, with a certificate generated on the operator's machine; the browser shows a certificate warning that the operator accepts. On Windows a console window opens with the broker's output; on macOS a Terminal window opens, because the executable is a plain program with no signed application (for now). Closing that window stops the broker. macOS may require allowing the unsigned executable (not verified). Running the executable with a command performs that command only (REQ-050).
- REQ-047 (implemented): When no database is configured, the interface opens on a set-up screen for the database: first the engine (REQ-062), then the settings that engine needs. It checks the connection before it saves the settings.
- REQ-048 (implemented): Every page of the interface shows whether a database is connected to every anonymous visitor (not signed in): the page banner and GET /api/v1/status show only that yes or no. Signed-in users see the database the broker is connected to (host, port, database name and user, never the password) on every page and on GET /api/v1/status. With no database the page shows a warning instead.
- REQ-049 (implemented): The broker can run with no database. It starts, shows the warning of REQ-048, and every REST API and MCP call returns an error message saying that no database is connected. Nothing is read or written.
- REQ-050 (implemented): Every administration action of the interface has a command-line equivalent: users and roles, teams, write tokens, faulty services (REQ-056) and the database settings. The interface offers no administration action that the command line lacks, except the certificate reload of REQ-091.
- REQ-051 (implemented): The interface sets every setting of the broker, in the sections of REQ-078. A database setting takes effect at once, after the connection test of REQ-047. The other settings (listen address, certificate and key, loopback plain HTTP port, body limit, pool size, request timeout) take effect at the next start. This supersedes the read-only part of REQ-039.
- REQ-052 (implemented): The settings chosen in the interface are saved in a local settings file. The database password is never shown again, and the file is readable only by the operator's account where the system allows it. A setting given by an environment variable overrides the file, so container deployments keep working.

## Decisions

- The double-click interface is the broker's own web interface (REQ-039, REQ-040), opened in the browser, with set-up screens added. No native window and no new GUI toolkit: one interface (user answer to Q1: browser).
- A missing database is a state, not a crash: the broker stays up so the operator can fix the settings from the interface.
- Database details are shown only to signed-in users (user decision, REQ-048). Anonymous visitors see only whether a database is connected, so the banner and the status endpoint reveal no host or database name to the public.
- Environment variables still win over the settings file, so the container image (REQ-041) and CI jobs behave as before.
- Command line and interface are the same program: the executable with arguments is the command line.
- Plain executable, no signed application for macOS or Windows in 0.2.0 (user answer: the Terminal or console window is accepted). Reason: no signing cost yet.
- The double-click launcher serves HTTPS on loopback with a locally generated certificate, so sign-in works in Safari; the browser warning is accepted (user answer). The launcher is the one start that makes its own certificate; the broker itself makes none on start (REQ-044, REQ-046, REQ-147).

## Known limitations

- A double click opens a Terminal window (macOS) or a console window (Windows) that must stay open: closing it stops the broker. No signed macOS application or Windows installer in 0.2.0; macOS may ask to allow the unsigned executable (not verified).
- The browser warns about the launcher's local certificate (REQ-046); the operator accepts it once per browser.
- A database setting saved in the interface takes effect at once, but the other start-up settings wait for the next start (REQ-051).
- The local settings file holds the database password; file permissions are the only protection.
