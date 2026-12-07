// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The script of the sign-in, set-up, account, configuration, team, map and API pages. It only calls the
// broker's JSON API and puts every value in the page as text.
"use strict";

const API = "/api/v1";
const ROLES = ["untrusted", "reader", "writer", "admin"];
// What the page offers to each role. The broker checks every request itself.
const MANAGES_TEAMS = ["writer", "admin"];
let csrfToken = "";

const byId = (id) => document.getElementById(id);
const segment = encodeURIComponent;

function say(text, failed) {
  const box = byId("message");
  box.textContent = text;
  box.className = failed ? "fail" : "";
  box.hidden = !text;
}

async function call(method, path, body, extra) {
  const headers = { ...extra };
  if (method !== "GET") {
    headers["Content-Type"] = "application/json";
    if (csrfToken) headers["X-CSRF-Token"] = csrfToken;
  }
  const response = await fetch(API + path, {
    method,
    headers,
    credentials: "same-origin",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (!response.ok) {
    const failure = new Error((data && data.message) || "request failed (" + response.status + ")");
    failure.code = data && data.error;
    throw failure;
  }
  return data;
}

// Runs an action and shows its failure; an ended session goes back to the sign-in page.
async function attempt(action) {
  say("");
  try {
    await action();
  } catch (failure) {
    if (failure.code === "unauthenticated" && !byId("sign-in") && !byId("setup")) {
      location.assign("/login");
      return;
    }
    say(failure.message, true);
  }
}

function onSubmit(form, action) {
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const values = Object.fromEntries(new FormData(form));
    attempt(async () => {
      await action(values);
      form.reset();
    });
  });
}

function element(tag, text) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  return node;
}

function link(href, text) {
  const node = element("a", text);
  node.href = href;
  return node;
}

// An option whose value may differ from its text.
function option(value, text) {
  const node = element("option", text);
  node.value = value;
  return node;
}

function button(label, action) {
  const node = element("button", label);
  node.type = "button";
  node.addEventListener("click", () => attempt(action));
  return node;
}

function row(...cells) {
  const line = element("tr");
  for (const cell of cells) {
    const column = element("td");
    column.append(...[cell].flat());
    line.append(column);
  }
  return line;
}

// A one-field form inside a table cell.
function inlineForm(placeholder, type, label, action) {
  const form = element("form");
  form.method = "post";
  const input = element("input");
  input.name = "value";
  input.type = type;
  input.placeholder = placeholder;
  input.required = true;
  input.setAttribute("aria-label", placeholder);
  if (type === "password") input.autocomplete = "new-password";
  const send = element("button", label);
  send.type = "submit";
  form.append(input, send);
  onSubmit(form, (values) => action(values.value));
  return form;
}

async function showTeams() {
  const { teams } = await call("GET", "/admin/teams");
  byId("team-rows").replaceChildren(...teams.map(teamRow));
}

function teamRow(team) {
  if (team.removed) return row(team.name, team.services.join(", "), "", "removed");
  const path = "/admin/teams/" + segment(team.name);
  const services = team.services.map((service) => {
    const line = element("div");
    line.append(link("/services/" + segment(service), service));
    return line;
  });
  const token = team.token
    ? "number " + team.token.id + ", created " + team.token.created_at
    : "none";
  const actions = [
    button(team.token ? "Replace token" : "Issue token", async () => {
      if (team.token && !confirm("The current token of " + team.name + " stops working. Replace it?")) return;
      const issued = await call("POST", path + "/token");
      byId("new-token-team").textContent = team.name;
      byId("new-token-value").textContent = issued.token;
      byId("new-token").hidden = false;
      await showTeams();
    }),
  ];
  if (team.token) {
    actions.push(button("Revoke token", async () => {
      if (!confirm("Revoke the token of " + team.name + "?")) return;
      await call("DELETE", path + "/token");
      byId("new-token").hidden = true;
      await showTeams();
    }));
  }
  // A removal deletes the services of the team: the name is typed again first.
  actions.push(inlineForm("type " + team.name + " to remove", "text", "Remove team", async (typed) => {
    if (typed !== team.name) {
      throw new Error("To remove the team " + team.name + ", type its name exactly.");
    }
    await call("DELETE", path);
    byId("new-token").hidden = true;
    await showTeams();
    say("The team " + team.name + " and its services are removed.");
  }));
  return row(team.name, services, token, actions);
}

