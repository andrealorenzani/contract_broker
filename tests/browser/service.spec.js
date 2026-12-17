// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The API reference, the service page and the map of a published service in a real browser.
// covers: REQ-167, REQ-168, REQ-169, REQ-170, REQ-183, REQ-184, REQ-187, REQ-193

const { test, expect } = require("@playwright/test");
const { signIn, skipSplash, watch } = require("./support");
const orders = require("./orders-api.json");

// A document made to break a careless reader: markup in every text, addresses, a reference that
// goes round, names every object has, and far more nesting than is drawn.
function hostile() {
  const markup = "<img src=x onerror=\"document.title='run'\">";
  const wide = {};
  for (let i = 0; i < 60; i += 1) wide["field" + i] = { $ref: "#/components/schemas/Wide" };
  let deep = { type: "string" };
  for (let i = 0; i < 40; i += 1) deep = { type: "object", properties: { deeper: deep } };
  return {
    openapi: "3.1.0",
    info: { title: markup, version: "1", description: markup },
    servers: [{ url: "https://elsewhere.example/api" }],
    externalDocs: { url: "javascript:alert(1)" },
    tags: [{ name: markup, description: markup }],
    paths: {
      ["/" + markup]: {
        post: {
          tags: [markup],
          summary: markup,
          parameters: [{ $ref: "#/__proto__" }, { $ref: "#/constructor/prototype" },
            { name: markup, in: "query", schema: { enum: [markup] } }],
          requestBody: { content: { [markup]: { schema: { $ref: "#/components/schemas/Wide" } } } },
          responses: {
            200: {
              description: markup,
              content: { "application/json": { schema: deep, example: { __proto__: null, markup } } },
            },
            [markup]: { $ref: "https://elsewhere.example/response.json" },
          },
        },
      },
    },
    components: {
      schemas: {
        Wide: { type: "object", properties: wide },
        Loop: { $ref: "#/components/schemas/Loop" },
        Out: { $ref: "https://elsewhere.example/schema.json" },
      },
    },
  };
}

// Publishes the documents as the build plugin does, with a new token of one team.
async function publish(page) {
  const origin = new URL(test.info().project.use.baseURL).origin;
  const session = await (await page.request.get("/api/v1/session")).json();
  const admin = { Origin: origin, "X-CSRF-Token": session.csrf_token };
  await page.request.post("/api/v1/admin/teams", { headers: admin, data: { name: "shop" } });
  const issued = await page.request.post("/api/v1/admin/teams/shop/token", {
    headers: { ...admin, "Content-Type": "application/json" },
  });
  const headers = { Authorization: "Bearer " + (await issued.json()).token };
  const put = async (path, data) => {
    const answer = await page.request.put("/api/v1/services/" + path, { headers, data });
    expect(answer.ok(), path + " " + (await answer.text())).toBeTruthy();
  };
  for (const service of ["shop-orders", "shop-hostile", "shop-web"]) {
    await put(service + "/registration", {});
  }
  await put("shop-orders/versions/2.4.0/endpoints", orders);
  await put("shop-hostile/versions/1/endpoints", hostile());
  await put("shop-web/versions/1.0/clients", {
    schemaVersion: 1, service: "shop-web", version: "1.0", unresolved: [],
    calls: [{ id: "c", provider: "shop-orders", method: "GET", path: "/v1/orders/{orderId}" }],
  });
  const run = await page.request.post("/api/v1/services/shop-web/versions/1.0/verifications", {
    headers,
    data: {
      environment: "test", outcome: "fail", findings: [{
        check: "broken_contract", status: "fail", consumer: "shop-web", provider: "shop-orders",
        call: "GET /v1/orders/{orderId}", counterpartVersion: "2.4.0", message: "a field is gone",
      }],
    },
  });
  expect(run.ok()).toBeTruthy();
}

