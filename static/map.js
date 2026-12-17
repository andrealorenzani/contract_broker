// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The map page: services grouped by team, their calls, filters, the faulty services with the
// reason of each, and the faulty mark.
"use strict";

// Who is offered the faulty mark. The broker checks every request itself.
const MARKS_FAULTS = ["writer", "admin"];

function shape(name, attributes) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  return node;
}

// The group of the services that no team owns. A team name has no space, so none can clash.
const NO_TEAM = "No team";

// The level shown for a service: its fault first, then its strongest notification.
function levelOf(service, notifications) {
  if (service.faulty) return "faulty";
  const levels = notifications.filter((n) => n.service === service.name).map((n) => n.level);
  if (levels.includes("red")) return "red";
  return levels.includes("yellow") ? "yellow" : "healthy";
}

// The services that pass the filters, and the lines between two of them. A service passes the
// status filters when any selected one applies; the team and the name narrow the result.
function filterMap(data, filters) {
  // One service asked for: it and those it calls or is called by.
  const near = new Set([filters.focus]);
  for (const line of data.calls) {
    if (line.caller === filters.focus) near.add(line.callee);
    if (line.callee === filters.focus) near.add(line.caller);
  }
  const services = data.services.filter((service) => {
    const level = levelOf(service, data.notifications);
    const impacted = data.notifications.some((n) => n.service === service.name);
    const statuses = [
      filters.faulty && Boolean(service.faulty),
      filters.impacted && impacted,
      filters.healthy && level === "healthy",
    ];
    const anyStatus = !(filters.faulty || filters.impacted || filters.healthy);
    const team = !filters.team || (service.team || NO_TEAM) === filters.team;
    const wanted = (filters.name || "").trim().toLowerCase();
    const named = [service.name, service.alias || ""]
      .some((name) => name.toLowerCase().includes(wanted));
    const close = !filters.focus || near.has(service.name);
    return (anyStatus || statuses.some(Boolean)) && team && named && close;
  });
  const shown = new Set(services.map((service) => service.name));
  const calls = data.calls.filter((line) => shown.has(line.caller) && shown.has(line.callee));
  return { services, calls };
}

// The filters that are on, in words.
function describeFilters(filters) {
  const on = [];
  if (filters.focus) on.push(filters.focus + " and its direct neighbours");
  const statuses = ["faulty", "impacted", "healthy"].filter((name) => filters[name]);
  if (statuses.length) on.push("status " + statuses.join(" or "));
  if (filters.team) on.push("team " + filters.team);
  if ((filters.name || "").trim()) on.push("name containing \"" + filters.name.trim() + "\"");
  return on.length ? "Filters on: " + on.join("; ") + "." : "No filter is on.";
}

// One group per team, by name, with the services no team owns last.
function groupByTeam(services) {
  const groups = new Map();
  for (const service of services) {
    const team = service.team || NO_TEAM;
    if (!groups.has(team)) groups.set(team, []);
    groups.get(team).push(service);
  }
  return [...groups].sort(([a], [b]) =>
    (a === NO_TEAM) - (b === NO_TEAM) || a.localeCompare(b));
}

// Places the team circles in rows and the services of each on a circle inside it. Everything is
// sorted, so the same services keep their places.
function layoutMap(services, rowWidth) {
  const places = new Map();
  const circles = [];
  let x = 0;
  let y = 0;
  let rowHeight = 0;
  let width = 0;
  for (const [team, members] of groupByTeam(services)) {
    const inner = members.length === 1 ? 0 : Math.max(60, members.length * 18);
    const radius = inner + 90;
    const cell = 2 * radius + 80;
    if (x > 0 && x + cell > rowWidth) {
      y += rowHeight;
      x = 0;
      rowHeight = 0;
    }
    const cx = x + cell / 2;
    const cy = y + radius + 40;
    circles.push({ team, cx, cy, r: radius });
    members.forEach((service, i) => {
      const angle = (2 * Math.PI * i) / members.length - Math.PI / 2;
      places.set(service.name, {
        x: cx + inner * Math.cos(angle),
        y: cy + inner * Math.sin(angle),
      });
    });
    x += cell;
    width = Math.max(width, x);
    rowHeight = Math.max(rowHeight, 2 * radius + 60);
  }
  return { places, circles, width, height: y + rowHeight };
}