async function showUsers() {
  const { users } = await call("GET", "/admin/users");
  byId("user-rows").replaceChildren(...users.map(userRow));
}

function userRow(user) {
  const path = "/admin/users/" + segment(user.username);
  const role = element("select");
  role.setAttribute("aria-label", "Role of " + user.username);
  for (const name of ROLES) role.append(element("option", name));
  role.value = user.role;
  role.addEventListener("change", () => attempt(async () => {
    try {
      await call("PUT", path + "/role", { role: role.value });
    } catch (failure) {
      role.value = user.role;
      throw failure;
    }
    await reload();
  }));
  const state = (user.disabled ? "disabled" : "enabled")
    + (user.must_change_password ? ", must change password" : "");
  const actions = [
    button(user.disabled ? "Enable" : "Disable", async () => {
      await call("PUT", path + "/disabled", { disabled: !user.disabled });
      await reload();
    }),
    inlineForm("temporary password", "password", "Reset password", async (password) => {
      await call("PUT", path + "/password", { password });
      await reload();
      say("Temporary password set: the user must change it at the next sign-in.");
    }),
  ];
  return row(user.username, role, state, actions);
}

// The start-up values shown in the form, so that only a changed field is sent.
let shownSettings = {};
const SETTING_FORMS = ["running-settings", "startup-settings"];

function showCertificate(certificate) {
  byId("reload-certificate").disabled = !certificate;
  byId("certificate-status").textContent = certificate
    ? "In use: certificate " + certificate.state + ", ends " + certificate.notAfter + ", "
      + certificate.daysLeft + " days left."
    : "No certificate to reload: this broker does not serve HTTPS with a configured one.";
}

// One certificate of the set in words.
function describeFile(label, file) {
  return label + (file
    ? " ends " + file.notAfter + ", " + file.daysLeft + " days left"
      + (file.names.length ? " (" + file.names.join(", ") + ")" : "")
    : " not made yet");
}

async function showCertificates() {
  const { set, serving } = await call("GET", "/admin/certificates");
  showCertificate(serving);
  byId("set-status").textContent = describeFile("Authority", set.authority) + ". "
    + describeFile("Server certificate", set.server) + ".";
  byId("download-authority").hidden = !set.authority;
  byId("make-certificates").disabled = set.authorityFile;
  byId("renew-certificates").disabled = !(set.authorityFile && set.authorityKey);
}

// The form of the certificates as the API takes it.
function certificateRequest() {
  const form = byId("certificate-form");
  const request = {
    names: form.elements.namedItem("names").value.split(",")
      .map((name) => name.trim()).filter((name) => name !== ""),
  };
  const days = form.elements.namedItem("days").value;
  if (days !== "") request.days = Number(days);
  return request;
}

async function writeCertificates(path) {
  const written = await call("POST", path, certificateRequest());
  await showCertificates();
  say("Written, valid until " + written.validUntil + ". Authority " + written.advice
    + ". Reload the certificate to use it.");
}

async function showSettings() {
  const { settings, editable } = await call("GET", "/admin/settings");
  const lines = Object.entries(settings).map(([name, value]) =>
    row(name.replaceAll("_", " "), value === null ? "not set" : String(value)));
  byId("setting-rows").replaceChildren(...lines);
  if (!editable) return;
  const sources = [];
  shownSettings = {};
  const fields = SETTING_FORMS.flatMap((id) => [...byId(id).querySelectorAll("input")]);
  for (const field of fields) {
    const entry = editable[field.name];
    const fixed = entry.source === "flag" || entry.source === "environment";
    const value = entry.source === "default" || entry.value === null ? "" : String(entry.value);
    field.defaultValue = value;
    field.value = value;
    field.disabled = fixed;
    shownSettings[field.name] = value;
    if (fixed) sources.push(field.name.replaceAll("_", " ") + " is set by the " + entry.source);
  }
  byId("setting-sources").textContent = sources.join("; ");
  const database = editable.database;
  if (database && database.value) {
    const target = byId("database-settings");
    const shown = database.value;
    target.elements.namedItem("engine").value = shown.engine;
    for (const name of ["host", "port", "name", "user"]) {
      target.elements.namedItem(name).defaultValue = shown[name] || "";
    }
    // The shown values of these two engines are kept in other fields.
    if (shown.engine === "sqlite") target.elements.namedItem("file").defaultValue = shown.name || "";
    if (shown.engine === "dynamodb") target.elements.namedItem("region").defaultValue = shown.host || "";
    showEngine(target);
    // Only ever disables: enabling every field would make the browser check the hidden ones
    // and silently refuse to send the form.
    if (database.source === "flag" || database.source === "environment") {
      for (const field of target.elements) field.disabled = true;
    }
  }
}

