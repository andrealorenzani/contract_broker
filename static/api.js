// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The endpoint list of the API page, with its filters.
"use strict";

// The query of the API page: the filled filters only.
function endpointQuery(values) {
  return new URLSearchParams(
    Object.entries(values).filter(([, value]) => value !== "")).toString();
}

function methodBadge(method) {
  const node = element("span", method);
  node.className = "method " + method.toLowerCase();
  return node;
}

// The reference of the version of an entry, and of its one operation.
const referenceOf = (entry) =>
  "/api/reference?service=" + segment(entry.service) + "&version=" + segment(entry.version);
const operationAddress = (entry) =>
  referenceOf(entry) + "#" + segment(entry.method + " " + entry.path);

function apiFilters() {
  return Object.fromEntries(new FormData(byId("api-filters")));
}

async function showEndpoints() {
  const query = endpointQuery(apiFilters());
  history.replaceState(null, "", query ? "/api?" + query : "/api");
  // A refused filter must not leave the list of the previous one.
  byId("api-rows").replaceChildren();
  byId("api-state").textContent = "";
  const { endpoints, truncated } = await call("GET", "/endpoints" + (query ? "?" + query : ""));
  byId("api-rows").replaceChildren(...endpoints.map((entry) => row(
    link("/services/" + segment(entry.service), entry.service),
    entry.team ? link("/teams/" + segment(entry.team), entry.team) : "",
    link(referenceOf(entry), entry.version),
    methodBadge(entry.method),
    link(operationAddress(entry), entry.path),
    entry.apiVersion || "unversioned",
    entry.summary || "",
    link(entry.document, "OpenAPI"),
  )));
  const on = [...new URLSearchParams(query)].map(([name, value]) => name + " " + value);
  // One service chosen: its whole document is one click away.
  const { service, version } = apiFilters();
  byId("api-reference").hidden = !service;
  byId("api-reference").href = service
    ? "/api/reference?service=" + segment(service) + (version ? "&version=" + segment(version) : "")
    : "/api/reference";
  byId("api-state").textContent = (on.length ? "Filters on: " + on.join("; ") + ". " : "No filter is on. ")
    + endpoints.length + " endpoints shown"
    + (truncated ? "; more match: narrow the filters." : ".");
}

// Fills the choices, then the filters of the address, as the link of the map gives them.
async function showApi() {
  const [{ services }, { teams }] = await Promise.all(
    [call("GET", "/services"), call("GET", "/teams")]);
  fill(byId("api-service"), [option("", "All services")], services.map((s) => s.name));
  fill(byId("api-team"), [option("", "All teams")], teams.map((t) => t.name));
  const fields = byId("api-filters").elements;
  for (const [name, value] of new URLSearchParams(location.search)) {
    const field = fields.namedItem(name);
    if (!field) continue;
    // A value that is no choice is kept as one, so that it still filters.
    if (field.options && ![...field.options].some((entry) => entry.value === value)) {
      field.append(option(value, value));
    }
    field.value = value;
  }
  await showEndpoints();
}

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
  await showApi();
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
byId("api-filters").addEventListener("submit", (event) => {
  event.preventDefault();
  attempt(showEndpoints);
});
attempt(showApi);
