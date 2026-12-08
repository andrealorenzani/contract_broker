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

byId("api-filters").addEventListener("submit", (event) => {
  event.preventDefault();
  attempt(showEndpoints);
});
attempt(showApi);