// Shows the fields of the chosen engine only; hidden fields are disabled, so they are neither
// checked nor sent.
function showEngine(form) {
  const engine = form.elements.namedItem("engine").value;
  for (const part of form.querySelectorAll("[data-engines]")) {
    const used = part.dataset.engines.split(" ").includes(engine);
    part.hidden = !used;
    for (const field of part.querySelectorAll("input")) field.disabled = !used;
  }
}

function watchEngine(form) {
  form.elements.namedItem("engine").addEventListener("change", () => showEngine(form));
  // A reset changes the engine back after the event.
  form.addEventListener("reset", () => setTimeout(() => showEngine(form)));
  showEngine(form);
}

// The fields as the API takes them: empty ones are left out.
function databaseFields(values) {
  const fields = Object.fromEntries(Object.entries(values).filter(([, value]) => value !== ""));
  for (const name of ["port", "replication_factor"]) {
    if (name in fields) fields[name] = Number(fields[name]);
  }
  if ("allow_unencrypted" in fields) fields.allow_unencrypted = true;
  return fields;
}

function changedSettings(values) {
  const change = {};
  for (const [name, value] of Object.entries(values)) {
    if (value === shownSettings[name]) continue;
    const number = ["body_limit", "pool_size", "request_timeout"].includes(name);
    change[name] = value === "" ? null : number ? Number(value) : value;
  }
  return change;
}

function shape(name, attributes) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  return node;
}

// The group of the services that no team owns. A team name has no space, so none can clash.
const NO_TEAM = "No team";

// The level shown for a service: its fault first, then its strongest notification.
function levelOf(service, notifications) {
  if (service.faulty) return "faulty";
  const levels = notifications.filter((n) => n.service === service.name).map((n) => n.level);
  if (levels.includes("red")) return "red";
  return levels.includes("yellow") ? "yellow" : "healthy";
}

// The services that pass the filters, and the lines between two of them. A service passes the
// status filters when any selected one applies; the team and the name narrow the result.
function filterMap(data, filters) {
  const services = data.services.filter((service) => {
    const level = levelOf(service, data.notifications);
    const impacted = data.notifications.some((n) => n.service === service.name);
    const statuses = [
      filters.faulty && Boolean(service.faulty),
      filters.impacted && impacted,
      filters.healthy && level === "healthy",
    ];
    const anyStatus = !(filters.faulty || filters.impacted || filters.healthy);
    const team = !filters.team || (service.team || NO_TEAM) === filters.team;
    const wanted = (filters.name || "").trim().toLowerCase();
    const named = [service.name, service.alias || ""]
      .some((name) => name.toLowerCase().includes(wanted));
    return (anyStatus || statuses.some(Boolean)) && team && named;
  });
  const shown = new Set(services.map((service) => service.name));
  const calls = data.calls.filter((line) => shown.has(line.caller) && shown.has(line.callee));
  return { services, calls };
}

// The filters that are on, in words.
function describeFilters(filters) {
  const on = [];
  const statuses = ["faulty", "impacted", "healthy"].filter((name) => filters[name]);
  if (statuses.length) on.push("status " + statuses.join(" or "));
  if (filters.team) on.push("team " + filters.team);
  if ((filters.name || "").trim()) on.push("name containing \"" + filters.name.trim() + "\"");
  return on.length ? "Filters on: " + on.join("; ") : "No filter is on.";
}

// One group per team, by name, with the services no team owns last.
function groupByTeam(services) {
  const groups = new Map();
  for (const service of services) {
    const team = service.team || NO_TEAM;
    if (!groups.has(team)) groups.set(team, []);
    groups.get(team).push(service);
  }
  return [...groups].sort(([a], [b]) =>
    (a === NO_TEAM) - (b === NO_TEAM) || a.localeCompare(b));
}

