# Business: community documents (0.6.0)

Visitors of the GitHub repository look for how to report a problem, how to propose a change and how people are expected to behave. The repository has none of these documents yet.

## Users

- **Visitors** who want to report a bug, ask for a feature or report a security problem.
- **Contributors** who send changes to the project.

## Requirements

- REQ-124 (implemented): The repository has the community documents GitHub shows to visitors: `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md` and `SUPPORT.md` at the root; issue forms for bug reports and feature requests and a pull request template under `.github/`; the README links to them.
- REQ-125 (implemented): The code of conduct is the Contributor Covenant 2.1 text with its attribution kept; its enforcement contact is the private reporting of the repository, not a personal address.
- REQ-126 (implemented): The security policy says how to report a vulnerability privately (GitHub private vulnerability reporting, never a public issue) and which versions receive fixes.

## Decisions

- Code of conduct text: Contributor Covenant 2.1 (MINOR). A widely used text; its licence (CC BY 4.0) requires the attribution in the file.
- Enforcement contact: the repository's private reporting, so no personal e-mail address is published (MINOR).
- Security fixes: the latest release only (MINOR, assumption: a small project with one maintainer).
- Contributing guide: how to build, run the checks and send a change; it does not describe the internal drafting workflow (MINOR).
- Contributions are under GPL-3.0 (assumption, stated in the guide).

## Known limitations

- Private vulnerability reporting and the issue forms depend on repository settings that only the owner can change in GitHub.