test.describe("a published service", () => {
  test.beforeEach(async ({ context, page }) => {
    await skipSplash(context);
    await signIn(page);
    await publish(page);
  });

  test("its reference shows every operation by tag and every schema", async ({ page }) => {
    const errors = watch(page);
    const outside = [];
    const origin = new URL(test.info().project.use.baseURL).origin;
    page.on("request", (request) => {
      if (!request.url().startsWith(origin)) outside.push(request.url());
    });
    await page.goto("/api/reference?service=shop-orders");
    await expect(page.locator("section.tag > h3")).toHaveText(["orders", "catalog", "default"]);
    const operations = Object.values(orders.paths).flatMap(
      (item) => Object.keys(item).filter((key) => key !== "parameters"));
    await expect(page.locator(".op")).toHaveCount(operations.length);
    await page.locator("#ref-expand").click();
    for (const path of Object.keys(orders.paths)) {
      await expect(page.locator(".op .path", { hasText: path }).first(), path).toBeVisible();
    }
    // The body of "place an order": nested references are resolved down to their fields.
    const placed = page.locator(".op.post");
    for (const field of ["customer", "address", "countryCode", "lines", "sku", "currency"]) {
      await expect(placed.locator(".tree .name", { hasText: field }).first(), field).toBeAttached();
    }
    await expect(placed).toContainText("422");
    await expect(placed).toContainText("The request is not valid");
    await expect(page.locator(".op.get").first()).toContainText("allowed: ");
    await expect(page.locator(".op.delete")).toContainText("Identifier of the order");
    for (const name of Object.keys(orders.components.schemas)) {
      const summary = page.locator(".model > summary", {
        has: page.locator(".name", { hasText: new RegExp("^" + name + "$") }),
      });
      await summary.click();
      await expect(summary.locator("xpath=..").locator(":scope > .tree"), name).toBeVisible();
    }
    await expect(page.locator("#schemas")).toContainText("see Category");
    await expect(page.locator("#schemas")).toContainText("external reference, not loaded");
    await page.locator("#ref-filter").fill("products");
    await expect(page.locator(".op:visible")).toHaveCount(1);
    // The caller is named on the operation it calls, and its address opens that operation.
    await page.goto("/api/reference?service=shop-orders#GET%20%2Fv1%2Forders%2F%7Bx%7D");
    await page.reload();
    await expect(page.locator(".op[open]")).toHaveCount(1);
    await expect(page.locator(".op[open] .called")).toContainText("shop-web");
    expect(outside).toEqual([]);
    expect(errors).toEqual([]);
  });

  test("a hostile document is only text and stays bounded", async ({ page }) => {
    const errors = watch(page);
    const outside = [];
    page.on("request", (request) => {
      if (request.url().includes("elsewhere") || request.url().endsWith("/x")) {
        outside.push(request.url());
      }
    });
    await page.goto("/api/reference?service=shop-hostile");
    await page.locator("#ref-expand").click();
    await expect(page.locator(".op[open] .op-body")).toBeVisible();
    for (const card of await page.locator(".model").all()) {
      await card.locator("summary").first().click();
    }
    await expect(page.locator("#reference img")).toHaveCount(0);
    await expect(page.locator("#reference a[href^='javascript'], #reference a[href*='elsewhere']"))
      .toHaveCount(0);
    expect(await page.title()).toBe("API reference - Contract broker");
    expect(await page.locator(".tree .field").count()).toBeLessThan(10000);
    await expect(page.locator("#reference")).toContainText("More is not shown");
    await expect(page.locator("#reference")).toContainText("deeper levels not shown");
    expect(outside).toEqual([]);
    expect(errors).toEqual([]);
  });

  test("it is marked as faulty from its page and the map says why", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/services/shop-orders");
    await expect(page.locator("#fault-form")).toBeHidden();
    await page.locator("#report > summary").click();
    await expect(page.locator("#fault-form [name=severity]")).toHaveValue("HIGH");
    await page.locator("#fault-description").fill("The database is full.\nRetrying.");
    await expect(page.locator("#fault-count")).toHaveText("31 of 500 characters");
    await page.locator("#fault-form button[type=submit]").click();
    await expect(page.locator(".hero")).toContainText("Faulty: HIGH");
    await expect(page.locator(".why-faulty")).toContainText("The database is full.");

    await page.getByRole("link", { name: "On the map" }).click();
    await expect(page.locator("#map-state")).toContainText("shop-orders and its direct neighbours");
    await expect(page.locator("#map .severity")).toHaveText("HIGH");
    await expect(page.locator("#faulty-list")).toContainText("The database is full.");
    await expect(page.locator("#faulty-list")).toContainText("HIGH");
    await expect(page.locator("#fault-severity")).toHaveValue("HIGH");
    await page.locator("#fault-severity").selectOption("CRITICAL");
    await page.locator("#fault-toggle").click();
    await expect(page.locator("#map .severity.critical")).toHaveText("CRITICAL");
    await page.locator("#fault-clear").click();
    await expect(page.locator("#faulty-list li")).toHaveCount(0);
    // A service that is not faulty offers HIGH again.
    await expect(page.locator("#fault-severity")).toHaveValue("HIGH");

    await page.goto("/services/shop-web");
    // Each check has its icon and says its status in words. Earlier checks published more runs.
    const rows = await page.locator(".check-row").count();
    await expect(page.locator(".check-row .badge svg")).toHaveCount(rows);
    await expect(page.locator(".check-row .badge").first()).toHaveText("failed");
    await page.locator("#verification > summary").click();
    await page.locator(".run > summary").first().click();
    await page.locator(".check-row code").first().click();
    await expect(page).toHaveURL(/\/api\/reference\?service=shop-orders#/);
    await expect(page.locator(".op[open]")).toHaveCount(1);
    expect(errors).toEqual([]);
  });

  test("the reference has buttons to what is related", async ({ page }) => {
    const errors = watch(page);
    await page.goto("/api/reference?service=shop-orders");
    await page.getByRole("button", { name: "Endpoint list" }).click();
    await expect(page).toHaveURL(/\/teams\?service=shop-orders#service-shop-orders/);
    expect(errors).toEqual([]);
  });

  test("an administrator imports API files, after saying what is replaced", async ({ page }) => {
    const errors = watch(page);
    const questions = [];
    page.on("dialog", (dialog) => {
      questions.push(dialog.message());
      dialog.accept();
    });
    const file = (name, text) => ({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
    const open = JSON.stringify({ openapi: "3.0.3", info: { title: "a", version: "1" }, paths: {} });
    await page.goto("/api");
    await page.getByRole("button", { name: "Add external API" }).click();
    await page.locator("#import-version").fill("9.9");
    await page.locator("#import-files").setInputFiles([
      file("shop-one.json", open),
      file("shop-two.yaml", "swagger: '2.0'\ninfo: {title: t, version: '1'}\npaths: {}\n"),
      file("shop-three.yml", "openapi: 3.0.3\npaths: {}\n"),
      file("notes.txt", "words"),
      file("shop-bad.json", "{}"),
    ]);
    await page.locator("#import-start").click();
    const outcome = page.locator("#import-outcome li");
    await expect(outcome).toHaveCount(5);
    await expect(outcome.filter({ hasText: "imported as" })).toHaveCount(3);
    await expect(outcome.filter({ hasText: "notes.txt: refused" })).toHaveCount(1);
    await expect(outcome.filter({ hasText: "shop-bad.json: refused" })).toHaveCount(1);
    await expect(outcome.filter({ hasText: "shop-two.yaml: imported" })).toContainText("converted");
    await page.locator("#import-start").click();
    await expect.poll(() => questions.length).toBe(2);
    expect(questions[1]).toContain("shop-one 9.9");
    await expect(outcome.filter({ hasText: "imported as" })).toHaveCount(3);
    expect(errors.filter((error) => !error.includes("422") && !error.includes("404"))).toEqual([]);
  });

  test("its pages fit a narrow screen", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    for (const path of ["/services/shop-web", "/api/reference?service=shop-orders"]) {
      await page.goto(path);
      if (path.startsWith("/api")) await page.locator("#ref-expand").click();
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, path).toBeLessThanOrEqual(0);
    }
  });
});
