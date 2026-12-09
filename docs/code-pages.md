# Code: interface, splash screen, project page and community files

Design: [splash](architecture-splash.md), [page and community](architecture-page.md). Requirements: REQ-124 to REQ-126, REQ-131 to REQ-133, REQ-134 to REQ-144.

## Interface

- Layout (`templates/base.html`): top menu (`aria-current` on the open entry, Teams a dropdown), the database line, then `main` with an optional side menu (`side_menu.html`) drawn from `Menu::side`. A handler sets both with `Menu::at(section, areas)`. No heading repeats the name of a menu entry.
- Areas, each a page of its own: `/teams`, `/teams/{team}`; `/history/outages`, `/history/broken`, `/history/changes` (administrators; `/history` redirects to the first); `/config/{teams,users,running,database,startup,certificates}` (`ui.rs:AREAS` gives name, icon and right; `/config` redirects to the first allowed, a forbidden area is 403, anonymous goes to `/login`). Map and API have one area; `/api/reference` belongs to the API entry.
- Configuration templates are one file per area (`config_<area>.html`) included by `config.html`; set-up and the database area share `database_fields.html`.
- Scripts: `static/app.js` holds the shared helpers and is loaded first; `account.js`, `config.js` (also set-up and the team assignment), `map.js`, `api.js`, `reference.js`, `service.js` (only for who may mark a fault) load only on their pages. Text goes in with `textContent` only. A new script is added to `ui.rs:SCRIPTS`.
- Style (`static/style.css`): colours are custom properties, dark under `prefers-color-scheme: dark`; the side menu becomes a wrapping strip below 720 px; tables with columns sit in `div.scroll`. No inline style or script (content security policy).
- Icons: `<symbol>` sprite in `templates/icons.html`, used as `<svg class="icon" aria-hidden="true"><use href="#i-name"/></svg>`, always beside a text.
- Tests: `ui.rs` unit (each area page, icons, scripts), `tests/broker/{teams,web}.rs` (rights, redirects, side menus), `tests/browser/pages.spec.js` (also 320 px wide) and `service.spec.js` (reference, hostile document, fault from the service page and the map).

## API reference

- `/api/reference?service=&version=` (readers; version defaults to the newest with a document). `static/reference.js` draws the document returned by the open API: operations by tag (`default` last), parameters, request body, responses with headers, an example and a schema tree for each body, the named schemas, and the consumers of each operation (from `/map`). `#GET /path` in the address opens one operation (parameter names are ignored).
- Not Swagger UI: no library is bundled and no request can be sent. Properties and paths show in alphabetical order, as the broker stores them.
- The document is untrusted: text nodes only, no link or load from its addresses, only `#/` references (own members only), limits of 8 nested levels, 2000 schema rows per operation, 1000 operations and schemas; operations and schemas are drawn when first opened.
- `tests/browser/orders-api.json` is the sample document of the Rust and browser tests.
- The service part of the reference has four buttons (`Service page`, `On the map`, `Endpoint list`, `Full document (JSON)`), cloned from a template of `reference.html`.
- The API page offers writers and administrators `Add external API` (`static/api.js`): files or a folder (at most 500), one request for each file; the file name without extension is the service; the page lists what will be replaced and asks first; each file's outcome is shown by its name.

## Service page and fault mark

- `src/web/service.rs` builds the page: header (state, test badge, notifications), links (map, reference, both histories, team), the fault area, the folded section of the last five verification runs with `See all` (`/services/{service}/runs`, 100 a page; disabled with five runs or fewer), and the folded section with latest version, versions, deployments, callers and callees. The test badge comes from the latest run of each consumer: `All tests pass`, `Not all tests pass`, `All consumers broken`, `No test results` (`verification::badge`). A finding is client input: only known service names and well-formed versions become links.
- Writers and administrators get the folded `Report as faulty` form (severity `HIGH` unless the service has another, description of at most 500 characters); the map's side panel has the same fields, lists every faulty service with its description, and badges the node with the severity. `/map?service=x` shows `x` with its direct neighbours; `/history/outages` and `/history/broken` take `?service=`.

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
- Generated blocks: `scripts/page-data.py` (Python 3.11 or later, standard library) writes the libraries tables and the timeline between the `<!-- generated:... -->` and `<!-- end:... -->` comments of `index.html`. Run it after a library update and when the page is regenerated for a release (it takes the newest release; `--release` chooses another); `--check` compares against the release the page names. Versions come from `Cargo.lock`, `java/pom.xml` and the release notes; the words (library descriptions, holders, licences, one sentence per version) are in the script. A released version without a sentence gets a line of its release notes: write one.
- Libraries table: the main libraries only (REQ-141): 15 direct dependencies of the broker, listed in `BROKER_LIBRARIES` of `tests/project_page.rs` (web server, TLS and certificates, database drivers, password hashing, MCP, pages, command line, JSON), with the version of `Cargo.lock`, description and licence from `cargo metadata`, holder from the first `Copyright` line of the package's licence files, the MIT file first (`not stated by the package` when there is none; e-mail addresses left out); and the 6 libraries the Maven plugin ships, from their POMs and jars.
- Release window: `/release` writes the snapshot of version V, commits and tags it, moves to the next major and only then regenerates the page. While the version in `Cargo.toml` is the newest snapshot, the tests accept a page for that release or the one before (timeline up to the release the page names); once the version has moved on, only the newest. The states are simulated in `tests/project_page.rs` with invented releases. A library update during a release is followed by `scripts/page-data.py` before the snapshot is made: after it, writing takes the new release (pass `--release` for the one the page names).
- Security section (REQ-138): the measures only; the remaining risks are linked (`docs/usage-limitations.md`, `docs/architecture-security.md`), never listed on the page.
- Before the first release the page says that no release exists and links no download. `tests/project_page.rs` switches to the released checks (`/releases/download/v...` links, `for release <version>`) once the text `No release exists yet` is gone.
- Tests: `tests/project_page.rs` (REQ-134 to REQ-143, REQ-180; needs `python3`), `tests/page_pictures.rs` (REQ-144, with the `png` dev-dependency).

## Community files

`CODE_OF_CONDUCT.md` (Contributor Covenant 2.1 text fetched from contributor-covenant.org, attribution kept, the contact line replaced by the private reporting of the repository), `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `.github/ISSUE_TEMPLATE/{bug_report,feature_request,config}.yml`, `.github/PULL_REQUEST_TEMPLATE.md`. Test: `tests/community_files.rs` (REQ-124 to REQ-126, including the README links).