// Places the team circles in rows and the services of each on a circle inside it. Everything is
// sorted, so the same services keep their places.
function layoutMap(services, rowWidth) {
  const places = new Map();
  const circles = [];
  let x = 0;
  let y = 0;
  let rowHeight = 0;
  let width = 0;
  for (const [team, members] of groupByTeam(services)) {
    const inner = members.length === 1 ? 0 : Math.max(60, members.length * 18);
    const radius = inner + 90;
    const cell = 2 * radius + 80;
    if (x > 0 && x + cell > rowWidth) {
      y += rowHeight;
      x = 0;
      rowHeight = 0;
    }
    const cx = x + cell / 2;
    const cy = y + radius + 40;
    circles.push({ team, cx, cy, r: radius });
    members.forEach((service, i) => {
      const angle = (2 * Math.PI * i) / members.length - Math.PI / 2;
      places.set(service.name, {
        x: cx + inner * Math.cos(angle),
        y: cy + inner * Math.sin(angle),
      });
    });
    x += cell;
    width = Math.max(width, x);
    rowHeight = Math.max(rowHeight, 2 * radius + 60);
  }
  return { places, circles, width, height: y + rowHeight };
}

// Team circles, then the lines, then the services. Each line is two halves: yellow near the
// caller, green near the service called.
// The API versions of a line, such as "v1, v2"; empty when no path carries one.
function apiVersions(line) {
  const found = (line.endpoints || []).map((entry) => entry.apiVersion).filter(Boolean);
  return [...new Set(found)].sort().join(", ");
}

// Every endpoint of a line with its API version.
function describeCall(line) {
  const endpoints = (line.endpoints || []).map(
    (entry) => entry.endpoint + " (" + (entry.apiVersion || "unversioned") + ")");
  return [line.caller + " calls " + line.callee, ...endpoints].join("\n");
}

function drawMap(data, onSelect) {
  const { places, circles, width, height } = layoutMap(data.services, 1400);
  const drawing = shape("svg", {
    viewBox: "0 0 " + width + " " + height, width: "100%", role: "img",
    "aria-label": "Services by team and their calls",
  });
  drawing.style.maxWidth = width + "px";
  for (const circle of circles) {
    const group = shape("g", { class: "group" });
    const title = shape("text", {
      x: circle.cx, y: circle.cy - circle.r - 8, "text-anchor": "middle",
    });
    title.textContent = circle.team;
    group.append(shape("circle", { cx: circle.cx, cy: circle.cy, r: circle.r }), title);
    drawing.append(group);
  }
  const pairs = new Set(data.calls.map((line) => line.caller + " " + line.callee));
  for (const line of data.calls) {
    const from = places.get(line.caller);
    const to = places.get(line.callee);
    const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    // Two services that call each other get two lines side by side.
    const shift = pairs.has(line.callee + " " + line.caller) ? 4 : 0;
    const dx = (-(to.y - from.y) / length) * shift;
    const dy = ((to.x - from.x) / length) * shift;
    const x = (from.x + to.x) / 2 + dx;
    const y = (from.y + to.y) / 2 + dy;
    const group = shape("g", { class: "call" });
    const detail = shape("title", {});
    detail.textContent = describeCall(line);
    group.append(
      detail,
      shape("line", { x1: from.x + dx, y1: from.y + dy, x2: x, y2: y, class: "caller" }),
      shape("line", { x1: x, y1: y, x2: to.x + dx, y2: to.y + dy, class: "callee" }),
    );
    const versions = apiVersions(line);
    if (versions) {
      const label = shape("text", { x: x + dx, y: y + dy - 4, "text-anchor": "middle" });
      label.textContent = versions;
      group.append(label);
    }
    drawing.append(group);
  }
  for (const service of data.services) {
    const place = places.get(service.name);
    const level = levelOf(service, data.notifications);
    const group = shape("g", { class: "node " + level, tabindex: "0", role: "link" });
    const label = shape("text", { x: place.x, y: place.y + 26, "text-anchor": "middle" });
    label.textContent = service.alias ? service.name + " (" + service.alias + ")" : service.name;
    group.append(shape("circle", { cx: place.x, cy: place.y, r: 12 }), label);
    group.addEventListener("click", () => onSelect(service));
    group.addEventListener("keydown", (event) => {
      if (event.key === "Enter") onSelect(service);
    });
    drawing.append(group);
  }
  return drawing;
}

