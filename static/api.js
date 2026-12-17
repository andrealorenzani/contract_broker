// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The button that adds external APIs to the table of APIs, for who may import them.
"use strict";

// The import of API files, offered to who may do it. The broker checks every request.
const FILES_MAX = 500;
const FILE_BYTES_MAX = 10 * 1024 * 1024;
const SERVICE_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,99}$/;

// What a chosen file would be imported as, or why it is refused.
function importEntry(file) {
  const found = /^(.*)\.(json|yaml|yml)$/i.exec(file.name);
  const entry = { file, name: file.webkitRelativePath || file.name };
  if (!found) return { ...entry, refused: "not a .json, .yaml or .yml file" };
  if (!SERVICE_NAME.test(found[1])) return { ...entry, refused: "not named after a service" };
  if (file.size > FILE_BYTES_MAX) return { ...entry, refused: "larger than 10 MiB" };
  return { ...entry, service: found[1], format: found[2].toLowerCase() === "json" ? "json" : "yaml" };
}

function outcome(name, text, failed) {
  const item = element("li", name + ": " + text);
  item.className = failed ? "fail" : "";
  byId("import-outcome").append(item);
}

async function stored(service, version) {
  try {
    await call("GET", "/services/" + segment(service) + "/versions/" + segment(version) + "/endpoints");
    return true;
  } catch (failure) {
    if (failure.code === "not_found") return false;
    throw failure;
  }
}

async function importFiles() {
  const version = byId("import-version").value.trim();
  const files = [...byId("import-files").files, ...byId("import-folder").files];
  if (!files.length) throw new Error("choose files or a folder");
  if (files.length > FILES_MAX) throw new Error("at most " + FILES_MAX + " files in one import");
  byId("import-outcome").replaceChildren();
  const entries = files.map(importEntry);
  const wanted = entries.filter((entry) => !entry.refused);
  for (const entry of wanted) {
    if (wanted.some((other) => other !== entry && other.service === entry.service)) {
      entry.refused = "more than one file for the service " + entry.service;
    }
  }
  for (const entry of entries.filter((entry) => entry.refused)) {
    outcome(entry.name, "refused: " + entry.refused, true);
  }
  const accepted = entries.filter((entry) => !entry.refused);
  if (!accepted.length) return;
  const replaced = [];
  for (const entry of accepted) {
    if (await stored(entry.service, version)) replaced.push(entry.service + " " + version);
  }
  const question = "Import " + accepted.length + " definition(s) in version " + version + "?"
    + (replaced.length ? "\nThis replaces the stored definition of:\n" + replaced.join("\n") : "");
  if (!confirm(question)) return;
  await signedIn();
  for (const entry of accepted) {
    try {
      const { notes } = await call(
        "PUT",
        "/admin/services/" + segment(entry.service) + "/versions/" + segment(version) + "/import",
        { format: entry.format, document: await entry.file.text() });
      outcome(entry.name, ["imported as " + entry.service + " " + version, ...notes].join("; "));
    } catch (failure) {
      outcome(entry.name, "refused: " + failure.message, true);
    }
  }
  // The table is made by the server: a link reads it again, so the outcome stays visible.
  const list = byId("import-outcome");
  list.parentElement.querySelector(".import-reload")?.remove();
  const again = document.createElement("a");
  again.className = "import-reload";
  again.href = "/api";
  again.textContent = "Show the updated table";
  list.after(again);
}

byId("import-open")?.addEventListener("click", () => {
  const form = byId("import-form");
  form.hidden = !form.hidden;
  byId("import-open").setAttribute("aria-expanded", String(!form.hidden));
});
byId("import-form")?.addEventListener("submit", (event) => {
  event.preventDefault();
  attempt(importFiles);
});
