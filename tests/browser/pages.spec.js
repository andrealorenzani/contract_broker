// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The pages with their scripts in a real browser: a script error or a missing field fails.
// covers: REQ-110

const fs = require("node:fs");
const { test, expect } = require("@playwright/test");

const PASSWORD = "browser-check-password";

// The splash screen is checked in splash.spec.js; here it is recorded as already shown, because an
// open modal dialog would block every click of the pages.
const VERSION = fs
  .readFileSync(__dirname + "/../../Cargo.toml", "utf8")
  .match(/^version = "([^"]+)"/m)[1];
test.beforeEach(async ({ context }) => {
  await context.addInitScript((version) => {
    try {
      window.localStorage.setItem("contract-broker.splash", version);
    } catch (error) {
      // Storage may be refused on some origins.
    }
  }, VERSION);
});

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

async function present(page, selectors) {
  for (const selector of selectors) {
    await expect(page.locator(selector), selector).toHaveCount(1);
  }
}

// Signs in as the administrator; the initial password is replaced the first time.
async function signIn(page) {
  for (const password of [PASSWORD, "password"]) {
    const answer = await page.request.post("/api/v1/session", {
      headers: { Origin: new URL(test.info().project.use.baseURL).origin },
      data: { username: "admin", password },
    });
    if (!answer.ok()) continue;
    if (password === "password") {
      await page.goto("/account");
      await page.locator("#change-password [name=current]").fill(password);
      await page.locator("#change-password [name=new]").fill(PASSWORD);
      await page.locator("#change-password button[type=submit]").click();
      await expect(page.locator("#message")).toHaveText("Password changed.");
    }
    return;
  }
  throw new Error("the administrator cannot sign in");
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

  test("the configuration page shows every section and field", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/config");
    for (const section of ["#teams", "#users", "#running", "#database", "#startup"]) {
      await expect(page.locator(section)).toBeVisible();
    }
    await present(page, [
      "#add-team [name=name]",
      "#add-user [name=username]",
      "#running-settings [name=body_limit]",
      "#running-settings [name=pool_size]",
      "#running-settings [name=request_timeout]",
      "#running-settings [name=allowed_hosts]",
      "#database-settings [name=engine]",
      "#database-settings [name=allow_unencrypted]",
      "#database-settings option[value=memory]",
      "#startup-settings [name=listen]",
      "#startup-settings [name=tls_certificate]",
      "#startup-settings [name=tls_key]",
      "#startup-settings [name=http_listen]",
      "#certificate-status",
      "#reload-certificate",
    ]);
    await expect(page.locator("#setting-rows tr").first()).toBeVisible();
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

  test("the history page shows the configuration changes", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/history");
    await present(page, ["#configuration-changes"]);
    await expect(page.locator("main h2")).toHaveCount(3);
    await page.getByRole("link", { name: "removed teams" }).click();
    await expect(page).toHaveURL(/kind=team_removed/);
    expect(errors).toEqual([]);
  });
});