function describeNotification(notification) {
  const why = notification.level === "red" ? " calls " : " is called by ";
  return notification.level + ": " + notification.service + why + notification.fault
    + ", which is faulty";
}

let mapData = { services: [], calls: [], notifications: [] };

function mapFilters() {
  const fields = byId("map-filters").elements;
  return {
    faulty: fields.namedItem("faulty").checked,
    impacted: fields.namedItem("impacted").checked,
    healthy: fields.namedItem("healthy").checked,
    team: fields.namedItem("team").value,
    name: fields.namedItem("name").value,
  };
}

function renderMap() {
  const filters = mapFilters();
  const { services, calls } = filterMap(mapData, filters);
  byId("map-state").textContent = describeFilters(filters)
    + " " + services.length + " of " + mapData.services.length + " services shown.";
  const shown = { services, calls, notifications: mapData.notifications };
  byId("map").replaceChildren(services.length
    ? drawMap(shown, (service) => location.assign("/api?service=" + segment(service.name)))
    : element("p", "No service to show."));
}

// Replaces the choices of a select, keeping the chosen one when it is still offered.
function fill(select, first, values) {
  const chosen = select.value;
  select.replaceChildren(...first, ...values.map((value) => option(value, value)));
  if ([...select.options].some((entry) => entry.value === chosen)) select.value = chosen;
}

function showFaultState() {
  const name = byId("fault-service").value;
  const service = mapData.services.find((entry) => entry.name === name);
  const faulty = service && service.faulty;
  byId("fault-toggle").textContent = faulty ? "Clear the fault" : "Set faulty";
  byId("fault-state").textContent = faulty
    ? "faulty since " + faulty.setAt + ", set by " + faulty.setBy
    : "not marked as faulty";
}

async function showMap() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  mapData = await call("GET", "/map");
  const teams = groupByTeam(mapData.services).map(([team]) => team);
  fill(byId("map-team"), [option("", "All teams")], teams);
  fill(byId("fault-service"), [], mapData.services.map((service) => service.name));
  byId("fault-panel").hidden = !MANAGES_TEAMS.includes(account.role) || !mapData.services.length;
  showFaultState();
  renderMap();
  byId("notifications").replaceChildren(
    ...mapData.notifications.map((n) => element("li", describeNotification(n))));
}

async function toggleFault() {
  const name = byId("fault-service").value;
  const service = mapData.services.find((entry) => entry.name === name);
  const path = "/admin/services/" + segment(name) + "/fault";
  await call(service.faulty ? "DELETE" : "PUT", path);
  await showMap();
}

// The query of the API page: the filled filters only.
function endpointQuery(values) {
  return new URLSearchParams(
    Object.entries(values).filter(([, value]) => value !== "")).toString();
}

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
    entry.version,
    entry.method,
    element("code", entry.path),
    entry.apiVersion || "unversioned",
    entry.summary || "",
    link(entry.document, "OpenAPI"),
  )));
  const on = [...new URLSearchParams(query)].map(([name, value]) => name + " " + value);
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

// The account of the account page.
async function showAccount() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  byId("who").textContent = account.username;
  byId("role").textContent = account.role;
  byId("account").hidden = false;
  byId("must-change").hidden = !account.must_change_password;
  byId("no-role").hidden = account.must_change_password || account.role !== "untrusted";
}

// Reads the account again and shows the configuration sections of its role.
async function reload() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  if (account.must_change_password) {
    location.assign("/account");
    return;
  }
  const teams = MANAGES_TEAMS.includes(account.role);
  const administrator = account.role === "admin";
  byId("teams").hidden = !teams;
  for (const id of ["users", "running", "database", "startup", "certificates"]) {
    byId(id).hidden = !administrator;
  }
  byId("no-section").hidden = teams || administrator;
  if (teams) await showTeams();
  if (administrator) {
    await showUsers();
    await showSettings();
    await showCertificates();
  }
}

if (byId("sign-in")) {
  onSubmit(byId("sign-in"), async (values) => {
    await call("POST", "/session", values);
    location.assign("/account");
  });
  onSubmit(byId("register"), async (values) => {
    await call("POST", "/accounts", values);
    say("Account created. You can sign in; an administrator gives it a role.");
  });
}

