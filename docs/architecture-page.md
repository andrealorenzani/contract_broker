# Architecture: project page and community documents (0.6.0)

Business rules: [project page](business-page.md), [community documents](business-community.md).

## Community documents

- At the repository root: `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`.
- Under `.github/`: `ISSUE_TEMPLATE/bug_report.yml`, `ISSUE_TEMPLATE/feature_request.yml`, `ISSUE_TEMPLATE/config.yml` (blank issues off, security reports sent to the private channel), `PULL_REQUEST_TEMPLATE.md`.
- The code of conduct is the Contributor Covenant 2.1 text, copied from its official source, with its attribution. Its contact is the private reporting of the repository, not an address.
- The security policy points to GitHub private vulnerability reporting and to the latest release as the only one that gets fixes.
- No file contains a personal address. The README links to the four root documents (documenter).
- Owner settings, made by the owner: private vulnerability reporting on, issues on for the forms.

## The project page

Files, all tracked in `github_page/`:

- `index.html`: the whole page, one static document.
- `style.css`: the only stylesheet.
- `images/`: the page pictures (PNG).
- `.nojekyll`: an empty file that stops Jekyll processing.
- `github_page/after release.md` is git-ignored: it holds the release text, never published as such.

Rules of the page:

- No JavaScript, no inline script, no web font, no external resource except the links. The `<meta http-equiv="Content-Security-Policy">` allows `default-src 'none'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'`, because GitHub Pages sends no headers of its own.
- The timeline needs no script: a horizontal flex row with overflow scroll, the newest version on the left, the scroll reaches 0.0.1.
- Each section has one picture (with alt text), one short paragraph and its list.

## How the page is generated

- At each release, from the release text of `github_page/after release.md` (git-ignored, written during the release). The page points to the last release only.
- Release link `https://github.com/andrealorenzani/contract_broker/releases/tag/v<version>`; asset names and links taken from the published release, never invented. Before the first release the release and download entries say that no release exists yet.
- Timeline: the entries of `docs/changelog.md` and the `releases/*/RELEASE_NOTES.md` files, one item per version from 0.0.1.
- Libraries: the direct dependencies of the broker from `cargo metadata --format-version 1` (licence and repository fields), the Maven plugin's direct dependencies from its POM and resolved metadata. The copyright holder is read from the package's licence or notice file. When the package does not state one, the page says `not stated by the package`.
- Footer date: the day of generation (`date`).

## Pictures (REQ-144)

- Sources: `assets/images/contract_testing.png`, `maven_to_spring.png`, `incident_impact.png`, `security.png` (page); `splash_screen.png` stays as delivered (splash, not a page picture).
- Measured by the architect (read only, Pillow): 30 to 60 % of the pixels already have alpha 0. Opaque pixels that are near-white and connected to the border are 20 (contract testing), 11 (incident impact), 8 (maven to spring) and 8 (security). So the white outside is nearly transparent already; the conversion must still guarantee it.
- Conversion, once, with the output committed:
  1. Flood fill from every border pixel through opaque pixels with `min(R,G,B) >= 235` and `max - min <= 20`; those pixels get alpha 0. White inside the picture (the paper of the contract picture) is not connected to the border and stays.
  2. Resize to at most 800 pixels wide, keeping the ratio and the alpha channel.
  3. Save as PNG with metadata stripped and the best compression.
  Tools: Pillow for steps 1 and 2 (a one-off, not a project dependency), or ImageMagick for step 2 (`convert in.png -strip -resize 800x800\> out.png`).
- Targets (assumption, to measure): each page picture at most 300 KB, all pictures at most 1.5 MB, no external request.
- Check in Rust (`tests/page_pictures.rs`): decode each picture with the `png` crate (dev-dependency), require an alpha channel, zero border-connected opaque near-white pixels, width at most 800.

## Pages workflow

- `.github/workflows/pages.yml` exists: on a push to `main` that changes `github_page/**` or the workflow, it uploads `github_page` as the Pages artifact and deploys it (`actions/configure-pages`, `actions/upload-pages-artifact`, `actions/deploy-pages`, actions pinned by commit).
- Owner setting, made by the owner: Settings → Pages → Source: GitHub Actions. Branch sources serve only `/` or `/docs`, so `github_page/` needs the artifact route.
- Expected address (assumption, check after the first deploy): `https://andrealorenzani.github.io/contract_broker/`.
- The gate is the Rust test suite on the files (below); the workflow itself is not tested.

## Tests

- `tests/community_files.rs` (REQ-124 to REQ-126): the files exist with their headings, the Covenant 2.1 marker and attribution, no e-mail address, the README links.
- `tests/project_page.rs` (REQ-134 to REQ-143): title first, the Download link just after it pointing to `#downloads`, the sections in the outline order, one picture and at most 80 words per paragraph, the footer wording, no forbidden term (list in `scripts/docs-check.sh`), no `<script`, only allowed external links, every timeline version found in the changelog or in the release notes.
- `tests/page_pictures.rs` (REQ-144): see Pictures.

## Decisions (0.6.0)

- Static HTML and CSS, no JavaScript, no build step (ADR-163).
- Deployment by the existing artifact workflow, not a branch (ADR-164).
- Pictures converted once: flood fill from the border and a width of 800 pixels; the splash is not converted (ADR-165).
- Page facts checked by tests against the changelog and release notes; no fact from memory (ADR-166).

## Security section (0.6.1, REQ-138; wording rewritten at 1.0.1, planned: plain loopback HTTP off by default, ADR-190)

- The section says what was considered: every connection that leaves the machine is HTTPS (REQ-145); one team token per team for writes; reads open without a token; plain HTTP only on the same machine, stated as the accepted risk; the local certificate made by the command (REQ-146) and the double-click start; the accepted risks in plain words (same-machine plain HTTP, leaked token, open reads, self-signed certificate, public initial administrator).
- The text is fixed by the business list; a test checks the section's key statements against it.

## Limits

- The page is regenerated at release; between releases it shows the last release.
- The Libraries section lists direct dependencies only (short page).
- The owner settings above must be made once; without them the workflow deploys nothing.

## Generated tables (1.1.0, planned)

- The library table and the timeline of the page are written by `scripts/page-data.py` (Python 3, standard library only) from the POMs, `Cargo.toml` and the changelog, between the markers `<!-- generated:libraries -->` and `<!-- generated:timeline -->` (REQ-180, ADR-219). The page keeps no script. A test compares the marked blocks with the script output and finds no version typed by hand.
