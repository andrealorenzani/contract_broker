# Architecture: splash screen (0.6.0)

Business rules: [splash screen](business-splash.md). Pages and headers: [configuration page](architecture-config-page.md).

## Assets embedded in the binary

- `assets/images/splash_screen.png` (1015 x 1511 pixels, 1.2 MB) is embedded with `include_bytes!` and served at `/static/splash_screen.png` (`image/png`, cached one hour). It is not resized or changed, because the text rectangle of REQ-132 refers to the image as delivered.
- `static/splash.js` is embedded with `include_str!`, like `static/app.js`.
- The splash markup is the template partial `templates/splash.html`, included by `templates/base.html`, so every page carries it.
- The version shown is the package version (`CARGO_PKG_VERSION`), full, for example `0.6.0`.

## Changes text (build time)

- `build.rs` writes `OUT_DIR/splash_changes.rs`: the version, and a constant list of strings written as Rust string literals (escaped by Rust's `Debug` format). It reruns when `docs/changelog.md` or `releases/` changes.
- Source, first found: `releases/<version> - <name>/RELEASE_NOTES.md` (the frozen notes of the release), else the entry `## <version> — <date>` of `docs/changelog.md`.
- Lines taken: the top-level bullets (`- `) of every section except `### Quality`. Sub-bullets and headings are not shown.
- No list when no earlier version exists in the changelog or in `releases/` (the first version shows no list, REQ-132).
- A version above the first one with no source gives an empty list; a test reports it (REQ-132).

## Display

- A `<dialog>` element in the partial. The image has `loading="lazy"`, so it is fetched only when the dialog opens.
- The text `Version <version>` is an absolutely positioned element over the rectangle of the image, as percentages of the image: left 6.50 % (66 / 1015), top 88.75 % (1341 / 1511), width 86.60 % (879 / 1015), height 7.15 % (108 / 1511). The image box keeps the aspect ratio 1015 / 1511, so the text stays on the rectangle at any width. The text is HTML, not part of the picture.
- The changes sit beside the image on wide screens and below it on narrow ones; a long list scrolls inside the dialog.
- The dialog has a close button. Escape closes it too (native behaviour of the dialog).

## Once per browser per version

- `static/splash.js` reads the local storage key `contract-broker.splash`. When it equals the version written on the dialog (attribute `data-version`), nothing is shown. Otherwise it calls `showModal()`.
- The version is written when the dialog closes (button or Escape), in its `close` event.
- If the storage cannot be read or written (disabled storage, private mode), the splash is not shown.
- The memory is per browser and per origin (scheme, host and port). The HTTPS listener and the plain loopback listener (0.6.1) are different origins, so a browser may see the splash once on each.
- Clearing the browser data shows it again.
- The configuration page uses the same partial and script: whichever page the browser opens first records the version.

## Security

- The changes text is escaped by the template engine; it comes from the repository at build time, not from a request.
- The script reads no server data; the only stored value is a version string under a fixed key.
- Headers of every HTML page (ADR-156): `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`. Read pages now allow `script-src 'self'` (one file) and `img-src 'self'` (the splash image); no inline script is allowed anywhere.

## Tests

- Rust (`src/splash.rs`, `src/ui.rs`): the partial and the script on every page, the `data-version` value, the percentages of the text rectangle, the first version without list, the list equal to the changelog entry, the configuration page with the partial, the image route bytes equal to the file.
- Browser (`tests/browser/pages.spec.js`, Playwright): shown once per version, closed by the button and by Escape, not shown again, shown again after a version change, the configuration page dialog.

## Decisions (0.6.0)

- Image embedded unchanged (ADR-152). Text as an overlay, not baked into the picture (ADR-154).
- Changes from the release notes or the changelog, at build time (ADR-153).
- Script and partial on every page; read pages gain one script (ADR-155, amends ADR-045 and ADR-014 in part, ADR-156).
- Storage failure hides the splash; the origin limit is accepted (ADR-157).
- List rule: top-level bullets, no list for the first version (ADR-158).

## README picture (2.0.1, planned)

- The README shows the same picture at the start of its introduction, floated on the right with the text beside it: `assets/images/splash_readme.png`, a 360 pixel copy made from `assets/images/splash_screen.png` (ImageMagick), shown at 180 pixels wide with `align="right"`.
- The copy is for the README only; the broker keeps the original, so the text rectangle above is unchanged.
- If GitHub does not keep the float, the picture is removed (REQ-204).

## Limits

- The text rectangle is fixed to the image as delivered; a new image needs new coordinates.
- The changes are the changelog bullets as written; they carry requirement ids and file names (decided by the user, option A).
- The image adds 1.2 MB to the binary and to the container image.
