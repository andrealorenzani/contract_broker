// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

const { defineConfig } = require("@playwright/test");

const port = Number(process.env.BROWSER_CHECK_PORT || 18095);
const launcher = port + 1;
// Holds the set-up token of a broker that lives only as long as the run.
const printed = "test-results-launcher/address.txt";

module.exports = defineConfig({
  testDir: ".",
  // One broker and one account: the pages are checked one after the other.
  workers: 1,
  forbidOnly: !!process.env.CI,
  reporter: "list",
  use: { baseURL: "http://127.0.0.1:" + port },
  metadata: { launcher: printed },
  projects: [{ name: "firefox", use: { browserName: "firefox" } }],
  webServer: [
    {
      command: "sh broker.sh " + port,
      url: "http://127.0.0.1:" + port + "/health",
      reuseExistingServer: false,
    },
    {
      // Without a database, so that the set-up page is served.
      command: "sh launcher.sh " + launcher + " " + printed,
      url: "https://127.0.0.1:" + launcher + "/static/style.css",
      ignoreHTTPSErrors: true,
      reuseExistingServer: false,
    },
  ],
});
