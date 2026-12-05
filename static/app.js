// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The script of the sign-in, set-up, configuration and map pages. It only calls the broker's JSON API and puts
// every value in the page as text.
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
    if (failure.code === "unauthenticated" && byId("account")) {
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
  if (team.removed) return row(team.name, "", "", "removed");
  const path = "/admin/teams/" + segment(team.name);
  const services = team.services.map((service) => {
    const line = element("div", service + " ");
    line.append(button("Remove grant", async () => {
      await call("DELETE", path + "/services/" + segment(service));
      await showTeams();
    }));
    return line;
  });
  services.push(inlineForm("service name", "text", "Grant", async (service) => {
    await call("PUT", path + "/services/" + segment(service));
    await showTeams();
  }));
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
  actions.push(button("Remove team", async () => {
    if (!confirm("Remove the team " + team.name + "? Its token stops working.")) return;
    await call("DELETE", path);
    await showTeams();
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

async function showSettings() {
  const { settings, editable } = await call("GET", "/admin/settings");
  const lines = Object.entries(settings).map(([name, value]) =>
    row(name.replaceAll("_", " "), value === null ? "not set" : String(value)));
  byId("setting-rows").replaceChildren(...lines);
  if (!editable) return;
  const sources = [];
  shownSettings = {};
  for (const field of byId("startup-settings").querySelectorAll("input")) {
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
    const fixed = database.source === "flag" || database.source === "environment";
    for (const field of target.elements) field.disabled = fixed;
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

// Services on a circle, sorted by name, so the same services keep their places. Each line is two
// halves: yellow near the caller, green near the service called.
function drawMap(data, onSelect) {
  const count = data.services.length;
  const radius = Math.max(160, count * 18);
  const size = 2 * radius + 240;
  const places = new Map(data.services.map((service, i) => {
    const angle = (2 * Math.PI * i) / count - Math.PI / 2;
    return [service.name, {
      x: size / 2 + radius * Math.cos(angle),
      y: size / 2 + radius * Math.sin(angle),
    }];
  }));
  const drawing = shape("svg", { viewBox: "0 0 " + size + " " + size, width: size, height: size });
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
    drawing.append(
      shape("line", { x1: from.x + dx, y1: from.y + dy, x2: x, y2: y, class: "caller" }),
      shape("line", { x1: x, y1: y, x2: to.x + dx, y2: to.y + dy, class: "callee" }),
    );
  }
  for (const service of data.services) {
    const place = places.get(service.name);
    const levels = data.notifications.filter((n) => n.service === service.name).map((n) => n.level);
    let level = "";
    if (service.faulty) level = "faulty";
    else if (levels.includes("red")) level = "red";
    else if (levels.includes("yellow")) level = "yellow";
    const group = shape("g", { class: "node " + level, tabindex: "0", role: "button" });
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

async function showMap() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  const marks = MANAGES_TEAMS.includes(account.role);
  const data = await call("GET", "/map");
  const select = (service) => {
    const panel = byId("selected");
    const mark = service.faulty
      ? "faulty since " + service.faulty.setAt + ", set by " + service.faulty.setBy
      : "not marked as faulty";
    panel.replaceChildren(element("strong", service.name), element("p", mark));
    if (marks) {
      const path = "/admin/services/" + segment(service.name) + "/fault";
      panel.append(button(service.faulty ? "Clear the fault" : "Set faulty", async () => {
        await call(service.faulty ? "DELETE" : "PUT", path);
        panel.replaceChildren();
        await showMap();
      }));
    }
  };
  byId("map").replaceChildren(drawMap(data, select));
  byId("notifications").replaceChildren(
    ...data.notifications.map((n) => element("li", describeNotification(n))));
}

// Reads the account again and shows the sections of its role.
async function reload() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  byId("who").textContent = account.username;
  byId("role").textContent = account.role;
  byId("account").hidden = false;
  byId("must-change").hidden = !account.must_change_password;
  const ready = !account.must_change_password;
  byId("no-role").hidden = !(ready && account.role === "untrusted");
  const teams = ready && MANAGES_TEAMS.includes(account.role);
  const administrator = ready && account.role === "admin";
  byId("teams").hidden = !teams;
  byId("users").hidden = !administrator;
  byId("settings").hidden = !administrator;
  if (teams) await showTeams();
  if (administrator) {
    await showUsers();
    await showSettings();
  }
}

if (byId("sign-in")) {
  onSubmit(byId("sign-in"), async (values) => {
    await call("POST", "/session", values);
    location.assign("/config");
  });
  onSubmit(byId("register"), async (values) => {
    await call("POST", "/accounts", values);
    say("Account created. You can sign in; an administrator gives it a role.");
  });
}

if (byId("account")) {
  onSubmit(byId("change-password"), async (values) => {
    await call("PUT", "/session/password", values);
    await reload();
    say("Password changed.");
  });
  watchEngine(byId("database-settings"));
  onSubmit(byId("database-settings"), async (values) => {
    await call("PUT", "/admin/settings/database", databaseFields(values));
    say("Database saved and connected. Sign in again if it is another database.");
  });
  onSubmit(byId("startup-settings"), async (values) => {
    await call("PUT", "/admin/settings", changedSettings(values));
    await showSettings();
    say("Saved. The new values take effect at the next start.");
  });
  onSubmit(byId("add-team"), async (values) => {
    await call("POST", "/admin/teams", values);
    await showTeams();
  });
  byId("sign-out").addEventListener("click", () => attempt(async () => {
    await call("DELETE", "/session");
    location.assign("/login");
  }));
  attempt(reload);
}

if (byId("map")) {
  attempt(showMap);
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