// Team circles, then the lines, then the services. Each line is two halves: yellow near the
// caller, green near the service called.
// The API versions of a line, such as "v1, v2"; empty when no path carries one.
function apiVersions(line) {
  const found = (line.endpoints || []).map((entry) => entry.apiVersion).filter(Boolean);
  return [...new Set(found)].sort().join(", ");
}

// Every endpoint of a line with its API version.
function describeCall(line) {
  const endpoints = (line.endpoints || []).map(
    (entry) => entry.endpoint + " (" + (entry.apiVersion || "unversioned") + ")");
  return [line.caller + " calls " + line.callee, ...endpoints].join("\n");
}

function drawMap(data, onSelect) {
  const { places, circles, width, height } = layoutMap(data.services, 1400);
  const drawing = shape("svg", {
    viewBox: "0 0 " + width + " " + height, width: "100%", role: "img",
    "aria-label": "Services by team and their calls",
  });
  drawing.style.maxWidth = width + "px";
  for (const circle of circles) {
    const group = shape("g", { class: "group" });
    const title = shape("text", {
      x: circle.cx, y: circle.cy - circle.r - 8, "text-anchor": "middle",
    });
    title.textContent = circle.team;
    group.append(shape("circle", { cx: circle.cx, cy: circle.cy, r: circle.r }), title);
    drawing.append(group);
  }
  const pairs = new Set(data.calls.map((line) => line.caller + " " + line.callee));
  for (const line of data.calls) {
    const from = places.get(line.caller);
    const to = places.get(line.callee);
    const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    // Two services that call each other get two lines side by side.
    const shift = pairs.has(line.callee + " " + line.caller) ? 4 : 0;
    const dx = (-(to.y - from.y) / length) * shift;
    const dy = ((to.x - from.x) / length) * shift;
    const x = (from.x + to.x) / 2 + dx;
    const y = (from.y + to.y) / 2 + dy;
    const group = shape("g", { class: "call" });
    const detail = shape("title", {});
    detail.textContent = describeCall(line);
    group.append(
      detail,
      shape("line", { x1: from.x + dx, y1: from.y + dy, x2: x, y2: y, class: "caller" }),
      shape("line", { x1: x, y1: y, x2: to.x + dx, y2: to.y + dy, class: "callee" }),
    );
    const versions = apiVersions(line);
    if (versions) {
      const label = shape("text", { x: x + dx, y: y + dy - 4, "text-anchor": "middle" });
      label.textContent = versions;
      group.append(label);
    }
    drawing.append(group);
  }
  for (const service of data.services) {
    const place = places.get(service.name);
    const level = levelOf(service, data.notifications);
    const marked = service.name === data.focus ? " focus" : "";
    const group = shape("g", { class: "node " + level + marked, tabindex: "0", role: "link" });
    const label = shape("text", { x: place.x, y: place.y + 26, "text-anchor": "middle" });
    label.textContent = service.alias ? service.name + " (" + service.alias + ")" : service.name;
    group.append(shape("circle", { cx: place.x, cy: place.y, r: 12 }), label);
    if (service.faulty) group.append(...severityBadge(service.faulty, place));
    group.addEventListener("click", () => onSelect(service));
    group.addEventListener("keydown", (event) => {
      if (event.key === "Enter") onSelect(service);
    });
    drawing.append(group);
  }
  return drawing;
}

// The severity of a faulty service, written above its node, and what was said about it as the
// hint of the node.
function severityBadge(fault, place) {
  const width = fault.severity.length * 7.5 + 12;
  const group = shape("g", { class: "severity " + fault.severity.toLowerCase() });
  const words = shape("text", { x: place.x, y: place.y - 19, "text-anchor": "middle" });
  words.textContent = fault.severity;
  group.append(shape("rect", {
    x: place.x - width / 2, y: place.y - 31, width, height: 16, rx: 8,
  }), words);
  const hint = shape("title", {});
  hint.textContent = "Faulty, " + fault.severity
    + (fault.description ? ": " + fault.description : "");
  return [hint, group];
}

const serviceLink = (name) => link("/services/" + segment(name), name);

function describeNotification(notification) {
  const why = notification.level === "red" ? " calls " : " is called by ";
  const item = element("li", notification.level + ": ");
  item.append(serviceLink(notification.service), why, serviceLink(notification.fault),
    ", which is faulty");
  return item;
}

