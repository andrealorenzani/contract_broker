// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// Shared by the browser checks.

const fs = require("node:fs");
const { test, expect } = require("@playwright/test");

const PASSWORD = "browser-check-password";

// Signs in as the administrator; the initial password is replaced the first time.
async function signIn(page) {
  const headers = { Origin: new URL(test.info().project.use.baseURL).origin };
  for (const password of [PASSWORD, "password"]) {
    const answer = await page.request.post("/api/v1/session", {
      headers,
      data: { username: "admin", password },
    });
    if (!answer.ok()) continue;
    if (password === "password") {
      const changed = await page.request.put("/api/v1/session/password", {
        headers: { ...headers, "X-CSRF-Token": (await answer.json()).csrf_token },
        data: { current: password, new: PASSWORD },
      });
      expect(changed.ok()).toBeTruthy();
    }
    return;
  }
  throw new Error("the administrator cannot sign in");
}

// The splash screen is checked in splash.spec.js; elsewhere it is recorded as already shown,
// because an open modal dialog would block every click of the pages.
async function skipSplash(context) {
  const version = fs
    .readFileSync(__dirname + "/../../Cargo.toml", "utf8")
    .match(/^version = "([^"]+)"/m)[1];
  await context.addInitScript((shown) => {
    try {
      window.localStorage.setItem("contract-broker.splash", shown);
    } catch (error) {
      // Storage may be refused on some origins.
    }
  }, version);
}

// Collects the script errors of a page. The only accepted console error is the icon that the
// content security policy refuses.
function watch(page) {
  const errors = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => {
    if (message.type() === "error" && !message.text().includes("favicon")) {
      errors.push(message.text());
    }
  });
  return errors;
}

module.exports = { PASSWORD, signIn, skipSplash, watch };
