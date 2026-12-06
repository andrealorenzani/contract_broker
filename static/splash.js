// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The splash screen: opened once per browser for each version of the broker. It reads no data
// from the server; the only value it keeps is the version it has shown.
"use strict";

(function () {
  const KEY = "contract-broker.splash";
  const dialog = document.getElementById("splash");
  if (!dialog || typeof dialog.showModal !== "function") return;
  const version = dialog.dataset.version;
  try {
    const storage = window.localStorage;
    if (storage.getItem(KEY) === version) return;
    // A browser that cannot keep the version would show the splash on every page: it shows none.
    storage.setItem(KEY + ".probe", "1");
    storage.removeItem(KEY + ".probe");
  } catch (error) {
    return;
  }
  // Both the button and Escape end in the close event.
  dialog.addEventListener("close", function () {
    try {
      window.localStorage.setItem(KEY, version);
    } catch (error) {
      // Nothing to do: the splash may open again.
    }
  });
  for (const button of dialog.querySelectorAll("[data-close]")) {
    button.addEventListener("click", function () {
      dialog.close();
    });
  }
  dialog.showModal();
})();