// A faulty service in the side panel: its severity, its description in full, who and since when.
function describeFault(service) {
  const fault = service.faulty;
  const item = element("li");
  item.append(badge(fault.severity, fault.severity.toLowerCase()), " ",
    serviceLink(service.name));
  const why = element("p", fault.description || "No description was given.");
  why.className = fault.description ? "why-faulty" : "muted";
  const who = element("p", "since " + when(fault.setAt) + ", set by " + fault.setBy);
  who.className = "muted";
  item.append(why, who);
  return item;
}

let mapData = { services: [], calls: [], notifications: [] };
// The service the address asks for, until the filters are cleared.
let focus = new URLSearchParams(location.search).get("service") || "";

function mapFilters() {
  const fields = byId("map-filters").elements;
  return {
    faulty: fields.namedItem("faulty").checked,
    impacted: fields.namedItem("impacted").checked,
    healthy: fields.namedItem("healthy").checked,
    team: fields.namedItem("team").value,
    name: fields.namedItem("name").value,
    focus,
  };
}

function renderMap() {
  const filters = mapFilters();
  const { services, calls } = filterMap(mapData, filters);
  byId("map-state").textContent = describeFilters(filters)
    + " " + services.length + " of " + mapData.services.length + " services shown.";
  const shown = { services, calls, notifications: mapData.notifications, focus };
  byId("map").replaceChildren(services.length
    ? drawMap(shown, (service) => location.assign("/teams?service=" + segment(service.name) + "#service-" + segment(service.name)))
    : element("p", "No service to show."));
  showFocused(byId("map"));
}

// On a narrow screen the map scrolls sideways: the service asked for is brought into view.
function showFocused(box) {
  const node = box.querySelector(".node.focus circle");
  if (!node) return;
  const from = node.getBoundingClientRect().left - box.getBoundingClientRect().left;
  box.scrollLeft += from - box.clientWidth / 2;
}

const chosenService = () =>
  mapData.services.find((entry) => entry.name === byId("fault-service").value);

const countDescription = counted(byId("fault-description"), byId("fault-count"));

// The form of the mark for the chosen service: its fault, or an empty one of severity HIGH.
function showFaultState() {
  const service = chosenService();
  const faulty = service && service.faulty;
  byId("fault-severity").value = faulty ? faulty.severity : "HIGH";
  byId("fault-description").value = faulty ? faulty.description : "";
  countDescription();
  byId("fault-toggle").textContent = faulty ? "Update the fault" : "Mark as faulty";
  byId("fault-clear").hidden = !faulty;
  byId("fault-state").textContent = faulty
    ? "Faulty since " + when(faulty.setAt) + ", set by " + faulty.setBy + "."
    : "Not marked as faulty.";
  byId("fault-page").href = service ? "/services/" + segment(service.name) : "/";
}

async function showMap() {
  const account = await signedIn();
  mapData = await call("GET", "/map");
  const names = mapData.services.map((service) => service.name);
  const teams = groupByTeam(mapData.services).map(([team]) => team);
  fill(byId("map-team"), [option("", "All teams")], teams);
  fill(byId("fault-service"), [], names);
  if (names.includes(focus)) byId("fault-service").value = focus;
  byId("fault-panel").hidden = !MARKS_FAULTS.includes(account.role) || !mapData.services.length;
  showFaultState();
  renderMap();
  byId("faulty-list").replaceChildren(
    ...mapData.services.filter((service) => service.faulty).map(describeFault));
  byId("notifications").replaceChildren(...mapData.notifications.map(describeNotification));
}

async function changeFault(method, details) {
  const path = "/admin/services/" + segment(byId("fault-service").value) + "/fault";
  await call(method, path, details);
  await showMap();
}

byId("map-filters").addEventListener("input", renderMap);
byId("map-filters").addEventListener("submit", (event) => event.preventDefault());
byId("map-clear").addEventListener("click", () => {
  byId("map-filters").reset();
  focus = "";
  history.replaceState(null, "", "/map");
  renderMap();
});
byId("fault-service").addEventListener("change", showFaultState);
byId("fault-form").addEventListener("submit", (event) => {
  event.preventDefault();
  attempt(() => changeFault("PUT", {
    severity: byId("fault-severity").value,
    description: byId("fault-description").value.trim(),
  }));
});
byId("fault-clear").addEventListener("click", () => attempt(() => changeFault("DELETE")));
attempt(showMap);
