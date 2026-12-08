// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The sign-in page and the account page.
"use strict";

async function showAccount() {
  const account = await signedIn();
  byId("who").textContent = account.username;
  byId("role").textContent = account.role;
  byId("account").hidden = false;
  byId("must-change").hidden = !account.must_change_password;
  byId("no-role").hidden = account.must_change_password || account.role !== "untrusted";
}

if (byId("sign-in")) {
  onSubmit(byId("sign-in"), async (values) => {
    await call("POST", "/session", values);
    location.assign("/account");
  });
  onSubmit(byId("register"), async (values) => {
    await call("POST", "/accounts", values);
    say("Account created. You can sign in; an administrator gives it a role.");
  });
}

if (byId("account")) {
  onSubmit(byId("change-password"), async (values) => {
    await call("PUT", "/session/password", values);
    await showAccount();
    say("Password changed.");
  });
  byId("sign-out").addEventListener("click", () => attempt(async () => {
    await call("DELETE", "/session");
    location.assign("/login");
  }));
  attempt(showAccount);
}
