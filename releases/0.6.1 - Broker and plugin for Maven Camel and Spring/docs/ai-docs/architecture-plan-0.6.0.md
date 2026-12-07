# PLAN 0.6.0 (planned, not built) — community documents, standalone Camel and XML routes, splash screen, project page

Scope: REQ-124 to REQ-144 (docs/business-community.md, business-camel.md § 0.6.0, business-splash.md, business-page.md). ADR-152 to ADR-168 in ai-docs/architecture.md. Human docs: docs/architecture-camel.md, architecture-splash.md, architecture-page.md (community inside it), architecture-security.md (0.6.0 additions), architecture-config-page.md (CSP and read-page text), architecture-quality.md (png dev-dependency).

## Facts measured at the PLAN (read only)

- Pictures in assets/images: PNG RGBA; sizes 0.86 to 1.25 MB; splash 1015 x 1511, rectangle (66,1341)-(945,1449) inside its cream box; transparent pixels 30 to 60 %; opaque near-white pixels connected to the border: contract_testing 20, incident_impact 11, maven_to_spring 8, security 8, splash 0.
- No existing `github_page/`; `.github/workflows/pages.yml` exists (artifact upload of `github_page`, deploy on push to main).
- `releases/` is empty; no git tag; changelog holds every version 0.0.1 to 0.6.0.
- Dockerfile copies only Cargo files, build.rs, src, migrations, templates, static; `.dockerignore` excludes everything else (`*`).
- CSP: read pages `default-src 'none'; style-src 'self'` (web.rs CSP, set by security_headers unless the page sets one); script pages `ui.rs` CSP with script-src self, no img-src.
- Plugin gate: `AbstractContractMojo.requireSpringBoot3()` (Spring Boot 3+ required, message "only Spring Boot 3.x or later is").
- ProjectAnalyzer.analyse(classesDirectory, classpath, service, version) -> Result(endpoints, clients, warnings, alias); ClientAnalyzer.analyse(ProjectClasses, ApplicationConfig) scans all classes; ApplicationConfig.resolvePlaceholders for `{{key}}`.
- `png` crate: 0.18.1, MIT OR Apache-2.0, rust-version 1.73 (cargo info).

## Ordered steps for the principal engineer

Batch A (independent, any order):
1. Community files (REQ-124, REQ-125, REQ-126): CONTRIBUTING.md, SECURITY.md, SUPPORT.md at the root; code of conduct = Contributor Covenant 2.1 text fetched from its official site (verify the text and its CC BY 4.0 attribution; never from memory); `.github/ISSUE_TEMPLATE/bug_report.yml`, `feature_request.yml`, `config.yml` (blank issues off, contact link to private security reporting), `.github/PULL_REQUEST_TEMPLATE.md`. No personal address. Test: tests/community_files.rs (covers REQ-124, REQ-125, REQ-126).
2. Plugin gate (REQ-017 rewritten, REQ-130): replace requireSpringBoot3 with the acceptance table of docs/architecture-camel.md (camel-api version from project artefacts). Messages: Camel 3 refused ("Apache Camel 3 is not supported: only Camel 4"); neither: "neither Spring Boot 3.x nor Apache Camel 4 is used"; Spring Boot < 3 without Camel 4: message as before. Update ConfigurationTest (covers REQ-017, REQ-130).
3. Standalone Camel 4 fixture (REQ-127): contract-analysis test compiles a plain Java project with a RouteBuilder (camel-core-model/camel-api test scope, no Spring) and asserts the to/toD calls and a REST DSL endpoint (covers REQ-127). If the fixture shows a Spring dependency in the analysis, stop and report it as a deviation.

