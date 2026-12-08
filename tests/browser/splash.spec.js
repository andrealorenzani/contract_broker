// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The splash screen in a real browser: shown once per version, closed by the button and by
// Escape, remembered across reloads. Support for REQ-131 to REQ-133 (not counted as coverage).

const fs = require("node:fs");
const { test, expect } = require("@playwright/test");
const { signIn } = require("./support");

const KEY = "contract-broker.splash";
const VERSION = fs
  .readFileSync(__dirname + "/../../Cargo.toml", "utf8")
  .match(/^version = "([^"]+)"/m)[1];

test("opens once per version and closes with the button", async ({ page }) => {
  await page.goto("/login");
  const dialog = page.locator("#splash");
  await expect(dialog).toBeVisible();
  await expect(page.locator(".splash-version")).toHaveText("Version " + VERSION);
  await page.locator("#splash [data-close]").click();
  await expect(dialog).toBeHidden();
  expect(await page.evaluate((key) => localStorage.getItem(key), KEY)).toBe(VERSION);
  await page.reload();
  await expect(dialog).toBeHidden();
});

test("closes with Escape and is remembered", async ({ page }) => {
  await page.goto("/login");
  await expect(page.locator("#splash")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#splash")).toBeHidden();
  await page.goto("/account");
  await expect(page.locator("#splash")).toBeHidden();
});

test("opens again after the version changes", async ({ page }) => {
  await page.goto("/login");
  await page.evaluate((key) => localStorage.setItem(key, "0.0.0-older"), KEY);
  await page.reload();
  await expect(page.locator("#splash")).toBeVisible();
});

test("the configuration page opens the same dialog once", async ({ page }) => {
  await signIn(page);
  await page.goto("/config/teams");
  await expect(page.locator("#splash")).toBeVisible();
  await page.locator("#splash [data-close]").click();
  await page.goto("/config/users");
  await expect(page.locator("#splash")).toBeHidden();
});
