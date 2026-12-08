# Business: project page (0.6.0)

The project page in `github_page/` is the first thing a visitor of the project sees. It must catch attention in a few seconds: short sections, one picture per section, and the links a visitor needs (download, latest release, source, latest build). It is regenerated at each release and shows the last release.

## Users

- **Visitors** who want to know what the project is, why it matters and how to get it.
- **Potential users and contributors** who want to see the security stance, the history and the licence.

## Requirements

- REQ-134 (implemented): The page opens with the title `contract_broker` and, just after it, a Download link to the Downloads section. Below it: links to the latest release, to the project page and to the latest build of the main branch. With no release yet, the release and download entries say that no release exists yet and do not point to a missing file.
- REQ-135 (implemented): The introduction, with the picture `contract_testing.png`, says in a few lines why contract testing matters more now that code and interfaces change quickly, with tools that write code for people, and what the project wants to achieve: one place for the contracts of all services, a build that fails on a break, and a map of who depends on whom.
- REQ-136 (implemented): The section `Thought for Maven and Spring` (heading kept as written) says that the project started as a Maven plugin and a Spring annotation (`@ContractProvider`), and what was added later: the database engines, the outage and broken-contract history, teams, the Apache Camel and HTTP library support, and the configuration page. Picture `maven_to_spring.png`.
- REQ-137 (implemented): The section `Incident tracking` with the picture `incident_impact.png` says that the project is not only contract testing: it keeps a map of services and their calls, marks services faulty, and shows the impact (the services that depend on a faulty one, their severity and the affected endpoints) through the REST API and MCP.
- REQ-138 (implemented): The section `Security` says what was considered about security and TLS: every connection that leaves the machine encrypted with HTTPS (REQ-145); a token per team for writes; reads open without a token; passwords, session cookies and tokens sent over HTTPS, and over plain HTTP only on the same machine, on loopback `127.0.0.1`, which is off by default and switched on by the operator; HTTPS with an own certificate; the local certificate set made by the broker command (REQ-146: a certificate authority (CA) certificate, which browsers and clients trust, and a server certificate signed by it, which the broker serves) and by the double-click start. The accepted risks are not on the page; they are stated in the usage limitations and in the security architecture. Picture `security.png`.
- REQ-139 (implemented): The timeline lists every version from the first one (0.0.1) to the latest, each with its changes taken from the changelog entries and the release notes (never invented). It is horizontal, opens at the newest version and can be scrolled back to the first.
- REQ-140 (implemented): The Downloads section lists every artefact of the latest release, named as the release names it: the executables for Linux, macOS and Windows, the container image, the Java artefacts (Maven plugin and its libraries) and the Maven Central coordinates when they are published.
- REQ-141 (implemented): The Libraries section lists the most important libraries of the broker and of the Maven plugin (the ones that define its behaviour: web server, database drivers, TLS and certificates, password hashing, analysis and Maven libraries), each with what it is for, its copyright holder and its licence, taken from the library's own metadata and never from memory.
- REQ-142 (implemented): The footer reads: `Page updated on <day month year> for release <version>.` then `Copyright (C) <year> Andrea Lorenzani.` then `Released under the GNU General Public License v3.0. See LICENSE, and the source code on GitHub.` The name links to andrealorenzani.github.io, LICENSE and the source code link to the repository. Before the first release the phrase `for release <version>` is replaced by `before the first release`.
- REQ-143 (implemented): The page is short: the first screen holds the title, the links and the introduction; each section has at most one picture and one paragraph of about 80 words or fewer besides its list; the page never mentions the internal workflow.
- REQ-144 (implemented): Every picture of the page is a PNG with a transparent background: the white outside the picture is made transparent. The splash screen is not part of the page rule.

## Page outline

Title and links, introduction, `Thought for Maven and Spring`, `Incident tracking`, `Security`, timeline, Downloads, Libraries, footer.

## Decisions

- Source pictures: the files in `assets/images/` are PNG (`contract_testing.png`, `incident_impact.png`, `security.png`, `maven_to_spring.png`, `splash_screen.png`); the names given as `.jpeg` in the request are read as these files (MINOR).
- Heading `Thought for Maven and Spring` is kept exactly as written in the request; the owner may correct it (MINOR).
- Introduction wording: the request's words about the current era of code-writing tools are written as "tools that write code for people", because the project keeps such terms out of the page and the human docs (MINOR, to confirm).
- Timeline direction: horizontal, opened at the newest end (MINOR; the request said "scrolled to the end").
- Libraries: direct dependencies only, to keep the section short (MINOR).
- Timeline source: the changelog until its entries are released, then the release notes kept with each release (MINOR).
- Testing: the page and community requirements are checked by a Rust test that reads the files, so that the feature coverage stays at 100% (assumption).

## Known limitations

- The page is generated at release; between releases it shows the last release and the date of that release.
- GitHub Pages must be enabled in the repository settings by the owner (external setting).

## Requirements (1.1.0)

- REQ-180 (implemented): The libraries table and the timeline of the project page are produced by a script from the POMs, `Cargo.toml` and the changelog, not typed by hand. Accepted when the script's output lists the library versions of the POMs and the release entries of the changelog, and a test finds no version typed in the page source that the script did not produce.