Batch B (Camel XML, sequential):
4. XML route reader (REQ-128): new class in contract-analysis clients package (e.g. XmlRoutes): finds `.xml` under the classes directory, recognises Camel-namespace route elements, hardened DOM (disallow-doctype-decl, external entities and XInclude off, 1 MiB limit), `to`/`toD` URIs with ApplicationConfig.resolvePlaceholders, `rest` verbs with param/outType/type/consumes/produces into the existing RestOperation and call records; wire into ClientAnalyzer. Tests: CamelXmlTest (Spring beans file with camelContext, standalone routes file, rest XML, `{{key}}` URI, DOCTYPE with external entity refused with a warning, oversize file skipped with a warning). Covers REQ-128.
5. XML provider link (REQ-129): ASM visitor collects LDC string constants and @ImportResource values per class; link rules of docs/architecture-camel.md; nearest decorated class via the existing Provider logic; unlinked file -> undeclared default. Tests: nearest wins, @ContractServiceName alias, unlinked file gives the strict default. Covers REQ-129.

Batch C (splash, Rust):
6. Build script (REQ-132): build.rs reads `releases/<version> - */RELEASE_NOTES.md` else the changelog `## <version> ` entry; writes OUT_DIR/splash_changes.rs (version, list of bullet strings via Debug formatting); no list when no earlier version exists; rerun-if-changed on docs/changelog.md and releases. std only, no crate.
7. Splash module (REQ-131, REQ-132, REQ-133): src/splash.rs (include_bytes! of assets/images/splash_screen.png, include of the generated list, the version); templates/splash.html partial (dialog, data-version, lazy img, overlay text with the percentages 6.50 / 88.75 / 86.60 / 7.15, list); base.html includes the partial and `<script src="/static/splash.js" defer>` on every page; static/splash.js (localStorage key `contract-broker.splash`, showModal when different, store on close, nothing when storage throws); routes `/static/splash.js` and `/static/splash_screen.png` (bytes, image/png) in ui.rs; the splash view reaches every page context (preferred: a field of Menu, or the PE adds it to each page struct).
8. CSP (ADR-156): web.rs CSP for read pages becomes `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`; ui.rs scripted CSP gains `img-src 'self'`. Existing tests asserting the CSP string are updated to the new value (not weakened); the no-inline-script test stays.
9. Rust tests (covers REQ-131, REQ-132, REQ-133) in src/splash.rs and src/ui.rs: partial and script on every page, data-version equals the package version, percentages, first version has no list, list equals the changelog entry for the version, configuration page includes the dialog, image route returns the file bytes.
10. Browser test (not counted in feature coverage): tests/browser/pages.spec.js: shown once, closed by button and by Escape, not shown after reload, shown again after a version change in storage, configuration page dialog once.
11. Docker: Dockerfile COPY of assets/images/splash_screen.png, docs/changelog.md and the release notes; `.dockerignore`: `!assets`, `!docs/changelog.md`, re-include `releases` and only `releases/*/RELEASE_NOTES.md` (exclude `releases/*/*` first, then `!releases/*/RELEASE_NOTES.md`). Verify with a docker build when the PE has Docker (or report).

