# Code: splash screen, project page and community files

Design: [splash](architecture-splash.md), [page and community](architecture-page.md). Requirements: REQ-124 to REQ-126, REQ-131 to REQ-133, REQ-134 to REQ-144.

## Splash screen

- `build.rs` writes `OUT_DIR/splash_changes.rs` (`const CHANGES`) with `src/splash/changes.rs`, a `std`-only module compiled both by the build script (`#[path]`) and, for its tests, by the library. `for_version` takes the top-level bullets of the `## <version>` entry of `releases/<version> - */RELEASE_NOTES.md` when it exists, else of `docs/changelog.md`, skipping `### Quality`. With no other version in either source, and no other release directory, the list is empty (the first version). The build reruns when `docs/changelog.md` or `releases/` changes.
- `src/splash.rs`: `VERSION` (`CARGO_PKG_VERSION`), `IMAGE` (`include_bytes!` of `assets/images/splash_screen.png`, unchanged), `SCRIPT` (`static/splash.js`), `changes()`.
- Every page: `templates/base.html` has `<script src="/static/splash.js" defer>` in the head and `{% include "splash.html" %}` at the end of the body. The values come from `Menu::splash_version()` and `Menu::splash_changes()`, so no page struct changed. The picture is lazy; the text `Version <version>` is an element positioned over the rectangle (66,1341)-(945,1449) with the percentages of `static/style.css` (6.50, 88.75, 86.60, 7.15 of the 1015 x 1511 picture).
- `static/splash.js`: key `contract-broker.splash`; nothing when the stored value is the version, or when storage cannot be read or written; the version is stored in the `close` event, so the button and Escape both count.
- Routes in `ui.rs`: `/static/splash.js`, `/static/splash_screen.png` (`image/png`, one hour).
- Headers (ADR-156): read pages (`web.rs`) now allow `script-src 'self'` and `img-src 'self'`; script pages (`ui.rs`) gain `img-src 'self'`. No inline script anywhere.
- Docker: the `Dockerfile` copies the picture, `docs/changelog.md` and `releases/`; `.dockerignore` keeps only `releases/*/RELEASE_NOTES.md`. The context was checked with a throw-away `COPY . /ctx` build; a full image build was not run.
- Tests: `src/splash.rs` (the list equals the entry, the picture is the file and 1015 x 1511), `src/splash/changes.rs`, `src/ui.rs` (dialog on every page, percentages, list escaped, script), `tests/broker/web.rs::every_page_carries_the_splash_and_the_image_is_the_delivered_file`, and `tests/browser/splash.spec.js` (not counted). `tests/browser/pages.spec.js` records the splash as shown so that it does not block the other checks.

## Project page

- `github_page/`: `index.html`, `style.css`, `images/*.png`, `.nojekyll`. No script, no external resource; a `<meta>` CSP. `.github/workflows/pages.yml` uploads the folder (the owner must set Pages to the GitHub Actions source).
- Pictures: converted once from `assets/images` (the originals stay): flood fill from the border through transparent or near-white pixels (min channel at least 235, spread at most 20) to alpha 0, resize to 800 px wide, quantised to 200 colours, fill again, PNG. Sizes 84 to 180 KB.
- Libraries table: the main libraries only (REQ-141): 15 direct dependencies of the broker, listed in `BROKER_LIBRARIES` of `tests/project_page.rs` (web server, TLS and certificates, database drivers, password hashing, MCP, pages, command line, JSON), with the version of `Cargo.lock`, description and licence from `cargo metadata`, holder from the first `Copyright` line of the package's licence files, the MIT file first (`not stated by the package` when there is none; e-mail addresses left out); and the 6 libraries the Maven plugin ships, from their POMs and jars. Regenerate it at each release.
- Security section (REQ-138): the measures only; the remaining risks are linked (`docs/usage-limitations.md`, `docs/architecture-security.md`), never listed on the page.
- Before the first release the page says that no release exists and links no download. `tests/project_page.rs` switches to the released checks (`/releases/download/v...` links, `for release <version>`) once the text `No release exists yet` is gone.
- Tests: `tests/project_page.rs` (REQ-134 to REQ-143), `tests/page_pictures.rs` (REQ-144, with the `png` dev-dependency).

## Community files

`CODE_OF_CONDUCT.md` (Contributor Covenant 2.1 text fetched from contributor-covenant.org, attribution kept, the contact line replaced by the private reporting of the repository), `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `.github/ISSUE_TEMPLATE/{bug_report,feature_request,config}.yml`, `.github/PULL_REQUEST_TEMPLATE.md`. Test: `tests/community_files.rs` (REQ-124 to REQ-126, including the README links).
