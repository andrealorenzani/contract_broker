// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The configuration areas, the set-up page and the assignment of a service on a team page. Each
// page holds one of these parts only.
"use strict";

const ROLES = ["untrusted", "reader", "writer", "admin"];

// The page of a list, 100 entries each, as the address names it.
async function pageOf(path) {
  const asked = Number(new URLSearchParams(location.search).get("page"));
  const page = Number.isInteger(asked) && asked > 0 ? asked : 1;
  const { data, response } = await exchange("GET", path + "?page=" + page);
  showPager(page, Number(response.headers.get("X-Total-Count")));
  return data;
}

// The total and the links to the neighbouring pages.
function showPager(page, total) {
  const pages = Math.max(1, Math.ceil(total / 100));
  const parts = [element("span", total + " in all, page " + page + " of " + pages)];
  if (page > 1) parts.push(link("?page=" + Math.min(page - 1, pages), "Previous"));
  if (page < pages) parts.push(link("?page=" + (page + 1), "Next"));
  byId("pager").replaceChildren(...parts);
}

async function showTeams() {
  const { teams } = await pageOf("/admin/teams");
  byId("team-rows").replaceChildren(...(teams.length
    ? teams.map(teamRow)
    : [emptyRow(4, "No team yet.")]));
}

function emptyRow(columns, text) {
  const line = row(text);
  line.firstChild.colSpan = columns;
  line.firstChild.className = "empty";
  return line;
}

function box(kind, ...children) {
  const node = element("div");
  node.className = kind;
  node.append(...children);
  return node;
}

// A rarely used action behind its name, so that a table row stays short.
function more(label, form, danger) {
  const node = element("details");
  node.className = danger ? "more danger" : "more";
  node.append(element("summary", label), form);
  return node;
}

function serviceChips(names) {
  const list = element("ul");
  list.className = "chips";
  for (const name of names) {
    const item = element("li");
    item.append(link("/services/" + segment(name), name));
    list.append(item);
  }
  return list;
}

function teamRow(team) {
  const name = element("strong", team.name);
  if (team.removed) return row(name, team.services.join(", "), "", badge("removed"));
  const path = "/admin/teams/" + segment(team.name);
  const token = team.token
    ? [badge("active", "ok"),
      box("sub", "number " + team.token.id + ", created " + when(team.token.created_at))]
    : badge("no token");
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
  const removal = inlineForm("type " + team.name + " to remove", "text", "Remove team", async (typed) => {
    if (typed !== team.name) {
      throw new Error("To remove the team " + team.name + ", type its name exactly.");
    }
    await call("DELETE", path);
    byId("new-token").hidden = true;
    await showTeams();
    say("The team " + team.name + " and its services are removed.");
  });
  removal.querySelector("button").className = "danger";
  actions.push(more("Remove\u2026", removal, true));
  return row(name, team.services.length ? serviceChips(team.services) : "none",
    token, box("row-actions", ...actions));
}

async function showUsers() {
  const { users } = await pageOf("/admin/users");
  byId("user-rows").replaceChildren(...users.map(userRow));
}

// After a change of an account: an administrator who gave up the role leaves the page.
async function usersChanged() {
  if ((await signedIn()).role !== "admin") {
    location.assign("/config");
    return;
  }
  await showUsers();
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
    await usersChanged();
  }));
  const state = [user.disabled ? badge("disabled", "fail") : badge("enabled", "ok")];
  if (user.must_change_password) state.push(" ", badge("must change password", "warn"));
  const actions = [
    button(user.disabled ? "Enable" : "Disable", async () => {
      await call("PUT", path + "/disabled", { disabled: !user.disabled });
      await usersChanged();
    }),
    more("Reset password\u2026",
      inlineForm("temporary password", "password", "Reset password", async (password) => {
        await call("PUT", path + "/password", { password });
        await usersChanged();
        say("Temporary password set: the user must change it at the next sign-in.");
      })),
  ];
  return row(element("strong", user.username), role, state, box("row-actions", ...actions));
}

