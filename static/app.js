// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The helpers shared by the page scripts: calls to the broker's JSON API with the CSRF token, the
// message line and elements made with text only. Loaded before the script of the page.
"use strict";

const API = "/api/v1";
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
  return (await exchange(method, path, body, extra)).data;
}

// As call, and the response too, for its headers.
async function exchange(method, path, body, extra) {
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
  return { data, response };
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

// Replaces the choices of a select, keeping the chosen one when it is still offered.
function fill(select, first, values) {
  const chosen = select.value;
  select.replaceChildren(...first, ...values.map((value) => option(value, value)));
  if ([...select.options].some((entry) => entry.value === chosen)) select.value = chosen;
}

// A short label with the colour of its kind; the text says the same without the colour.
function badge(text, kind) {
  const node = element("span", text);
  node.className = "badge" + (kind ? " " + kind : "");
  return node;
}

// Shows how many characters of a limited field are used. The broker counts characters, not
// the units the field's own limit counts.
function counted(field, output) {
  const show = () => {
    output.textContent = [...field.value].length + " of " + field.maxLength + " characters";
  };
  field.addEventListener("input", show);
  show();
  return show;
}

// A time of the API, to the minute.
function when(time) {
  return String(time).replace("T", " ").slice(0, 16) + " UTC";
}

// The account of the session; its CSRF token is kept for the writes.
async function signedIn() {
  const account = await call("GET", "/session");
  csrfToken = account.csrf_token;
  return account;
}
