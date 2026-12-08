// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The pages with their scripts in a real browser: a script error or a missing field fails.
// covers: REQ-110

const fs = require("node:fs");
const { test, expect } = require("@playwright/test");
const { signIn, skipSplash, watch } = require("./support");

test.beforeEach(async ({ context }) => skipSplash(context));

async function present(page, selectors) {
  for (const selector of selectors) {
    await expect(page.locator(selector), selector).toHaveCount(1);
  }
}

test.describe("the set-up page", () => {
  // The certificate of this machine is not one the browser knows.
  test.use({ ignoreHTTPSErrors: true });

  test("has its fields and accepts the token of the address", async ({ page }) => {
    const printed = fs.readFileSync(test.info().config.metadata.launcher, "utf8");
    const address = printed.match(/https:\/\/\S+#setup=\S+/)[0];
    const errors = watch(page);
    await page.goto(address);
    await present(page, [
      "#saved-reason",
      "#setup [name=engine]",
      "#setup [name=host]",
      "#setup [name=allow_unencrypted]",
      "#test-database",
    ]);
    await page.locator("#setup [name=engine]").selectOption("sqlite");
    await expect(page.locator("#setup [name=file]")).toBeVisible();
    await expect(page.locator("#setup [name=host]")).toBeHidden();
    await page.locator("#setup [name=engine]").selectOption("memory");
    await page.locator("#test-database").click();
    await expect(page.locator("#message")).toHaveText("The database answers.");
    expect(errors).toEqual([]);
  });
});

test.describe("the pages of a signed-in administrator", () => {
  test.beforeEach(async ({ page }) => {
    await signIn(page);
  });

  // Each area of the configuration with the fields its script needs and fills.
  const AREAS = [
    ["teams", "Teams", ["#add-team [name=name]"], "#team-rows tr"],
    ["users", "Users", ["#add-user [name=username]"], "#user-rows tr"],
    ["running", "Running settings", [
      "#running-settings [name=body_limit]",
      "#running-settings [name=pool_size]",
      "#running-settings [name=request_timeout]",
      "#running-settings [name=allowed_hosts]",
    ], "#setting-rows tr"],
    ["database", "Database", [
      "#database-settings [name=engine]",
      "#database-settings [name=allow_unencrypted]",
      "#database-settings option[value=memory]",
    ], "#setting-rows tr"],
    ["startup", "Start-up settings", [
      "#startup-settings [name=listen]",
      "#startup-settings [name=tls_certificate]",
      "#startup-settings [name=tls_key]",
      "#startup-settings [name=http_listen]",
    ], "#setting-rows tr"],
    ["certificates", "Certificates", [
      "#certificate-status",
      "#reload-certificate",
    ], "#certificate-rows tr"],
    ["retention", "Retention", [
      "#retention-settings [name=enabled]",
      "#retention-settings [name=runMonths]",
      "#retention-settings [name=runLimit]",
      "#retention-settings [name=historyMonths]",
    ], "#retention-settings"],
  ];

  test("the configuration entry has a side menu with one page per area", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/config");
    await expect(page).toHaveURL(/\/config\/teams$/);
    for (const [area, title, fields, filled] of AREAS) {
      await page.locator(".side").getByRole("link", { name: title, exact: true }).click();
      await expect(page).toHaveURL(new RegExp("/config/" + area + "$"));
      await expect(page.locator("h1")).toHaveText(title);
      await expect(page.locator(".side [aria-current=page]")).toHaveText(title);
      await present(page, fields);
      await expect(page.locator(filled).first(), area).toBeVisible();
      await expect(page.locator("#message")).toBeHidden();
    }
    expect(errors).toEqual([]);
  });

  test("a team is created from its area", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/config/teams");
    await page.locator("#add-team [name=name]").fill("browser");
    await page.locator("#add-team button[type=submit]").click();
    await expect(page.locator("#team-rows")).toContainText("browser");
    expect(errors).toEqual([]);
  });

  test("the map is drawn with its filters", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/map");
    await present(page, [
      "#map-filters [name=faulty]",
      "#map-filters [name=impacted]",
      "#map-filters [name=healthy]",
      "#map-team",
      "#map-filters [name=name]",
      "#map-clear",
      "#fault-service",
    ]);
    await expect(page.locator("#map-state")).toContainText("services shown");
    await page.locator("#map-filters [name=name]").fill("nothing");
    await expect(page.locator("#map")).toContainText("No service to show.");
    expect(errors).toEqual([]);
  });

  test("the API page lists endpoints with its filters", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/api");
    await present(page, [
      "#api-service",
      "#api-team",
      "#api-filters [name=method]",
      "#api-filters [name=path]",
      "#api-filters [name=version]",
    ]);
    await expect(page.locator("#api-state")).toContainText("endpoints shown");
    await page.locator("#api-filters [name=method]").selectOption("GET");
    await page.locator("#api-filters button[type=submit]").click();
    await expect(page.locator("#api-state")).toContainText("method GET");
    expect(errors).toEqual([]);
  });

  test("the history has one area per kind", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/history");
    await expect(page).toHaveURL(/\/history\/outages$/);
    for (const [name, title] of [
      ["Broken contracts", "Broken contracts"],
      ["Configuration changes", "Configuration changes"],
      ["Outages", "Outages and faulty marks"],
    ]) {
      await page.locator(".side").getByRole("link", { name }).click();
      await expect(page.locator("h1")).toHaveText(title);
    }
    await page.goto("/history/changes");
    await page.getByRole("link", { name: "removed teams" }).click();
    await expect(page).toHaveURL(/kind=team_removed/);
    expect(errors).toEqual([]);
  });

  test("a narrow screen keeps every entry and does not scroll sideways", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    for (const path of ["/config/users", "/config/database", "/history/outages", "/map", "/api", "/api/reference"]) {
      await page.goto(path);
      await expect(page.getByRole("link", { name: "Configuration", exact: true })).toBeVisible();
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, path).toBeLessThanOrEqual(0);
    }
  });
});