if (byId("account")) {
  onSubmit(byId("change-password"), async (values) => {
    await call("PUT", "/session/password", values);
    await showAccount();
    say("Password changed.");
  });
  byId("sign-out").addEventListener("click", () => attempt(async () => {
    await call("DELETE", "/session");
    location.assign("/login");
  }));
  attempt(showAccount);
}

if (byId("team-rows")) {
  watchEngine(byId("database-settings"));
  onSubmit(byId("database-settings"), async (values) => {
    await call("PUT", "/admin/settings/database", databaseFields(values));
    say("Database saved and connected. Sign in again if it is another database.");
  });
  for (const [id, path] of [
    ["running-settings", "/admin/settings/running"],
    ["startup-settings", "/admin/settings/startup"],
  ]) {
    onSubmit(byId(id), async (values) => {
      await call("PUT", path, changedSettings(values));
      await showSettings();
      say("Saved. Host names apply at once, the other values at the next start.");
    });
  }
  byId("reload-certificate").addEventListener("click", () => attempt(async () => {
    await call("POST", "/admin/certificates/reload");
    await showCertificates();
    say("Certificate reloaded.");
  }));
  onSubmit(byId("certificate-form"), () => writeCertificates("/admin/certificates"));
  byId("renew-certificates").addEventListener("click", () => attempt(() =>
    writeCertificates("/admin/certificates/renew")));
  onSubmit(byId("add-team"), async (values) => {
    await call("POST", "/admin/teams", values);
    await showTeams();
  });
  onSubmit(byId("add-user"), async (values) => {
    await call("POST", "/admin/users", values);
    await showUsers();
    say("Account created: the password is temporary and is changed at the first sign-in.");
  });
  attempt(reload);
}

// The assignment form of a team page, shown to administrators.
if (byId("assign-service")) {
  const form = byId("assign-service");
  const team = form.dataset.team;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const service = form.elements.namedItem("service").value;
    attempt(async () => {
      if (!confirm("Give " + service + " to the team " + team + "? Only this team will write it.")) return;
      csrfToken = (await call("GET", "/session")).csrf_token;
      await call("PUT", "/admin/services/" + segment(service) + "/team", { team });
      location.reload();
    });
  });
}

if (byId("map")) {
  byId("map-filters").addEventListener("input", renderMap);
  byId("map-filters").addEventListener("submit", (event) => event.preventDefault());
  byId("map-clear").addEventListener("click", () => {
    byId("map-filters").reset();
    renderMap();
  });
  byId("fault-service").addEventListener("change", showFaultState);
  byId("fault-form").addEventListener("submit", (event) => {
    event.preventDefault();
    attempt(toggleFault);
  });
  attempt(showMap);
}

if (byId("api-rows")) {
  byId("api-filters").addEventListener("submit", (event) => {
    event.preventDefault();
    attempt(showEndpoints);
  });
  attempt(showApi);
}

if (byId("setup")) {
  // The launch token arrives in the fragment (#setup=...). It is kept in memory only and removed
  // from the address and the history.
  const prefix = "#setup=";
  const token = location.hash.startsWith(prefix) ? location.hash.slice(prefix.length) : "";
  history.replaceState(null, "", location.pathname);
  if (!token) say("Open the address printed by the broker in its window to set it up.", true);
  const headers = { "X-Setup-Token": token };
  watchEngine(byId("setup"));
  // Why the saved database was not used at this start, when one is saved.
  if (token) attempt(async () => {
    const saved = await call("GET", "/setup/database/reason", undefined, headers);
    if (saved.reason) {
      const place = byId("saved-reason");
      place.textContent = "The saved database does not connect: " + saved.reason + ".";
      place.hidden = false;
    }
  });
  const fields = () => databaseFields(Object.fromEntries(new FormData(byId("setup"))));
  byId("test-database").addEventListener("click", () => attempt(async () => {
    await call("POST", "/setup/database/test", fields(), headers);
    say("The database answers.");
  }));
  byId("setup").addEventListener("submit", (event) => {
    event.preventDefault();
    attempt(async () => {
      await call("PUT", "/setup/database", fields(), headers);
      location.assign("/login");
    });
  });
}
