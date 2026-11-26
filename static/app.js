// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The script of the sign-in and configuration pages. It only calls the broker's JSON API and puts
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

async function call(method, path, body) {
  const headers = {};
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

async function showSettings() {
  const { settings } = await call("GET", "/admin/settings");
  const lines = Object.entries(settings).map(([name, value]) =>
    row(name.replaceAll("_", " "), value === null ? "not set" : String(value)));
  byId("setting-rows").replaceChildren(...lines);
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
