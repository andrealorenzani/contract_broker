# Business: splash screen (0.6.0)

Each new version of the broker shows its users what changed, once, on the first page they open after the update.

## Users

- **Operators and users of the broker's web pages**: see the new version and its changes after an update.
- **Broker administrators**: see the same splash on the configuration page.

## Requirements

- REQ-131 (implemented): The broker opens a splash screen over the first page a browser loads for each broker version, once per browser per version. A button closes it. The browser remembers the version it has shown.
- REQ-132 (implemented): The splash shows the image `splash_screen.png`, with `Version <full version>` written inside the rectangle from (66,1341) to (945,1449) of the image. Beside the image it lists the changes of this version since the previous version, from its changelog entry. The first version shows no list.
- REQ-133 (implemented): The configuration page opens the same splash as a dialog inside the page, under the same once-per-browser-per-version rule, whichever page the browser opens first.

## Decisions

- Version text: the full version (for example 0.6.0), not only the first two numbers as the example suggested (MINOR).
- Memory: the browser's local storage (MINOR). Clearing the browser data shows the splash again.
- Popup: a dialog inside the page, not a browser window, because pop-up blockers stop windows (MINOR).
- Image: `splash_screen.png` keeps its own background; the transparency rule does not apply to it (MINOR).

## Known limitations

- The text rectangle is fixed to the image as delivered; a new image needs new coordinates.