// The start-up values shown in the form, so that only a changed field is sent.
let shownSettings = {};
// How the settings in force are named.
const SETTING_NAMES = {
  transport: "Transport",
  listen: "Listen address",
  tls_certificate: "Certificate file",
  http_listen: "Plain HTTP address",
  body_limit: "Body limit (bytes)",
  pool_size: "Connection pool size",
  request_timeout_seconds: "Request timeout (seconds)",
  database_engine: "Engine",
  database_host: "Host",
  database_name: "Database",
};

function showCertificate(certificate) {
  byId("reload-certificate").disabled = !certificate;
  byId("certificate-status").textContent = certificate
    ? "In use: certificate " + certificate.state + ", ends " + when(certificate.notAfter) + ", "
      + certificate.daysLeft + " days left."
    : "No certificate to reload: this broker does not serve HTTPS with a configured one.";
}

// One certificate of the set as a row of the table.
function certificateRow(label, file) {
  if (!file) return row(label, badge("not made yet"), "-", "-", "-");
  const state = file.daysLeft < 0 ? badge("expired", "fail")
    : file.daysLeft < 30 ? badge("ends soon", "warn") : badge("valid", "ok");
  const line = row(label, state, when(file.notAfter), String(file.daysLeft),
    file.names.join(", ") || "-");
  line.children[3].className = "number";
  return line;
}

async function showCertificates() {
  const { set, serving } = await call("GET", "/admin/certificates");
  showCertificate(serving);
  byId("certificate-rows").replaceChildren(
    certificateRow("Authority", set.authority), certificateRow("Server certificate", set.server));
  byId("download-authority").hidden = !(set.authority && set.authorityKey && set.authoritySignsServer);
  showChain(set.chain);
  byId("make-certificates").disabled = set.authorityFile;
  byId("renew-certificates").disabled = !(set.authorityFile && set.authorityKey);
}

// What the server certificate file holds: complete when it ends in a root (REQ-212).
function showChain(chain) {
  byId("chain-status").textContent = !chain ? ""
    : chain.complete
      ? "Chain complete: " + chain.certificates + " certificate(s) are sent to clients."
      : "Chain incomplete: " + chain.certificates + " certificate(s), the last one is "
        + chain.lastSubject + ", which is not a root. Renew, or upload the missing authorities.";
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
  for (const name of ["organization", "unit", "country", "state", "city"]) {
    const value = form.elements.namedItem(name).value.trim();
    if (value !== "") request[name] = value;
  }
  return request;
}

async function writeCertificates(path) {
  const written = await call("POST", path, certificateRequest());
  await showCertificates();
  say("Written, valid until " + written.validUntil + ". Authority " + written.advice
    + ". Reload the certificate to use it.");
}