Batch D (project page, static):
12. Page pictures (REQ-144): convert contract_testing, maven_to_spring, incident_impact, security to github_page/images/*.png: flood fill from border (min channel >= 235 and max-min <= 20 -> alpha 0), resize to at most 800 px wide, strip, PNG. Keep the originals in assets/ unchanged. Test: tests/page_pictures.rs with png 0.18.1 dev-dependency (covers REQ-144): alpha present, no border-connected opaque near-white pixel, width <= 800, size <= 300 KB each.
13. Page (REQ-134 to REQ-143): github_page/index.html and style.css as docs/architecture-page.md: title, Download link to #downloads just after the title, links (latest release, page, latest main build), introduction with contract_testing, `Thought for Maven and Spring` (exact heading), `Incident tracking`, `Security`, timeline (newest on the left, CSS scroll), Downloads (names from the release; before the first release: "no release exists yet"), Libraries (direct dependencies: cargo metadata for Rust, POM for the plugin; holder "not stated by the package" when absent), footer wording of REQ-142, `.nojekyll`. No script, no external resource. Test: tests/project_page.rs (covers REQ-134 to REQ-143): structure, word counts (<= 80 per paragraph), one picture per section, footer, forbidden terms (scripts/docs-check.sh list), links allowed, timeline versions present in changelog or release notes.
14. Pages workflow: keep .github/workflows/pages.yml; check its paths after the page exists. Owner setting to report in the final report.

Batch E:
15. Java and Rust test annotations: every REQ-124..144 implemented has `// covers:` in tests (feature coverage 100%).
16. The principal engineer runs the suite once at the end (cargo fmt --check, clippy -D warnings, cargo test, coverage.sh --fail-under 85, java-coverage.sh --fail-under 85, feature-coverage.sh) and reports line coverage and feature coverage.

## Tests per requirement

- REQ-124 to REQ-126: tests/community_files.rs.
- REQ-127: contract-analysis CamelStandaloneTest (fixture without Spring).
- REQ-128: CamelXmlTest.
- REQ-129: CamelXmlProviderTest (nearest wins, alias, unlinked).
- REQ-130 and REQ-017: ConfigurationTest.
- REQ-131 to REQ-133: src/splash.rs and src/ui.rs tests; browser spec (support).
- REQ-134 to REQ-143: tests/project_page.rs.
- REQ-144: tests/page_pictures.rs.

## NFR targets (0.6.0, assumptions until measured)

- Binary growth at most 1.3 MB (splash image as delivered); no new runtime crate; MSRV 1.100 unchanged; Java 17 bytecode unchanged.
- Pages: no script on the project page; each picture at most 300 KB; all pictures at most 1.5 MB.
- Broker pages: one extra request for splash.js; the splash image only when the dialog opens (lazy).
- Plugin: XML reading adds one directory walk over the classes directory; files over 1 MiB skipped.

## Security (0.6.0)

- XML: no DOCTYPE, no external entity, no XInclude, size limit; failures are warnings.
- Splash: escaped text, fixed storage key, version string only; CSP changes listed in ADR-156.
- Project page and community: public static content; no personal address; no internal workflow text; facts from changelog and release notes; no secret.
- Supply chain: png as dev-dependency only (MIT OR Apache-2.0); cargo deny licence list covers both.

## Risks and open points

- Splash list text (decided, option A): changelog bullets carry requirement ids and file names; accepted by the user.
- Camel 3 refusal changes the build result of a Spring Boot 3 project with Camel 3 (business REQ-130 asks for it; the owner should know).
- The release notes source for the splash exists only after the first release that keeps `releases/`; until then the changelog entry is used. Release step 4 cleans the changelog after the snapshot, so the tagged source must keep the release notes (collect-release.sh writes them before the tag).
- Docker build context changes (Dockerfile and .dockerignore) must be checked by a real image build.
- The page's Libraries copyright holder may be absent from packages: "not stated" is the fallback, not a guess.
- The owner must enable GitHub Pages with source GitHub Actions and private vulnerability reporting; without them the page and the security reporting do not work.
- Browser storage is per origin: the HTTPS and plain token listeners show the splash once each.

## Decisions (TECHNICAL, decided here; reasons in the architecture notes)

- Splash picture embedded as delivered; text as an HTML overlay with the business percentages.
- Changes from the release notes or the changelog at build time (no runtime file; the container has none).
- Splash script on every page; read pages get script-src self and img-src self; the no-JS promise of the read pages is amended to "one script for the splash" (ADR-045/ADR-014 amended in part).
- Camel 3 refused when Camel 4 is absent, even with Spring Boot 3.
- XML provider link by ImportResource or by constant path plus a Camel type in the class.
- Page: static HTML, CSS-only timeline, deployment by the artifact workflow (branch sources cannot serve github_page/).
- Page pictures: flood fill from the border and 800 px width; originals unchanged.

## Decided by the user

- Splash list text: option A, the changelog bullets as written (user answer at REFINE 1). No further change to the documenter's rules; the list carries the bullets of the version's entry (or of its release notes), REQ ids and file names included.

## Future work (for the roadmap)

- Splash coordinates are tied to the delivered image; a new picture needs new coordinates.
- Image size: a lossless recompression of splash_screen.png would shrink the binary; not done (coordinates unchanged if the size is kept).
- Camel YAML DSL, Camel components beyond camel-http, Camel 3 analysis: still postponed.
- Page translations and a generated page (the page is hand-written per release in 0.6.0).
