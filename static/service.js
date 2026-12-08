// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The faulty mark of a service page, for who may change it. The broker checks every request.
"use strict";

const faultForm = byId("fault-form");
const faultPath = "/admin/services/" + segment(faultForm.dataset.service) + "/fault";

// The page is written by the broker: it is read again to show the new state.
async function changeFault(method, details) {
  await signedIn();
  await call(method, faultPath, details);
  location.reload();
}

counted(byId("fault-description"), byId("fault-count"));
faultForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const details = Object.fromEntries(new FormData(faultForm));
  // A form sends new lines as two characters; the broker takes one.
  details.description = faultForm.elements.namedItem("description").value.trim();
  attempt(() => changeFault("PUT", details));
});
byId("fault-clear")?.addEventListener("click", () => attempt(() => changeFault("DELETE")));