// The settings in force named by the table, then the saved values in the form of the page.
async function showSettings() {
  const { settings, editable } = await call("GET", "/admin/settings");
  const table = byId("setting-rows");
  // An engine without a server has no host: such a line says nothing.
  const keys = table.dataset.keys.split(" ")
    .filter((name) => !name.startsWith("database_") || settings[name]);
  table.replaceChildren(...keys.map((name) => {
    const value = settings[name];
    const line = element("tr");
    const head = element("th", SETTING_NAMES[name]);
    head.scope = "row";
    line.append(head, element("td", value === null || value === "" ? "not set" : String(value)));
    return line;
  }));
  if (!editable) return;
  const sources = [];
  shownSettings = {};
  const fields = document.querySelectorAll("#running-settings input, #startup-settings input");
  for (const field of fields) {
    const entry = editable[field.name];
    const fixed = entry.source === "flag" || entry.source === "environment";
    const value = entry.source === "default" || entry.value === null ? "" : String(entry.value);
    field.defaultValue = value;
    field.value = value;
    field.disabled = fixed;
    shownSettings[field.name] = value;
    const label = field.closest("label").firstChild.textContent.trim();
    if (fixed) sources.push(label + " is set by the " + entry.source + ".");
  }
  const note = byId("setting-sources");
  if (note) note.textContent = sources.join(" ");
  const target = byId("database-settings");
  const database = editable.database;
  if (target && database && database.value) {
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

const RETENTION_NUMBERS = ["runMonths", "runLimit", "historyMonths"];

async function showRetention() {
  const policy = await call("GET", "/admin/settings/retention");
  const fields = byId("retention-settings").elements;
  fields.namedItem("enabled").checked = policy.enabled;
  for (const name of RETENTION_NUMBERS) fields.namedItem(name).value = policy[name];
}

// The area of this page, once the session allows to read it.
async function showArea(show) {
  if ((await signedIn()).must_change_password) {
    location.assign("/account");
    return;
  }
  await show();
}

if (byId("team-rows")) {
  onSubmit(byId("add-team"), async (values) => {
    await call("POST", "/admin/teams", values);
    await showTeams();
  });
  attempt(() => showArea(showTeams));
}

if (byId("user-rows")) {
  onSubmit(byId("add-user"), async (values) => {
    await call("POST", "/admin/users", values);
    await showUsers();
    say("Account created: the password is temporary and is changed at the first sign-in.");
  });
  attempt(() => showArea(showUsers));
}

for (const [id, path] of [
  ["running-settings", "/admin/settings/running"],
  ["startup-settings", "/admin/settings/startup"],
]) {
  if (!byId(id)) continue;
  onSubmit(byId(id), async (values) => {
    await call("PUT", path, changedSettings(values));
    await showSettings();
    say("Saved. Host names apply at once, the other values at the next start.");
  });
  attempt(() => showArea(showSettings));
}

if (byId("retention-settings")) {
  const form = byId("retention-settings");
  // Not onSubmit: the saved values stay in the form.
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const fields = form.elements;
    const policy = { enabled: fields.namedItem("enabled").checked };
    for (const name of RETENTION_NUMBERS) policy[name] = Number(fields.namedItem(name).value);
    attempt(async () => {
      if (policy.enabled && !confirm("Old verification results and history entries are deleted for good. Save?")) return;
      await call("PUT", "/admin/settings/retention", policy);
      await showRetention();
      say("Saved. It applies from the next hourly pass.");
    });
  });
  attempt(() => showArea(showRetention));
}

if (byId("database-settings")) {
  watchEngine(byId("database-settings"));
  onSubmit(byId("database-settings"), async (values) => {
    await call("PUT", "/admin/settings/database", databaseFields(values));
    say("Database saved and connected. Sign in again if it is another database.");
  });
  attempt(() => showArea(showSettings));
}

if (byId("certificate-form")) {
  byId("reload-certificate").addEventListener("click", () => attempt(async () => {
    await call("POST", "/admin/certificates/reload");
    await showCertificates();
    say("Certificate reloaded.");
  }));
  onSubmit(byId("certificate-form"), () => writeCertificates("/admin/certificates"));
  byId("renew-certificates").addEventListener("click", () => attempt(() =>
    writeCertificates("/admin/certificates/renew")));
  // The text of the files is read here and sent as JSON, over HTTPS only.
  const upload = byId("certificate-upload");
  const readFile = (name) => {
    const file = upload.elements.namedItem(name).files[0];
    return file ? file.text() : Promise.resolve(undefined);
  };
  onSubmit(upload, async () => {
    const [certificate, key, chain] = await Promise.all(["certificate", "key", "chain"].map(readFile));
    const body = { certificate, key };
    if (chain) body.chain = chain;
    const done = await call("POST", "/admin/certificates/upload", body);
    upload.reset();
    await showCertificates();
    say("Uploaded and reloaded, valid until " + done.validUntil + ".");
  });
  attempt(() => showArea(showCertificates));
}

// The forms of the team tree that give a service to another team, shown to administrators.
for (const form of document.querySelectorAll("form.move-service")) {
  const service = form.dataset.service;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const team = form.elements.namedItem("team").value;
    attempt(async () => {
      if (!confirm("Give " + service + " to the team " + team + "? Only this team will write it.")) return;
      csrfToken = (await call("GET", "/session")).csrf_token;
      await call("PUT", "/admin/services/" + segment(service) + "/team", { team });
      location.assign("/teams?team=" + segment(team) + "#team-" + segment(team));
    });
  });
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
